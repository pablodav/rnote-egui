//! iPadOS `staticlib` C-ABI bridge for Apple Pencil (240Hz coalesced `UITouch`) and `PDFKit`.

#![allow(unsafe_code)]

use ink_core::{PdfBitmap, PdfError, PdfProvider};
use ink_ui::RnoteApp;
use ink_ui::input::{StylusEventQueue, StylusPhase, StylusSample, TouchPanZoom};
use kurbo::Size;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

static GLOBAL_QUEUE: OnceLock<StylusEventQueue> = OnceLock::new();
static GLOBAL_APP: OnceLock<Mutex<RnoteApp>> = OnceLock::new();

fn queue() -> &'static StylusEventQueue {
    GLOBAL_QUEUE.get_or_init(StylusEventQueue::default)
}

/// C callback signature provided by Swift `PDFKit` host to rasterize a page into RGBA8 bytes.
pub type IosPdfRenderFn = unsafe extern "C" fn(
    ctx: *mut c_void,
    page_index: usize,
    width: u32,
    height: u32,
    out_rgba: *mut u8,
    out_len: usize,
) -> bool;

/// Native iPadOS [`PdfProvider`] backed by Swift `PDFKit` callbacks.
#[derive(Debug)]
pub struct IosPdfProvider {
    page_sizes: Vec<Size>,
    swift_ctx: usize,
    render_cb: IosPdfRenderFn,
}

impl IosPdfProvider {
    /// Creates an [`IosPdfProvider`] from Swift-supplied page sizes and a render callback.
    #[must_use]
    pub fn new(page_sizes: Vec<Size>, swift_ctx: *mut c_void, render_cb: IosPdfRenderFn) -> Self {
        Self {
            page_sizes,
            swift_ctx: swift_ctx as usize,
            render_cb,
        }
    }
}

impl PdfProvider for IosPdfProvider {
    fn page_count(&self) -> usize {
        self.page_sizes.len()
    }

    fn page_size(&self, page_index: usize) -> Result<Size, PdfError> {
        self.page_sizes
            .get(page_index)
            .copied()
            .ok_or(PdfError::PageOutOfBounds {
                index: page_index,
                total: self.page_sizes.len(),
            })
    }

    fn render_page(
        &self,
        page_index: usize,
        target_width: u32,
        target_height: u32,
    ) -> Result<PdfBitmap, PdfError> {
        let _ = self.page_size(page_index)?;
        let len = (target_width as usize)
            .checked_mul(target_height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| PdfError::Render("requested bitmap dimensions overflow".to_owned()))?;
        let mut rgba = vec![0_u8; len];
        // Safety: Swift `render_cb` writes at most `len` bytes into `rgba.as_mut_ptr()`.
        let ok = unsafe {
            (self.render_cb)(
                self.swift_ctx as *mut c_void,
                page_index,
                target_width,
                target_height,
                rgba.as_mut_ptr(),
                len,
            )
        };
        if !ok {
            return Err(PdfError::Render(
                "Swift PDFKit callback failed to rasterize page".to_owned(),
            ));
        }
        Ok(PdfBitmap {
            width: target_width,
            height: target_height,
            rgba,
        })
    }
}

/// Initializes the Rust app state for the iOS Metal view host.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_init(_metal_view: *mut c_void) {
    let mut app = RnoteApp::new();
    app.ios_queue = queue().clone();
    let _ = GLOBAL_APP.set(Mutex::new(app));
}

/// Pushes an Apple Pencil (`UITouch.type == .pencil`) coalesced sample into the thread-safe queue.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_push_stylus_sample(
    phase: u8,
    x: f32,
    y: f32,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    timestamp_s: f64,
) {
    let phase = match phase {
        0 => StylusPhase::Began,
        1 => StylusPhase::Moved,
        2 => StylusPhase::Ended,
        _ => StylusPhase::Cancelled,
    };
    queue().push_stylus(StylusSample {
        phase,
        x,
        y,
        pressure: pressure.clamp(0.0, 1.0),
        tilt_x,
        tilt_y,
        timestamp_s,
    });
}

/// Pushes a two-finger touch pan/pinch gesture delta into the thread-safe queue.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_push_touch_pan_zoom(
    pan_dx: f32,
    pan_dy: f32,
    zoom_factor: f32,
    anchor_x: f32,
    anchor_y: f32,
) {
    queue().push_pan_zoom(TouchPanZoom {
        pan_dx,
        pan_dy,
        zoom_factor,
        anchor_x,
        anchor_y,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn mock_pdfkit_render(
        _ctx: *mut c_void,
        _page_index: usize,
        _width: u32,
        _height: u32,
        out_rgba: *mut u8,
        out_len: usize,
    ) -> bool {
        if out_rgba.is_null() {
            return false;
        }
        // Safety: test guarantees `out_rgba` points to `out_len` writable bytes.
        unsafe {
            std::ptr::write_bytes(out_rgba, 0xEE, out_len);
        }
        true
    }

    #[test]
    fn ffi_stylus_push_is_queued_for_app() {
        rnote_egui_ios_push_stylus_sample(0, 50.0, 60.0, 0.75, 0.1, 0.2, 1.0);
        let drained = queue().drain_stylus();
        assert!(!drained.is_empty());
        assert_eq!(drained.last().map(|s| s.x), Some(50.0));
    }

    #[test]
    fn ios_pdf_provider_invokes_callback() {
        let provider = IosPdfProvider::new(
            vec![Size::new(612.0, 792.0)],
            std::ptr::null_mut(),
            mock_pdfkit_render,
        );
        assert_eq!(provider.page_count(), 1);
        let bmp = provider.render_page(0, 32, 32).expect("mock render");
        assert_eq!(bmp.rgba.len(), 32 * 32 * 4);
        assert_eq!(bmp.rgba[0], 0xEE);
    }

    #[test]
    fn ios_pdf_provider_reports_out_of_bounds_and_callback_failure() {
        unsafe extern "C" fn failing_render(
            _ctx: *mut c_void,
            _page_index: usize,
            _width: u32,
            _height: u32,
            _out_rgba: *mut u8,
            _out_len: usize,
        ) -> bool {
            false
        }

        let provider = IosPdfProvider::new(
            vec![Size::new(612.0, 792.0)],
            std::ptr::null_mut(),
            failing_render,
        );
        assert!(matches!(
            provider.page_size(1),
            Err(PdfError::PageOutOfBounds { index: 1, total: 1 })
        ));
        assert!(matches!(
            provider.render_page(0, 32, 32),
            Err(PdfError::Render(_))
        ));
    }
}
