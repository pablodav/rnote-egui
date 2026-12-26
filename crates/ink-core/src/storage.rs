//! Versioned gzipped JSON storage for `.inkbook` and `.rnote` interoperability.

use crate::document::Document;
use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use thiserror::Error;

/// Storage and serialization errors.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Gzip compression or decompression failed.
    #[error("compression error: {0}")]
    Compression(#[from] std::io::Error),
    /// JSON serialization or deserialization failed.
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
    /// Unsupported or unrecognized file version.
    #[error("unsupported file format version: {0}")]
    UnsupportedVersion(semver::Version),
}

/// Versioned `.inkbook` wrapper matching Rnote's gzipped-JSON envelope convention.
#[derive(Debug, Serialize, Deserialize)]
struct InkbookWrapper {
    version: semver::Version,
    document: Document,
}

/// Header probe for inspecting `.rnote` files (`version` + `data` envelope).
#[derive(Debug, Deserialize)]
pub struct RnoteHeaderProbe {
    /// Semver version recorded by Rnote.
    pub version: semver::Version,
    /// Raw JSON payload for forward/migration parsing.
    pub data: ijson::IValue,
}

/// Serializes a [`Document`] into gzipped `.inkbook` bytes.
pub fn save_inkbook(doc: &Document) -> Result<Vec<u8>, StorageError> {
    #[derive(Serialize)]
    struct InkbookWrapperRef<'a> {
        version: semver::Version,
        document: &'a Document,
    }
    let payload = serde_json::to_vec(&InkbookWrapperRef {
        version: semver::Version::new(0, 1, 0),
        document: doc,
    })?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::new(5));
    encoder.write_all(&payload)?;
    Ok(encoder.finish()?)
}

/// Deserializes a [`Document`] from gzipped `.inkbook` bytes and rebuilds its spatial index.
pub fn load_inkbook(bytes: &[u8]) -> Result<Document, StorageError> {
    let decompressed = decompress_gzip(bytes)?;
    let mut wrapper: InkbookWrapper = serde_json::from_slice(&decompressed)?;
    if wrapper.version.major != 0 {
        return Err(StorageError::UnsupportedVersion(wrapper.version));
    }
    tracing::debug!(version = %wrapper.version, "loaded inkbook document");
    wrapper.document.rebuild_spatial_index();
    Ok(wrapper.document)
}

/// Probes a `.rnote` file's gzipped JSON wrapper to read its [`semver::Version`] and payload.
pub fn probe_rnote_bytes(bytes: &[u8]) -> Result<RnoteHeaderProbe, StorageError> {
    let decompressed = decompress_gzip(bytes)?;
    Ok(serde_json::from_slice(&decompressed)?)
}

fn decompress_gzip(bytes: &[u8]) -> Result<Vec<u8>, StorageError> {
    let mut decoder = MultiGzDecoder::new(bytes);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::{BrushPreset, Color, Stroke, StrokePoint};

    #[test]
    fn inkbook_round_trip_preserves_strokes() {
        let mut doc = Document::new();
        doc.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(1.0, 2.0, 0.5, 0.0),
                StrokePoint::new(20.0, 30.0, 0.9, 0.02),
            ],
            Color::BLACK,
            4.0,
            BrushPreset::FountainPen,
        ));

        let bytes = save_inkbook(&doc).expect("save should succeed");
        let loaded = load_inkbook(&bytes).expect("load should succeed");
        assert_eq!(loaded.stroke_count(), 1);
        assert_eq!(
            loaded
                .visible_strokes(kurbo::Rect::new(0.0, 0.0, 25.0, 35.0))
                .len(),
            1
        );
    }

    #[test]
    fn invalid_gzip_returns_error() {
        let err = load_inkbook(b"not-gzip-data").unwrap_err();
        assert!(matches!(err, StorageError::Compression(_)));
    }

    #[test]
    fn unsupported_major_version_returns_error() {
        let json = serde_json::json!({
            "version": "1.0.0",
            "document": Document::new(),
        });
        let payload = serde_json::to_vec(&json).expect("serialize wrapper");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&payload).expect("gzip write");
        let bytes = encoder.finish().expect("gzip finish");

        let err = load_inkbook(&bytes).unwrap_err();
        assert!(matches!(
            err,
            StorageError::UnsupportedVersion(v) if v == semver::Version::new(1, 0, 0)
        ));
    }

    #[test]
    fn probe_rnote_bytes_reads_version_and_data() {
        let json = serde_json::json!({
            "version": "0.11.0",
            "data": { "engine": { "strokes": [] } }
        });
        let payload = serde_json::to_vec(&json).expect("serialize probe payload");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&payload).expect("gzip write");
        let bytes = encoder.finish().expect("gzip finish");

        let probe = probe_rnote_bytes(&bytes).expect("probe should succeed");
        assert_eq!(probe.version, semver::Version::new(0, 11, 0));
        assert!(probe.data.is_object());
    }
}
