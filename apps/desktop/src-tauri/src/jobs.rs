//! Every tool runs through `run_op`: one place for progress, cancel, history and undo.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use droparc_engine::media::{self, Ctl};
use droparc_engine::{self as engine, files, imgtools, pdfedit, pdftools};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::logfile::log;
use crate::settings;

type Paths = Vec<PathBuf>;

/// Fractions of the picture or page, measured from the top left.
#[derive(Clone, Debug, Deserialize)]
pub struct Frac {
    #[serde(default)]
    page: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Frac {
    fn px(&self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        let (fw, fh) = (w as f32, h as f32);
        let (x, y) = (((self.x * fw).round() as u32).min(w.saturating_sub(1)), ((self.y * fh).round() as u32).min(h.saturating_sub(1)));
        (x, y, ((self.w * fw).round() as u32).clamp(1, w - x), ((self.h * fh).round() as u32).clamp(1, h - y))
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct StampIn {
    #[serde(flatten)]
    at: Frac,
    /// PNG data URL
    png: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Convert { paths: Paths, target: String },
    ImageCompress { paths: Paths, quality: u8, target_bytes: Option<u64> },
    ImageCrop { path: PathBuf, area: Frac },
    ImageBackground { path: PathBuf, colors: [[u8; 3]; 4], image: Option<PathBuf>, padding: u32, radius: u32, shadow: u32, ratio: String },
    ImageCutout { path: PathBuf, strength: u8 },
    ImageEdit { paths: Paths, rotate: i32, flip_h: bool, flip_v: bool, width: Option<u32>, height: Option<u32>, brightness: i32, contrast: f32, saturation: f32 },
    ImageRedact { path: PathBuf, areas: Vec<Frac>, mode: String },
    ImageClean { paths: Paths },
    ImageText { path: PathBuf },
    ImageQr { path: PathBuf },
    Collage { paths: Paths, columns: u32, gap: u32, color: [u8; 3] },
    PicturesToPdf { paths: Paths },
    PdfOrganize { path: PathBuf, pages: Vec<(usize, i64)> },
    PdfSplit { path: PathBuf, ranges: String },
    PdfMerge { paths: Paths },
    PdfCrop { path: PathBuf, area: Frac, only: Vec<usize> },
    PdfCompress { paths: Paths, level: String },
    PdfLock { path: PathBuf, password: String },
    PdfUnlock { path: PathBuf, password: String },
    PdfNumbers { path: PathBuf },
    PdfSearchable { path: PathBuf },
    PdfText { path: PathBuf },
    PdfRedact { path: PathBuf, areas: Vec<Frac> },
    PdfStamp { path: PathBuf, stamps: Vec<StampIn> },
    MediaCompress { paths: Paths, target_bytes: u64 },
    MediaTrim { path: PathBuf, start: f64, end: f64 },
    MediaSplit { path: PathBuf, at: Vec<f64> },
    MediaSpeed { path: PathBuf, factor: f64 },
    MediaCrop { path: PathBuf, area: Frac },
    MediaMute { path: PathBuf },
    MediaGif { path: PathBuf, start: f64, end: f64, width: u32 },
    MediaFrames { path: PathBuf, at: Vec<f64> },
    MediaJoin { paths: Paths },
    Zip { paths: Paths },
    Duplicate { paths: Paths },
    Rename { path: PathBuf, name: String },
    CopyTo { paths: Paths, dir: PathBuf },
    MoveTo { paths: Paths, dir: PathBuf },
}

#[derive(Default, Serialize)]
pub struct Done {
    /// Pass to `undo_op`. Zero when there is nothing to undo.
    pub undo: u32,
    pub outputs: Vec<String>,
    /// Text result (copied text, QR content)
    pub text: Option<String>,
    pub before: u64,
    pub after: u64,
    /// Files that failed, with the reason
    pub failed: Vec<(String, String)>,
}

enum Undo {
    Created(Paths),
    Moved(Vec<(PathBuf, PathBuf)>),
}

struct Out {
    paths: Paths,
    text: Option<String>,
    undo: Option<Undo>,
    failed: Vec<(String, String)>,
}

impl From<Paths> for Out {
    fn from(paths: Paths) -> Out {
        Out { undo: Some(Undo::Created(paths.clone())), paths, text: None, failed: vec![] }
    }
}

impl From<PathBuf> for Out {
    fn from(p: PathBuf) -> Out {
        vec![p].into()
    }
}

impl From<String> for Out {
    fn from(t: String) -> Out {
        Out { paths: vec![], text: Some(t), undo: None, failed: vec![] }
    }
}

static NEXT: AtomicU32 = AtomicU32::new(1);
static RUNNING: Mutex<Option<HashMap<u32, Arc<AtomicBool>>>> = Mutex::new(None);
static UNDO: Mutex<Vec<(u32, Undo)>> = Mutex::new(Vec::new());

/// Runs `f` for each file, a few at a time. One bad file doesn't stop the rest.
fn each(paths: &[PathBuf], ctl: &Ctl, heavy: bool, f: impl Fn(&Path, &Ctl) -> Result<Paths, String> + Sync) -> Result<Out, String> {
    let n = paths.len().max(1);
    // Video already uses every core by itself.
    let workers = if heavy { 1 } else { std::thread::available_parallelism().map(|c| c.get() / 2).unwrap_or(2).clamp(1, 4) }.min(n);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let shares: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(vec![0.0; n]));
    let results: Mutex<Vec<(usize, Result<Paths, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Relaxed);
                if i >= paths.len() || ctl.cancel.load(Relaxed) {
                    break;
                }
                let (shares, up) = (shares.clone(), ctl.progress.clone());
                let part = Ctl {
                    cancel: ctl.cancel.clone(),
                    progress: Arc::new(move |v| {
                        if let Ok(mut g) = shares.lock() {
                            g[i] = v;
                            up(g.iter().sum::<f32>() / g.len() as f32);
                        }
                    }),
                };
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&paths[i], &part))).unwrap_or_else(|_| Err("This file could not be read".into()));
                (part.progress)(1.0);
                if let Ok(mut g) = results.lock() {
                    g.push((i, r));
                }
            });
        }
    });
    let mut all = results.into_inner().map_err(|_| "The job stopped unexpectedly")?;
    all.sort_by_key(|r| r.0);
    let (mut made, mut failed) = (Vec::new(), Vec::new());
    for (i, r) in all {
        match r {
            Ok(p) => made.extend(p),
            Err(e) => failed.push((paths[i].display().to_string(), e)),
        }
    }
    if ctl.cancel.load(Relaxed) {
        for p in &made {
            let _ = std::fs::remove_file(p);
        }
        return Err(media::CANCELLED.into());
    }
    if made.is_empty() {
        return Err(failed.into_iter().next().map(|f| f.1).unwrap_or_else(|| "Nothing to do".into()));
    }
    Ok(Out { failed, ..made.into() })
}

fn execute(op: Op, ctl: &Ctl) -> Result<Out, String> {
    let one = |p: PathBuf| vec![p];
    Ok(match op {
        Op::Convert { paths, target } => {
            let heavy = paths.iter().any(|p| matches!(engine::kind_of(p), "video" | "slides"));
            each(&paths, ctl, heavy, |p, c| engine::convert_with(p, &target, c))?
        }
        Op::ImageCompress { paths, quality, target_bytes } => each(&paths, ctl, false, |p, _| imgtools::compress_image(p, quality, target_bytes).map(|r| one(r.path.into())))?,
        Op::ImageCrop { path, area } => {
            let i = engine::load_image(&path)?;
            let (x, y, w, h) = area.px(i.width(), i.height());
            imgtools::crop_image(&path, x, y, w, h)?.into()
        }
        Op::ImageBackground { path, colors, image, padding, radius, shadow, ratio } => {
            imgtools::add_bg_image(&path, &imgtools::BgOptions { colors, bg_image: image, padding, radius, shadow, ratio })?.into()
        }
        Op::ImageCutout { path, strength } => imgtools::remove_background(&path, strength)?.into(),
        Op::ImageEdit { paths, rotate, flip_h, flip_v, width, height, brightness, contrast, saturation } => {
            let o = imgtools::EditOptions { rotate_deg: rotate, flip_h, flip_v, resize_w: width, resize_h: height, brightness, contrast, saturation };
            each(&paths, ctl, false, |p, _| imgtools::edit_image(p, &o).map(one))?
        }
        Op::ImageRedact { path, areas, mode } => {
            let i = engine::load_image(&path)?;
            let r: Vec<_> = areas
                .iter()
                .map(|a| {
                    let (x, y, w, h) = a.px(i.width(), i.height());
                    imgtools::RedactRect { x, y, w, h, mode: mode.clone() }
                })
                .collect();
            imgtools::redact_image(&path, &r)?.into()
        }
        Op::ImageClean { paths } => each(&paths, ctl, false, |p, _| imgtools::strip_metadata(p, None).map(one))?,
        Op::ImageText { path } => imgtools::read_text(&path)?.into(),
        Op::ImageQr { path } => imgtools::read_qr(&path)?.join("\n").into(),
        Op::Collage { paths, columns, gap, color } => imgtools::collage(&paths, columns, gap, color)?.into(),
        Op::PicturesToPdf { paths } => pdftools::pictures_to_pdf(&paths)?.into(),
        Op::PdfOrganize { path, pages } => pdfedit::organize(&path, &pages)?.into(),
        Op::PdfSplit { path, ranges } => {
            let n = pdftools::page_count(&path)?;
            let g = if ranges.trim().is_empty() { (0..n).map(|i| vec![i]).collect() } else { pdfedit::parse_ranges(&ranges, n)? };
            pdfedit::split(&path, &g)?.into()
        }
        Op::PdfMerge { paths } => pdfedit::merge(&paths)?.into(),
        Op::PdfCrop { path, area, only } => pdfedit::crop(&path, area.x, area.y, area.w, area.h, &only)?.into(),
        Op::PdfCompress { paths, level } => {
            let (q, side) = match level.as_str() {
                "small" => (50, 1100),
                "sharp" => (82, 2400),
                _ => (68, 1700),
            };
            each(&paths, ctl, false, |p, _| pdfedit::compress(p, q, side).map(one))?
        }
        Op::PdfLock { path, password } => pdfedit::set_password(&path, &password)?.into(),
        Op::PdfUnlock { path, password } => pdfedit::remove_password(&path, &password)?.into(),
        Op::PdfNumbers { path } => pdfedit::page_numbers(&path)?.into(),
        Op::PdfSearchable { path } => pdfedit::searchable(&path, |v| (ctl.progress)(v))?.into(),
        Op::PdfText { path } => pdftools::text(&path)?.into(),
        Op::PdfRedact { path, areas } => {
            let b: Vec<_> = areas.iter().map(|a| pdftools::Box01 { page: a.page, x: a.x, y: a.y, w: a.w, h: a.h }).collect();
            pdftools::redact(&path, &b, |v| (ctl.progress)(v))?.into()
        }
        Op::PdfStamp { path, stamps } => {
            let s = stamps
                .into_iter()
                .map(|s| {
                    let png = s.png.split_once("base64,").and_then(|x| engine::b64_decode(x.1)).ok_or("Bad picture")?;
                    Ok(pdfedit::Stamp { page: s.at.page, x: s.at.x, y: s.at.y, w: s.at.w, h: s.at.h, png })
                })
                .collect::<Result<Vec<_>, String>>()?;
            pdfedit::stamp(&path, &s)?.into()
        }
        Op::MediaCompress { paths, target_bytes } => each(&paths, ctl, true, |p, c| media::compress_to(p, target_bytes, c).map(one))?,
        Op::MediaTrim { path, start, end } => media::trim(&path, start, end, ctl)?.into(),
        Op::MediaSplit { path, at } => media::split(&path, &at, ctl)?.into(),
        Op::MediaSpeed { path, factor } => media::speed(&path, factor, ctl)?.into(),
        Op::MediaCrop { path, area } => {
            let p = media::probe(&path)?;
            let (x, y, w, h) = area.px(p.width, p.height);
            media::crop(&path, x, y, w, h, ctl)?.into()
        }
        Op::MediaMute { path } => media::mute(&path, ctl)?.into(),
        Op::MediaGif { path, start, end, width } => media::gif(&path, start, end, width, ctl)?.into(),
        Op::MediaFrames { path, at } => media::frames(&path, &at, ctl)?.into(),
        Op::MediaJoin { paths } => media::join(&paths, ctl)?.into(),
        Op::Zip { paths } => files::zip(&paths)?.into(),
        Op::Duplicate { paths } => files::duplicate(&paths)?.into(),
        Op::CopyTo { paths, dir } => files::copy_to(&paths, &dir)?.into(),
        Op::Rename { path, name } => {
            let to = files::rename(&path, &name)?;
            Out { paths: vec![to.clone()], text: None, undo: Some(Undo::Moved(vec![(path, to)])), failed: vec![] }
        }
        Op::MoveTo { paths, dir } => {
            let m = files::move_to(&paths, &dir)?;
            Out { paths: m.iter().map(|x| x.1.clone()).collect(), text: None, undo: Some(Undo::Moved(m)), failed: vec![] }
        }
    })
}

/// First input and total input size, for history and the "before / after" line.
fn inputs(op: &serde_json::Value) -> (String, u64) {
    let list: Vec<&str> = match op.get("paths").and_then(|p| p.as_array()) {
        Some(a) => a.iter().filter_map(|x| x.as_str()).collect(),
        None => op.get("path").and_then(|p| p.as_str()).into_iter().collect(),
    };
    (list.first().unwrap_or(&"").to_string(), size(list.iter().map(Path::new)))
}

fn size<'a>(p: impl Iterator<Item = &'a Path>) -> u64 {
    p.filter_map(|p| std::fs::metadata(p).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

#[tauri::command]
pub async fn run_op(job: u32, op: serde_json::Value, on_progress: Channel<f32>) -> Result<Done, String> {
    let name = op.get("op").and_then(|o| o.as_str()).unwrap_or("").to_string();
    let (input, before) = inputs(&op);
    let parsed: Op = serde_json::from_value(op.clone()).map_err(|e| format!("Bad request: {e}"))?;
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut g) = RUNNING.lock() {
        g.get_or_insert_with(HashMap::new).insert(job, cancel.clone());
    }
    let ctl = Ctl { cancel, progress: Arc::new(move |v| drop(on_progress.send(v))) };
    let res = tauri::async_runtime::spawn_blocking(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| execute(parsed, &ctl))).unwrap_or_else(|_| Err("This file could not be processed. It may be damaged.".into()))
    })
    .await
    .map_err(|e| e.to_string())?;
    if let Ok(mut g) = RUNNING.lock() {
        g.get_or_insert_with(HashMap::new).remove(&job);
    }
    let out = res.inspect_err(|e| log(format!("{name} failed: {e}")))?;
    let label = match op.get("target").and_then(|t| t.as_str()) {
        Some(t) => format!("to {t}"),
        None => name.replace('_', " ").replace("image ", "").replace("media ", ""),
    };
    if let Some(p) = out.paths.first() {
        settings::record(&input, &label, &p.display().to_string());
    }
    let mut undo = 0;
    if let (Some(u), Ok(mut g)) = (out.undo, UNDO.lock()) {
        undo = NEXT.fetch_add(1, Relaxed);
        g.push((undo, u));
        if g.len() > 50 {
            g.remove(0);
        }
    }
    Ok(Done { undo, after: size(out.paths.iter().map(|p| p.as_path())), before, outputs: out.paths.iter().map(|p| p.display().to_string()).collect(), text: out.text, failed: out.failed })
}

#[tauri::command]
pub fn cancel_op(job: u32) {
    if let Some(c) = RUNNING.lock().ok().and_then(|g| g.as_ref()?.get(&job).cloned()) {
        c.store(true, Relaxed);
    }
}

/// Puts moved files back, or sends the files this app just made to the Recycle Bin.
/// It takes an id, not paths, so it can never touch anything else.
#[tauri::command]
pub async fn undo_op(id: u32) -> Result<(), String> {
    let u = {
        let mut g = UNDO.lock().map_err(|_| "Undo isn't available")?;
        let i = g.iter().position(|x| x.0 == id).ok_or("This was already undone")?;
        g.remove(i).1
    };
    tauri::async_runtime::spawn_blocking(move || match u {
        Undo::Created(p) => {
            let here: Vec<_> = p.into_iter().filter(|p| p.exists()).collect();
            if here.is_empty() { Ok(()) } else { trash::delete_all(here).map_err(|e| format!("Could not undo: {e}")) }
        }
        Undo::Moved(m) => m.iter().rev().try_for_each(|(from, to)| files::move_one(to, from)),
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Saves a drawing made in the app. The PNG arrives as raw bytes, which is far faster than JSON.
#[tauri::command]
pub async fn save_drawing(req: tauri::ipc::Request<'_>) -> Result<Done, String> {
    let tauri::ipc::InvokeBody::Raw(png) = req.body() else { return Err("No picture".into()) };
    let path = req.headers().get("path").and_then(|h| h.to_str().ok()).map(engine::percent_decode).ok_or("No file")?;
    let png = png.clone();
    let (p2, before) = (PathBuf::from(&path), size([Path::new(&path)].into_iter()));
    let out = tauri::async_runtime::spawn_blocking(move || imgtools::save_annotated(&p2, &png)).await.map_err(|e| e.to_string())??;
    let s = out.display().to_string();
    settings::record(&path, "annotate", &s);
    let undo = NEXT.fetch_add(1, Relaxed);
    if let Ok(mut g) = UNDO.lock() {
        g.push((undo, Undo::Created(vec![out.clone()])));
    }
    Ok(Done { undo, before, after: size([out.as_path()].into_iter()), outputs: vec![s], ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bad_file_does_not_stop_the_batch_and_cancel_cleans_up() {
        let d = std::env::temp_dir().join(format!("droparc-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mk = |n: &str, t: &str| {
            std::fs::write(d.join(n), t).unwrap();
            d.join(n)
        };
        let paths = vec![mk("a.md", "# A"), mk("b.docx", "broken"), mk("c.md", "# C")];
        let op = Op::Convert { paths: paths.clone(), target: "TXT".into() };
        let out = execute(op, &Ctl::none()).unwrap();
        assert_eq!((out.paths.len(), out.failed.len()), (2, 1));
        assert!(out.failed[0].0.ends_with("b.docx"));

        let ctl = Ctl::none();
        ctl.cancel.store(true, Relaxed);
        assert!(execute(Op::Convert { paths, target: "PDF".into() }, &ctl).is_err());
        assert!(!d.join("a.pdf").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn ops_parse_from_the_ui() {
        for j in [
            r#"{"op":"image_crop","path":"C:\\a.png","area":{"x":0.1,"y":0,"w":0.5,"h":1}}"#,
            r#"{"op":"pdf_organize","path":"a.pdf","pages":[[1,90],[0,0]]}"#,
            r#"{"op":"pdf_stamp","path":"a.pdf","stamps":[{"page":2,"x":0,"y":0,"w":1,"h":1,"png":"data:"}]}"#,
            r#"{"op":"image_compress","paths":["a"],"quality":80,"target_bytes":null}"#,
        ] {
            serde_json::from_str::<Op>(j).unwrap_or_else(|e| panic!("{j}: {e}"));
        }
    }

    #[test]
    fn fractions_stay_inside_the_picture() {
        let f = Frac { page: 0, x: 0.9, y: 0.0, w: 0.5, h: 2.0 };
        assert_eq!(f.px(100, 50), (90, 0, 10, 50));
    }
}
