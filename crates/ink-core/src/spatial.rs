//! R-tree spatial indexing for viewport culling and hit-testing.

use crate::stroke::StrokeKey;
use kurbo::Rect;
use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{AABB, RTree};

type SpatialEntry = GeomWithData<Rectangle<[f64; 2]>, StrokeKey>;

/// Spatial index mapping stroke bounding boxes to [`StrokeKey`]s.
#[derive(Debug, Default)]
pub struct SpatialIndex {
    tree: RTree<SpatialEntry>,
}

impl SpatialIndex {
    /// Creates an empty [`SpatialIndex`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a stroke key with its world-space bounding box.
    pub fn insert(&mut self, key: StrokeKey, bounds: Rect) {
        self.tree.insert(to_entry(key, bounds));
    }

    /// Removes a stroke key from the spatial index.
    pub fn remove(&mut self, key: StrokeKey) -> bool {
        let Some(entry) = self.tree.iter().find(|item| item.data == key).cloned() else {
            return false;
        };
        self.tree.remove(&entry).is_some()
    }

    /// Updates the bounding box for an existing stroke key.
    pub fn update(&mut self, key: StrokeKey, new_bounds: Rect) {
        self.remove(key);
        self.insert(key, new_bounds);
    }

    /// Returns all stroke keys whose bounding boxes intersect `viewport`.
    #[must_use]
    pub fn query_intersecting(&self, viewport: Rect) -> Vec<StrokeKey> {
        let envelope = AABB::from_corners([viewport.x0, viewport.y0], [viewport.x1, viewport.y1]);
        self.tree
            .locate_in_envelope_intersecting(&envelope)
            .map(|entry| entry.data)
            .collect()
    }

    /// Bulk-rebuilds the R-tree from an iterator of `(StrokeKey, Rect)`.
    pub fn rebuild(&mut self, entries: impl IntoIterator<Item = (StrokeKey, Rect)>) {
        let objects: Vec<SpatialEntry> = entries
            .into_iter()
            .map(|(k, b)| to_entry(k, b))
            .collect();
        self.tree = RTree::bulk_load(objects);
    }

    /// Returns the number of indexed entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tree.size()
    }

    /// Returns `true` if the spatial index contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tree.size() == 0
    }
}

fn to_entry(key: StrokeKey, bounds: Rect) -> SpatialEntry {
    SpatialEntry::new(
        Rectangle::from_corners([bounds.x0, bounds.y0], [bounds.x1, bounds.y1]),
        key,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use slotmap::SlotMap;

    #[test]
    fn spatial_query_matches_linear_scan() {
        let mut map: SlotMap<StrokeKey, Rect> = SlotMap::with_key();
        let mut index = SpatialIndex::new();

        let rects = [
            Rect::new(0.0, 0.0, 10.0, 10.0),
            Rect::new(50.0, 50.0, 80.0, 80.0),
            Rect::new(-100.0, -100.0, -90.0, -90.0),
            Rect::new(5.0, 5.0, 55.0, 55.0),
        ];

        for r in rects {
            let k = map.insert(r);
            index.insert(k, r);
        }

        let viewport = Rect::new(8.0, 8.0, 52.0, 52.0);
        let mut got = index.query_intersecting(viewport);
        let mut expected: Vec<StrokeKey> = map
            .iter()
            .filter(|(_, r)| !r.intersect(viewport).is_zero_area() || r.overlaps(viewport))
            .map(|(k, _)| k)
            .collect();

        got.sort();
        expected.sort();
        assert_eq!(got, expected);
    }
}
