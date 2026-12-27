//! Document state, layouts, background grids, selection edits, and undo/redo history.

use crate::spatial::SpatialIndex;
use crate::stroke::{Color, Stroke, StrokeKey};
use kurbo::{Point, Rect};
use serde::{Deserialize, Serialize};
use slotmap::{SecondaryMap, SlotMap};

/// Background paper pattern styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GridStyle {
    /// Blank canvas.
    None,
    /// Horizontal ruled lines.
    Lined,
    /// Square graph grid.
    #[default]
    Square,
    /// Subtle dot grid.
    Dots,
    /// Triangular isometric grid.
    IsometricGrid,
    /// Isometric dot matrix.
    IsometricDots,
}

/// Page orientation (`Portrait` or `Landscape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PageOrientation {
    /// Taller than wide.
    #[default]
    Portrait,
    /// Wider than tall.
    Landscape,
}

/// Predefined paper sizes (ISO 216 & US standards at 96 DPI) plus custom dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum PageFormat {
    /// ISO A6 (`105 x 148 mm`).
    A6,
    /// ISO A5 (`148 x 210 mm`).
    A5,
    /// ISO A4 (`210 x 297 mm` — `793.7 x 1122.5 px` at 96 DPI).
    #[default]
    A4,
    /// ISO A3 (`297 x 420 mm`).
    A3,
    /// ISO A2 (`420 x 594 mm`).
    A2,
    /// US Letter (`215.9 x 279.4 mm`).
    UsLetter,
    /// US Legal (`215.9 x 355.6 mm`).
    UsLegal,
    /// Custom size in world pixels (`width x height` in Portrait orientation).
    Custom {
        /// Width in pixels.
        width: f64,
        /// Height in pixels.
        height: f64,
    },
}

impl PageFormat {
    /// Standard display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::A6 => "A6",
            Self::A5 => "A5",
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::A2 => "A2",
            Self::UsLetter => "US Letter",
            Self::UsLegal => "US Legal",
            Self::Custom { .. } => "Custom",
        }
    }

    /// Returns `(width, height)` in world pixels at 96 DPI for `orientation`.
    #[must_use]
    pub fn size_px(self, orientation: PageOrientation) -> (f64, f64) {
        const PX_PER_MM_96DPI: f64 = 96.0 / 25.4;
        let (mut w, mut h) = match self {
            Self::A6 => (105.0 * PX_PER_MM_96DPI, 148.0 * PX_PER_MM_96DPI),
            Self::A5 => (148.0 * PX_PER_MM_96DPI, 210.0 * PX_PER_MM_96DPI),
            Self::A4 => (793.7, 1122.5),
            Self::A3 => (297.0 * PX_PER_MM_96DPI, 420.0 * PX_PER_MM_96DPI),
            Self::A2 => (420.0 * PX_PER_MM_96DPI, 594.0 * PX_PER_MM_96DPI),
            Self::UsLetter => (215.9 * PX_PER_MM_96DPI, 279.4 * PX_PER_MM_96DPI),
            Self::UsLegal => (215.9 * PX_PER_MM_96DPI, 355.6 * PX_PER_MM_96DPI),
            Self::Custom { width, height } => (width.max(120.0), height.max(120.0)),
        };
        if orientation == PageOrientation::Landscape {
            std::mem::swap(&mut w, &mut h);
        }
        (w, h)
    }
}

/// High-level document layout classification (matching Rnote's 4 layout modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LayoutKind {
    /// Fixed single page (`page_width x page_height`).
    FixedSize,
    /// Fixed width with discrete vertically stacked pages.
    ContinuousVertical,
    /// Anchored at `(0, 0)`, endless in `+X` and `+Y` with tiled page-size borders.
    #[default]
    SemiInfinite,
    /// Unbounded in all 4 directions.
    Infinite,
}

/// Page layout mode for the document canvas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum DocumentLayout {
    /// Unbounded infinite canvas across all 4 quadrants.
    #[default]
    Infinite,
    /// Endless canvas starting at `(0, 0)` and extending infinitely right & down with tiled page borders.
    SemiInfinite {
        /// Page tile width in world units.
        page_width: f64,
        /// Page tile height in world units.
        page_height: f64,
    },
    /// Fixed-width pages stacked vertically (e.g., A4 study sheets).
    ContinuousVerticalPages {
        /// Page width in world units (`793.7` ≈ A4 @ 96 DPI).
        page_width: f64,
        /// Page height in world units (`1122.5` ≈ A4 @ 96 DPI).
        page_height: f64,
        /// Vertical gap between pages.
        page_gap: f64,
    },
    /// Single fixed page (`page_width x page_height`) anchored at `(0, 0)`.
    FixedSize {
        /// Page width in world units.
        page_width: f64,
        /// Page height in world units.
        page_height: f64,
    },
}

impl DocumentLayout {
    /// Standard A4 vertical pages at 96 DPI.
    #[must_use]
    pub const fn a4_vertical() -> Self {
        Self::ContinuousVerticalPages {
            page_width: 793.7,
            page_height: 1122.5,
            page_gap: 28.0,
        }
    }

    /// Standard A4 Semi-Infinite layout at 96 DPI.
    #[must_use]
    pub const fn a4_semi_infinite() -> Self {
        Self::SemiInfinite {
            page_width: 793.7,
            page_height: 1122.5,
        }
    }

    /// Constructs a [`DocumentLayout`] from `kind`, `format`, and `orientation`.
    #[must_use]
    pub fn from_kind_and_format(
        kind: LayoutKind,
        format: PageFormat,
        orientation: PageOrientation,
    ) -> Self {
        let (page_width, page_height) = format.size_px(orientation);
        match kind {
            LayoutKind::FixedSize => Self::FixedSize {
                page_width,
                page_height,
            },
            LayoutKind::ContinuousVertical => Self::ContinuousVerticalPages {
                page_width,
                page_height,
                page_gap: 28.0,
            },
            LayoutKind::SemiInfinite => Self::SemiInfinite {
                page_width,
                page_height,
            },
            LayoutKind::Infinite => Self::Infinite,
        }
    }

    /// Returns the high-level [`LayoutKind`] for this layout.
    #[must_use]
    pub const fn kind(&self) -> LayoutKind {
        match self {
            Self::FixedSize { .. } => LayoutKind::FixedSize,
            Self::ContinuousVerticalPages { .. } => LayoutKind::ContinuousVertical,
            Self::SemiInfinite { .. } => LayoutKind::SemiInfinite,
            Self::Infinite => LayoutKind::Infinite,
        }
    }

    /// Returns the configured page width in world units, if bounded or tiled by a page format.
    #[must_use]
    pub const fn page_width(&self) -> Option<f64> {
        match *self {
            Self::FixedSize { page_width, .. }
            | Self::ContinuousVerticalPages { page_width, .. }
            | Self::SemiInfinite { page_width, .. } => Some(page_width),
            Self::Infinite => None,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_border_color() -> Color {
    Color::new(0.68, 0.72, 0.78, 0.85)
}

/// Paper and grid appearance settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperConfig {
    /// Background paper color.
    pub background: Color,
    /// Grid pattern style.
    pub grid_style: GridStyle,
    /// Base grid spacing in world units.
    pub grid_spacing: f64,
    /// Grid line/dot color.
    pub grid_color: Color,
    /// Document page layout mode.
    #[serde(default)]
    pub layout: DocumentLayout,
    /// Selected page format (A4, A3, A5, A6, US Letter, US Legal, Custom).
    #[serde(default)]
    pub page_format: PageFormat,
    /// Selected page orientation (`Portrait` or `Landscape`).
    #[serde(default)]
    pub orientation: PageOrientation,
    /// Whether tiled format page borders are shown in paged / Semi-Infinite / Infinite modes.
    #[serde(default = "default_true")]
    pub show_format_borders: bool,
    /// Color used to draw page format borders.
    #[serde(default = "default_border_color")]
    pub format_border_color: Color,
}

impl PaperConfig {
    /// Recomputes `layout` keeping the current [`LayoutKind`] with `page_format` and `orientation`.
    pub fn apply_format(&mut self, format: PageFormat, orientation: PageOrientation) {
        self.page_format = format;
        self.orientation = orientation;
        self.layout = DocumentLayout::from_kind_and_format(self.layout.kind(), format, orientation);
    }

    /// Switches `layout` to `kind` using the currently configured `page_format` and `orientation`.
    pub fn apply_layout(&mut self, kind: LayoutKind) {
        self.layout =
            DocumentLayout::from_kind_and_format(kind, self.page_format, self.orientation);
    }

    /// Resets page format and orientation to Rnote's A4 Portrait default while preserving `layout` kind.
    pub fn reset_format_defaults(&mut self) {
        self.apply_format(PageFormat::A4, PageOrientation::Portrait);
    }
}

impl Default for PaperConfig {
    fn default() -> Self {
        Self {
            background: Color::PAPER_LIGHT,
            grid_style: GridStyle::Square,
            grid_spacing: 32.0,
            grid_color: Color::new(0.76, 0.80, 0.86, 0.55),
            layout: DocumentLayout::Infinite,
            page_format: PageFormat::A4,
            orientation: PageOrientation::Portrait,
            show_format_borders: true,
            format_border_color: default_border_color(),
        }
    }
}

/// Reversible document editing command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UndoCommand {
    /// A stroke was added.
    AddStroke {
        /// Key assigned to the stroke.
        key: StrokeKey,
        /// Stroke data.
        stroke: Stroke,
    },
    /// A stroke was removed.
    RemoveStroke {
        /// Key of the removed stroke.
        key: StrokeKey,
        /// Stroke data for restoration.
        stroke: Stroke,
    },
    /// Translates one or more existing strokes.
    TranslateStrokes {
        /// Affected stroke keys.
        keys: Vec<StrokeKey>,
        /// World X delta.
        dx: f64,
        /// World Y delta.
        dy: f64,
    },
    /// Recolors one or more strokes, storing `(key, old_color, new_color)`.
    RecolorStrokes {
        /// Color transitions per stroke.
        changes: Vec<(StrokeKey, Color, Color)>,
    },
    /// Atomic batch of commands undone/redone together.
    Batch(Vec<UndoCommand>),
}

/// Core document holding all strokes, spatial index, paper config, and undo/redo stacks.
#[derive(Debug, Serialize, Deserialize)]
pub struct Document {
    /// Paper background and grid configuration.
    pub paper: PaperConfig,
    strokes: SlotMap<StrokeKey, Stroke>,
    draw_order: Vec<StrokeKey>,
    #[serde(skip)]
    draw_rank: SecondaryMap<StrokeKey, usize>,
    #[serde(skip)]
    next_rank: usize,
    #[serde(skip)]
    spatial: SpatialIndex,
    #[serde(skip)]
    undo_stack: Vec<UndoCommand>,
    #[serde(skip)]
    redo_stack: Vec<UndoCommand>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// Creates a new empty document with default paper settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            paper: PaperConfig::default(),
            strokes: SlotMap::with_key(),
            draw_order: Vec::new(),
            draw_rank: SecondaryMap::new(),
            next_rank: 0,
            spatial: SpatialIndex::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Rebuilds internal spatial index and draw-rank map (e.g. after deserialization).
    pub fn rebuild_spatial_index(&mut self) {
        self.draw_rank.clear();
        self.next_rank = 0;
        for &key in &self.draw_order {
            if self.strokes.contains_key(key) {
                self.draw_rank.insert(key, self.next_rank);
                self.next_rank += 1;
            }
        }
        self.spatial
            .rebuild(self.strokes.iter().map(|(k, s)| (k, s.bounds())));
    }

    fn insert_stroke_raw(&mut self, stroke: Stroke) -> StrokeKey {
        let bounds = stroke.bounds();
        let key = self.strokes.insert(stroke);
        self.draw_order.push(key);
        self.draw_rank.insert(key, self.next_rank);
        self.next_rank += 1;
        self.spatial.insert(key, bounds);
        key
    }

    fn remove_stroke_raw(&mut self, key: StrokeKey) -> Option<Stroke> {
        let stroke = self.strokes.remove(key)?;
        self.draw_order.retain(|&k| k != key);
        self.draw_rank.remove(key);
        self.spatial.remove(key);
        Some(stroke)
    }

    /// Adds a stroke to the document and records an undo command.
    pub fn add_stroke(&mut self, stroke: Stroke) -> StrokeKey {
        let key = self.insert_stroke_raw(stroke.clone());
        self.undo_stack.push(UndoCommand::AddStroke { key, stroke });
        self.redo_stack.clear();
        key
    }

    /// Removes a stroke by key and records an undo command if it existed.
    pub fn remove_stroke(&mut self, key: StrokeKey) -> Option<Stroke> {
        let stroke = self.remove_stroke_raw(key)?;
        self.undo_stack.push(UndoCommand::RemoveStroke {
            key,
            stroke: stroke.clone(),
        });
        self.redo_stack.clear();
        Some(stroke)
    }

    /// Erases or splits strokes intersecting the circular eraser at `center` with `radius`.
    /// Returns the number of modified/deleted strokes.
    pub fn erase_at(&mut self, center: Point, radius: f64, split_mode: bool) -> usize {
        let pad = radius + 32.0;
        let query = Rect::from_center_size(center, (pad * 2.0, pad * 2.0));
        let candidates = self.spatial.query_intersecting(query);
        let mut cmds = Vec::new();
        let mut touched = 0;

        for key in candidates {
            let Some(stroke) = self.strokes.get(key) else {
                continue;
            };
            if !stroke.intersects_circle(center, radius) {
                continue;
            }
            touched += 1;
            let replacements = if split_mode {
                stroke.split_by_eraser(center, radius)
            } else {
                Vec::new()
            };
            if let Some(removed) = self.remove_stroke_raw(key) {
                cmds.push(UndoCommand::RemoveStroke {
                    key,
                    stroke: removed,
                });
            }
            for rep in replacements {
                let new_key = self.insert_stroke_raw(rep.clone());
                cmds.push(UndoCommand::AddStroke {
                    key: new_key,
                    stroke: rep,
                });
            }
        }

        if !cmds.is_empty() {
            self.undo_stack.push(UndoCommand::Batch(cmds));
            self.redo_stack.clear();
        }
        touched
    }

    /// Returns all stroke keys enclosed by the lasso `polygon`.
    #[must_use]
    pub fn select_in_lasso(&self, polygon: &[Point]) -> Vec<StrokeKey> {
        let Some(first) = polygon.first() else {
            return Vec::new();
        };
        let mut bbox = Rect::from_points(*first, *first);
        for &pt in polygon.iter().skip(1) {
            bbox = bbox.union_pt(pt);
        }
        self.spatial
            .query_intersecting(bbox)
            .into_iter()
            .filter(|&k| {
                self.strokes
                    .get(k)
                    .is_some_and(|s| s.is_enclosed_by_polygon(polygon))
            })
            .collect()
    }

    /// Translates `keys` by `(dx, dy)` and records an undoable command if `record_undo` is true.
    pub fn translate_strokes(&mut self, keys: &[StrokeKey], dx: f64, dy: f64, record_undo: bool) {
        if keys.is_empty() || (dx.abs() <= f64::EPSILON && dy.abs() <= f64::EPSILON) {
            return;
        }
        let mut moved = Vec::new();
        for &key in keys {
            if let Some(stroke) = self.strokes.get_mut(key) {
                stroke.translate(dx, dy);
                self.spatial.update(key, stroke.bounds());
                moved.push(key);
            }
        }
        if record_undo && !moved.is_empty() {
            self.undo_stack.push(UndoCommand::TranslateStrokes {
                keys: moved,
                dx,
                dy,
            });
            self.redo_stack.clear();
        }
    }

    /// Recolors `keys` to `new_color` and records an undoable command.
    pub fn recolor_strokes(&mut self, keys: &[StrokeKey], new_color: Color) {
        let mut changes = Vec::new();
        for &key in keys {
            if let Some(stroke) = self.strokes.get_mut(key) {
                let old_color = stroke.color;
                stroke.color = new_color;
                changes.push((key, old_color, new_color));
            }
        }
        if !changes.is_empty() {
            self.undo_stack
                .push(UndoCommand::RecolorStrokes { changes });
            self.redo_stack.clear();
        }
    }

    /// Pushes a pre-built [`UndoCommand::TranslateStrokes`] (for live drag followed by one undo entry).
    pub fn record_translation(&mut self, keys: Vec<StrokeKey>, dx: f64, dy: f64) {
        if !keys.is_empty() && (dx.abs() > f64::EPSILON || dy.abs() > f64::EPSILON) {
            self.undo_stack
                .push(UndoCommand::TranslateStrokes { keys, dx, dy });
            self.redo_stack.clear();
        }
    }

    /// Removes all strokes from the document in a single undoable batch.
    pub fn clear(&mut self) -> usize {
        let keys: Vec<StrokeKey> = self.draw_order.clone();
        if keys.is_empty() {
            return 0;
        }
        let mut cmds = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(stroke) = self.remove_stroke_raw(key) {
                cmds.push(UndoCommand::RemoveStroke { key, stroke });
            }
        }
        let count = cmds.len();
        if !cmds.is_empty() {
            self.undo_stack.push(UndoCommand::Batch(cmds));
            self.redo_stack.clear();
        }
        count
    }

    /// Shifts all strokes whose top edge (`bounds().y0`) is at or below `y_threshold` vertically
    /// by `delta_y` as one undoable command. Returns the number of translated strokes.
    pub fn insert_vertical_space(&mut self, y_threshold: f64, delta_y: f64) -> usize {
        if delta_y.abs() <= f64::EPSILON {
            return 0;
        }
        let keys: Vec<StrokeKey> = self
            .draw_order
            .iter()
            .copied()
            .filter(|&k| {
                self.strokes
                    .get(k)
                    .is_some_and(|s| s.bounds().y0 >= y_threshold)
            })
            .collect();
        let count = keys.len();
        self.translate_strokes(&keys, 0.0, delta_y, true);
        count
    }

    /// Replaces `key` with `replacement` in one atomic undoable batch.
    pub fn replace_stroke(&mut self, key: StrokeKey, replacement: Stroke) -> Option<StrokeKey> {
        let old_stroke = self.remove_stroke_raw(key)?;
        let new_key = self.insert_stroke_raw(replacement.clone());
        self.undo_stack.push(UndoCommand::Batch(vec![
            UndoCommand::RemoveStroke {
                key,
                stroke: old_stroke,
            },
            UndoCommand::AddStroke {
                key: new_key,
                stroke: replacement,
            },
        ]));
        self.redo_stack.clear();
        Some(new_key)
    }

    fn apply_undo_cmd(
        &mut self,
        cmd: UndoCommand,
        remaps: &mut Vec<(StrokeKey, StrokeKey)>,
    ) -> UndoCommand {
        match cmd {
            UndoCommand::AddStroke { key, stroke } => {
                self.remove_stroke_raw(key);
                UndoCommand::AddStroke { key, stroke }
            }
            UndoCommand::RemoveStroke { key, stroke } => {
                let new_key = self.insert_stroke_raw(stroke.clone());
                if new_key != key {
                    remaps.push((key, new_key));
                }
                UndoCommand::RemoveStroke {
                    key: new_key,
                    stroke,
                }
            }
            UndoCommand::TranslateStrokes { keys, dx, dy } => {
                for &k in &keys {
                    if let Some(s) = self.strokes.get_mut(k) {
                        s.translate(-dx, -dy);
                        self.spatial.update(k, s.bounds());
                    }
                }
                UndoCommand::TranslateStrokes { keys, dx, dy }
            }
            UndoCommand::RecolorStrokes { changes } => {
                for &(k, old_c, _) in &changes {
                    if let Some(s) = self.strokes.get_mut(k) {
                        s.color = old_c;
                    }
                }
                UndoCommand::RecolorStrokes { changes }
            }
            UndoCommand::Batch(mut cmds) => {
                let mut redo_cmds = Vec::with_capacity(cmds.len());
                while let Some(c) = cmds.pop() {
                    let start_len = remaps.len();
                    let rc = self.apply_undo_cmd(c, remaps);
                    for &(old_k, new_k) in &remaps[start_len..] {
                        for pending in &mut cmds {
                            remap_key_in_cmd(pending, old_k, new_k);
                        }
                        for done in &mut redo_cmds {
                            remap_key_in_cmd(done, old_k, new_k);
                        }
                    }
                    redo_cmds.push(rc);
                }
                redo_cmds.reverse();
                UndoCommand::Batch(redo_cmds)
            }
        }
    }

    fn apply_redo_cmd(
        &mut self,
        cmd: UndoCommand,
        remaps: &mut Vec<(StrokeKey, StrokeKey)>,
    ) -> UndoCommand {
        match cmd {
            UndoCommand::AddStroke { key, stroke } => {
                let new_key = self.insert_stroke_raw(stroke.clone());
                if new_key != key {
                    remaps.push((key, new_key));
                }
                UndoCommand::AddStroke {
                    key: new_key,
                    stroke,
                }
            }
            UndoCommand::RemoveStroke { key, stroke } => {
                self.remove_stroke_raw(key);
                UndoCommand::RemoveStroke { key, stroke }
            }
            UndoCommand::TranslateStrokes { keys, dx, dy } => {
                for &k in &keys {
                    if let Some(s) = self.strokes.get_mut(k) {
                        s.translate(dx, dy);
                        self.spatial.update(k, s.bounds());
                    }
                }
                UndoCommand::TranslateStrokes { keys, dx, dy }
            }
            UndoCommand::RecolorStrokes { changes } => {
                for &(k, _, new_c) in &changes {
                    if let Some(s) = self.strokes.get_mut(k) {
                        s.color = new_c;
                    }
                }
                UndoCommand::RecolorStrokes { changes }
            }
            UndoCommand::Batch(mut cmds) => {
                let mut undo_cmds = Vec::with_capacity(cmds.len());
                cmds.reverse();
                while let Some(c) = cmds.pop() {
                    let start_len = remaps.len();
                    let uc = self.apply_redo_cmd(c, remaps);
                    for &(old_k, new_k) in &remaps[start_len..] {
                        for pending in &mut cmds {
                            remap_key_in_cmd(pending, old_k, new_k);
                        }
                        for done in &mut undo_cmds {
                            remap_key_in_cmd(done, old_k, new_k);
                        }
                    }
                    undo_cmds.push(uc);
                }
                UndoCommand::Batch(undo_cmds)
            }
        }
    }

    fn remap_key_in_history(&mut self, old_key: StrokeKey, new_key: StrokeKey) {
        if old_key == new_key {
            return;
        }
        for cmd in &mut self.undo_stack {
            remap_key_in_cmd(cmd, old_key, new_key);
        }
        for cmd in &mut self.redo_stack {
            remap_key_in_cmd(cmd, old_key, new_key);
        }
    }

    /// Undoes the most recent edit, returning `true` if state changed.
    pub fn undo(&mut self) -> bool {
        let Some(cmd) = self.undo_stack.pop() else {
            return false;
        };
        let mut remaps = Vec::new();
        let redo_cmd = self.apply_undo_cmd(cmd, &mut remaps);
        for (old_k, new_k) in remaps {
            self.remap_key_in_history(old_k, new_k);
        }
        self.redo_stack.push(redo_cmd);
        true
    }

    /// Redoes the most recently undone edit, returning `true` if state changed.
    pub fn redo(&mut self) -> bool {
        let Some(cmd) = self.redo_stack.pop() else {
            return false;
        };
        let mut remaps = Vec::new();
        let undo_cmd = self.apply_redo_cmd(cmd, &mut remaps);
        for (old_k, new_k) in remaps {
            self.remap_key_in_history(old_k, new_k);
        }
        self.undo_stack.push(undo_cmd);
        true
    }

    /// Returns references to strokes intersecting `viewport`, sorted by layer then draw order.
    #[must_use]
    pub fn visible_strokes(&self, viewport: Rect) -> Vec<(StrokeKey, &Stroke)> {
        let keys = self.spatial.query_intersecting(viewport);
        let mut items: Vec<(StrokeKey, &Stroke)> = keys
            .into_iter()
            .filter_map(|k| self.strokes.get(k).map(|s| (k, s)))
            .collect();
        items.sort_by_key(|(k, s)| {
            (
                s.layer,
                self.draw_rank.get(*k).copied().unwrap_or(usize::MAX),
            )
        });
        items
    }

    /// Returns a stroke reference by key.
    #[must_use]
    pub fn get_stroke(&self, key: StrokeKey) -> Option<&Stroke> {
        self.strokes.get(key)
    }

    /// Computes combined bounding box for a slice of stroke keys.
    #[must_use]
    pub fn combined_bounds(&self, keys: &[StrokeKey]) -> Option<Rect> {
        let mut iter = keys
            .iter()
            .filter_map(|&k| self.strokes.get(k).map(Stroke::bounds));
        let first = iter.next()?;
        Some(iter.fold(first, |acc, r| acc.union(r)))
    }

    /// Returns total number of strokes in the document.
    #[must_use]
    pub fn stroke_count(&self) -> usize {
        self.strokes.len()
    }

    /// Returns all strokes in draw order.
    pub fn iter_strokes(&self) -> impl Iterator<Item = (StrokeKey, &Stroke)> {
        self.draw_order
            .iter()
            .filter_map(|&k| self.strokes.get(k).map(|s| (k, s)))
    }
}

fn remap_key_in_cmd(cmd: &mut UndoCommand, old_key: StrokeKey, new_key: StrokeKey) {
    match cmd {
        UndoCommand::AddStroke { key, .. } | UndoCommand::RemoveStroke { key, .. } => {
            if *key == old_key {
                *key = new_key;
            }
        }
        UndoCommand::TranslateStrokes { keys, .. } => {
            for k in keys {
                if *k == old_key {
                    *k = new_key;
                }
            }
        }
        UndoCommand::RecolorStrokes { changes } => {
            for (k, _, _) in changes {
                if *k == old_key {
                    *k = new_key;
                }
            }
        }
        UndoCommand::Batch(cmds) => {
            for c in cmds {
                remap_key_in_cmd(c, old_key, new_key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{BrushPreset, StrokeLayer, StrokePoint};
    use proptest::prelude::*;

    #[test]
    fn undo_redo_restores_stroke_count_and_spatial_index() {
        let mut doc = Document::new();
        let s1 = Stroke::new(
            vec![StrokePoint::new(0.0, 0.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::FountainPen,
        );
        let k1 = doc.add_stroke(s1);
        assert_eq!(doc.stroke_count(), 1);
        assert_eq!(
            doc.visible_strokes(Rect::new(-10.0, -10.0, 10.0, 10.0))
                .len(),
            1
        );

        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 0);
        assert_eq!(
            doc.visible_strokes(Rect::new(-10.0, -10.0, 10.0, 10.0))
                .len(),
            0
        );

        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 1);
        assert!(doc.remove_stroke(k1).is_none());
    }

    #[test]
    fn remove_stroke_undo_and_redo_restores_state() {
        let mut doc = Document::new();
        let k1 = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(0.0, 0.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));
        assert!(doc.remove_stroke(k1).is_some());
        assert_eq!(doc.stroke_count(), 0);

        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 1);
        assert_eq!(
            doc.visible_strokes(Rect::new(-5.0, -5.0, 5.0, 5.0)).len(),
            1
        );

        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 0);
    }

    #[test]
    fn erase_split_and_lasso_translate_recolor_undo_redo() {
        let mut doc = Document::new();
        let pts = (0..=10)
            .map(|i| StrokePoint::new(f64::from(i) * 10.0, 0.0, 0.6, f64::from(i) * 0.01))
            .collect();
        doc.add_stroke(Stroke::new(pts, Color::BLACK, 2.0, BrushPreset::Fineliner));
        let touched = doc.erase_at(Point::new(50.0, 0.0), 12.0, true);
        assert_eq!(touched, 1);
        assert_eq!(doc.stroke_count(), 2);

        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 1);
        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 2);

        let lasso = vec![
            Point::new(-5.0, -5.0),
            Point::new(45.0, -5.0),
            Point::new(45.0, 5.0),
            Point::new(-5.0, 5.0),
        ];
        let selected = doc.select_in_lasso(&lasso);
        assert_eq!(selected.len(), 1);
        doc.translate_strokes(&selected, 0.0, 100.0, true);
        doc.recolor_strokes(&selected, Color::BLUE);
        assert_eq!(
            doc.get_stroke(selected[0]).map(|s| s.color),
            Some(Color::BLUE)
        );
        assert!(doc.undo()); // undo recolor
        assert_eq!(
            doc.get_stroke(selected[0]).map(|s| s.color),
            Some(Color::BLACK)
        );
        assert!(doc.undo()); // undo translate
        assert_eq!(
            doc.visible_strokes(Rect::new(-10.0, -10.0, 45.0, 10.0))
                .len(),
            1
        );
    }

    #[test]
    fn visible_strokes_are_sorted_by_layer_then_draw_order() {
        let mut doc = Document::new();
        let k_ink1 = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(0.0, 0.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));
        let k_hi = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(2.0, 2.0, 0.5, 0.0)],
            Color::HIGHLIGHTER_YELLOW,
            8.0,
            BrushPreset::Highlighter,
        ));
        let k_ink2 = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(4.0, 4.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::FountainPen,
        ));

        let visible = doc.visible_strokes(Rect::new(-20.0, -20.0, 20.0, 20.0));
        let order: Vec<(StrokeKey, StrokeLayer)> =
            visible.into_iter().map(|(k, s)| (k, s.layer)).collect();
        assert_eq!(
            order,
            vec![
                (k_hi, StrokeLayer::Highlighter),
                (k_ink1, StrokeLayer::UserInk),
                (k_ink2, StrokeLayer::UserInk),
            ]
        );
    }

    proptest! {
        #[test]
        fn undo_after_add_always_returns_to_previous_count(
            xs in prop::collection::vec(-1000.0f64..1000.0, 1..20)
        ) {
            let mut doc = Document::new();
            for x in &xs {
                let s = Stroke::new(
                    vec![StrokePoint::new(*x, *x * 0.5, 0.7, 0.0)],
                    Color::BLACK,
                    2.5,
                    BrushPreset::Fineliner,
                );
                doc.add_stroke(s);
            }
            prop_assert_eq!(doc.stroke_count(), xs.len());
            for _ in &xs {
                prop_assert!(doc.undo());
            }
            prop_assert_eq!(doc.stroke_count(), 0);
        }
    }

    #[test]
    fn undo_redo_across_add_translate_recolor_and_erase_remains_consistent() {
        let mut doc = Document::new();
        let k1 = doc.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(0.0, 0.0, 0.5, 0.0),
                StrokePoint::new(20.0, 0.0, 0.5, 0.01),
            ],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));
        doc.translate_strokes(&[k1], 10.0, 20.0, true);
        doc.recolor_strokes(&[k1], Color::RED);
        assert!(doc.remove_stroke(k1).is_some());
        assert_eq!(doc.stroke_count(), 0);

        // Undo remove -> undo recolor -> undo translate -> undo add
        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 1);
        assert!(doc.undo());
        assert!(doc.undo());
        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 0);
        assert!(!doc.undo());

        // Redo add -> redo translate -> redo recolor -> redo remove
        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 1);
        assert!(doc.redo());
        assert!(doc.redo());
        let (_, stroke) = doc.iter_strokes().next().expect("stroke exists");
        assert_eq!(stroke.color, Color::RED);
        assert_eq!(stroke.points[0].pos, Point::new(10.0, 20.0));
        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 0);
    }

    #[test]
    fn clear_and_insert_vertical_space_are_undoable() {
        let mut doc = Document::new();
        doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(10.0, 40.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Textured,
        ));
        doc.add_stroke(Stroke::new_text(
            Point::new(20.0, 220.0),
            "Section B".to_owned(),
            Color::BLUE,
            24.0,
        ));
        doc.add_stroke(Stroke::new_filled_shape(
            crate::stroke::ShapeKind::Rectangle {
                p0: Point::new(40.0, 280.0),
                p1: Point::new(140.0, 340.0),
            },
            Color::BLACK,
            Some(Color::HIGHLIGHTER_YELLOW),
            2.5,
        ));

        let shifted = doc.insert_vertical_space(150.0, 75.0);
        assert_eq!(shifted, 2);
        let texts: Vec<_> = doc
            .iter_strokes()
            .filter_map(|(_, s)| s.text.as_ref().map(|t| (t.as_str(), s.points[0].pos.y)))
            .collect();
        assert_eq!(texts, vec![("Section B", 295.0)]);

        assert!(doc.undo());
        let texts_after_undo: Vec<_> = doc
            .iter_strokes()
            .filter_map(|(_, s)| s.text.as_ref().map(|t| (t.as_str(), s.points[0].pos.y)))
            .collect();
        assert_eq!(texts_after_undo, vec![("Section B", 220.0)]);

        assert_eq!(doc.clear(), 3);
        assert_eq!(doc.stroke_count(), 0);
        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 3);
    }

    #[test]
    fn semi_infinite_and_page_formats_compute_dimensions_correctly() {
        let mut paper = PaperConfig::default();
        paper.apply_format(PageFormat::A4, PageOrientation::Portrait);
        paper.apply_layout(LayoutKind::SemiInfinite);
        assert_eq!(
            paper.layout,
            DocumentLayout::SemiInfinite {
                page_width: 793.7,
                page_height: 1122.5,
            }
        );

        paper.apply_format(PageFormat::A3, PageOrientation::Landscape);
        assert_eq!(paper.layout.kind(), LayoutKind::SemiInfinite);
        let pw = paper.layout.page_width().expect("semi-infinite has width");
        assert!(pw > 1500.0 && pw < 1650.0);

        paper.apply_layout(LayoutKind::FixedSize);
        assert!(matches!(paper.layout, DocumentLayout::FixedSize { .. }));
        paper.apply_layout(LayoutKind::ContinuousVertical);
        assert!(matches!(
            paper.layout,
            DocumentLayout::ContinuousVerticalPages { .. }
        ));
    }
}
