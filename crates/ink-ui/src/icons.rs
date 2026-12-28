//! Embedded Rnote symbolic SVG icons (GPL-3.0-or-later, normalized white for theme tinting).

use eframe::egui;

/// Available symbolic icons bundled from Rnote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Sidebar reveal/hide toggle.
    SidebarReveal,
    /// New document tab.
    TabNew,
    /// Focus mode toggle.
    FocusMode,
    /// Save document.
    Save,
    /// Canvas / zoom menu.
    CanvasMenu,
    /// App menu.
    MiscMenu,
    /// Stroke color nib.
    StrokeColor,
    /// Fill color bucket.
    FillColor,
    /// Custom color wheel.
    ColorWheel,
    /// Brush pen tool.
    PenBrush,
    /// Solid smooth brush style.
    BrushSolid,
    /// Highlighter marker brush style.
    BrushMarker,
    /// Textured bristle brush style.
    BrushTextured,
    /// Shaper tool.
    PenShaper,
    /// Typewriter text tool.
    PenTypewriter,
    /// Eraser tool.
    PenEraser,
    /// Eraser split colliding strokes mode.
    EraserSplit,
    /// Eraser trash whole colliding strokes mode.
    EraserTrash,
    /// Selector tool.
    PenSelector,
    /// Lasso polygon selector mode.
    SelectorPolygon,
    /// Rectangular/square selector mode.
    SelectorRectangle,
    /// Click/single-object selector mode.
    SelectorSingle,
    /// Intersecting-path selector mode.
    SelectorIntersectingPath,
    /// Lock aspect ratio while resizing selection.
    SelectionLockAspectRatio,
    /// Select all strokes in document.
    SelectionSelectAll,
    /// Deselect all selected strokes.
    SelectionDeselectAll,
    /// Invert color brightness of selected strokes.
    SelectionInvertColor,
    /// Canvas tools (vertical space, zoom, laser).
    PenTools,
    /// Laser pointer tool.
    ToolsLaser,
    /// Vertical space insertion tool.
    ToolsVerticalSpace,
    /// Drag zoom box tool.
    ToolsZoom,
    /// Zoom in (`+`).
    ZoomIn,
    /// Zoom out (`-`).
    ZoomOut,
    /// Zoom to fit page width.
    ZoomFitWidth,
    /// Return camera to document origin `(0, 0)`.
    ReturnOrigin,
    /// Close tab or popover.
    WindowClose,
    /// Undo action.
    Undo,
    /// Redo action.
    Redo,
    /// Increment stepper (`+`).
    Plus,
    /// Decrement stepper (`-`).
    Minus,
    /// Duplicate selection.
    Duplicate,
    /// Delete selection.
    Trash,
    /// Line shape builder.
    ShapeLine,
    /// Rectangle shape builder.
    ShapeRect,
    /// Ellipse shape builder.
    ShapeEllipse,
    /// Arrow shape builder.
    ShapeArrow,
    /// 2D four-quadrant X-Y coordinate cross builder.
    ShapeCoordSystem2D,
    /// 1st-quadrant 2D coordinate axes builder.
    ShapeQuadrantCoordSystem2D,
    /// 3D X-Y-Z coordinate axes builder.
    ShapeCoordSystem3D,
    /// Rectangular grid shape builder.
    ShapeGrid,
    /// Workspace browser tab icon.
    Workspace,
    /// Settings gear tab icon.
    Settings,
    /// Workspace folder icon.
    Folder,
    /// Workspace file/document icon.
    Document,
    /// Restore/reset preset icon.
    Restore,
    /// Stylus primary barrel button icon.
    StylusButtonPrimary,
    /// Stylus secondary barrel button icon.
    StylusButtonSecondary,
    /// Mouse secondary button icon.
    MouseButtonSecondary,
    /// Two-finger touch long-press icon.
    TouchLongPress,
    /// Keyboard Ctrl+Space shortcut icon.
    KeyboardShortcut,
}

impl Icon {
    /// Returns the embedded `egui::ImageSource` for this icon.
    #[must_use]
    pub fn source(self) -> egui::ImageSource<'static> {
        match self {
            Self::SidebarReveal => {
                egui::include_image!("../assets/icons/sidebar-reveal-symbolic.svg")
            }
            Self::TabNew => egui::include_image!("../assets/icons/tab-new-symbolic.svg"),
            Self::FocusMode => egui::include_image!("../assets/icons/focus-mode-symbolic.svg"),
            Self::Save => egui::include_image!("../assets/icons/save-symbolic.svg"),
            Self::CanvasMenu => egui::include_image!("../assets/icons/canvasmenu-symbolic.svg"),
            Self::MiscMenu => egui::include_image!("../assets/icons/misc-menu-symbolic.svg"),
            Self::StrokeColor => egui::include_image!("../assets/icons/stroke-color-symbolic.svg"),
            Self::FillColor => egui::include_image!("../assets/icons/fill-color-symbolic.svg"),
            Self::ColorWheel => {
                egui::include_image!("../assets/icons/preferences-color-symbolic.svg")
            }
            Self::PenBrush => egui::include_image!("../assets/icons/pen-brush-symbolic.svg"),
            Self::BrushSolid => {
                egui::include_image!("../assets/icons/pen-brush-style-solid-symbolic.svg")
            }
            Self::BrushMarker => {
                egui::include_image!("../assets/icons/pen-brush-style-marker-symbolic.svg")
            }
            Self::BrushTextured => {
                egui::include_image!("../assets/icons/pen-brush-style-textured-symbolic.svg")
            }
            Self::PenShaper => egui::include_image!("../assets/icons/pen-shaper-symbolic.svg"),
            Self::PenTypewriter => {
                egui::include_image!("../assets/icons/pen-typewriter-symbolic.svg")
            }
            Self::PenEraser => egui::include_image!("../assets/icons/pen-eraser-symbolic.svg"),
            Self::EraserSplit => egui::include_image!(
                "../assets/icons/pen-eraser-split-colliding-strokes-symbolic.svg"
            ),
            Self::EraserTrash => egui::include_image!(
                "../assets/icons/pen-eraser-trash-colliding-strokes-symbolic.svg"
            ),
            Self::PenSelector => egui::include_image!("../assets/icons/pen-selector-symbolic.svg"),
            Self::SelectorPolygon => {
                egui::include_image!("../assets/icons/pen-selector-polygon-symbolic.svg")
            }
            Self::SelectorRectangle => {
                egui::include_image!("../assets/icons/pen-selector-rectangle-symbolic.svg")
            }
            Self::SelectorSingle => {
                egui::include_image!("../assets/icons/pen-selector-single-symbolic.svg")
            }
            Self::SelectorIntersectingPath => {
                egui::include_image!("../assets/icons/pen-selector-intersectingpath-symbolic.svg")
            }
            Self::SelectionLockAspectRatio => {
                egui::include_image!(
                    "../assets/icons/selection-resize-lock-aspectratio-symbolic.svg"
                )
            }
            Self::SelectionSelectAll => {
                egui::include_image!("../assets/icons/selection-select-all-symbolic.svg")
            }
            Self::SelectionDeselectAll => {
                egui::include_image!("../assets/icons/selection-deselect-all-symbolic.svg")
            }
            Self::SelectionInvertColor => {
                egui::include_image!("../assets/icons/selection-invert-color-symbolic.svg")
            }
            Self::PenTools => egui::include_image!("../assets/icons/pen-tools-symbolic.svg"),
            Self::ToolsLaser => {
                egui::include_image!("../assets/icons/pen-tools-laser-symbolic.svg")
            }
            Self::ToolsVerticalSpace => {
                egui::include_image!("../assets/icons/pen-tools-verticalspacetool-symbolic.svg")
            }
            Self::ToolsZoom => {
                egui::include_image!("../assets/icons/pen-tools-zoomtool-symbolic.svg")
            }
            Self::ZoomIn => egui::include_image!("../assets/icons/zoom-in-symbolic.svg"),
            Self::ZoomOut => egui::include_image!("../assets/icons/zoom-out-symbolic.svg"),
            Self::ZoomFitWidth => {
                egui::include_image!("../assets/icons/zoom-fit-width-symbolic.svg")
            }
            Self::ReturnOrigin => {
                egui::include_image!("../assets/icons/return-origin-page-symbolic.svg")
            }
            Self::WindowClose => {
                egui::include_image!("../assets/icons/window-close-symbolic.svg")
            }
            Self::Undo => egui::include_image!("../assets/icons/edit-undo-symbolic.svg"),
            Self::Redo => egui::include_image!("../assets/icons/edit-redo-symbolic.svg"),
            Self::Plus => egui::include_image!("../assets/icons/plus-symbolic.svg"),
            Self::Minus => egui::include_image!("../assets/icons/minus-symbolic.svg"),
            Self::Duplicate => {
                egui::include_image!("../assets/icons/selection-duplicate-symbolic.svg")
            }
            Self::Trash => egui::include_image!("../assets/icons/selection-trash-symbolic.svg"),
            Self::ShapeLine => {
                egui::include_image!("../assets/icons/shapebuilder-line-symbolic.svg")
            }
            Self::ShapeRect => {
                egui::include_image!("../assets/icons/shapebuilder-rectangle-symbolic.svg")
            }
            Self::ShapeEllipse => {
                egui::include_image!("../assets/icons/shapebuilder-ellipse-symbolic.svg")
            }
            Self::ShapeArrow => {
                egui::include_image!("../assets/icons/shapebuilder-arrow-symbolic.svg")
            }
            Self::ShapeCoordSystem2D => {
                egui::include_image!("../assets/icons/shapebuilder-coordsystem2d-symbolic.svg")
            }
            Self::ShapeQuadrantCoordSystem2D => {
                egui::include_image!(
                    "../assets/icons/shapebuilder-quadrantcoordsystem2d-symbolic.svg"
                )
            }
            Self::ShapeCoordSystem3D => {
                egui::include_image!("../assets/icons/shapebuilder-coordsystem3d-symbolic.svg")
            }
            Self::ShapeGrid => {
                egui::include_image!("../assets/icons/shapebuilder-grid-symbolic.svg")
            }
            Self::Workspace => {
                egui::include_image!("../assets/icons/workspacebrowser-symbolic.svg")
            }
            Self::Settings => egui::include_image!("../assets/icons/settings-symbolic.svg"),
            Self::Folder => {
                egui::include_image!("../assets/icons/workspacelistentryicon-folder-symbolic.svg")
            }
            Self::Document => {
                egui::include_image!("../assets/icons/workspacelistentryicon-document-symbolic.svg")
            }
            Self::Restore => egui::include_image!("../assets/icons/restore-symbolic.svg"),
            Self::StylusButtonPrimary => {
                egui::include_image!("../assets/icons/stylus-button-primary-symbolic.svg")
            }
            Self::StylusButtonSecondary => {
                egui::include_image!("../assets/icons/stylus-button-secondary-symbolic.svg")
            }
            Self::MouseButtonSecondary => {
                egui::include_image!("../assets/icons/mouse-button-secondary-symbolic.svg")
            }
            Self::TouchLongPress => {
                egui::include_image!("../assets/icons/touch-two-finger-long-press-symbolic.svg")
            }
            Self::KeyboardShortcut => {
                egui::include_image!("../assets/icons/keyboard-ctrl-space-shortcut-symbolic.svg")
            }
        }
    }
}

/// Renders an inline tinted symbolic icon (`size` x `size`) with the current foreground color.
pub fn inline_icon(ui: &mut egui::Ui, icon: Icon, size: f32) -> egui::Response {
    ui.add(
        egui::Image::new(icon.source())
            .fit_to_exact_size(egui::vec2(size, size))
            .tint(ui.visuals().text_color()),
    )
}

/// Renders an accessible symbolic icon button tinted to match the active Adwaita theme.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, selected: bool, tooltip: &str) -> egui::Response {
    let fg = ui.visuals().text_color();
    let img = egui::Image::new(icon.source())
        .fit_to_exact_size(egui::vec2(16.0, 16.0))
        .tint(fg);
    let mut btn = egui::Button::image(img)
        .min_size(egui::vec2(28.0, 28.0))
        .corner_radius(egui::CornerRadius::same(7));
    if selected {
        btn = btn.selected(true);
    }
    let resp = ui.add(btn);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    resp.on_hover_text(tooltip)
}
