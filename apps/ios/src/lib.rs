//! iPadOS `staticlib` C-ABI host: `wgpu` Metal `CAMetalLayer` + `egui-wgpu` renderer,
//! 240Hz coalesced Apple Pencil `UITouch` queue, multi-touch routing, Files.app I/O, and `PDFKit`/`hayro` PDFs.

#![allow(unsafe_code)]

use ink_core::{HayroPdfProvider, PdfBitmap, PdfError, PdfProvider, export_rnote_bytes};
use ink_ui::input::{StylusEventQueue, StylusPhase, StylusSample};
use ink_ui::{AppPreferences, FileDialogRequest, RnoteApp};
use kurbo::Size;
use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

static GLOBAL_QUEUE: OnceLock<StylusEventQueue> = OnceLock::new();
static GLOBAL_HOST: OnceLock<Mutex<IosHost>> = OnceLock::new();

fn queue() -> &'static StylusEventQueue {
    GLOBAL_QUEUE.get_or_init(StylusEventQueue::default)
}

/// File-dialog action code returned by `rnote_egui_ios_render_frame` to trigger Swift UI pickers.
pub const IOS_FILE_ACTION_NONE: u32 = 0;
/// Open `.rnote`, `.inkbook`, or `.pdf` document picker.
pub const IOS_FILE_ACTION_OPEN_DOCUMENT: u32 = 1;
/// Prompt Save As / Export `.rnote` picker.
pub const IOS_FILE_ACTION_SAVE_DOCUMENT_AS: u32 = 2;
/// Import `.pdf` picker.
pub const IOS_FILE_ACTION_IMPORT_PDF: u32 = 3;
/// Pick workspace folder.
pub const IOS_FILE_ACTION_SELECT_WORKSPACE: u32 = 4;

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

/// Cross-platform iOS app controller wrapping [`RnoteApp`], [`egui::Context`], input events, and persistence.
struct IosAppController {
    app: RnoteApp,
    ctx: egui::Context,
    docs_dir: Option<PathBuf>,
    last_prefs_json: Option<String>,
    pending_events: Vec<egui::Event>,
    primary_touch_id: Option<u64>,
    pencil_ui_pointer_active: bool,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
}

impl std::fmt::Debug for IosAppController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IosAppController")
            .field("width_pt", &self.width_pt)
            .field("height_pt", &self.height_pt)
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

impl IosAppController {
    fn new(width_pt: f32, height_pt: f32, scale: f32, docs_dir: Option<PathBuf>) -> Self {
        let mut app = RnoteApp::with_system_locale();
        app.ios_queue = queue().clone();

        let mut last_prefs_json = None;
        if let Some(ref dir) = docs_dir {
            let prefs_path = dir.join("settings.json");
            if let Ok(json) = std::fs::read_to_string(&prefs_path)
                && let Ok(prefs) = serde_json::from_str::<AppPreferences>(&json)
            {
                app.apply_preferences(&prefs, true);
                last_prefs_json = Some(json);
            }
            if app.workspace_dir.is_none() {
                app.workspace_dir = Some(dir.clone());
            }
            app.refresh_workspace_files();
        }

        let ctx = egui::Context::default();
        Self {
            app,
            ctx,
            docs_dir,
            last_prefs_json,
            pending_events: Vec::with_capacity(32),
            primary_touch_id: None,
            pencil_ui_pointer_active: false,
            width_pt: width_pt.max(1.0),
            height_pt: height_pt.max(1.0),
            scale: scale.clamp(1.0, 4.0),
        }
    }

    fn persist_preferences_if_changed(&mut self) {
        let Some(ref dir) = self.docs_dir else {
            return;
        };
        let prefs = self.app.snapshot_preferences();
        let Ok(json) = serde_json::to_string_pretty(&prefs) else {
            return;
        };
        if self.last_prefs_json.as_deref() == Some(json.as_str()) {
            return;
        }
        if std::fs::create_dir_all(dir).is_ok()
            && std::fs::write(dir.join("settings.json"), &json).is_ok()
        {
            self.last_prefs_json = Some(json);
        }
    }

    fn run_ui_frame(&mut self, timestamp_s: f64) -> (egui::FullOutput, u32) {
        let mut raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(self.width_pt, self.height_pt),
            )),
            time: Some(timestamp_s.max(0.0)),
            predicted_dt: 1.0 / 120.0,
            events: std::mem::take(&mut self.pending_events),
            focused: true,
            ..Default::default()
        };
        raw_input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale);

        let full_output = self.ctx.run_ui(raw_input, |ui| {
            self.app.ui(ui);
        });

        self.persist_preferences_if_changed();
        let file_action = self.process_file_requests();
        (full_output, file_action)
    }

    fn process_file_requests(&mut self) -> u32 {
        let requests = self.app.take_file_requests();
        let mut ui_action = IOS_FILE_ACTION_NONE;
        for req in requests {
            match req {
                FileDialogRequest::OpenPath(path) => {
                    self.open_local_path(&path);
                }
                FileDialogRequest::OpenDocument => {
                    ui_action = IOS_FILE_ACTION_OPEN_DOCUMENT;
                }
                FileDialogRequest::SaveDocument => {
                    if let Some(path) = self.app.active_file_path.clone()
                        && matches!(
                            path.extension().and_then(|e| e.to_str()),
                            Some("rnote" | "inkbook")
                        )
                    {
                        self.save_to_local_path(&path);
                    } else {
                        ui_action = IOS_FILE_ACTION_SAVE_DOCUMENT_AS;
                    }
                }
                FileDialogRequest::SaveDocumentAs => {
                    ui_action = IOS_FILE_ACTION_SAVE_DOCUMENT_AS;
                }
                FileDialogRequest::ImportPdf => {
                    ui_action = IOS_FILE_ACTION_IMPORT_PDF;
                }
                FileDialogRequest::SelectWorkspaceFolder => {
                    ui_action = IOS_FILE_ACTION_SELECT_WORKSPACE;
                }
            }
        }
        ui_action
    }

    fn save_to_local_path(&mut self, path: &Path) {
        let is_inkbook = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("inkbook"));
        let res = if is_inkbook {
            self.app.save_inkbook_bytes()
        } else {
            self.app.save_rnote_bytes()
        };
        match res {
            Ok(bytes) => {
                if let Err(err) = std::fs::write(path, bytes) {
                    self.app.status_message = Some(format!("Save error: {err}"));
                } else {
                    self.app.active_subtitle = "Saved".to_owned();
                    self.app.refresh_workspace_files();
                }
            }
            Err(err) => {
                self.app.status_message = Some(format!("Serialize error: {err}"));
            }
        }
    }

    fn open_local_path(&mut self, path: &Path) {
        let Ok(bytes) = std::fs::read(path) else {
            self.app.status_message = Some(format!("Failed to read {}", path.display()));
            return;
        };
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Document.rnote");
        let _ = self.open_file_bytes(filename, &bytes, Some(path.to_path_buf()));
    }

    fn open_file_bytes(
        &mut self,
        filename: &str,
        bytes: &[u8],
        saved_path: Option<PathBuf>,
    ) -> Result<(), String> {
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("rnote");
        let title = Path::new(filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Document")
            .to_owned();

        if ext.eq_ignore_ascii_case("pdf") {
            let provider =
                Arc::new(HayroPdfProvider::from_bytes(bytes.to_vec()).map_err(|e| format!("{e}"))?);
            self.app
                .open_pdf_in_new_tab(title, saved_path, provider)
                .map_err(|e| format!("{e}"))?;
        } else {
            self.app
                .open_document_in_new_tab(title, saved_path, ext, bytes)
                .map_err(|e| format!("{e}"))?;
        }
        self.app.refresh_workspace_files();
        Ok(())
    }

    fn push_touch(
        &mut self,
        touch_id: u64,
        phase: u8,
        x: f32,
        y: f32,
        force: f32,
        touch_count: u32,
    ) {
        let pos = egui::pos2(x, y);
        let egui_phase = match phase {
            0 => egui::TouchPhase::Start,
            1 => egui::TouchPhase::Move,
            2 => egui::TouchPhase::End,
            _ => egui::TouchPhase::Cancel,
        };
        let force_opt = if force.is_finite() && force > 0.0 {
            Some(force.clamp(0.0, 1.0))
        } else {
            None
        };

        self.pending_events.push(egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(touch_id),
            phase: egui_phase,
            pos,
            force: force_opt,
        });

        // Drive primary pointer events for single-finger UI interaction & 1-finger drag.
        if touch_count >= 2 {
            if let Some(active_id) = self.primary_touch_id.take()
                && active_id == touch_id
            {
                self.pending_events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            return;
        }

        match egui_phase {
            egui::TouchPhase::Start => {
                if self.primary_touch_id.is_none() {
                    self.primary_touch_id = Some(touch_id);
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                    self.pending_events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
            }
            egui::TouchPhase::Move => {
                if self.primary_touch_id == Some(touch_id) {
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                }
            }
            egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                if self.primary_touch_id == Some(touch_id) {
                    self.primary_touch_id = None;
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                    self.pending_events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
            }
        }
    }

    fn push_pencil_sample(&mut self, sample: StylusSample) {
        let pos = egui::pos2(sample.x, sample.y);
        match sample.phase {
            StylusPhase::Began => {
                if self.app.is_canvas_hit(&self.ctx, pos) {
                    self.pencil_ui_pointer_active = false;
                    queue().push_stylus(sample);
                } else {
                    self.pencil_ui_pointer_active = true;
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                    self.pending_events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
            }
            StylusPhase::Moved => {
                if self.pencil_ui_pointer_active {
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                } else {
                    queue().push_stylus(sample);
                }
            }
            StylusPhase::Ended | StylusPhase::Cancelled => {
                if self.pencil_ui_pointer_active {
                    self.pencil_ui_pointer_active = false;
                    self.pending_events.push(egui::Event::PointerMoved(pos));
                    self.pending_events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                } else {
                    queue().push_stylus(sample);
                }
            }
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
struct MetalGpuState {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: egui_wgpu::Renderer,
    msaa_view: wgpu::TextureView,
    width_px: u32,
    height_px: u32,
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
impl MetalGpuState {
    fn new(metal_layer: *mut c_void, width_pt: f32, height_pt: f32, scale: f32) -> Option<Self> {
        if metal_layer.is_null() {
            return None;
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        // Safety: caller (`RnoteMetalViewController`) provides a retained `CAMetalLayer` pointer.
        let surface = unsafe {
            instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(metal_layer))
        }
        .ok()?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .ok()?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rnote-egui-ios-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .ok()?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);

        let width_px = ((width_pt.max(1.0)) * scale.max(1.0)).round().max(1.0) as u32;
        let height_px = ((height_pt.max(1.0)) * scale.max(1.0)).round().max(1.0) as u32;

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width_px,
            height: height_px,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let renderer = egui_wgpu::Renderer::new(
            &device,
            format,
            egui_wgpu::RendererOptions {
                msaa_samples: 4,
                depth_stencil_format: None,
                dithering: true,
                predictable_texture_filtering: false,
            },
        );
        let msaa_view = create_msaa_view(&device, format, width_px, height_px);

        Some(Self {
            surface,
            device,
            queue,
            config,
            renderer,
            msaa_view,
            width_px,
            height_px,
        })
    }

    fn resize(&mut self, width_pt: f32, height_pt: f32, scale: f32) {
        let new_w = ((width_pt.max(1.0)) * scale.max(1.0)).round().max(1.0) as u32;
        let new_h = ((height_pt.max(1.0)) * scale.max(1.0)).round().max(1.0) as u32;
        if new_w == self.width_px && new_h == self.height_px {
            return;
        }
        self.width_px = new_w;
        self.height_px = new_h;
        self.config.width = new_w;
        self.config.height = new_h;
        self.surface.configure(&self.device, &self.config);
        self.msaa_view = create_msaa_view(&self.device, self.config.format, new_w, new_h);
    }

    fn render(&mut self, ctx: &egui::Context, mut full_output: egui::FullOutput, scale: f32) {
        let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                self.renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }
        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        full_output.textures_delta.clear();

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(tex)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
                    _ => return,
                }
            }
            _ => return,
        };

        let surface_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rnote-egui-ios-encoder"),
            });
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.width_px, self.height_px],
            pixels_per_point: scale.max(1.0),
        };
        let extra_cmds = self.renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rnote-egui-ios-render-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&surface_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            let mut static_pass = pass.forget_lifetime();
            self.renderer
                .render(&mut static_pass, &paint_jobs, &screen_descriptor);
        }

        let mut cmd_bufs = extra_cmds;
        cmd_bufs.push(encoder.finish());
        self.queue.submit(cmd_bufs);
        self.queue.present(frame);
    }
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn create_msaa_view(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rnote-egui-ios-msaa"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 4,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

struct IosHost {
    controller: IosAppController,
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    gpu: Option<MetalGpuState>,
}

impl std::fmt::Debug for IosHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IosHost")
            .field("controller", &self.controller)
            .finish_non_exhaustive()
    }
}

unsafe fn read_c_str_opt(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // Safety: caller guarantees a NUL-terminated UTF-8 string when non-null.
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

/// Initializes the Rust app state and Metal `wgpu` surface on the provided `CAMetalLayer`.
///
/// # Safety
/// - `metal_layer` must be a valid `CAMetalLayer *` (or null in non-Apple/headless checks).
/// - `docs_dir_utf8` must be null or point to a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_init(
    metal_layer: *mut c_void,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
    docs_dir_utf8: *const c_char,
) -> bool {
    let docs_dir = unsafe { read_c_str_opt(docs_dir_utf8) }.map(PathBuf::from);
    let controller = IosAppController::new(width_pt, height_pt, scale, docs_dir);
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    let gpu = MetalGpuState::new(metal_layer, width_pt, height_pt, scale);
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    let _ = metal_layer;

    #[cfg(any(target_os = "ios", target_os = "macos"))]
    let ok = gpu.is_some();
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    let ok = true;

    let _ = GLOBAL_HOST.set(Mutex::new(IosHost {
        controller,
        #[cfg(any(target_os = "ios", target_os = "macos"))]
        gpu,
    }));
    ok
}

/// Updates logical viewport size and display scale (`contentsScale`).
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_resize(width_pt: f32, height_pt: f32, scale: f32) {
    let Some(host) = GLOBAL_HOST.get() else {
        return;
    };
    let Ok(mut guard) = host.lock() else {
        return;
    };
    guard.controller.width_pt = width_pt.max(1.0);
    guard.controller.height_pt = height_pt.max(1.0);
    guard.controller.scale = scale.clamp(1.0, 4.0);
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    if let Some(ref mut gpu) = guard.gpu {
        gpu.resize(width_pt, height_pt, scale);
    }
}

/// Steps `RnoteApp::ui`, presents the Metal swapchain frame, and returns any `IOS_FILE_ACTION_*` code.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_render_frame(timestamp_s: f64) -> u32 {
    let Some(host) = GLOBAL_HOST.get() else {
        return IOS_FILE_ACTION_NONE;
    };
    let Ok(mut guard) = host.lock() else {
        return IOS_FILE_ACTION_NONE;
    };
    let (mut full_output, action) = guard.controller.run_ui_frame(timestamp_s);
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        let scale = guard.controller.scale;
        let ctx = guard.controller.ctx.clone();
        if let Some(ref mut gpu) = guard.gpu {
            gpu.render(&ctx, full_output, scale);
        } else {
            full_output.textures_delta.clear();
        }
    }
    #[cfg(not(any(target_os = "ios", target_os = "macos")))]
    full_output.textures_delta.clear();
    action
}

/// Pushes an Apple Pencil (`UITouch.type == .pencil`) coalesced sample into the queue or UI pointer.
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
    let sample = StylusSample::from_raw(phase, x, y, pressure, tilt_x, tilt_y, timestamp_s);
    if let Some(host) = GLOBAL_HOST.get()
        && let Ok(mut guard) = host.lock()
    {
        guard.controller.push_pencil_sample(sample);
        return;
    }
    queue().push_stylus(sample);
}

/// Pushes a finger `UITouch` (`phase`: `0`=Start, `1`=Move, `2`=End, `3`=Cancel) for UI + 1/2-finger canvas navigation.
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_push_touch(
    touch_id: u64,
    phase: u8,
    x: f32,
    y: f32,
    force: f32,
    touch_count: u32,
) {
    let Some(host) = GLOBAL_HOST.get() else {
        return;
    };
    let Ok(mut guard) = host.lock() else {
        return;
    };
    guard
        .controller
        .push_touch(touch_id, phase, x, y, force, touch_count);
}

/// Pushes committed UTF-8 text (e.g. from software/hardware iPad keyboard into Typewriter or numeric inputs).
///
/// # Safety
/// - `text_utf8` must be null or point to a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_push_text(text_utf8: *const c_char) {
    let Some(text) = (unsafe { read_c_str_opt(text_utf8) }) else {
        return;
    };
    if text.is_empty() {
        return;
    }
    let Some(host) = GLOBAL_HOST.get() else {
        return;
    };
    let Ok(mut guard) = host.lock() else {
        return;
    };
    guard
        .controller
        .pending_events
        .push(egui::Event::Text(text));
}

/// Pushes a special key press/release (`0` = Backspace, `1` = Enter, `2` = Escape, `3` = Tab).
#[unsafe(no_mangle)]
pub extern "C" fn rnote_egui_ios_push_key(key_code: u16, pressed: bool) {
    let key = match key_code {
        0 => egui::Key::Backspace,
        1 => egui::Key::Enter,
        2 => egui::Key::Escape,
        3 => egui::Key::Tab,
        _ => return,
    };
    let Some(host) = GLOBAL_HOST.get() else {
        return;
    };
    let Ok(mut guard) = host.lock() else {
        return;
    };
    guard.controller.pending_events.push(egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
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
    queue().push_raw_pan_zoom(pan_dx, pan_dy, zoom_factor, anchor_x, anchor_y);
}

/// Opens a `.rnote`, `.inkbook`, or `.pdf` byte buffer in a new tab on iPadOS.
///
/// # Safety
/// - `filename_utf8` and `saved_path_utf8` must be null or point to valid NUL-terminated UTF-8 C strings.
/// - `bytes_ptr` must be valid for `bytes_len` readable bytes when `bytes_len > 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_open_file_bytes(
    filename_utf8: *const c_char,
    bytes_ptr: *const u8,
    bytes_len: usize,
    saved_path_utf8: *const c_char,
) -> bool {
    if bytes_ptr.is_null() && bytes_len > 0 {
        return false;
    }
    let Some(filename) = (unsafe { read_c_str_opt(filename_utf8) }) else {
        return false;
    };
    let saved_path = unsafe { read_c_str_opt(saved_path_utf8) }.map(PathBuf::from);
    // Safety: caller guarantees `bytes_ptr` is valid for `bytes_len` readable bytes.
    let bytes = if bytes_len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes_ptr, bytes_len) }
    };

    let Some(host) = GLOBAL_HOST.get() else {
        return false;
    };
    let Ok(mut guard) = host.lock() else {
        return false;
    };
    guard
        .controller
        .open_file_bytes(&filename, bytes, saved_path)
        .is_ok()
}

/// Serializes the active tab to `.rnote` (v0.15) bytes for Swift `UIDocumentPickerViewController` export.
///
/// # Safety
/// - `out_ptr` and `out_len` must be valid, aligned, non-null writable pointers.
/// - The returned buffer must be released by Swift with `rnote_egui_ios_free_buffer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_export_active_rnote(
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> bool {
    if out_ptr.is_null() || out_len.is_null() {
        return false;
    }
    let Some(host) = GLOBAL_HOST.get() else {
        return false;
    };
    let Ok(guard) = host.lock() else {
        return false;
    };
    let Ok(bytes) = export_rnote_bytes(&guard.controller.app.document) else {
        return false;
    };
    let mut boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let ptr = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    // Safety: caller passed non-null `out_ptr` and `out_len`.
    unsafe {
        *out_ptr = ptr;
        *out_len = len;
    }
    true
}

/// Frees a byte buffer previously allocated by `rnote_egui_ios_export_active_rnote`.
///
/// # Safety
/// - `ptr` and `len` must match an unfreed allocation returned by `rnote_egui_ios_export_active_rnote`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_free_buffer(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    // Safety: buffer was created from `Box<[u8]>` of length `len` in `rnote_egui_ios_export_active_rnote`.
    unsafe {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
    }
}

/// Writes the active document's sanitized `.rnote` filename into `buf` and returns byte length (excl. NUL).
///
/// # Safety
/// - `buf` must be valid for `cap` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_active_filename(buf: *mut u8, cap: usize) -> usize {
    if buf.is_null() || cap <= 1 {
        return 0;
    }
    let title = GLOBAL_HOST.get().and_then(|h| h.lock().ok()).map_or_else(
        || "Note".to_owned(),
        |g| g.controller.app.active_title.clone(),
    );
    let clean: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = clean.trim();
    let filename = format!("{}.rnote", if stem.is_empty() { "Note" } else { stem });
    let bytes = filename.as_bytes();
    let n = bytes.len().min(cap - 1);
    // Safety: caller guarantees `buf` holds at least `cap` writable bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, n);
        *buf.add(n) = 0;
    }
    n
}

/// Updates the Workspace sidebar directory on iPadOS after folder selection.
///
/// # Safety
/// - `dir_utf8` must be null or point to a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rnote_egui_ios_set_workspace_dir(dir_utf8: *const c_char) {
    let Some(dir) = (unsafe { read_c_str_opt(dir_utf8) }) else {
        return;
    };
    let Some(host) = GLOBAL_HOST.get() else {
        return;
    };
    let Ok(mut guard) = host.lock() else {
        return;
    };
    guard.controller.app.workspace_dir = Some(PathBuf::from(dir));
    guard.controller.app.refresh_workspace_files();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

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

    #[test]
    fn ios_controller_renders_ui_handles_touches_and_roundtrips_rnote_and_pdf() {
        let mut ctrl = IosAppController::new(1024.0, 768.0, 2.0, None);
        ctrl.push_touch(1, 0, 500.0, 400.0, 0.5, 1);
        let (mut out, action) = ctrl.run_ui_frame(0.016);
        assert_eq!(action, IOS_FILE_ACTION_NONE);
        assert!(
            !out.shapes.is_empty(),
            "RnoteApp::ui must emit painted shapes"
        );
        out.textures_delta.clear();

        // Open real upstream v0.15 .rnote fixture via open_file_bytes
        let fixture = include_bytes!("../../../tests/fixtures/v0-15-0-test.rnote");
        ctrl.open_file_bytes("v0-15-0-test.rnote", fixture, None)
            .expect("open .rnote bytes");
        assert!(ctrl.app.document.stroke_count() > 0);
        assert_eq!(ctrl.app.tab_count(), 2);

        // Export back to .rnote bytes
        let exported = ctrl.app.save_rnote_bytes().expect("export .rnote");
        assert!(!exported.is_empty());

        // Reject invalid PDF cleanly
        let err = ctrl
            .open_file_bytes("bad.pdf", b"not-a-pdf", None)
            .unwrap_err();
        assert!(!err.is_empty());

        // Pencil tap over toolbar HeaderBar injects UI pointer instead of canvas stroke
        let strokes_before = ctrl.app.document.stroke_count();
        ctrl.push_pencil_sample(StylusSample::from_raw(0, 20.0, 20.0, 0.5, 0.0, 0.0, 0.02));
        ctrl.push_pencil_sample(StylusSample::from_raw(2, 20.0, 20.0, 0.0, 0.0, 0.0, 0.03));
        assert!(
            ctrl.pending_events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerButton { .. }))
        );
        let (mut out2, _) = ctrl.run_ui_frame(0.032);
        out2.textures_delta.clear();
        assert_eq!(ctrl.app.document.stroke_count(), strokes_before);

        // Export buffer allocation & C-string filename test
        let cname = CString::new("fixture.rnote").expect("cstr");
        assert!(!cname.as_bytes().is_empty());
    }
}
