//! Standalone CLI/JSON helper binary for DropArc's Go + Wails v3 shell.
//! Protocol: reads ONE JSON request per line on stdin, writes zero or more
//! `{"type":"progress",...}` lines and ONE final `{"type":"ok",...}` or
//! `{"type":"err","error":"..."}` line on stdout. Never panics, never opens a shell or network.
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn esc_json(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn emit(line: &str) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Minimal key extractor for flat JSON request lines (keeps `crates/engine` zero new deps).
fn json_str<'a>(line: &'a str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let rest = line.split_once(&needle)?.1;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn json_u32(line: &str, key: &str) -> Option<u32> {
    let needle = format!("\"{key}\":");
    let rest = line.split_once(&needle)?.1.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn handle(line: &str) -> Result<String, String> {
    let id = json_str(line, "id").unwrap_or_default();
    let op = json_str(line, "op").ok_or("missing 'op' field")?;
    let payload = match op.as_str() {
        "ping" => "\"pong\"".to_string(),
        "version" => format!("\"{}\"", env!("CARGO_PKG_VERSION")),
        "targets" => {
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let ts = droparc_engine::targets(&PathBuf::from(input));
            let items: Vec<String> = ts.iter().map(|t| format!("\"{}\"", esc_json(t))).collect();
            format!("[{}]", items.join(","))
        }
        "convert" => {
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let target = json_str(line, "target").ok_or("missing 'target'")?;
            emit(&format!("{{\"type\":\"progress\",\"id\":\"{}\",\"pct\":10}}", esc_json(&id)));
            let outs = droparc_engine::convert_all(&PathBuf::from(input), &target)?;
            emit(&format!("{{\"type\":\"progress\",\"id\":\"{}\",\"pct\":100}}", esc_json(&id)));
            let items: Vec<String> = outs.iter().map(|p| format!("\"{}\"", esc_json(&p.display().to_string()))).collect();
            format!("[{}]", items.join(","))
        }
        "pdf_info" => {
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let n = droparc_engine::pdftools::page_count(&PathBuf::from(input))?;
            n.to_string()
        }
        "pdf_split" => {
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let input = PathBuf::from(input);
            let pages: Vec<Vec<usize>> = (0..droparc_engine::pdftools::page_count(&input)?).map(|i| vec![i]).collect();
            let outs = droparc_engine::pdfedit::split(&input, &pages)?;
            let items: Vec<String> = outs.iter().map(|p| format!("\"{}\"", esc_json(&p.display().to_string()))).collect();
            format!("[{}]", items.join(","))
        }
        "pdf_redact" => {
            // Destructive pixel redaction: renders page, overwrites region with solid black,
            // writes fresh rasterized PDF with zero recoverable hidden text layer.
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let page = json_u32(line, "page").unwrap_or(0) as usize;
            let x = json_u32(line, "x").ok_or("missing 'x'")?;
            let y = json_u32(line, "y").ok_or("missing 'y'")?;
            let w = json_u32(line, "w").ok_or("missing 'w'")?;
            let h = json_u32(line, "h").ok_or("missing 'h'")?;
            // The caller measures in pixels of a 144 dpi page.
            let input = PathBuf::from(input);
            let img = droparc_engine::pdftools::render_page(&input, page, 2.0)?;
            let (pw, ph) = (img.width() as f32, img.height() as f32);
            let area = droparc_engine::pdftools::Box01 { page, x: x as f32 / pw, y: y as f32 / ph, w: w as f32 / pw, h: h as f32 / ph };
            let out = droparc_engine::pdftools::redact(&input, &[area], |_| {})?;
            format!("\"{}\"", esc_json(&out.display().to_string()))
        }
        "img_crop" => {
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let x = json_u32(line, "x").unwrap_or(0);
            let y = json_u32(line, "y").unwrap_or(0);
            let w = json_u32(line, "w").ok_or("missing 'w'")?;
            let h = json_u32(line, "h").ok_or("missing 'h'")?;
            let out = droparc_engine::imgtools::crop_image(&PathBuf::from(input), x, y, w, h)?;
            format!("\"{}\"", esc_json(&out.display().to_string()))
        }
        "img_redact" => {
            let input = json_str(line, "input").ok_or("missing 'input'")?;
            let mode = json_str(line, "mode").unwrap_or_else(|| "solid".into());
            let x = json_u32(line, "x").unwrap_or(0);
            let y = json_u32(line, "y").unwrap_or(0);
            let w = json_u32(line, "w").ok_or("missing 'w'")?;
            let h = json_u32(line, "h").ok_or("missing 'h'")?;
            let out = droparc_engine::imgtools::redact_image(
                &PathBuf::from(input),
                &[droparc_engine::imgtools::RedactRect { x, y, w, h, mode }],
            )?;
            format!("\"{}\"", esc_json(&out.display().to_string()))
        }
        other => return Err(format!("unknown op: {other}")),
    };
    Ok(format!("{{\"type\":\"ok\",\"id\":\"{}\",\"result\":{payload}}}", esc_json(&id)))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let id = json_str(&line, "id").unwrap_or_default();
        let res = std::panic::catch_unwind(|| handle(&line));
        match res {
            Ok(Ok(ok)) => emit(&ok),
            Ok(Err(e)) => emit(&format!("{{\"type\":\"err\",\"id\":\"{}\",\"error\":\"{}\"}}", esc_json(&id), esc_json(&e))),
            Err(_) => emit(&format!("{{\"type\":\"err\",\"id\":\"{}\",\"error\":\"engine worker panicked (recovered)\"}}", esc_json(&id))),
        }
    }
}
