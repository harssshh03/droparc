//! SVG rendering with resvg (pure Rust).
use std::path::Path;

use image::{DynamicImage, RgbaImage};
use resvg::{tiny_skia, usvg};

use crate::util::Res;

/// Windows' fonts, loaded once because scanning them takes a moment.
fn fonts() -> &'static usvg::FontdbResolver {
    static F: std::sync::OnceLock<usvg::FontdbResolver> = std::sync::OnceLock::new();
    F.get_or_init(usvg::FontdbResolver::system)
}

/// Renders an SVG file; small drawings are scaled up so the result stays crisp.
pub fn render(input: &Path, scale: f32) -> Res<DynamicImage> {
    let data = std::fs::read(input).map_err(|e| format!("Could not read the SVG: {e}"))?;
    render_bytes(&data, scale)
}

pub fn render_bytes(data: &[u8], scale: f32) -> Res<DynamicImage> {
    // Never pull other files or links into the picture.
    let mut res = usvg::Resolvers { font: fonts(), ..Default::default() };
    res.image_href.resolve_string = Box::new(|_, _, _| None);
    let tree = usvg::Tree::from_data(data, &usvg::Options::default(), &res).map_err(|e| format!("Could not read the SVG: {e}"))?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = scale.max(512.0 / w.max(h)).min(8192.0 / w.max(h));
    let (pw, ph) = ((w * scale).ceil().max(1.0) as u32, (h * scale).ceil().max(1.0) as u32);
    let mut pm = tiny_skia::Pixmap::new(pw, ph).ok_or("The SVG has no size")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    let mut px = Vec::with_capacity((pw * ph * 4) as usize);
    for p in pm.pixels() {
        let c = p.demultiply();
        px.extend([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    RgbaImage::from_raw(pw, ph, px).map(DynamicImage::ImageRgba8).ok_or_else(|| "Could not render the SVG".into())
}
