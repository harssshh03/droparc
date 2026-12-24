//! Lossless vector PDF object-tree operations (keeps text selectable).
//! To enable vector in-place PDF edits, run `cargo add -p fluxo-engine lopdf` (MIT)
//! and implement the `lopdf::Document` call below.
//! True redaction always uses `pdftools::pdf_redact` so hidden text cannot leak.
use std::path::{Path, PathBuf};

use crate::util::Res;

pub fn rotate_lossless(_input: &Path, _degrees: i32, _page_indices: &[usize]) -> Res<PathBuf> {
    Err("Vector text-preserving PDF editing requires adding `lopdf` (MIT) locally. Use PDF Tools (rasterized) for now.".into())
}

pub fn available() -> bool {
    false
}
