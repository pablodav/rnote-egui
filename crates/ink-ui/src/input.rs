//! Unified stylus, mouse, and multi-touch input state machine with palm rejection & 240Hz Apple Pencil queue.

use std::sync::{Arc, Mutex};

/// Geometric shape mode for the Shaper tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeToolMode {
    /// Straight line segment.
    Line,
    /// Axis-aligned rectangle.
    Rectangle,
    /// Axis-aligned ellipse.
    Ellipse,
    /// Directed arrow.
    Arrow,
    /// 2D four-quadrant X-Y coordinate system cross.
    CoordSystem2D,
    /// 1st-quadrant 2D L-shaped coordinate axes.
    QuadrantCoordSystem2D,
    /// 3D X-Y-Z coordinate axes.
    CoordSystem3D,
    /// Rectangular table/grid shape.
    Grid,
}

/// Selection style for the Selector tool (matching upstream Rnote `SelectorStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectorMode {
    /// Drag a rectangular/square selection marquee box.
    #[default]
    Rectangle,
    /// Draw a freehand closed lasso polygon.
    Polygon,
    /// Click/tap individual objects one by one to add/select them.
    Single,
    /// Draw a freehand path and select every stroke/object it crosses.
    IntersectingPath,
}

/// Utility mode for Rnote's Tools pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    /// Insert vertical gap by shifting lower strokes down/up.
    VerticalSpace,
    /// Drag a marquee box to zoom to region.
    Zoom,
    /// Ephemeral red laser pointer trail.
    Laser,
}

/// Active editing tool selected in the floating toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTool {
    /// Freehand ink pen.
    #[default]
    Pen,
    /// Parametric geometric shape tool.
    Shape(ShapeToolMode),
    /// Typewriter text placement and editing tool.
    Typewriter,
    /// Stroke eraser.
    Eraser,
    /// Selection tool (`Rectangle`, `Polygon`, `Single`, or `IntersectingPath`).
    Selector(SelectorMode),
    /// Canvas utilities (vertical space, zoom box, laser pointer).
    Tools(ToolMode),
}

/// Physical tool end of a hardware stylus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StylusToolKind {
    /// Primary pen/brush nib.
    #[default]
    Pen,
    /// Dedicated eraser end of a two-ended stylus.
    Eraser,
}

/// Lifecycle phase of a hardware stylus sample (Apple Pencil / tablet pen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StylusPhase {
    /// Stylus touched down.
    Began = 0,
    /// Stylus moved (including 240Hz coalesced samples).
    Moved = 1,
    /// Stylus lifted.
    Ended = 2,
    /// Stylus touch cancelled by OS.
    Cancelled = 3,
}

impl StylusPhase {
    /// Decodes a raw FFI phase byte (`0` = Began, `1` = Moved, `2` = Ended, other = Cancelled).
    #[must_use]
    pub fn from_raw(phase: u8) -> Self {
        match phase {
            0 => Self::Began,
            1 => Self::Moved,
            2 => Self::Ended,
            _ => Self::Cancelled,
        }
    }
}

/// Hardware stylus sample bridged from iPadOS `UITouch` or desktop tablet events.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StylusSample {
    /// Lifecycle phase.
    pub phase: StylusPhase,
    /// Screen X coordinate in points.
    pub x: f32,
    /// Screen Y coordinate in points.
    pub y: f32,
    /// Normalized force/pressure in `0.0..=1.0`.
    pub pressure: f32,
    /// Altitude/azimuth tilt X in radians.
    pub tilt_x: f32,
    /// Altitude/azimuth tilt Y in radians.
    pub tilt_y: f32,
    /// Timestamp in seconds.
    pub timestamp_s: f64,
}

impl StylusSample {
    /// Builds a [`StylusSample`] from raw FFI primitives, clamping pressure to `0.0..=1.0`.
    #[must_use]
    pub fn from_raw(
        phase: u8,
        x: f32,
        y: f32,
        pressure: f32,
        tilt_x: f32,
        tilt_y: f32,
        timestamp_s: f64,
    ) -> Self {
        Self {
            phase: StylusPhase::from_raw(phase),
            x,
            y,
            pressure: pressure.clamp(0.0, 1.0),
            tilt_x,
            tilt_y,
            timestamp_s,
        }
    }
}

/// Two-finger pan/zoom gesture delta bridged from platform touch recognizers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPanZoom {
    /// Screen-space pan delta X.
    pub pan_dx: f32,
    /// Screen-space pan delta Y.
    pub pan_dy: f32,
    /// Multiplicative zoom delta (`1.0` = no zoom change).
    pub zoom_factor: f32,
    /// Gesture anchor X in screen points.
    pub anchor_x: f32,
    /// Gesture anchor Y in screen points.
    pub anchor_y: f32,
}

/// Hardware stylus event carrying sample geometry, tool end, and barrel-button state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StylusEnvelope {
    /// Position, pressure, tilt, and phase sample.
    pub sample: StylusSample,
    /// Primary nib vs dedicated hardware eraser end.
    pub tool_kind: StylusToolKind,
    /// Whether the primary stylus barrel button is currently pressed.
    pub barrel_button: bool,
}

/// Thread-safe event buffer connecting Swift/Obj-C `UITouch`, Android, and Wayland tablet callbacks to `RnoteApp::update`.
#[derive(Debug, Default, Clone)]
pub struct StylusEventQueue {
    stylus: Arc<Mutex<Vec<StylusEnvelope>>>,
    pan_zoom: Arc<Mutex<Vec<TouchPanZoom>>>,
}

impl StylusEventQueue {
    /// Pushes a coalesced stylus sample into the queue using default pen nib metadata.
    pub fn push_stylus(&self, sample: StylusSample) {
        self.push_stylus_with_meta(sample, StylusToolKind::Pen, false);
    }

    /// Pushes a stylus sample along with hardware tool end (`Pen` vs `Eraser`) and barrel-button state.
    pub fn push_stylus_with_meta(
        &self,
        sample: StylusSample,
        tool_kind: StylusToolKind,
        barrel_button: bool,
    ) {
        if let Ok(mut guard) = self.stylus.lock() {
            guard.push(StylusEnvelope {
                sample,
                tool_kind,
                barrel_button,
            });
        }
    }

    /// Pushes a two-finger touch pan/zoom event into the queue.
    pub fn push_pan_zoom(&self, gesture: TouchPanZoom) {
        if let Ok(mut guard) = self.pan_zoom.lock() {
            guard.push(gesture);
        }
    }

    /// Pushes raw FFI two-finger pan/zoom gesture parameters into the queue.
    pub fn push_raw_pan_zoom(
        &self,
        pan_dx: f32,
        pan_dy: f32,
        zoom_factor: f32,
        anchor_x: f32,
        anchor_y: f32,
    ) {
        self.push_pan_zoom(TouchPanZoom {
            pan_dx,
            pan_dy,
            zoom_factor,
            anchor_x,
            anchor_y,
        });
    }

    /// Drains all pending stylus samples in arrival order.
    #[must_use]
    pub fn drain_stylus(&self) -> Vec<StylusSample> {
        self.drain_stylus_envelopes()
            .into_iter()
            .map(|e| e.sample)
            .collect()
    }

    /// Drains all pending stylus samples together with hardware tool & barrel metadata.
    #[must_use]
    pub fn drain_stylus_envelopes(&self) -> Vec<StylusEnvelope> {
        if let Ok(mut guard) = self.stylus.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }

    /// Drains all pending two-finger touch pan/zoom gestures.
    #[must_use]
    pub fn drain_pan_zoom(&self) -> Vec<TouchPanZoom> {
        if let Ok(mut guard) = self.pan_zoom.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }
}

/// Classified pointer input source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerSource {
    /// Apple Pencil or desktop tablet stylus.
    Stylus,
    /// Primary mouse button.
    Mouse,
    /// Finger/palm direct touch.
    Touch,
}

/// High-level routed action after palm-rejection filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutedAction {
    /// Route to active ink/editing tool.
    Tool,
    /// Route to touch canvas panning without zooming.
    Pan,
    /// Route to two-finger canvas pan/zoom.
    PanZoom,
    /// Suppress stray palm touch.
    IgnoredPalm,
}

/// Input state tracking stylus activity, touch-drawing preference, and palm rejection.
#[derive(Debug, Default)]
pub struct InputState {
    /// Currently selected tool.
    pub active_tool: ActiveTool,
    /// Whether a stylus stroke is currently in progress.
    pub stylus_active: bool,
    /// Whether single-finger touch draws ink (when stylus is inactive).
    pub touch_drawing: bool,
    /// Whether two-finger pinch/zoom gestures are blocked (pan still permitted).
    pub block_pinch_zoom: bool,
}

impl InputState {
    /// Routes an incoming pointer event based on source and active touch count.
    #[must_use]
    pub fn route_pointer(&self, source: PointerSource, touch_count: usize) -> RoutedAction {
        match source {
            PointerSource::Stylus | PointerSource::Mouse => RoutedAction::Tool,
            PointerSource::Touch => {
                if self.stylus_active {
                    RoutedAction::IgnoredPalm
                } else if touch_count >= 2 {
                    if self.block_pinch_zoom {
                        RoutedAction::Pan
                    } else {
                        RoutedAction::PanZoom
                    }
                } else if touch_count == 1 {
                    if self.touch_drawing {
                        RoutedAction::Tool
                    } else {
                        RoutedAction::Pan
                    }
                } else {
                    RoutedAction::IgnoredPalm
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palm_touch_is_rejected_while_stylus_is_active() {
        let mut state = InputState::default();
        assert_eq!(
            state.route_pointer(PointerSource::Stylus, 0),
            RoutedAction::Tool
        );
        state.stylus_active = true;
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 2),
            RoutedAction::IgnoredPalm
        );
        state.stylus_active = false;
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 2),
            RoutedAction::PanZoom
        );
    }

    #[test]
    fn stylus_queue_buffers_and_drains_in_order() {
        let queue = StylusEventQueue::default();
        queue.push_stylus(StylusSample {
            phase: StylusPhase::Began,
            x: 10.0,
            y: 20.0,
            pressure: 0.4,
            tilt_x: 0.1,
            tilt_y: 0.0,
            timestamp_s: 0.0,
        });
        queue.push_stylus(StylusSample {
            phase: StylusPhase::Moved,
            x: 14.0,
            y: 24.0,
            pressure: 0.7,
            tilt_x: 0.1,
            tilt_y: 0.0,
            timestamp_s: 0.004,
        });
        let drained = queue.drain_stylus();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].phase, StylusPhase::Began);
        assert_eq!(drained[1].phase, StylusPhase::Moved);
        assert!(queue.drain_stylus().is_empty());
    }

    #[test]
    fn touch_drawing_and_pinch_block_flags_control_routing() {
        let mut state = InputState::default();
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 1),
            RoutedAction::Pan
        );
        state.touch_drawing = true;
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 1),
            RoutedAction::Tool
        );
        state.stylus_active = true;
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 1),
            RoutedAction::IgnoredPalm
        );
        state.stylus_active = false;
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 2),
            RoutedAction::PanZoom
        );
        state.block_pinch_zoom = true;
        assert_eq!(
            state.route_pointer(PointerSource::Touch, 2),
            RoutedAction::Pan
        );
    }
}
