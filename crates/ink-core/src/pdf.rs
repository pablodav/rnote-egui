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

/// Layout and page-navigation metadata for an open PDF textbook.
#[derive(Debug, Clone, Default)]
pub struct PdfDocumentState {
    /// Stacked world-space page rectangles.
    pub pages: Vec<PdfPageLayout>,
}

impl PdfDocumentState {
    /// Builds page layouts from any [`PdfProvider`].
    pub fn from_provider(provider: &dyn PdfProvider, page_gap: f64) -> Result<Self, PdfError> {
        let count = provider.page_count();
        let mut sizes = Vec::with_capacity(count);
        for idx in 0..count {
            sizes.push(provider.page_size(idx)?);
        }
        Ok(Self {
            pages: layout_pages_vertically(&sizes, page_gap),
        })
    }

    /// Returns the 0-based page index closest to `world_y`.
    #[must_use]
    pub fn page_at_y(&self, world_y: f64) -> Option<usize> {
        if self.pages.is_empty() {
            return None;
        }
        if let Some(hit) = self
            .pages
            .iter()
            .find(|p| world_y >= p.world_rect.y0 && world_y <= p.world_rect.y1)
        {
            return Some(hit.page_index);
        }
        self.pages
            .iter()
            .min_by(|a, b| {
                let da = (a.world_rect.center().y - world_y).abs();
                let db = (b.world_rect.center().y - world_y).abs();
                da.total_cmp(&db)
            })
            .map(|p| p.page_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPdfProvider;

    impl PdfProvider for MockPdfProvider {
        fn page_count(&self) -> usize {
            3
        }

        fn page_size(&self, page_index: usize) -> Result<Size, PdfError> {
            if page_index >= 3 {
                return Err(PdfError::PageOutOfBounds {
                    index: page_index,
                    total: 3,
                });
            }
            Ok(Size::new(600.0, 800.0))
        }

        fn render_page(
            &self,
            page_index: usize,
            target_width: u32,
            target_height: u32,
        ) -> Result<PdfBitmap, PdfError> {
            let _ = self.page_size(page_index)?;
            Ok(PdfBitmap {
                width: target_width,
                height: target_height,
                rgba: vec![255; (target_width * target_height * 4) as usize],
            })
        }
    }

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

    #[test]
    fn pdf_document_state_tracks_active_page() {
        let state = PdfDocumentState::from_provider(&MockPdfProvider, 20.0).expect("mock pdf");
        assert_eq!(state.pages.len(), 3);
        assert_eq!(state.page_at_y(100.0), Some(0));
        assert_eq!(state.page_at_y(900.0), Some(1));
        assert_eq!(state.page_at_y(1800.0), Some(2));
    }
}
