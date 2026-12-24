//! Spreadsheets: XLSX / XLS / ODS / CSV / TSV are read into a small table model and written back as
//! XLSX, ODS, CSV, TSV or PDF. Numbers stay numbers and dates stay dates when going to XLSX / ODS.
use std::io::Cursor;
use std::path::Path;

use calamine::{Data, Reader};

use crate::doc::{Block, Doc, Run};
use crate::pdfout::{doc_to_pdf, Opts};
use crate::util::{decode_text, esc, read_bytes, Res, ZipOut};

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Num(f64),
    Bool(bool),
    /// Excel serial date (days since 1899-12-30, fraction = time of day)
    Date(f64),
}

#[derive(Clone, Debug)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
}

// ---- formatting -----------------------------------------------------------------------------------------------

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    // Howard Hinnant's algorithm; z = days since 1970-01-01
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day, hour, minute, second) of an Excel serial.
fn serial_parts(serial: f64) -> (i64, u32, u32, u32, u32, u32) {
    let mut days = serial.floor();
    let mut secs = ((serial - days) * 86400.0).round() as i64;
    if secs >= 86400 {
        secs -= 86400;
        days += 1.0;
    }
    let days = days as i64;
    // Excel's 1900 leap-year bug: serials below 61 are shifted by one day.
    let unix = if days < 61 { days - 25568 } else { days - 25569 };
    let (y, m, d) = civil_from_days(unix);
    (y, m, d, (secs / 3600) as u32, ((secs % 3600) / 60) as u32, (secs % 60) as u32)
}

pub fn serial_to_iso(serial: f64) -> String {
    let (y, m, d, hh, mm, ss) = serial_parts(serial);
    if serial.fract().abs() < 1e-9 {
        format!("{y:04}-{m:02}-{d:02}")
    } else {
        format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}")
    }
}

fn serial_to_ods(serial: f64) -> String {
    let (y, m, d, hh, mm, ss) = serial_parts(serial);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}")
}

pub fn fmt_num(n: f64) -> String {
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

impl Cell {
    pub fn display(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Text(s) => s.clone(),
            Cell::Num(n) => fmt_num(*n),
            Cell::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            Cell::Date(d) => serial_to_iso(*d),
        }
    }
}

/// Text from a CSV file becomes a number only when that can't lose information (no leading zeros, no `+`).
fn infer(s: &str) -> Cell {
    if s.is_empty() {
        return Cell::Empty;
    }
    let t = s.trim();
    if t.eq_ignore_ascii_case("true") {
        return Cell::Bool(true);
    }
    if t.eq_ignore_ascii_case("false") {
        return Cell::Bool(false);
    }
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    let ok_chars = t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | 'e' | 'E'));
    if ok_chars && digits > 0 && digits <= 15 && s == t {
        let body = t.strip_prefix('-').unwrap_or(t);
        let leading_zero = body.len() > 1 && body.starts_with('0') && !body.starts_with("0.");
        if !leading_zero {
            if let Ok(n) = t.parse::<f64>() {
                if n.is_finite() {
                    return Cell::Num(n);
                }
            }
        }
    }
    Cell::Text(s.to_string())
}

// ---- reading --------------------------------------------------------------------------------------------------

fn from_calamine(d: &Data) -> Cell {
    match d {
        Data::Empty => Cell::Empty,
        Data::String(s) => {
            if s.is_empty() {
                Cell::Empty
            } else {
                Cell::Text(s.clone())
            }
        }
        Data::Float(f) => Cell::Num(*f),
        Data::Int(i) => Cell::Num(*i as f64),
        Data::Bool(b) => Cell::Bool(*b),
        Data::DateTime(dt) => {
            if dt.is_duration() {
                let total = (dt.as_f64() * 86400.0).round() as i64;
                Cell::Text(format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60))
            } else {
                Cell::Date(dt.as_f64())
            }
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => Cell::Text(s.clone()),
        Data::Error(e) => Cell::Text(format!("{e}")),
    }
}

fn collect<R>(wb: &mut R) -> Res<Vec<Sheet>>
where
    R: Reader<Cursor<Vec<u8>>>,
    R::Error: std::fmt::Display,
{
    let names = wb.sheet_names();
    let mut out = Vec::new();
    for name in names {
        let range = wb.worksheet_range(&name).map_err(|e| format!("Could not read sheet '{name}': {e}"))?;
        let (r0, c0) = range.start().unwrap_or((0, 0));
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        for _ in 0..r0 {
            rows.push(Vec::new());
        }
        for row in range.rows() {
            let mut cells: Vec<Cell> = vec![Cell::Empty; c0 as usize];
            cells.extend(row.iter().map(from_calamine));
            rows.push(cells);
        }
        out.push(Sheet { name, rows });
    }
    Ok(out)
}

pub fn read_sheets(path: &Path, ext: &str) -> Res<Vec<Sheet>> {
    let bytes = read_bytes(path)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Sheet1").to_string();
    let sheets = match ext {
        "csv" | "tsv" => {
            let text = decode_text(&bytes);
            let delim = if ext == "tsv" { b'\t' } else { sniff_delim(&text) };
            let mut rdr = csv::ReaderBuilder::new().delimiter(delim).has_headers(false).flexible(true).from_reader(text.as_bytes());
            let mut rows = Vec::new();
            for rec in rdr.records() {
                let rec = rec.map_err(|e| format!("Malformed row: {e}"))?;
                rows.push(rec.iter().map(infer).collect());
            }
            vec![Sheet { name: stem, rows }]
        }
        "xlsx" | "xlsm" => {
            let mut wb: calamine::Xlsx<_> = calamine::Xlsx::new(Cursor::new(bytes)).map_err(|e| format!("Could not open workbook: {e}"))?;
            collect(&mut wb)?
        }
        "xls" => {
            let mut wb: calamine::Xls<_> = calamine::Xls::new(Cursor::new(bytes)).map_err(|e| format!("Could not open workbook: {e}"))?;
            collect(&mut wb)?
        }
        "ods" => {
            let mut wb: calamine::Ods<_> = calamine::Ods::new(Cursor::new(bytes)).map_err(|e| format!("Could not open workbook: {e}"))?;
            collect(&mut wb)?
        }
        _ => return Err(format!("Not a spreadsheet: .{ext}")),
    };
    if sheets.iter().all(|s| s.rows.iter().all(|r| r.iter().all(|c| *c == Cell::Empty))) {
        return Err("The spreadsheet is empty".into());
    }
    Ok(sheets)
}

/// CSV from Excel in some locales uses `;`. Pick the delimiter that appears most in the first lines.
fn sniff_delim(text: &str) -> u8 {
    let head: String = text.lines().take(5).collect::<Vec<_>>().join("\n");
    let count = |c: char| head.matches(c).count();
    let (comma, semi, tab) = (count(','), count(';'), count('\t'));
    if tab > comma && tab > semi {
        b'\t'
    } else if semi > comma {
        b';'
    } else {
        b','
    }
}

// ---- writing --------------------------------------------------------------------------------------------------

pub fn to_delimited(sh: &Sheet, delim: u8, bom: bool) -> Res<Vec<u8>> {
    let mut w = csv::WriterBuilder::new().delimiter(delim).flexible(true).from_writer(Vec::new());
    for r in &sh.rows {
        // drop trailing empty cells so rows aren't padded with separators
        let mut cells: Vec<String> = r.iter().map(|c| c.display()).collect();
        while cells.last().map(|c| c.is_empty()).unwrap_or(false) {
            cells.pop();
        }
        w.write_record(&cells).map_err(|e| e.to_string())?;
    }
    let body = w.into_inner().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(body.len() + 3);
    if bom {
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    out.extend(body);
    Ok(out)
}

fn xlsx_name(raw: &str, used: &mut Vec<String>) -> String {
    let mut n: String = raw.chars().map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') { '_' } else { c }).collect();
    n = n.trim_matches('\'').to_string();
    if n.trim().is_empty() {
        n = "Sheet".into();
    }
    let base: String = n.chars().take(28).collect();
    let mut cand: String = n.chars().take(31).collect();
    let mut i = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&cand)) {
        cand = format!("{base} ({i})");
        i += 1;
    }
    used.push(cand.clone());
    cand
}

pub fn to_xlsx(sheets: &[Sheet]) -> Res<Vec<u8>> {
    use rust_xlsxwriter::{Format, Workbook};
    let e = |x: rust_xlsxwriter::XlsxError| format!("Could not write XLSX: {x}");
    let mut wb = Workbook::new();
    let date_fmt = Format::new().set_num_format("yyyy-mm-dd");
    let datetime_fmt = Format::new().set_num_format("yyyy-mm-dd hh:mm:ss");
    let mut used = Vec::new();
    for sh in sheets {
        let ws = wb.add_worksheet();
        ws.set_name(xlsx_name(&sh.name, &mut used)).map_err(e)?;
        for (r, row) in sh.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let (r, c) = (r as u32, c as u16);
                match cell {
                    Cell::Empty => {}
                    Cell::Text(s) => {
                        let s: String = s.chars().take(32000).collect();
                        ws.write_string(r, c, s).map_err(e)?;
                    }
                    Cell::Num(n) => {
                        ws.write_number(r, c, *n).map_err(e)?;
                    }
                    Cell::Bool(b) => {
                        ws.write_boolean(r, c, *b).map_err(e)?;
                    }
                    Cell::Date(d) => {
                        let f = if d.fract().abs() < 1e-9 { &date_fmt } else { &datetime_fmt };
                        ws.write_number_with_format(r, c, *d, f).map_err(e)?;
                    }
                }
            }
        }
        if sh.rows.len() <= 5000 {
            ws.autofit();
        }
    }
    wb.save_to_buffer().map_err(e)
}

pub fn to_ods(sheets: &[Sheet]) -> Res<Vec<u8>> {
    let mut body = String::new();
    for sh in sheets {
        body.push_str(&format!("<table:table table:name=\"{}\">", esc(&sh.name.replace(['[', ']', '*', '?', ':', '/', '\\'], "_"))));
        let width = sh.rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
        body.push_str(&format!("<table:table-column table:number-columns-repeated=\"{width}\"/>"));
        for row in &sh.rows {
            body.push_str("<table:table-row>");
            if row.is_empty() {
                body.push_str("<table:table-cell/>");
            }
            for c in row {
                match c {
                    Cell::Empty => body.push_str("<table:table-cell/>"),
                    Cell::Text(s) => {
                        let mut paras = String::new();
                        for line in esc(s).split('\n') {
                            paras.push_str(&format!("<text:p>{line}</text:p>"));
                        }
                        body.push_str(&format!("<table:table-cell office:value-type=\"string\" calcext:value-type=\"string\">{paras}</table:table-cell>"));
                    }
                    Cell::Num(n) => body.push_str(&format!("<table:table-cell office:value-type=\"float\" office:value=\"{n}\" calcext:value-type=\"float\"><text:p>{}</text:p></table:table-cell>", fmt_num(*n))),
                    Cell::Bool(b) => body.push_str(&format!("<table:table-cell office:value-type=\"boolean\" office:boolean-value=\"{b}\" calcext:value-type=\"boolean\"><text:p>{}</text:p></table:table-cell>", if *b { "TRUE" } else { "FALSE" })),
                    Cell::Date(d) => {
                        let style = if d.fract().abs() < 1e-9 { "ceDate" } else { "ceDateTime" };
                        body.push_str(&format!("<table:table-cell table:style-name=\"{style}\" office:value-type=\"date\" office:date-value=\"{}\" calcext:value-type=\"date\"><text:p>{}</text:p></table:table-cell>", serial_to_ods(*d), serial_to_iso(*d)));
                    }
                }
            }
            body.push_str("</table:table-row>");
        }
        body.push_str("</table:table>");
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:number=\"urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0\" xmlns:calcext=\"urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" office:version=\"1.3\"><office:automatic-styles>\
<number:date-style style:name=\"NDate\"><number:year number:style=\"long\"/><number:text>-</number:text><number:month number:style=\"long\"/><number:text>-</number:text><number:day number:style=\"long\"/></number:date-style>\
<number:date-style style:name=\"NDateTime\"><number:year number:style=\"long\"/><number:text>-</number:text><number:month number:style=\"long\"/><number:text>-</number:text><number:day number:style=\"long\"/><number:text> </number:text><number:hours number:style=\"long\"/><number:text>:</number:text><number:minutes number:style=\"long\"/><number:text>:</number:text><number:seconds number:style=\"long\"/></number:date-style>\
<style:style style:name=\"ceDate\" style:family=\"table-cell\" style:data-style-name=\"NDate\"/><style:style style:name=\"ceDateTime\" style:family=\"table-cell\" style:data-style-name=\"NDateTime\"/></office:automatic-styles><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"
    );
    let mut z = ZipOut::new();
    z.add_stored("mimetype", b"application/vnd.oasis.opendocument.spreadsheet")?;
    z.add(
        "META-INF/manifest.xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>",
    )?;
    z.add("content.xml", content.as_bytes())?;
    z.finish()
}

pub fn to_pdf(sheets: &[Sheet], title: &str) -> Res<Vec<u8>> {
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    let mut max_cols = 0;
    let show_names = sheets.len() > 1;
    let mut first = true;
    for sh in sheets {
        let mut rows: Vec<Vec<String>> = sh.rows.iter().map(|r| r.iter().map(|c| c.display()).collect()).collect();
        while rows.last().map(|r| r.iter().all(|c| c.is_empty())).unwrap_or(false) {
            rows.pop();
        }
        // columns that are empty in every row only waste width
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let keep: Vec<usize> = (0..cols).filter(|c| rows.iter().any(|r| r.get(*c).map(|x| !x.is_empty()).unwrap_or(false))).collect();
        let rows: Vec<Vec<String>> = rows.into_iter().map(|r| keep.iter().map(|c| r.get(*c).cloned().unwrap_or_default()).collect()).collect();
        if rows.is_empty() || keep.is_empty() {
            continue;
        }
        max_cols = max_cols.max(keep.len());
        if !first {
            doc.blocks.push(Block::PageBreak);
        }
        first = false;
        if show_names {
            doc.blocks.push(Block::Heading(2, vec![Run::plain(sh.name.clone())]));
        }
        doc.blocks.push(Block::Table { rows, header: true });
    }
    if doc.blocks.is_empty() {
        return Err("The spreadsheet is empty".into());
    }
    doc_to_pdf(&doc, &Opts { landscape: max_cols > 6, title: title.to_string() })
}
