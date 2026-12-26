//! Pure-Rust PDF rasterization provider powered by `hayro` (Desktop & Android).

use crate::pdf::{PdfBitmap, PdfError, PdfProvider};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{PixmapSettings, RenderCache, RenderSettings, vello_cpu};
use kurbo::Size;
use std::sync::Arc;

/// Pure-Rust [`PdfProvider`] powered by `hayro` (shared by Desktop and Android).
pub struct HayroPdfProvider {
    pdf: Pdf,
    interpreter_settings: InterpreterSettings,
}

impl std::fmt::Debug for HayroPdfProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HayroPdfProvider")
            .field("page_count", &self.pdf.pages().len())
            .finish()
    }
}

impl HayroPdfProvider {
    /// Parses PDF bytes into a [`HayroPdfProvider`].
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, PdfError> {
        let pdf = Pdf::new(Arc::new(bytes))
            .map_err(|err| PdfError::Decode(format!("hayro failed to parse PDF: {err:?}")))?;
        Ok(Self {
            pdf,
            interpreter_settings: InterpreterSettings::default(),
        })
    }
}

impl PdfProvider for HayroPdfProvider {
    fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    fn page_size(&self, page_index: usize) -> Result<Size, PdfError> {
        let pages = self.pdf.pages();
        let page = pages.get(page_index).ok_or(PdfError::PageOutOfBounds {
            index: page_index,
            total: pages.len(),
        })?;
        let (w, h) = page.render_dimensions();
        Ok(Size::new(f64::from(w), f64::from(h)))
    }

    fn render_page(
        &self,
        page_index: usize,
        target_width: u32,
        target_height: u32,
    ) -> Result<PdfBitmap, PdfError> {
        if target_width == 0 || target_height == 0 {
            return Err(PdfError::Render(
                "target bitmap dimensions must be non-zero".to_owned(),
            ));
        }
        let pages = self.pdf.pages();
        let page = pages.get(page_index).ok_or(PdfError::PageOutOfBounds {
            index: page_index,
            total: pages.len(),
        })?;
        let (intrinsic_w, intrinsic_h) = page.render_dimensions();
        if intrinsic_w <= 0.0 || intrinsic_h <= 0.0 {
            return Err(PdfError::Render("zero-sized PDF page".to_owned()));
        }
        let x_scale = (target_width as f32) / intrinsic_w;
        let y_scale = (target_height as f32) / intrinsic_h;

        let render_cache = RenderCache::new();
        let pixmap = hayro::render(
            page,
            &render_cache,
            &self.interpreter_settings,
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale,
                y_scale,
                bg_color: vello_cpu::color::AlphaColor::WHITE,
            },
        );
        let width = u32::from(pixmap.width());
        let height = u32::from(pixmap.height());
        let rgba = pixmap.data_as_u8_slice().to_vec();

        Ok(PdfBitmap {
            width,
            height,
            rgba,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_pdf_bytes() -> Vec<u8> {
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n");
        let off1 = pdf.len();
        pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        let off2 = pdf.len();
        pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
        let off3 = pdf.len();
        pdf.extend_from_slice(
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 4 0 R >>\nendobj\n",
        );
        let stream = b"0.1 0.3 0.8 rg 20 20 160 260 re f\n";
        let off4 = pdf.len();
        pdf.extend_from_slice(
            format!("4 0 obj\n<< /Length {} >>\nstream\n", stream.len()).as_bytes(),
        );
        pdf.extend_from_slice(stream);
        pdf.extend_from_slice(b"endstream\nendobj\n");
        let xref_off = pdf.len();
        pdf.extend_from_slice(b"xref\n0 5\n");
        pdf.extend_from_slice(b"0000000000 65535 f \n");
        for off in [off1, off2, off3, off4] {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n")
                .as_bytes(),
        );
        pdf
    }

    #[test]
    fn hayro_renders_minimal_pdf_page_to_rgba() {
        let provider = HayroPdfProvider::from_bytes(minimal_pdf_bytes()).expect("parse PDF");
        assert_eq!(provider.page_count(), 1);
        let size = provider.page_size(0).expect("page 0 size");
        assert!((size.width - 200.0).abs() < 1.0);
        assert!((size.height - 300.0).abs() < 1.0);

        let bmp = provider.render_page(0, 100, 150).expect("render page 0");
        assert_eq!(bmp.width, 100);
        assert_eq!(bmp.height, 150);
        assert_eq!(bmp.rgba.len(), 100 * 150 * 4);
    }

    #[test]
    fn hayro_reports_out_of_bounds_and_zero_dimensions() {
        let provider = HayroPdfProvider::from_bytes(minimal_pdf_bytes()).expect("parse PDF");
        assert!(matches!(
            provider.page_size(1),
            Err(PdfError::PageOutOfBounds { index: 1, total: 1 })
        ));
        assert!(matches!(
            provider.render_page(0, 0, 150),
            Err(PdfError::Render(_))
        ));
    }
}
