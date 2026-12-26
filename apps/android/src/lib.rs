//! Android (`cdylib`) entry point and stylus/PDF bridge for `rnote-egui` on Android tablets.

#![allow(unsafe_code)]

use ink_core::HayroPdfProvider;
use ink_ui::RnoteApp;
use ink_ui::input::{StylusEventQueue, StylusSample};
use std::ffi::c_void;
use std::sync::{Arc, OnceLock};

static ANDROID_QUEUE: OnceLock<StylusEventQueue> = OnceLock::new();

fn queue() -> &'static StylusEventQueue {
    ANDROID_QUEUE.get_or_init(StylusEventQueue::default)
}

/// Builds a configured [`RnoteApp`] attached to the shared Android stylus queue.
#[must_use]
pub fn build_android_app() -> RnoteApp {
    let mut app = RnoteApp::new();
    app.ios_queue = queue().clone();
    app
}

/// Loads PDF bytes into an [`RnoteApp`] using the pure-Rust `hayro` provider.
pub fn attach_pdf_bytes(app: &mut RnoteApp, pdf_bytes: Vec<u8>) -> Result<(), ink_core::PdfError> {
    let provider = Arc::new(HayroPdfProvider::from_bytes(pdf_bytes)?);
    app.set_pdf_provider(provider)
}

/// Pushes an Android `MotionEvent` stylus sample (`TOOL_TYPE_STYLUS`, e.g. S-Pen / USI).
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_android_push_stylus_sample(
    phase: u8,
    x: f32,
    y: f32,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    timestamp_s: f64,
) {
    queue().push_stylus(StylusSample::from_raw(
        phase,
        x,
        y,
        pressure,
        tilt_x,
        tilt_y,
        timestamp_s,
    ));
}

/// JNI entry point matching `net.flxzt.rnote.egui.MainActivity.nativePushStylusSample`.
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_net_flxzt_rnote_egui_MainActivity_nativePushStylusSample(
    _env: *mut c_void,
    _class: *mut c_void,
    phase: i8,
    x: f32,
    y: f32,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    timestamp_s: f64,
) {
    rnote_egui_android_push_stylus_sample(phase as u8, x, y, pressure, tilt_x, tilt_y, timestamp_s);
}

/// Pushes a two-finger touch pan/pinch gesture delta from Android `MotionEvent`.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_android_push_touch_pan_zoom(
    pan_dx: f32,
    pan_dy: f32,
    zoom_factor: f32,
    anchor_x: f32,
    anchor_y: f32,
) {
    queue().push_raw_pan_zoom(pan_dx, pan_dy, zoom_factor, anchor_x, anchor_y);
}

/// Android native entry point invoked by `android-activity`.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "Rust" fn android_main(app: android_activity::AndroidApp) {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        android_app: Some(app),
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "rnote-egui",
        options,
        Box::new(|_cc| Ok(Box::new(build_android_app()))),
    ) {
        tracing::error!("Android eframe exited with error: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_stylus_and_touch_events_queue_cleanly() {
        rnote_egui_android_push_stylus_sample(0, 120.0, 240.0, 0.8, 0.2, -0.1, 0.5);
        Java_net_flxzt_rnote_egui_MainActivity_nativePushStylusSample(
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            1,
            125.0,
            245.0,
            1.4,
            0.1,
            -0.2,
            0.504,
        );
        rnote_egui_android_push_touch_pan_zoom(12.0, -8.0, 1.1, 300.0, 400.0);

        let stylus = queue().drain_stylus();
        let touch = queue().drain_pan_zoom();
        assert!(stylus.len() >= 2);
        assert!(!touch.is_empty());
        assert_eq!(stylus.last().map(|s| s.pressure), Some(1.0));
        assert_eq!(stylus.last().map(|s| s.x), Some(125.0));
        assert_eq!(touch.last().map(|g| g.pan_dx), Some(12.0));
    }

    #[test]
    fn android_app_rejects_invalid_pdf_gracefully() {
        let mut app = build_android_app();
        let err = attach_pdf_bytes(&mut app, b"not-a-pdf".to_vec()).unwrap_err();
        assert!(matches!(err, ink_core::PdfError::Decode(_)));
    }
}
