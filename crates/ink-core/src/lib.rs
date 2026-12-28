#![warn(missing_docs)]

//! Pure-Rust core engine for `rnote-egui`.
//!
//! Contains geometry, strokes, `rstar` spatial indexing, document state,
//! undo/redo history, `.rnote`/`.inkbook` storage, and the `PdfProvider` trait.
//! Zero GUI, windowing, or OS-specific dependencies are permitted in this crate.

pub mod document;
#[cfg(feature = "hayro-pdf")]
pub mod hayro_provider;
pub mod pdf;
pub mod spatial;
pub mod storage;
pub mod stroke;

pub use document::{
    Document, DocumentLayout, GridStyle, LayoutKind, PageFormat, PageOrientation, PaperConfig,
    UndoCommand,
};
#[cfg(feature = "hayro-pdf")]
pub use hayro_provider::HayroPdfProvider;
pub use pdf::{PdfBitmap, PdfDocumentState, PdfError, PdfPageLayout, PdfProvider};
pub use spatial::SpatialIndex;
pub use storage::{
    StorageError, export_rnote_bytes, import_rnote_bytes, load_inkbook, probe_rnote_bytes,
    save_inkbook,
};
pub use stroke::{
    BitmapImageData, BrushPreset, Color, ShapeKind, Stroke, StrokeKey, StrokeLayer, StrokePoint,
    VectorImageData,
};
