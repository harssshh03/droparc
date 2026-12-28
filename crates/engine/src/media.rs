//! Video and audio through the user's own ffmpeg. Arguments are passed as a list, never a shell string.
//! Every job writes to a temporary name first, so a failed or cancelled job leaves nothing behind.
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

use crate::util::{quiet, stamp, Res};
use crate::{engines, ext_of, kind_of, reserve_output};

/// Progress and cancel hooks for a running job.
#[derive(Clone)]
pub struct Ctl {
    pub cancel: Arc<AtomicBool>,
    pub progress: Arc<dyn Fn(f32) + Send + Sync>,
}

impl Ctl {
    pub fn none() -> Ctl {
        Ctl { cancel: Arc::new(AtomicBool::new(false)), progress: Arc::new(|_| {}) }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Probe {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub has_video: bool,
    pub has_audio: bool,
}

pub const CANCELLED: &str = "Cancelled";

fn exe() -> Res<PathBuf> {
    engines::ffmpeg().ok_or_else(|| engines::missing_message("ffmpeg"))
}

fn args<const N: usize>(a: [&str; N]) -> Vec<OsString> {
    a.iter().map(OsString::from).collect()
}

pub fn probe(input: &Path) -> Res<Probe> {
    let out = quiet(&exe()?).args(["-hide_banner", "-nostdin", "-i"]).arg(input).output().map_err(|e| format!("Could not start ffmpeg: {e}"))?;
    let p = parse_probe(&String::from_utf8_lossy(&out.stderr));
    if !p.has_audio && !p.has_video {
        return Err("This file has no video or sound that ffmpeg can read".into());
    }
    Ok(p)
}

/// Reads the stream summary that `ffmpeg -i` prints.
fn parse_probe(text: &str) -> Probe {
    let mut p = Probe::default();
    let mut quarter_turn = false;
    for line in text.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("Duration: ") {
            let t: Vec<f64> = rest.split(',').next().unwrap_or("").split(':').filter_map(|x| x.trim().parse().ok()).collect();
            if let [h, m, s] = t[..] {
                p.duration = h * 3600.0 + m * 60.0 + s;
            }
        } else if l.starts_with("Stream #") && l.contains("Video:") && !l.contains("attached pic") && !p.has_video {
            p.has_video = true;
            for tok in l.split([',', ' ']) {
                if let Some((w, h)) = tok.split_once('x') {
                    if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                        if w > 0 && h > 0 {
                            (p.width, p.height) = (w, h);
                            break;
                        }
                    }
                }
            }
        } else if l.starts_with("Stream #") && l.contains("Audio:") {
            p.has_audio = true;
        } else if l.contains("rotation of") && (l.contains("90.00") || l.contains("270.00")) {
            quarter_turn = true;
        }
    }
    if quarter_turn {
        std::mem::swap(&mut p.width, &mut p.height);
    }
    p
}

/// Runs ffmpeg and moves the finished file to a free name beside the input.
fn run(input: &Path, pre: Vec<OsString>, post: Vec<OsString>, suffix: &str, ext: &str, secs: f64, ctl: &Ctl) -> Res<PathBuf> {
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
    let out = reserve_output(input, stem, suffix, ext)?;
    let tmp = out.with_file_name(format!(".droparc-{}.{ext}", stamp()));
    match exec(pre, post, &tmp, secs, ctl).and_then(|_| std::fs::rename(&tmp, &out).map_err(|e| format!("Could not save the file: {e}"))) {
        Ok(()) => Ok(out),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&out);
            Err(e)
        }
    }
}

fn exec(pre: Vec<OsString>, post: Vec<OsString>, out: &Path, secs: f64, ctl: &Ctl) -> Res<()> {
    let mut child = quiet(&exe()?)
        .args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-progress", "pipe:1"])
        .args(pre)
        .args(post)
        .arg(out)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start ffmpeg: {e}"))?;
    let mut stderr = child.stderr.take().ok_or("ffmpeg gave no output")?;
    let errs = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = stderr.read_to_end(&mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    // ffmpeg reports about twice a second, which is also how often cancel is noticed.
    let mut last = -1;
    for line in BufReader::new(child.stdout.take().ok_or("ffmpeg gave no output")?).lines().map_while(Result::ok) {
        if ctl.cancel.load(Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) {
            let pct = ((us / 1e6 / secs.max(0.1)) * 100.0).clamp(0.0, 99.0) as i32;
            if pct != last {
                last = pct;
                (ctl.progress)(pct as f32 / 100.0);
            }
        }
    }
    let st = child.wait().map_err(|e| e.to_string())?;
    let err = errs.join().unwrap_or_default();
    if st.success() {
        (ctl.progress)(1.0);
        Ok(())
    } else {
        Err(friendly(&err))
    }
}

fn friendly(err: &str) -> String {
    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unknown error").trim();
    if err.contains("No space left") {
        "The disk is full".into()
    } else if err.contains("moov atom not found") || err.contains("Invalid data found") {
        "This file is damaged or incomplete".into()
    } else {
        format!("ffmpeg could not finish: {}", last.chars().take(200).collect::<String>())
    }
}

fn input_args(input: &Path) -> Vec<OsString> {
    vec!["-i".into(), input.into()]
}

const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";

fn h264() -> Vec<OsString> {
    args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "21", "-pix_fmt", "yuv420p"])
}

fn audio_codec(ext: &str) -> Vec<OsString> {
    match ext {
        "mp3" => args(["-c:a", "libmp3lame", "-q:a", "2"]),
        "wav" => args(["-c:a", "pcm_s16le"]),
        "aiff" => args(["-c:a", "pcm_s16be"]),
        "flac" => args(["-c:a", "flac"]),
        _ => args(["-c:a", "aac", "-b:a", "192k"]),
    }
}

fn is_audio_ext(e: &str) -> bool {
    matches!(e, "mp3" | "m4a" | "wav" | "aiff" | "flac")
}

/// Extension an edited copy is saved with.
fn edit_ext(input: &Path) -> String {
    let e = ext_of(input);
    if kind_of(input) == "audio" {
        if is_audio_ext(&e) { e } else { "m4a".into() }
    } else if e == "mov" {
        e
    } else {
        "mp4".into()
    }
}

/// Codec arguments for an edited copy with the given filters.
fn edited(input: &Path, p: &Probe, vf: Option<String>, af: Option<String>) -> Vec<OsString> {
    let mut a = Vec::new();
    if kind_of(input) != "audio" && p.has_video {
        let f = vf.map(|v| format!("{v},{EVEN}")).unwrap_or_else(|| EVEN.into());
        a.extend(["-map".into(), "0:v:0".into(), "-map".into(), "0:a:0?".into(), "-vf".into(), OsString::from(f)]);
        a.extend(h264());
        a.extend(args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]));
    } else {
        a.push("-vn".into());
        a.extend(audio_codec(&edit_ext(input)));
    }
    if let (Some(f), true) = (af, p.has_audio) {
        a.extend(["-af".into(), OsString::from(f)]);
    }
    a
}

const GIF: &str = "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4";

fn gif_filter(width: u32, fps: u32) -> String {
    format!("fps={fps},scale='min({width},iw)':-2:flags=lanczos,{GIF}")
}

pub fn convert(input: &Path, t: &str, ctl: &Ctl) -> Res<PathBuf> {
    let p = probe(input)?;
    let mut post = Vec::new();
    if is_audio_ext(t) {
        if !p.has_audio {
            return Err("This video has no sound to save".into());
        }
        post.push("-vn".into());
        post.extend(audio_codec(t));
    } else if t == "gif" {
        post.extend(["-an".into(), "-vf".into(), OsString::from(gif_filter(640, 12))]);
    } else {
        post = edited(input, &p, None, None);
    }
    run(input, input_args(input), post, "", t, p.duration, ctl)
}

fn check_range(start: f64, end: f64, dur: f64) -> Res<(f64, f64)> {
    // Checked first: max and min quietly turn "not a number" into a valid time.
    if !start.is_finite() || !end.is_finite() {
        return Err("Type a time such as 1:23".into());
    }
    let (s, e) = (start.max(0.0), if dur > 0.0 { end.min(dur) } else { end });
    if e - s < 0.05 {
        return Err("The end has to come after the start".into());
    }
    Ok((s, e))
}

pub fn trim(input: &Path, start: f64, end: f64, ctl: &Ctl) -> Res<PathBuf> {
    let p = probe(input)?;
    let (s, e) = check_range(start, end, p.duration)?;
    cut(input, &p, s, e, " Trimmed", ctl)
}

fn cut(input: &Path, p: &Probe, s: f64, e: f64, suffix: &str, ctl: &Ctl) -> Res<PathBuf> {
    let mut pre = vec!["-ss".into(), OsString::from(format!("{s:.3}"))];
    pre.extend(input_args(input));
    pre.extend(["-t".into(), OsString::from(format!("{:.3}", e - s))]);
    run(input, pre, edited(input, p, None, None), suffix, &edit_ext(input), e - s, ctl)
}

/// Cuts the file at each time in `at`; every piece becomes its own file.
pub fn split(input: &Path, at: &[f64], ctl: &Ctl) -> Res<Vec<PathBuf>> {
    let p = probe(input)?;
    let mut marks: Vec<f64> = at.iter().copied().filter(|t| *t > 0.05 && *t < p.duration - 0.05).collect();
    marks.sort_by(f64::total_cmp);
    marks.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    if marks.is_empty() {
        return Err("Add at least one cut inside the clip".into());
    }
    marks.insert(0, 0.0);
    marks.push(p.duration);
    let n = marks.len() - 1;
    let mut outs = Vec::new();
    for i in 0..n {
        let whole = ctl.progress.clone();
        let part = Ctl { cancel: ctl.cancel.clone(), progress: Arc::new(move |v| whole((i as f32 + v) / n as f32)) };
        match cut(input, &p, marks[i], marks[i + 1], &format!(" part {}", i + 1), &part) {
            Ok(o) => outs.push(o),
            Err(e) => {
                for o in &outs {
                    let _ = std::fs::remove_file(o);
                }
                return Err(e);
            }
        }
    }
    Ok(outs)
}

pub fn speed(input: &Path, factor: f64, ctl: &Ctl) -> Res<PathBuf> {
    if !(0.5..=2.0).contains(&factor) {
        return Err("Speed goes from 0.5x to 2x".into());
    }
    let p = probe(input)?;
    let post = edited(input, &p, Some(format!("setpts=PTS/{factor}")), Some(format!("atempo={factor}")));
    run(input, input_args(input), post, &format!(" {factor}x"), &edit_ext(input), p.duration / factor, ctl)
}

pub fn crop(input: &Path, x: u32, y: u32, w: u32, h: u32, ctl: &Ctl) -> Res<PathBuf> {
    let p = probe(input)?;
    if w < 16 || h < 16 || x.saturating_add(w) > p.width || y.saturating_add(h) > p.height {
        return Err("The crop box is outside the picture".into());
    }
    run(input, input_args(input), edited(input, &p, Some(format!("crop={w}:{h}:{x}:{y}")), None), " Cropped", &edit_ext(input), p.duration, ctl)
}

pub fn mute(input: &Path, ctl: &Ctl) -> Res<PathBuf> {
    let p = probe(input)?;
    let ext = ext_of(input);
    // The picture is copied untouched, so this takes seconds.
    run(input, input_args(input), args(["-map", "0:v:0", "-c", "copy", "-an"]), " No sound", &ext, p.duration, ctl)
}

pub fn gif(input: &Path, start: f64, end: f64, width: u32, ctl: &Ctl) -> Res<PathBuf> {
    let p = probe(input)?;
    let (s, e) = check_range(start, end, p.duration)?;
    let mut pre = vec!["-ss".into(), OsString::from(format!("{s:.3}")), "-t".into(), OsString::from(format!("{:.3}", e - s))];
    pre.extend(input_args(input));
    let post = vec!["-an".into(), "-vf".into(), gif_filter(width.clamp(120, 1280), 12).into()];
    run(input, pre, post, "", "gif", e - s, ctl)
}

/// Saves the picture shown at each time as a PNG.
pub fn frames(input: &Path, at: &[f64], ctl: &Ctl) -> Res<Vec<PathBuf>> {
    if at.is_empty() {
        return Err("Pick at least one moment".into());
    }
    let mut outs = Vec::new();
    for t in at {
        let mut pre = vec!["-ss".into(), OsString::from(format!("{:.3}", t.max(0.0)))];
        pre.extend(input_args(input));
        outs.push(run(input, pre, args(["-frames:v", "1"]), &format!(" frame {:02}m{:05.2}s", (*t / 60.0) as u32, t % 60.0), "png", 1.0, ctl)?);
    }
    Ok(outs)
}

/// Bitrates (video, audio, max height) that fit `target` bytes, or an error when it can't look acceptable.
fn plan_bitrate(target: u64, p: &Probe) -> Res<(u64, u64, u32)> {
    if p.duration <= 0.0 {
        return Err("Could not read how long this file is".into());
    }
    let total = (target as f64 * 8.0 * 0.96 / p.duration) as u64;
    if !p.has_video {
        return if total < 24_000 { Err("That size is too small for a recording this long".into()) } else { Ok((0, total.min(320_000), 0)) };
    }
    let audio = if !p.has_audio { 0 } else if total > 1_200_000 { 128_000 } else if total > 300_000 { 96_000 } else { 48_000 };
    let video = total.saturating_sub(audio);
    if video < 60_000 {
        return Err("That size is too small for a video this long".into());
    }
    let height = match video {
        0..=350_000 => 360,
        350_001..=900_000 => 480,
        900_001..=2_200_000 => 720,
        2_200_001..=6_000_000 => 1080,
        _ => 2160,
    };
    Ok((video, audio, height))
}

/// Makes a copy no bigger than `target` bytes.
pub fn compress_to(input: &Path, target: u64, ctl: &Ctl) -> Res<PathBuf> {
    let before = std::fs::metadata(input).map_err(|e| e.to_string())?.len();
    if target >= before {
        return Err("The file is already smaller than that".into());
    }
    let p = Probe { has_video: kind_of(input) != "audio", ..probe(input)? };
    let mut budget = target;
    for _ in 0..3 {
        let (v, a, h) = plan_bitrate(budget, &p)?;
        let (ext, post) = if p.has_video {
            let mut x = args(["-map", "0:v:0", "-map", "0:a:0?", "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p"]);
            for (k, val) in [("-b:v", v), ("-maxrate", v * 5 / 4), ("-bufsize", v * 2)] {
                x.extend([k.into(), OsString::from(val.to_string())]);
            }
            // `h` is the short side, so upright phone videos are treated the same as wide ones.
            let sc = if p.width >= p.height { format!("scale=-2:'min({h},trunc(ih/2)*2)'") } else { format!("scale='min({h},trunc(iw/2)*2)':-2") };
            x.extend(["-vf".into(), sc.into(), "-c:a".into(), "aac".into(), "-b:a".into(), a.max(32_000).to_string().into()]);
            x.extend(args(["-movflags", "+faststart"]));
            ("mp4", x)
        } else {
            ("m4a", vec!["-vn".into(), "-c:a".into(), "aac".into(), "-b:a".into(), a.to_string().into()])
        };
        let out = run(input, input_args(input), post, " Compressed", ext, p.duration, ctl)?;
        let got = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        if got <= target {
            return Ok(out);
        }
        let _ = std::fs::remove_file(&out);
        budget = (budget as f64 * target as f64 / got as f64 * 0.95) as u64;
    }
    Err("Could not get the file that small. Try a larger size.".into())
}

/// Filter graph that brings every clip to the same shape before joining.
fn join_graph(ps: &[Probe], video: bool) -> String {
    let (w, h) = (ps[0].width / 2 * 2, ps[0].height / 2 * 2);
    let mut g = String::new();
    for (i, p) in ps.iter().enumerate() {
        if video {
            g += &format!("[{i}:v:0]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30,format=yuv420p[v{i}];");
        }
        if p.has_audio {
            g += &format!("[{i}:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo[a{i}];");
        } else {
            g += &format!("anullsrc=r=48000:cl=stereo,atrim=duration={:.3}[a{i}];", p.duration);
        }
    }
    for i in 0..ps.len() {
        if video {
            g += &format!("[v{i}]");
        }
        g += &format!("[a{i}]");
    }
    g + &format!("concat=n={}:v={}:a=1{}[a]", ps.len(), video as u8, if video { "[v]" } else { "" })
}

/// Joins clips end to end in the given order.
pub fn join(inputs: &[PathBuf], ctl: &Ctl) -> Res<PathBuf> {
    if inputs.len() < 2 {
        return Err("Pick at least two clips to join".into());
    }
    let video = kind_of(&inputs[0]) == "video";
    if inputs.iter().any(|p| (kind_of(p) == "video") != video) {
        return Err("Join only videos with videos, or recordings with recordings".into());
    }
    let ps = inputs.iter().map(|p| probe(p)).collect::<Res<Vec<_>>>()?;
    let mut pre = Vec::new();
    for i in inputs {
        pre.extend(input_args(i));
    }
    pre.extend(["-filter_complex".into(), OsString::from(join_graph(&ps, video))]);
    let ext = edit_ext(&inputs[0]);
    let mut post = Vec::new();
    if video {
        post.extend(args(["-map", "[v]", "-map", "[a]"]));
        post.extend(h264());
        post.extend(args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]));
    } else {
        post.extend(args(["-map", "[a]"]));
        post.extend(audio_codec(&ext));
    }
    run(&inputs[0], pre, post, " Joined", &ext, ps.iter().map(|p| p.duration).sum(), ctl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_ffmpeg_summary() {
        let t = "  Duration: 00:01:02.50, start: 0.000000, bitrate: 1205 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv), 1920x1080 [SAR 1:1 DAR 16:9], 30 fps\n    displaymatrix: rotation of -90.00 degrees\n  Stream #0:1: Audio: aac (LC), 48000 Hz, stereo";
        assert_eq!(parse_probe(t), Probe { duration: 62.5, width: 1080, height: 1920, has_video: true, has_audio: true });
        // album art is not a video
        assert!(!parse_probe("Stream #0:1: Video: mjpeg, yuvj420p, 600x600, 90k tbr (attached pic)").has_video);
    }

    #[test]
    fn bitrate_plan_fits_the_target() {
        let p = Probe { duration: 60.0, width: 1920, height: 1080, has_video: true, has_audio: true };
        for mb in [2u64, 8, 25, 100] {
            let (v, a, _) = plan_bitrate(mb * 1_000_000, &p).unwrap();
            assert!((v + a) * 60 / 8 <= mb * 1_000_000);
        }
        assert!(plan_bitrate(100_000, &p).is_err());
    }

    #[test]
    fn joins_a_silent_clip_with_a_sounding_one() {
        let a = Probe { duration: 2.0, width: 641, height: 360, has_video: true, has_audio: true };
        let g = join_graph(&[a.clone(), Probe { has_audio: false, ..a }], true);
        assert!(g.contains("pad=640:360") && g.contains("anullsrc") && g.ends_with("[v0][a0][v1][a1]concat=n=2:v=1:a=1[v][a]"));
    }

    #[test]
    fn rejects_backwards_ranges() {
        assert!(check_range(5.0, 2.0, 10.0).is_err());
        assert!(check_range(f64::NAN, f64::NAN, 10.0).is_err());
        assert_eq!(check_range(-1.0, 99.0, 10.0).unwrap(), (0.0, 10.0));
    }
}
