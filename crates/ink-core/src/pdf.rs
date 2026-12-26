//! Platform-agnostic PDF provider trait and page layout metadata.

use kurbo::{Rect, Size};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by a [`PdfProvider`] implementation.
#[derive(Debug, Error)]
pub enum PdfError {
    /// Requested page index is out of bounds.
    #[error("PDF page index {index} out of bounds (total pages: {total})")]
    PageOutOfBounds {
        /// Requested 0-based page index.
        index: usize,
        /// Total page count in the document.
        total: usize,
    },
    /// Failed to parse or decode PDF bytes.
    #[error("PDF decode error: {0}")]
    Decode(String),
    /// Rasterization failed on the host backend.
    #[error("PDF render error: {0}")]
    Render(String),
}

/// Raw RGBA8 bitmap produced by [`PdfProvider::render_page`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfBitmap {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Tightly packed RGBA8 pixel buffer (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// World-space layout rectangle for a single PDF page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PdfPageLayout {
    /// 0-based page index.
    pub page_index: usize,
    /// Page rectangle in canvas world coordinates.
    pub world_rect: Rect,
}

/// Platform-agnostic PDF rasterization backend (`hayro` on Desktop, `PDFKit` on iPadOS).
pub trait PdfProvider: Send + Sync {
    /// Returns the total number of pages in the PDF.
    fn page_count(&self) -> usize;

    /// Returns the intrinsic point size of `page_index`.
    fn page_size(&self, page_index: usize) -> Result<Size, PdfError>;

    /// Rasterizes `page_index` at the requested pixel dimensions.
    fn render_page(
        &self,
        page_index: usize,
        target_width: u32,
        target_height: u32,
    ) -> Result<PdfBitmap, PdfError>;
}

/// Computes a vertical stacked layout of PDF pages in world coordinates.
#[must_use]
pub fn layout_pages_vertically(sizes: &[Size], page_gap: f64) -> Vec<PdfPageLayout> {
    let mut y = 0.0;
    sizes
        .iter()
        .enumerate()
        .map(|(page_index, size)| {
            let x0 = -size.width * 0.5;
            let world_rect = Rect::new(x0, y, x0 + size.width, y + size.height);
            y += size.height + page_gap;
            PdfPageLayout {
                page_index,
                world_rect,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_layout_is_centered_and_non_overlapping() {
        let sizes = [Size::new(600.0, 800.0), Size::new(600.0, 800.0)];
        let layout = layout_pages_vertically(&sizes, 24.0);
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].world_rect, Rect::new(-300.0, 0.0, 300.0, 800.0));
        assert_eq!(
            layout[1].world_rect,
            Rect::new(-300.0, 824.0, 300.0, 1624.0)
        );
    }
}
