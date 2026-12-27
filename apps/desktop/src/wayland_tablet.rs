//! Native Wayland `zwp_tablet_manager_v2` stylus bridge for Linux (Wacom / USI / AES pens).
//!
//! `winit` 0.30 does not bind `zwp_tablet_manager_v2` on Wayland, so compositors such as KDE KWin
//! do not deliver stylus pen pressure, tilt, eraser tip, or reliable drawing clicks without binding
//! the tablet protocol directly on `eframe`'s `wl_display` / `wl_surface`.

use eframe::egui;
use ink_ui::input::{StylusPhase, StylusToolKind};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use wayland_backend::client::ObjectId;
use wayland_backend::sys::client::Backend;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols::wp::tablet::zv2::client::{
    zwp_tablet_manager_v2::ZwpTabletManagerV2,
    zwp_tablet_pad_group_v2::ZwpTabletPadGroupV2,
    zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
    zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
    zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
    zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
    zwp_tablet_tool_v2::{self, ZwpTabletToolV2},
    zwp_tablet_v2::{self, ZwpTabletV2},
};

const BTN_STYLUS: u32 = 0x14b;
const BTN_STYLUS2: u32 = 0x14c;

/// Single atomic frame of Wayland tablet-tool state flushed on `zwp_tablet_tool_v2::frame`.
#[derive(Debug, Clone, Copy)]
pub struct WaylandStylusEvent {
    /// Surface-local X coordinate (matches `egui` logical points).
    pub x: f32,
    /// Surface-local Y coordinate (matches `egui` logical points).
    pub y: f32,
    /// Normalized pen pressure (`0.0..=1.0`).
    pub pressure: f32,
    /// Tilt X in radians.
    pub tilt_x: f32,
    /// Tilt Y in radians.
    pub tilt_y: f32,
    /// Compositor frame timestamp in seconds.
    pub timestamp_s: f64,
    /// Primary nib vs hardware eraser end.
    pub tool_kind: StylusToolKind,
    /// Whether stylus barrel button (`BTN_STYLUS` / `BTN_STYLUS2`) is currently held.
    pub barrel_button: bool,
    /// Tip phase transition / motion when touching (`None` while hovering).
    pub phase: Option<StylusPhase>,
    /// Whether the stylus is currently hovering over our window surface.
    pub in_proximity: bool,
}

/// Manages the Wayland `zwp_tablet_manager_v2` background reader thread.
pub struct WaylandTabletBridge {
    events: Arc<Mutex<Vec<WaylandStylusEvent>>>,
    running: Arc<AtomicBool>,
}

impl Drop for WaylandTabletBridge {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl WaylandTabletBridge {
    /// Connects to the host compositor's Wayland display and listens for `zwp_tablet_v2` events.
    /// Returns `None` gracefully on non-Wayland backends (X11/headless) or if tablet protocol is absent.
    pub fn try_start(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        let RawDisplayHandle::Wayland(display_handle) = cc.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(window_handle) = cc.window_handle().ok()?.as_raw() else {
            return None;
        };

        // SAFETY: `eframe` guarantees `display_handle.display` is a valid C `wl_display*`
        // for the lifetime of the window, and `wayland-backend` uses `from_foreign_display`
        // (`owns_display = false`) with an isolated `wl_event_queue`.
        #[allow(unsafe_code)]
        let backend =
            unsafe { Backend::from_foreign_display(display_handle.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let target_surface_ptr = window_handle.surface.as_ptr() as usize;

        let events = Arc::new(Mutex::new(Vec::new()));
        let running = Arc::new(AtomicBool::new(true));

        let mut event_queue = conn.new_event_queue::<TabletState>();
        let qh = event_queue.handle();
        let _registry = conn.display().get_registry(&qh, ());

        let mut state = TabletState {
            target_surface_ptr,
            seats: Vec::new(),
            tablet_manager: None,
            tablet_seats: Vec::new(),
            tools: HashMap::new(),
            outbound: events.clone(),
            egui_ctx: cc.egui_ctx.clone(),
        };

        if let Err(err) = event_queue.roundtrip(&mut state) {
            tracing::warn!("Wayland tablet registry roundtrip failed: {err}");
            return None;
        }
        if state.tablet_manager.is_none() {
            tracing::info!("Wayland compositor does not advertise zwp_tablet_manager_v2");
            return None;
        }
        // Complete initial tablet/tool enumeration before event loop begins.
        if let Err(err) = event_queue.roundtrip(&mut state) {
            tracing::warn!("Wayland tablet seat enumeration failed: {err}");
        }

        let thread_running = running.clone();
        if let Err(err) = std::thread::Builder::new()
            .name("wayland-tablet".to_owned())
            .spawn(move || {
                while thread_running.load(Ordering::Relaxed) {
                    if let Err(err) = event_queue.blocking_dispatch(&mut state) {
                        tracing::debug!("Wayland tablet dispatch ended: {err}");
                        break;
                    }
                }
            })
        {
            tracing::warn!("Failed to spawn Wayland tablet thread: {err}");
            return None;
        }

        tracing::info!("Enabled native Wayland zwp_tablet_manager_v2 stylus input");
        Some(Self { events, running })
    }

    /// Drains all buffered Wayland stylus frames in arrival order.
    pub fn drain_events(&self) -> Vec<WaylandStylusEvent> {
        if let Ok(mut guard) = self.events.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }
}

#[derive(Debug, Default)]
struct PerToolState {
    in_surface: bool,
    tool_kind: StylusToolKind,
    x: f32,
    y: f32,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    is_down: bool,
    barrel_button: bool,
    pending_down: bool,
    pending_up: bool,
    pending_motion: bool,
    pending_proximity_out: bool,
}

struct TabletState {
    target_surface_ptr: usize,
    seats: Vec<WlSeat>,
    tablet_manager: Option<ZwpTabletManagerV2>,
    tablet_seats: Vec<ZwpTabletSeatV2>,
    tools: HashMap<ObjectId, PerToolState>,
    outbound: Arc<Mutex<Vec<WaylandStylusEvent>>>,
    egui_ctx: egui::Context,
}

impl TabletState {
    fn maybe_bind_tablet_seats(&mut self, qh: &QueueHandle<Self>) {
        let Some(ref manager) = self.tablet_manager else {
            return;
        };
        if self.tablet_seats.len() < self.seats.len() {
            for seat in &self.seats {
                let ts = manager.get_tablet_seat(seat, qh, ());
                self.tablet_seats.push(ts);
            }
        }
    }

    fn emit_frame(&mut self, id: &ObjectId, time_ms: u32) {
        let Some(tool) = self.tools.get_mut(id) else {
            return;
        };
        let was_in_surface = tool.in_surface;
        if !was_in_surface && !tool.is_down && !tool.pending_proximity_out {
            tool.pending_down = false;
            tool.pending_up = false;
            tool.pending_motion = false;
            return;
        }

        let phase = if tool.pending_proximity_out {
            tool.pending_proximity_out = false;
            tool.in_surface = false;
            if tool.is_down {
                tool.is_down = false;
                Some(StylusPhase::Ended)
            } else {
                None
            }
        } else if tool.pending_down {
            tool.pending_down = false;
            tool.is_down = true;
            Some(StylusPhase::Began)
        } else if tool.pending_up {
            tool.pending_up = false;
            tool.is_down = false;
            Some(StylusPhase::Ended)
        } else if tool.is_down {
            Some(StylusPhase::Moved)
        } else {
            None
        };

        let should_send = phase.is_some() || tool.pending_motion || !tool.in_surface;
        tool.pending_motion = false;

        if !should_send {
            return;
        }

        let ev = WaylandStylusEvent {
            x: tool.x,
            y: tool.y,
            pressure: if tool.is_down || phase == Some(StylusPhase::Began) {
                if tool.pressure > 0.0 {
                    tool.pressure
                } else {
                    0.5
                }
            } else {
                0.0
            },
            tilt_x: tool.tilt_x,
            tilt_y: tool.tilt_y,
            timestamp_s: f64::from(time_ms) / 1000.0,
            tool_kind: tool.tool_kind,
            barrel_button: tool.barrel_button,
            phase,
            in_proximity: tool.in_surface,
        };

        if let Ok(mut guard) = self.outbound.lock() {
            guard.push(ev);
        }
        self.egui_ctx.request_repaint();
    }
}

impl Dispatch<WlRegistry, ()> for TabletState {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_seat" => {
                    let seat: WlSeat = registry.bind(name, version.min(7), qh, ());
                    state.seats.push(seat);
                    state.maybe_bind_tablet_seats(qh);
                }
                "zwp_tablet_manager_v2" => {
                    let manager: ZwpTabletManagerV2 = registry.bind(name, version.min(2), qh, ());
                    state.tablet_manager = Some(manager);
                    state.maybe_bind_tablet_seats(qh);
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpTabletManagerV2, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &ZwpTabletManagerV2,
        _: <ZwpTabletManagerV2 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpTabletSeatV2, ()> for TabletState {
    fn event(
        state: &mut Self,
        _: &ZwpTabletSeatV2,
        event: zwp_tablet_seat_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_tablet_seat_v2::Event::ToolAdded { id } = event {
            state.tools.insert(id.id(), PerToolState::default());
        }
    }

    event_created_child!(TabletState, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, ()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, ()),
    ]);
}

impl Dispatch<ZwpTabletV2, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &ZwpTabletV2,
        _: zwp_tablet_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpTabletToolV2, ()> for TabletState {
    fn event(
        state: &mut Self,
        tool: &ZwpTabletToolV2,
        event: zwp_tablet_tool_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let obj_id = tool.id();
        match event {
            zwp_tablet_tool_v2::Event::Type {
                tool_type: WEnum::Value(tt),
            } => {
                let entry = state.tools.entry(obj_id).or_default();
                entry.tool_kind = if tt == zwp_tablet_tool_v2::Type::Eraser {
                    StylusToolKind::Eraser
                } else {
                    StylusToolKind::Pen
                };
            }
            zwp_tablet_tool_v2::Event::Removed => {
                state.tools.remove(&obj_id);
            }
            zwp_tablet_tool_v2::Event::ProximityIn { surface, .. } => {
                let is_target = (surface.id().as_ptr() as usize) == state.target_surface_ptr;
                let entry = state.tools.entry(obj_id).or_default();
                entry.in_surface = is_target;
                entry.pending_proximity_out = false;
            }
            zwp_tablet_tool_v2::Event::ProximityOut => {
                if let Some(entry) = state.tools.get_mut(&obj_id) {
                    entry.pending_proximity_out = true;
                }
            }
            zwp_tablet_tool_v2::Event::Down { .. } => {
                let entry = state.tools.entry(obj_id).or_default();
                entry.pending_down = true;
            }
            zwp_tablet_tool_v2::Event::Up => {
                if let Some(entry) = state.tools.get_mut(&obj_id) {
                    entry.pending_up = true;
                }
            }
            zwp_tablet_tool_v2::Event::Motion { x, y } => {
                let entry = state.tools.entry(obj_id).or_default();
                entry.x = x as f32;
                entry.y = y as f32;
                entry.pending_motion = true;
            }
            zwp_tablet_tool_v2::Event::Pressure { pressure } => {
                let entry = state.tools.entry(obj_id).or_default();
                entry.pressure = (f32::from(pressure as u16) / 65535.0).clamp(0.0, 1.0);
            }
            zwp_tablet_tool_v2::Event::Tilt { tilt_x, tilt_y } => {
                let entry = state.tools.entry(obj_id).or_default();
                entry.tilt_x = (tilt_x as f32).to_radians();
                entry.tilt_y = (tilt_y as f32).to_radians();
            }
            zwp_tablet_tool_v2::Event::Button {
                button,
                state: WEnum::Value(btn_state),
                ..
            } => {
                if button == BTN_STYLUS || button == BTN_STYLUS2 {
                    let entry = state.tools.entry(obj_id).or_default();
                    entry.barrel_button = btn_state == zwp_tablet_tool_v2::ButtonState::Pressed;
                }
            }
            zwp_tablet_tool_v2::Event::Frame { time } => {
                state.emit_frame(&obj_id, time);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwpTabletPadV2, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &ZwpTabletPadV2,
        _: zwp_tablet_pad_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(TabletState, ZwpTabletPadV2, [
        zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadGroupV2, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &ZwpTabletPadGroupV2,
        _: <ZwpTabletPadGroupV2 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(TabletState, ZwpTabletPadGroupV2, [
        0 => (ZwpTabletPadRingV2, ()),
        1 => (ZwpTabletPadStripV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadRingV2, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &ZwpTabletPadRingV2,
        _: <ZwpTabletPadRingV2 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpTabletPadStripV2, ()> for TabletState {
    fn event(
        _: &mut Self,
        _: &ZwpTabletPadStripV2,
        _: <ZwpTabletPadStripV2 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
