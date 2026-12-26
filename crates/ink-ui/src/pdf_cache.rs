//! LRU PDF page texture cache using quantized zoom buckets to stay memory-bounded.

use eframe::egui;
use ink_core::{PdfDocumentState, PdfError, PdfProvider};
use kurbo::Rect;
use std::collections::HashMap;

/// Quantized zoom scale buckets (`1.0x`, `1.5x`, `2.0x`, `3.0x`) avoiding per-frame re-rasterization.
#[must_use]
pub fn quantize_zoom_bucket(zoom: f32) -> u32 {
    if zoom <= 1.15 {
        100
    } else if zoom <= 1.75 {
        150
    } else if zoom <= 2.5 {
        200
    } else {
        300
    }
}

struct CachedPage {
    texture: egui::TextureHandle,
    last_used_frame: u64,
    byte_size: usize,
}

/// Manages GPU [`egui::TextureHandle`]s for visible PDF pages with distance/LRU eviction.
pub struct PdfTextureCache {
    pages: HashMap<(usize, u32), CachedPage>,
    frame_counter: u64,
    max_bytes: usize,
}

impl std::fmt::Debug for PdfTextureCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfTextureCache")
            .field("cached_pages", &self.pages.len())
            .field("total_bytes", &self.total_bytes())
            .finish()
    }
}

impl Default for PdfTextureCache {
    fn default() -> Self {
        Self::new(150 * 1024 * 1024)
    }
}

impl PdfTextureCache {
    /// Creates a new [`PdfTextureCache`] capped at `max_bytes` of decoded RGBA textures.
    #[must_use]
    pub fn new(max_bytes: usize) -> Self {
        Self {
            pages: HashMap::new(),
            frame_counter: 0,
            max_bytes: max_bytes.max(1024),
        }
    }

    /// Advances the frame counter and evicts pages far outside `visible_world`.
    pub fn begin_frame(&mut self, visible_world: Rect, doc: &PdfDocumentState) {
        self.frame_counter += 1;
        let padded_top = visible_world.y0 - visible_world.height() * 2.0;
        let padded_bottom = visible_world.y1 + visible_world.height() * 2.0;

        self.pages.retain(|(page_idx, _), _| {
            doc.pages.get(*page_idx).is_some_and(|layout| {
                layout.world_rect.y1 >= padded_top && layout.world_rect.y0 <= padded_bottom
            })
        });
    }

    /// Fetches or rasterizes `page_index` for `zoom` and uploads it as an `egui::TextureHandle`.
    pub fn get_or_render(
        &mut self,
        ctx: &egui::Context,
        provider: &dyn PdfProvider,
        doc: &PdfDocumentState,
        page_index: usize,
        zoom: f32,
    ) -> Result<egui::TextureId, PdfError> {
        let bucket = quantize_zoom_bucket(zoom);
        let key = (page_index, bucket);
        if let Some(entry) = self.pages.get_mut(&key) {
            entry.last_used_frame = self.frame_counter;
            return Ok(entry.texture.id());
        }

        let layout = doc.pages.get(page_index).ok_or(PdfError::PageOutOfBounds {
            index: page_index,
            total: doc.pages.len(),
        })?;
        let scale = (bucket as f32 / 100.0).clamp(1.0, 3.0);
        let target_w = ((layout.world_rect.width() as f32) * scale)
            .round()
            .clamp(64.0, 4096.0) as u32;
        let target_h = ((layout.world_rect.height() as f32) * scale)
            .round()
            .clamp(64.0, 4096.0) as u32;

        let bitmap = provider.render_page(page_index, target_w, target_h)?;
        let byte_size = bitmap.rgba.len();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [bitmap.width as usize, bitmap.height as usize],
            &bitmap.rgba,
        );
        let texture = ctx.load_texture(
            format!("pdf_p{page_index}_z{bucket}"),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        self.pages.insert(
            key,
            CachedPage {
                texture,
                last_used_frame: self.frame_counter,
                byte_size,
            },
        );
        self.evict_over_budget();
        Ok(id)
    }

    fn evict_over_budget(&mut self) {
        while self.total_bytes() > self.max_bytes && !self.pages.is_empty() {
            let Some(oldest_key) = self
                .pages
                .iter()
                .min_by_key(|(_, v)| v.last_used_frame)
                .map(|(k, _)| *k)
            else {
                break;
            };
            self.pages.remove(&oldest_key);
        }
    }

    /// Total resident pixel bytes in cache.
    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.pages.values().map(|v| v.byte_size).sum()
    }

    /// Number of cached `(page, zoom_bucket)` textures.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Returns `true` if no textures are cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_core::PdfBitmap;
    use ink_core::pdf::layout_pages_vertically;
    use kurbo::Size;

    struct DummyPdf {
        count: usize,
    }

    impl PdfProvider for DummyPdf {
        fn page_count(&self) -> usize {
            self.count
        }

        fn page_size(&self, page_index: usize) -> Result<Size, PdfError> {
            if page_index >= self.count {
                return Err(PdfError::PageOutOfBounds {
                    index: page_index,
                    total: self.count,
                });
            }
            Ok(Size::new(200.0, 300.0))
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
                rgba: vec![240; (target_width * target_height * 4) as usize],
            })
        }
    }

    #[test]
    fn zoom_buckets_quantize_smoothly() {
        assert_eq!(quantize_zoom_bucket(0.8), 100);
        assert_eq!(quantize_zoom_bucket(1.4), 150);
        assert_eq!(quantize_zoom_bucket(2.1), 200);
        assert_eq!(quantize_zoom_bucket(3.5), 300);
    }

    #[test]
    fn cache_evicts_distant_pages_and_respects_budget() {
        let ctx = egui::Context::default();
        let provider = DummyPdf { count: 6 };
        let sizes = vec![Size::new(200.0, 300.0); 6];
        let doc = PdfDocumentState {
            pages: layout_pages_vertically(&sizes, 20.0),
        };
        let mut cache = PdfTextureCache::new(600_000);
        cache.begin_frame(Rect::new(-200.0, 0.0, 200.0, 400.0), &doc);
        let _ = cache
            .get_or_render(&ctx, &provider, &doc, 0, 1.0)
            .expect("page 0");
        let _ = cache
            .get_or_render(&ctx, &provider, &doc, 5, 1.0)
            .expect("page 5");
        assert!(cache.total_bytes() <= 600_000);

        // Next frame looking only at page 0 should evict far-away page 5 if cached.
        cache.begin_frame(Rect::new(-200.0, 0.0, 200.0, 300.0), &doc);
        assert!(cache.len() <= 1);
    }
}
