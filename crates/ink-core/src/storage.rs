//! Versioned gzipped JSON storage for `.inkbook` and `.rnote` interoperability.

use crate::document::{Document, GridStyle, LayoutKind, PageFormat, PageOrientation};
use crate::stroke::{BrushPreset, Color, ShapeKind, Stroke, StrokeLayer, StrokePoint};
use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use kurbo::Point;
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
    /// `.rnote` payload did not match expected schema structure.
    #[error("invalid .rnote structure: {0}")]
    InvalidRnoteStructure(String),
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
    #[derive(Deserialize)]
    struct InkbookVersionProbe {
        version: semver::Version,
    }
    let decompressed = decompress_gzip(bytes)?;
    let probe: InkbookVersionProbe = serde_json::from_slice(&decompressed)?;
    if probe.version.major != 0 {
        return Err(StorageError::UnsupportedVersion(probe.version));
    }
    let mut wrapper: InkbookWrapper = serde_json::from_slice(&decompressed)?;
    tracing::debug!(version = %wrapper.version, "loaded inkbook document");
    wrapper.document.rebuild_spatial_index();
    Ok(wrapper.document)
}

/// Probes a `.rnote` file's gzipped JSON wrapper to read its [`semver::Version`] and payload.
pub fn probe_rnote_bytes(bytes: &[u8]) -> Result<RnoteHeaderProbe, StorageError> {
    let decompressed = decompress_gzip(bytes)?;
    Ok(serde_json::from_slice(&decompressed)?)
}

/// Imports an upstream `.rnote` (v0.15+) notebook into an [`Document`].
pub fn import_rnote_bytes(bytes: &[u8]) -> Result<Document, StorageError> {
    let decompressed = decompress_gzip(bytes)?;
    let root: serde_json::Value = serde_json::from_slice(&decompressed)?;
    let version_str = root
        .get("version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| StorageError::InvalidRnoteStructure("missing 'version'".to_owned()))?;
    let version = semver::Version::parse(version_str)
        .map_err(|e| StorageError::InvalidRnoteStructure(format!("invalid version: {e}")))?;

    let snap = root
        .get("data")
        .and_then(|d| d.get("engine_snapshot"))
        .ok_or_else(|| {
            StorageError::InvalidRnoteStructure("missing 'data.engine_snapshot'".to_owned())
        })?;

    let mut doc = Document::new();

    if let Some(cfg) = snap.get("document").and_then(|d| d.get("config")) {
        if let Some(bg) = cfg.get("background") {
            if let Some(color) = parse_rnote_color(bg.get("color")) {
                doc.paper.background = color;
            }
            if let Some(pattern) = bg.get("pattern").and_then(|p| p.as_str()) {
                doc.paper.grid_style = match pattern {
                    "none" => GridStyle::None,
                    "lines" => GridStyle::Lined,
                    "grid" => GridStyle::Square,
                    "dots" => GridStyle::Dots,
                    "isometric_grid" => GridStyle::IsometricGrid,
                    "isometric_dots" => GridStyle::IsometricDots,
                    _ => GridStyle::Square,
                };
            }
            if let Some(spacing) = bg
                .get("pattern_size")
                .and_then(|s| s.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.as_f64())
            {
                doc.paper.grid_spacing = spacing.max(8.0);
            }
        }
        if let Some(fmt) = cfg.get("format") {
            let orient = match fmt.get("orientation").and_then(|o| o.as_str()) {
                Some("landscape") => PageOrientation::Landscape,
                _ => PageOrientation::Portrait,
            };
            let format = match fmt.get("predefined_format").and_then(|f| f.as_str()) {
                Some("a6") => PageFormat::A6,
                Some("a5") => PageFormat::A5,
                Some("a4") => PageFormat::A4,
                Some("a3") => PageFormat::A3,
                Some("a2") => PageFormat::A2,
                Some("us_letter") => PageFormat::UsLetter,
                Some("us_legal") => PageFormat::UsLegal,
                _ => {
                    let w = fmt.get("width").and_then(|v| v.as_f64()).unwrap_or(793.7);
                    let h = fmt.get("height").and_then(|v| v.as_f64()).unwrap_or(1122.5);
                    if (w - 793.7).abs() < 2.0 && (h - 1122.5).abs() < 2.0 {
                        PageFormat::A4
                    } else {
                        PageFormat::Custom {
                            width: w.max(120.0),
                            height: h.max(120.0),
                        }
                    }
                }
            };
            if let Some(show_b) = fmt.get("show_borders").and_then(|v| v.as_bool()) {
                doc.paper.show_format_borders = show_b;
            }
            doc.paper.apply_format(format, orient);
        }
        if let Some(layout_str) = cfg.get("layout").and_then(|l| l.as_str()) {
            let kind = match layout_str {
                "fixed_size" => LayoutKind::FixedSize,
                "continuous_vertical" => LayoutKind::ContinuousVertical,
                "semi_infinite" => LayoutKind::SemiInfinite,
                _ => LayoutKind::Infinite,
            };
            doc.paper.apply_layout(kind);
        }
    }

    let chrono_layers: Vec<StrokeLayer> = snap
        .get("chrono_components")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .map(|entry| {
                    let layer = entry
                        .get("value")
                        .and_then(|v| v.get("layer"))
                        .and_then(|l| l.as_str())
                        .unwrap_or("user_layer");
                    if layer.eq_ignore_ascii_case("highlighter") {
                        StrokeLayer::Highlighter
                    } else {
                        StrokeLayer::UserInk
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    if let Some(comps) = snap.get("stroke_components").and_then(|c| c.as_array()) {
        for (idx, comp) in comps.iter().enumerate() {
            let Some(val) = comp.get("value").filter(|v| !v.is_null()) else {
                continue;
            };
            let layer = chrono_layers
                .get(idx)
                .copied()
                .unwrap_or(StrokeLayer::UserInk);

            if let Some(bs) = val.get("brushstroke")
                && let Some(mut stroke) = parse_rnote_brushstroke(bs, layer)
            {
                stroke.layer = layer;
                doc.add_stroke(stroke);
            } else if let Some(ss) = val.get("shapestroke")
                && let Some(mut stroke) = parse_rnote_shapestroke(ss)
            {
                stroke.layer = layer;
                doc.add_stroke(stroke);
            }
        }
    }

    tracing::debug!(
        %version,
        imported_strokes = doc.stroke_count(),
        "imported .rnote notebook"
    );
    Ok(doc)
}

fn parse_rnote_color(val: Option<&serde_json::Value>) -> Option<Color> {
    let obj = val?.as_object()?;
    Some(Color::new(
        obj.get("r")?.as_f64()? as f32,
        obj.get("g")?.as_f64()? as f32,
        obj.get("b")?.as_f64()? as f32,
        obj.get("a")?.as_f64()? as f32,
    ))
}

fn parse_rnote_element(val: &serde_json::Value) -> Option<StrokePoint> {
    let pos = val.get("pos")?.as_array()?;
    let x = pos.first()?.as_f64()?;
    let y = pos.get(1)?.as_f64()?;
    let pressure = val.get("pressure").and_then(|p| p.as_f64()).unwrap_or(0.5) as f32;
    Some(StrokePoint::new(x, y, pressure, 0.0))
}

fn parse_rnote_brushstroke(bs: &serde_json::Value, layer: StrokeLayer) -> Option<Stroke> {
    let path = bs.get("path")?;
    let mut points = Vec::new();
    if let Some(start) = path.get("start").and_then(parse_rnote_element) {
        points.push(start);
    }
    if let Some(segments) = path.get("segments").and_then(|s| s.as_array()) {
        for seg in segments {
            let end = seg
                .get("lineto")
                .and_then(|l| l.get("end"))
                .or_else(|| seg.get("quadbez").and_then(|q| q.get("end")))
                .or_else(|| seg.get("cubbez").and_then(|c| c.get("end")));
            if let Some(pt) = end.and_then(parse_rnote_element) {
                points.push(pt);
            }
        }
    }
    if points.is_empty() {
        return None;
    }

    let style_obj = bs.get("style");
    let smooth_or_tex = style_obj
        .and_then(|s| s.get("smooth").or_else(|| s.get("textured")))
        .unwrap_or(serde_json::Value::Null.borrow_or_empty());
    let color = parse_rnote_color(smooth_or_tex.get("stroke_color")).unwrap_or(Color::BLACK);
    let width = smooth_or_tex
        .get("stroke_width")
        .and_then(|w| w.as_f64())
        .unwrap_or(3.0) as f32;
    let preset = if layer == StrokeLayer::Highlighter {
        BrushPreset::Highlighter
    } else if smooth_or_tex.get("pressure_curve").and_then(|c| c.as_str()) == Some("const") {
        BrushPreset::Fineliner
    } else {
        BrushPreset::FountainPen
    };

    Some(Stroke::new(points, color, width, preset))
}

fn parse_rnote_shapestroke(ss: &serde_json::Value) -> Option<Stroke> {
    let shape = ss.get("shape")?;
    let parse_pt = |arr: Option<&serde_json::Value>| -> Option<Point> {
        let a = arr?.as_array()?;
        Some(Point::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?))
    };

    let kind = if let Some(line) = shape.get("line") {
        ShapeKind::Line {
            start: parse_pt(line.get("start"))?,
            end: parse_pt(line.get("end"))?,
        }
    } else {
        let cub = shape.get("cubbez")?;
        ShapeKind::Line {
            start: parse_pt(cub.get("start"))?,
            end: parse_pt(cub.get("end"))?,
        }
    };

    let style_obj = ss.get("style");
    let inner = style_obj
        .and_then(|s| s.get("smooth").or_else(|| s.get("rough")))
        .unwrap_or(serde_json::Value::Null.borrow_or_empty());
    let color = parse_rnote_color(inner.get("stroke_color")).unwrap_or(Color::BLACK);
    let width = inner
        .get("stroke_width")
        .and_then(|w| w.as_f64())
        .unwrap_or(3.0) as f32;
    Some(Stroke::new_shape(kind, color, width))
}

trait ValueBorrowExt {
    fn borrow_or_empty(&self) -> &serde_json::Value;
}

impl ValueBorrowExt for serde_json::Value {
    fn borrow_or_empty(&self) -> &serde_json::Value {
        self
    }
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
        for shape in [
            ShapeKind::CoordSystem2D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(80.0, 80.0),
            },
            ShapeKind::QuadrantCoordSystem2D {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(60.0, 60.0),
            },
            ShapeKind::CoordSystem3D {
                p0: Point::new(10.0, 10.0),
                p1: Point::new(90.0, 90.0),
            },
            ShapeKind::Grid {
                p0: Point::new(20.0, 20.0),
                p1: Point::new(116.0, 84.0),
            },
        ] {
            doc.add_stroke(Stroke::new_shape(shape, Color::BLUE, 2.5));
        }

        let bytes = save_inkbook(&doc).expect("save should succeed");
        let loaded = load_inkbook(&bytes).expect("load should succeed");
        assert_eq!(loaded.stroke_count(), 5);
        assert_eq!(
            loaded
                .visible_strokes(kurbo::Rect::new(0.0, 0.0, 25.0, 35.0))
                .len(),
            5
        );
    }

    #[test]
    fn invalid_gzip_returns_error() {
        let err = load_inkbook(b"not-gzip-data").unwrap_err();
        assert!(matches!(err, StorageError::Compression(_)));
    }

    #[test]
    fn unsupported_major_version_returns_error() {
        let payload = br#"{"version":"1.0.0","document":{"paper":{"background":{"r":1.0,"g":1.0,"b":1.0,"a":1.0},"grid_style":"Square","grid_spacing":32.0,"grid_color":{"r":0.5,"g":0.5,"b":0.5,"a":1.0}},"strokes":{"slots":[],"freelist":[],"len":0},"draw_order":[]}}"#;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(payload).expect("write payload");
        let gz = encoder.finish().expect("finish gzip");

        let err = load_inkbook(&gz).unwrap_err();
        assert!(matches!(err, StorageError::UnsupportedVersion(v) if v.major == 1));
    }

    #[test]
    fn probe_rnote_bytes_reads_version_and_data() {
        let payload = br#"{"version":"0.15.0","data":{"strokes":[]}}"#;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(payload).expect("write payload");
        let gz = encoder.finish().expect("finish gzip");

        let probe = probe_rnote_bytes(&gz).expect("probe should succeed");
        assert_eq!(probe.version, semver::Version::new(0, 15, 0));
    }

    #[test]
    fn import_real_v0_15_rnote_fixture() {
        let fixture = include_bytes!("../../../tests/fixtures/v0-15-0-test.rnote");
        let doc = import_rnote_bytes(fixture).expect("v0.15 .rnote fixture should import");
        assert!(
            doc.stroke_count() >= 400,
            "expected >=400 imported strokes, got {}",
            doc.stroke_count()
        );
        assert_eq!(doc.paper.grid_style, GridStyle::Dots);
    }
}
