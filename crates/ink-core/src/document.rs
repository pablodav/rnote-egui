//! Document state, background grid configuration, and undo/redo history.

use crate::spatial::SpatialIndex;
use crate::stroke::{Color, Stroke, StrokeKey};
use kurbo::Rect;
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
}

impl Default for PaperConfig {
    fn default() -> Self {
        Self {
            background: Color::PAPER_LIGHT,
            grid_style: GridStyle::Square,
            grid_spacing: 32.0,
            grid_color: Color::new(0.76, 0.80, 0.86, 0.55),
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

    /// Rebuilds the internal R-tree spatial index (for example after deserialization).
    pub fn rebuild_spatial_index(&mut self) {
        self.spatial
            .rebuild(self.strokes.iter().map(|(k, s)| (k, s.bounds())));
        self.draw_rank.clear();
        for (rank, &key) in self.draw_order.iter().enumerate() {
            self.draw_rank.insert(key, rank);
        }
        self.next_rank = self.draw_order.len();
    }

    /// Adds a stroke to the document and records an undo command.
    pub fn add_stroke(&mut self, stroke: Stroke) -> StrokeKey {
        let bounds = stroke.bounds();
        let key = self.strokes.insert(stroke.clone());
        self.push_draw_order(key);
        self.spatial.insert(key, bounds);
        self.undo_stack.push(UndoCommand::AddStroke { key, stroke });
        self.redo_stack.clear();
        key
    }

    /// Removes a stroke by key and records an undo command if it existed.
    pub fn remove_stroke(&mut self, key: StrokeKey) -> Option<Stroke> {
        let stroke = self.strokes.remove(key)?;
        self.remove_draw_order(key);
        self.spatial.remove(key);
        self.undo_stack.push(UndoCommand::RemoveStroke {
            key,
            stroke: stroke.clone(),
        });
        self.redo_stack.clear();
        Some(stroke)
    }

    /// Undoes the most recent edit, returning `true` if state changed.
    pub fn undo(&mut self) -> bool {
        let Some(cmd) = self.undo_stack.pop() else {
            return false;
        };
        match &cmd {
            UndoCommand::AddStroke { key, .. } => {
                self.strokes.remove(*key);
                self.remove_draw_order(*key);
                self.spatial.remove(*key);
            }
            UndoCommand::RemoveStroke { stroke, .. } => {
                let bounds = stroke.bounds();
                let new_key = self.strokes.insert(stroke.clone());
                self.push_draw_order(new_key);
                self.spatial.insert(new_key, bounds);
                self.redo_stack.push(UndoCommand::RemoveStroke {
                    key: new_key,
                    stroke: stroke.clone(),
                });
                return true;
            }
        }
        self.redo_stack.push(cmd);
        true
    }

    /// Redoes the most recently undone edit, returning `true` if state changed.
    pub fn redo(&mut self) -> bool {
        let Some(cmd) = self.redo_stack.pop() else {
            return false;
        };
        match cmd {
            UndoCommand::AddStroke { stroke, .. } => {
                let bounds = stroke.bounds();
                let new_key = self.strokes.insert(stroke.clone());
                self.push_draw_order(new_key);
                self.spatial.insert(new_key, bounds);
                self.undo_stack.push(UndoCommand::AddStroke {
                    key: new_key,
                    stroke,
                });
            }
            UndoCommand::RemoveStroke { key, .. } => {
                if let Some(stroke) = self.strokes.remove(key) {
                    self.remove_draw_order(key);
                    self.spatial.remove(key);
                    self.undo_stack
                        .push(UndoCommand::RemoveStroke { key, stroke });
                }
            }
        }
        true
    }

    fn push_draw_order(&mut self, key: StrokeKey) {
        self.draw_order.push(key);
        self.draw_rank.insert(key, self.next_rank);
        self.next_rank += 1;
    }

    fn remove_draw_order(&mut self, key: StrokeKey) {
        self.draw_order.retain(|&k| k != key);
        self.draw_rank.remove(key);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{BrushPreset, StrokePoint};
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
        assert!(doc.remove_stroke(k1).is_none()); // key changed on redo re-insert
    }

    #[test]
    fn remove_stroke_undo_and_redo_restores_state() {
        let mut doc = Document::new();
        let k1 = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(5.0, 5.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));
        assert!(doc.remove_stroke(k1).is_some());
        assert_eq!(doc.stroke_count(), 0);
        assert!(
            doc.visible_strokes(Rect::new(-20.0, -20.0, 20.0, 20.0))
                .is_empty()
        );

        assert!(doc.undo());
        assert_eq!(doc.stroke_count(), 1);
        assert_eq!(
            doc.visible_strokes(Rect::new(-20.0, -20.0, 20.0, 20.0))
                .len(),
            1
        );

        assert!(doc.redo());
        assert_eq!(doc.stroke_count(), 0);
        assert!(
            doc.visible_strokes(Rect::new(-20.0, -20.0, 20.0, 20.0))
                .is_empty()
        );
    }

    #[test]
    fn visible_strokes_are_sorted_by_layer_then_draw_order() {
        let mut doc = Document::new();
        let k_ink_first = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(10.0, 10.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::FountainPen,
        ));
        let k_highlighter = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(0.0, 0.0, 0.5, 0.0)],
            Color::HIGHLIGHTER_YELLOW,
            12.0,
            BrushPreset::Highlighter,
        ));
        let k_ink_second = doc.add_stroke(Stroke::new(
            vec![StrokePoint::new(-10.0, -10.0, 0.5, 0.0)],
            Color::BLACK,
            3.0,
            BrushPreset::Fineliner,
        ));

        let visible: Vec<StrokeKey> = doc
            .visible_strokes(Rect::new(-50.0, -50.0, 50.0, 50.0))
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(visible, vec![k_highlighter, k_ink_first, k_ink_second]);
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
}
