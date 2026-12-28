//! Versioned gzipped JSON storage for `.inkbook` and `.rnote` interoperability.

use crate::document::{Document, GridStyle, LayoutKind, PageFormat, PageOrientation};
use crate::stroke::{
    BitmapImageData, BrushPreset, Color, ShapeKind, Stroke, StrokeLayer, StrokePoint,
    VectorImageData,
};
use base64::Engine as _;
use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use kurbo::{Point, Rect};
use serde::{Deserialize, Serialize};
use serde_json::json;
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

/// Exports a [`Document`] into upstream-compatible `.rnote` (v0.15.0) gzipped JSON bytes.
pub fn export_rnote_bytes(doc: &Document) -> Result<Vec<u8>, StorageError> {
    let layout_str = match doc.paper.layout.kind() {
        LayoutKind::FixedSize => "fixed_size",
        LayoutKind::ContinuousVertical => "continuous_vertical",
        LayoutKind::SemiInfinite => "semi_infinite",
        LayoutKind::Infinite => "infinite",
    };
    let pattern_str = match doc.paper.grid_style {
        GridStyle::None => "none",
        GridStyle::Lined => "lines",
        GridStyle::Square => "grid",
        GridStyle::Dots => "dots",
        GridStyle::IsometricGrid => "isometric_grid",
        GridStyle::IsometricDots => "isometric_dots",
    };
    let (fmt_w, fmt_h) = doc.paper.page_format.size_px(doc.paper.orientation);
    let orient_str = match doc.paper.orientation {
        PageOrientation::Portrait => "portrait",
        PageOrientation::Landscape => "landscape",
    };

    let mut stroke_components = Vec::new();
    let mut chrono_components = Vec::new();
    let mut t_counter: u32 = 0;

    for (_, stroke) in doc.iter_strokes() {
        let layer_val = match stroke.layer {
            StrokeLayer::Image => json!("image"),
            StrokeLayer::Highlighter => json!("highlighter"),
            StrokeLayer::UserInk => json!({ "user_layer": 0 }),
        };

        let entries = encode_rnote_stroke_entries(stroke);
        for val in entries {
            stroke_components.push(json!({
                "value": val,
                "version": 1
            }));
            chrono_components.push(json!({
                "value": {
                    "t": t_counter,
                    "layer": layer_val
                },
                "version": 1
            }));
            t_counter = t_counter.saturating_add(1);
        }
    }

    let root = json!({
        "version": "0.15.0",
        "data": {
            "engine_snapshot": {
                "document": {
                    "config": {
                        "format": {
                            "width": fmt_w,
                            "height": fmt_h,
                            "dpi": 96.0,
                            "orientation": orient_str,
                            "border_color": encode_rnote_color(doc.paper.format_border_color),
                            "show_borders": doc.paper.show_format_borders,
                            "show_origin_indicator": true
                        },
                        "background": {
                            "color": encode_rnote_color(doc.paper.background),
                            "pattern": pattern_str,
                            "pattern_size": [doc.paper.grid_spacing, doc.paper.grid_spacing],
                            "pattern_color": encode_rnote_color(doc.paper.grid_color)
                        },
                        "layout": layout_str
                    },
                    "x": 0.0,
                    "y": 0.0,
                    "width": fmt_w,
                    "height": fmt_h
                },
                "camera": {
                    "offset": [0.0, 0.0],
                    "size": [1024.0, 768.0],
                    "zoom": 1.0
                },
                "stroke_components": stroke_components,
                "chrono_components": chrono_components,
                "chrono_counter": t_counter
            }
        }
    });

    let payload = serde_json::to_vec(&root)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::new(5));
    encoder.write_all(&payload)?;
    Ok(encoder.finish()?)
}

/// Imports an upstream `.rnote` (v0.14+ / v0.15+) notebook into a [`Document`].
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
            if let Some(pattern_color) = parse_rnote_color(bg.get("pattern_color")) {
                doc.paper.grid_color = pattern_color;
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
                    let (pw, ph) = if orient == PageOrientation::Landscape {
                        (h, w)
                    } else {
                        (w, h)
                    };
                    if (pw - 793.7).abs() < 2.0 && (ph - 1122.5).abs() < 2.0 {
                        PageFormat::A4
                    } else {
                        PageFormat::Custom {
                            width: pw.max(120.0),
                            height: ph.max(120.0),
                        }
                    }
                }
            };
            if let Some(show_b) = fmt.get("show_borders").and_then(|v| v.as_bool()) {
                doc.paper.show_format_borders = show_b;
            }
            if let Some(border_color) = parse_rnote_color(fmt.get("border_color")) {
                doc.paper.format_border_color = border_color;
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

    let chrono_meta: Vec<(u32, StrokeLayer)> = snap
        .get("chrono_components")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(idx, entry)| {
                    let val = entry.get("value");
                    let t = val
                        .and_then(|v| v.get("t"))
                        .and_then(|t| t.as_u64())
                        .map_or(idx as u32, |t| t as u32);
                    let layer = parse_rnote_layer(val.and_then(|v| v.get("layer")));
                    (t, layer)
                })
                .collect()
        })
        .unwrap_or_default();

    if let Some(comps) = snap.get("stroke_components").and_then(|c| c.as_array()) {
        let mut parsed: Vec<(u32, usize, Stroke)> = Vec::new();
        for (idx, comp) in comps.iter().enumerate() {
            let Some(val) = comp.get("value").filter(|v| !v.is_null()) else {
                continue;
            };
            let (t, layer) = chrono_meta
                .get(idx)
                .copied()
                .unwrap_or((idx as u32, StrokeLayer::UserInk));

            if let Some(bs) = val.get("brushstroke")
                && let Some(mut stroke) = parse_rnote_brushstroke(bs, layer)
            {
                stroke.layer = layer;
                parsed.push((t, idx, stroke));
            } else if let Some(ss) = val.get("shapestroke")
                && let Some(mut stroke) = parse_rnote_shapestroke(ss)
            {
                stroke.layer = layer;
                parsed.push((t, idx, stroke));
            } else if let Some(ts) = val.get("textstroke")
                && let Some(mut stroke) = parse_rnote_textstroke(ts)
            {
                stroke.layer = layer;
                parsed.push((t, idx, stroke));
            } else if let Some(bi) = val.get("bitmapimage")
                && let Some(stroke) = parse_rnote_bitmapimage(bi)
            {
                parsed.push((t, idx, stroke));
            } else if let Some(vi) = val.get("vectorimage")
                && let Some(stroke) = parse_rnote_vectorimage(vi)
            {
                parsed.push((t, idx, stroke));
            }
        }
        parsed.sort_by_key(|(t, idx, _)| (*t, *idx));
        for (_, _, stroke) in parsed {
            doc.add_stroke(stroke);
        }
    }

    tracing::debug!(
        %version,
        imported_strokes = doc.stroke_count(),
        "imported .rnote notebook"
    );
    Ok(doc)
}

fn encode_rnote_color(c: Color) -> serde_json::Value {
    json!({
        "r": c.r,
        "g": c.g,
        "b": c.b,
        "a": c.a
    })
}

fn encode_rnote_rect(rect: Rect) -> serde_json::Value {
    let cx = (rect.x0 + rect.x1) * 0.5;
    let cy = (rect.y0 + rect.y1) * 0.5;
    let hx = (rect.width() * 0.5).max(0.5);
    let hy = (rect.height() * 0.5).max(0.5);
    json!({
        "cuboid": { "half_extents": [hx, hy] },
        "affine": [1.0, 0.0, 0.0, 1.0, cx, cy]
    })
}

fn encode_rnote_stroke_entries(stroke: &Stroke) -> Vec<serde_json::Value> {
    if let Some(img) = &stroke.bitmap_image {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&img.rgba_premul);
        let rect_json = encode_rnote_rect(img.rect);
        return vec![json!({
            "bitmapimage": {
                "image": {
                    "data": b64,
                    "rectangle": {
                        "cuboid": { "half_extents": [f64::from(img.pixel_width) * 0.5, f64::from(img.pixel_height) * 0.5] },
                        "affine": [1.0, 0.0, 0.0, 1.0, f64::from(img.pixel_width) * 0.5, f64::from(img.pixel_height) * 0.5]
                    },
                    "pixel_width": img.pixel_width,
                    "pixel_height": img.pixel_height,
                    "memory_format": "R8g8b8a8Premultiplied"
                },
                "rectangle": rect_json
            }
        })];
    }
    if let Some(vec_img) = &stroke.vector_image {
        return vec![json!({
            "vectorimage": {
                "svg_data": vec_img.svg_data,
                "intrinsic_size": [vec_img.intrinsic_size.0, vec_img.intrinsic_size.1],
                "rectangle": encode_rnote_rect(vec_img.rect)
            }
        })];
    }
    if let Some(text) = &stroke.text {
        let anchor = stroke.points.first().map_or(Point::ZERO, |p| p.pos);
        return vec![json!({
            "textstroke": {
                "text": text,
                "affine": [1.0, 0.0, 0.0, 1.0, anchor.x, anchor.y],
                "text_style": {
                    "font_family": "sans-serif",
                    "font_size": f64::from(stroke.base_width),
                    "font_weight": 400,
                    "font_style": "regular",
                    "color": encode_rnote_color(stroke.color),
                    "max_width": serde_json::Value::Null,
                    "alignment": "start",
                    "ranged_text_attributes": []
                }
            }
        })];
    }
    if let Some(shape) = &stroke.shape {
        let style_json = json!({
            "smooth": {
                "stroke_width": f64::from(stroke.base_width),
                "stroke_color": encode_rnote_color(stroke.color),
                "fill_color": stroke.fill_color.map(encode_rnote_color),
                "pressure_curve": "const"
            }
        });
        return match *shape {
            ShapeKind::Line { start, end } => vec![json!({
                "shapestroke": {
                    "shape": {
                        "line": { "start": [start.x, start.y], "end": [end.x, end.y] }
                    },
                    "style": style_json
                }
            })],
            ShapeKind::Arrow { start, end } => vec![json!({
                "shapestroke": {
                    "shape": {
                        "arrow": { "start": [start.x, start.y], "tip": [end.x, end.y] }
                    },
                    "style": style_json
                }
            })],
            ShapeKind::Rectangle { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                vec![json!({
                    "shapestroke": {
                        "shape": { "rect": encode_rnote_rect(rect) },
                        "style": style_json
                    }
                })]
            }
            ShapeKind::Ellipse { p0, p1 } => {
                let rect = Rect::from_points(p0, p1);
                let cx = (rect.x0 + rect.x1) * 0.5;
                let cy = (rect.y0 + rect.y1) * 0.5;
                vec![json!({
                    "shapestroke": {
                        "shape": {
                            "ellipse": {
                                "radii": [(rect.width() * 0.5).max(0.5), (rect.height() * 0.5).max(0.5)],
                                "affine": [1.0, 0.0, 0.0, 1.0, cx, cy]
                            }
                        },
                        "style": style_json
                    }
                })]
            }
            ShapeKind::CoordSystem2D { .. }
            | ShapeKind::QuadrantCoordSystem2D { .. }
            | ShapeKind::CoordSystem3D { .. }
            | ShapeKind::Grid { .. } => shape
                .to_polylines()
                .into_iter()
                .filter(|pts| pts.len() >= 2)
                .map(|pts| {
                    let start = pts[0];
                    let end = pts[pts.len() - 1];
                    json!({
                        "shapestroke": {
                            "shape": {
                                "line": { "start": [start.x, start.y], "end": [end.x, end.y] }
                            },
                            "style": style_json
                        }
                    })
                })
                .collect(),
        };
    }

    let Some(first) = stroke.points.first() else {
        return Vec::new();
    };
    let segments: Vec<serde_json::Value> = stroke
        .points
        .iter()
        .skip(1)
        .map(|pt| {
            json!({
                "lineto": {
                    "end": {
                        "pos": [pt.pos.x, pt.pos.y],
                        "pressure": pt.pressure
                    }
                }
            })
        })
        .collect();
    let style_json = match stroke.preset {
        BrushPreset::Textured => json!({
            "textured": {
                "stroke_width": f64::from(stroke.base_width),
                "stroke_color": encode_rnote_color(stroke.color)
            }
        }),
        BrushPreset::Fineliner | BrushPreset::Highlighter => json!({
            "smooth": {
                "stroke_width": f64::from(stroke.base_width),
                "stroke_color": encode_rnote_color(stroke.color),
                "pressure_curve": "const"
            }
        }),
        BrushPreset::FountainPen => json!({
            "smooth": {
                "stroke_width": f64::from(stroke.base_width),
                "stroke_color": encode_rnote_color(stroke.color),
                "pressure_curve": "pow2"
            }
        }),
    };
    vec![json!({
        "brushstroke": {
            "path": {
                "start": {
                    "pos": [first.pos.x, first.pos.y],
                    "pressure": first.pressure
                },
                "segments": segments
            },
            "style": style_json
        }
    })]
}

fn parse_rnote_layer(val: Option<&serde_json::Value>) -> StrokeLayer {
    let Some(val) = val else {
        return StrokeLayer::UserInk;
    };
    if let Some(s) = val.as_str() {
        if s.eq_ignore_ascii_case("highlighter") {
            return StrokeLayer::Highlighter;
        }
        if s.eq_ignore_ascii_case("image") || s.eq_ignore_ascii_case("document") {
            return StrokeLayer::Image;
        }
        return StrokeLayer::UserInk;
    }
    if val.get("highlighter").is_some() {
        return StrokeLayer::Highlighter;
    }
    if val.get("image").is_some() || val.get("document").is_some() {
        return StrokeLayer::Image;
    }
    StrokeLayer::UserInk
}

/// Parses either upstream 6-element (`[m00, m01, m10, m11, tx, ty]`) or
/// v0.14 9-element (`[m00, m01, 0, m10, m11, 0, tx, ty, 1]`) affine matrices.
fn parse_rnote_affine(val: Option<&serde_json::Value>) -> Option<[f64; 6]> {
    let arr = if let Some(a) = val?.as_array() {
        a
    } else {
        val?.get("affine")?.as_array()?
    };
    match arr.len() {
        6 => Some([
            arr[0].as_f64()?,
            arr[1].as_f64()?,
            arr[2].as_f64()?,
            arr[3].as_f64()?,
            arr[4].as_f64()?,
            arr[5].as_f64()?,
        ]),
        9 => Some([
            arr[0].as_f64()?,
            arr[1].as_f64()?,
            arr[3].as_f64()?,
            arr[4].as_f64()?,
            arr[6].as_f64()?,
            arr[7].as_f64()?,
        ]),
        _ => None,
    }
}

fn parse_rnote_rect(val: Option<&serde_json::Value>) -> Option<Rect> {
    let obj = val?;
    let he = obj.get("cuboid")?.get("half_extents")?.as_array()?;
    let hx = he.first()?.as_f64()?.abs();
    let hy = he.get(1)?.as_f64()?.abs();
    let affine_val = obj.get("affine").or_else(|| obj.get("transform"));
    let [m00, m01, m10, m11, tx, ty] = parse_rnote_affine(affine_val)?;
    let corners = [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in corners {
        let wx = m00 * x + m10 * y + tx;
        let wy = m01 * x + m11 * y + ty;
        min_x = min_x.min(wx);
        min_y = min_y.min(wy);
        max_x = max_x.max(wx);
        max_y = max_y.max(wy);
    }
    if min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite() {
        Some(Rect::new(min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

fn parse_rnote_bitmapimage(bi: &serde_json::Value) -> Option<Stroke> {
    let img = bi.get("image")?;
    let pixel_width = img.get("pixel_width")?.as_u64()? as u32;
    let pixel_height = img.get("pixel_height")?.as_u64()? as u32;
    if pixel_width == 0 || pixel_height == 0 {
        return None;
    }
    let data_b64 = img.get("data")?.as_str()?;
    let mut rgba_premul = base64::engine::general_purpose::STANDARD
        .decode(data_b64.as_bytes())
        .ok()?;
    let expected_len = (pixel_width as usize)
        .checked_mul(pixel_height as usize)?
        .checked_mul(4)?;
    if rgba_premul.len() != expected_len {
        return None;
    }
    if let Some(fmt) = img.get("memory_format").and_then(|f| f.as_str())
        && fmt.starts_with("B8g8r8a8")
    {
        for px in rgba_premul.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
    }
    let rect = parse_rnote_rect(bi.get("rectangle").or_else(|| img.get("rectangle")))?;
    Some(Stroke::new_bitmap_image(BitmapImageData {
        pixel_width,
        pixel_height,
        rgba_premul,
        rect,
    }))
}

fn parse_rnote_vectorimage(vi: &serde_json::Value) -> Option<Stroke> {
    let svg_data = vi.get("svg_data")?.as_str()?.to_owned();
    let intrinsic = vi.get("intrinsic_size").and_then(|s| s.as_array());
    let iw = intrinsic
        .and_then(|a| a.first())
        .and_then(|v| v.as_f64())
        .unwrap_or(100.0)
        .max(1.0);
    let ih = intrinsic
        .and_then(|a| a.get(1))
        .and_then(|v| v.as_f64())
        .unwrap_or(100.0)
        .max(1.0);
    let rect = parse_rnote_rect(vi.get("rectangle"))?;
    Some(Stroke::new_vector_image(VectorImageData {
        svg_data,
        intrinsic_size: (iw, ih),
        rect,
    }))
}

fn parse_rnote_textstroke(ts: &serde_json::Value) -> Option<Stroke> {
    let text = ts.get("text")?.as_str()?.to_owned();
    let [_, _, _, _, tx, ty] =
        parse_rnote_affine(ts.get("affine").or_else(|| ts.get("transform")))?;
    let style = ts.get("text_style");
    let font_size = style
        .and_then(|s| s.get("font_size"))
        .and_then(|v| v.as_f64())
        .unwrap_or(24.0) as f32;
    let color = parse_rnote_color(style.and_then(|s| s.get("color"))).unwrap_or(Color::BLACK);
    Some(Stroke::new_text(Point::new(tx, ty), text, color, font_size))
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
    } else if let Some(arrow) = shape.get("arrow") {
        ShapeKind::Arrow {
            start: parse_pt(arrow.get("start"))?,
            end: parse_pt(arrow.get("tip").or_else(|| arrow.get("end")))?,
        }
    } else if let Some(rect) = shape.get("rect") {
        let world = parse_rnote_rect(Some(rect))?;
        ShapeKind::Rectangle {
            p0: Point::new(world.x0, world.y0),
            p1: Point::new(world.x1, world.y1),
        }
    } else if let Some(el) = shape.get("ellipse") {
        let radii = el.get("radii")?.as_array()?;
        let rx = radii.first()?.as_f64()?.abs();
        let ry = radii.get(1)?.as_f64()?.abs();
        let [_, _, _, _, cx, cy] =
            parse_rnote_affine(el.get("affine").or_else(|| el.get("transform")))?;
        ShapeKind::Ellipse {
            p0: Point::new(cx - rx, cy - ry),
            p1: Point::new(cx + rx, cy + ry),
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
    let fill_color = parse_rnote_color(inner.get("fill_color"));
    let width = inner
        .get("stroke_width")
        .and_then(|w| w.as_f64())
        .unwrap_or(3.0) as f32;
    Some(Stroke::new_filled_shape(kind, color, fill_color, width))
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
        let strokes: Vec<_> = doc.iter_strokes().collect();
        assert!(strokes.iter().any(|(_, s)| s.bitmap_image.is_some()));
        assert!(strokes.iter().any(|(_, s)| s.vector_image.is_some()));
        assert!(strokes.iter().any(|(_, s)| s.text.is_some()));
    }

    #[test]
    fn import_documento_nuevo_rnote_preserves_strokes_and_bitmap_image() {
        let fixture = include_bytes!("../../../tests/Documento nuevo.rnote");
        let doc = import_rnote_bytes(fixture).expect("Documento nuevo.rnote should import");
        assert_eq!(doc.paper.layout.kind(), LayoutKind::SemiInfinite);
        assert_eq!(doc.paper.grid_style, GridStyle::Square);
        let bitmaps: Vec<_> = doc
            .iter_strokes()
            .filter_map(|(_, s)| s.bitmap_image.as_ref())
            .collect();
        assert_eq!(bitmaps.len(), 1, "expected 1 embedded bitmap image");
        let img = bitmaps[0];
        assert_eq!(img.pixel_width, 557);
        assert_eq!(img.pixel_height, 495);
        assert_eq!(img.rgba_premul.len(), 557 * 495 * 4);
        assert!(img.rect.width() > 400.0 && img.rect.height() > 400.0);
        // Original fixture has >=85 entries (strokes, shapes, and bitmap image).
        assert!(doc.stroke_count() >= 85);
    }

    #[test]
    fn export_and_reimport_rnote_round_trip_preserves_all_content() {
        let mut doc = Document::new();
        doc.paper
            .apply_format(PageFormat::A4, PageOrientation::Landscape);
        doc.paper.apply_layout(LayoutKind::SemiInfinite);
        doc.paper.grid_style = GridStyle::Dots;
        doc.paper.grid_color = Color::DEFAULT_GRID_LIGHT;

        doc.add_stroke(Stroke::new(
            vec![
                StrokePoint::new(10.0, 20.0, 0.4, 0.0),
                StrokePoint::new(60.0, 50.0, 0.8, 0.02),
            ],
            Color::BLUE,
            3.5,
            BrushPreset::FountainPen,
        ));
        doc.add_stroke(Stroke::new_filled_shape(
            ShapeKind::Rectangle {
                p0: Point::new(100.0, 40.0),
                p1: Point::new(220.0, 140.0),
            },
            Color::RED,
            Some(Color::HIGHLIGHTER_YELLOW),
            2.0,
        ));
        doc.add_stroke(Stroke::new_shape(
            ShapeKind::CoordSystem2D {
                p0: Point::new(250.0, 40.0),
                p1: Point::new(350.0, 140.0),
            },
            Color::BLACK,
            2.0,
        ));
        doc.add_stroke(Stroke::new_text(
            Point::new(50.0, 180.0),
            "Saved Native .rnote".to_owned(),
            Color::GREEN,
            18.0,
        ));
        doc.add_stroke(Stroke::new_bitmap_image(BitmapImageData {
            pixel_width: 2,
            pixel_height: 2,
            rgba_premul: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
            rect: Rect::new(20.0, 220.0, 120.0, 320.0),
        }));
        doc.add_stroke(Stroke::new_vector_image(VectorImageData {
            svg_data: r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#.to_owned(),
            intrinsic_size: (10.0, 10.0),
            rect: Rect::new(140.0, 220.0, 240.0, 320.0),
        }));

        let exported = export_rnote_bytes(&doc).expect("export .rnote should succeed");
        let probe = probe_rnote_bytes(&exported).expect("exported .rnote should probe");
        assert_eq!(probe.version, semver::Version::new(0, 15, 0));

        let reimported = import_rnote_bytes(&exported).expect("exported .rnote should reimport");
        assert_eq!(reimported.paper.layout.kind(), LayoutKind::SemiInfinite);
        assert_eq!(reimported.paper.orientation, PageOrientation::Landscape);
        assert_eq!(reimported.paper.grid_style, GridStyle::Dots);
        // CoordSystem2D decomposes cleanly into 2 standard Rnote Line strokes + 5 other items = 7.
        assert_eq!(reimported.stroke_count(), 7);
        assert!(
            reimported
                .iter_strokes()
                .any(|(_, s)| s.bitmap_image.is_some())
        );
        assert!(
            reimported
                .iter_strokes()
                .any(|(_, s)| s.vector_image.is_some())
        );
        assert!(
            reimported
                .iter_strokes()
                .any(|(_, s)| s.text.as_deref() == Some("Saved Native .rnote"))
        );
    }
}
