#![warn(missing_docs)]

//! Pure-Rust core engine for `rnote-egui`.
//!
//! Contains geometry, strokes, `rstar` spatial indexing, document state,
//! undo/redo history, `.rnote`/`.inkbook` storage, and the `PdfProvider` trait.
//! Zero GUI, windowing, or OS-specific dependencies are permitted in this crate.

pub mod document;
pub mod pdf;
pub mod spatial;
pub mod storage;
pub mod stroke;

pub use document::{Document, GridStyle, PaperConfig, UndoCommand};
pub use pdf::{PdfBitmap, PdfError, PdfPageLayout, PdfProvider};
pub use spatial::SpatialIndex;
pub use storage::{StorageError, load_inkbook, save_inkbook};
pub use stroke::{BrushPreset, Color, Stroke, StrokeKey, StrokeLayer, StrokePoint};
