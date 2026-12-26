//! iPadOS `staticlib` entry point stub for `rnote-egui`.

#![allow(unsafe_code)]

use ink_ui::RnoteApp;
use std::ffi::c_void;

/// C-ABI entry point invoked by the Swift/Metal host on iPadOS.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_init(_metal_view: *mut c_void) {
    let _app = RnoteApp::new();
}
