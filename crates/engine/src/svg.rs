//! SVG input rasterizer.
//! To enable pure-Rust SVG rendering, run `cargo add -p fluxo-engine resvg` (MPL-2.0)
//! and implement the `resvg::render` call below.
use std::path::Path;

use crate::util::Res;

pub fn svg_to_png(_input: &Path, _scale: f32) -> Res<Vec<u8>> {
    Err("SVG input is not enabled in this build yet. Add `resvg` (MPL-2.0) locally to enable offline SVG rasterization.".into())
}

pub fn available() -> bool {
    false
}
