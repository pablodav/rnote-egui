//! Unified stylus, mouse, and multi-touch input state machine with palm rejection.

/// Active editing tool selected in the floating toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTool {
    /// Freehand ink pen.
    #[default]
    Pen,
    /// Stroke eraser.
    Eraser,
    /// Lasso selection.
    Lasso,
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
    /// Route to two-finger canvas pan/zoom.
    PanZoom,
    /// Suppress stray palm touch.
    IgnoredPalm,
}

/// Input state tracking stylus activity for palm rejection.
#[derive(Debug, Default)]
pub struct InputState {
    /// Currently selected tool.
    pub active_tool: ActiveTool,
    /// Whether a stylus stroke is currently in progress.
    pub stylus_active: bool,
}

impl InputState {
    /// Routes an incoming pointer event based on source and active touch count.
    #[must_use]
    pub fn route_pointer(&self, source: PointerSource, touch_count: usize) -> RoutedAction {
        match source {
            PointerSource::Stylus | PointerSource::Mouse => RoutedAction::Tool,
            PointerSource::Touch => {
                if self.stylus_active || touch_count < 2 {
                    RoutedAction::IgnoredPalm
                } else {
                    RoutedAction::PanZoom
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
}
