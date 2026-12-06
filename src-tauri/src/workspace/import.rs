use super::{default_operation, VectorLayer};
use crate::{models::*, Error, Result};
use kurbo::{BezPath, PathEl};
use std::collections::BTreeMap;
use svgtypes::{SimplePathSegment as S, Transform};

type Groups = BTreeMap<String, Vec<Polyline>>;
fn invalid(e: impl std::fmt::Display) -> Error {
    Error::Invalid(e.to_string())
}
fn add(groups: &mut Groups, name: String, paths: Vec<Polyline>) {
    groups
        .entry(name)
        .or_default()
        .extend(paths.into_iter().filter(|p| !p.is_empty()));
}
pub fn import_vectors(filename: &str, content: &str) -> Result<Vec<VectorLayer>> {
    if content.len() > 8 * 1024 * 1024 {
        return Err(invalid("vector file exceeds 8 MiB"));
    }
    let groups = if filename.to_lowercase().ends_with(".svg") {
        svg(content)?
    } else if filename.to_lowercase().ends_with(".dxf") {
        dxf(content)?
    } else {
        return Err(invalid("choose an SVG or ASCII DXF file"));
    };
    let palette = [
        "#2563eb", "#dc2626", "#16a34a", "#9333ea", "#d97706", "#0891b2",
    ];
    let mut layers = Vec::new();
    let mut count = 0;
    for (i, (name, paths)) in groups.into_iter().enumerate() {
        for path in &paths {
            count += path.len();
            if path.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
                return Err(invalid("non-finite imported coordinate"));
            }
        }
        if count > 200000 {
            return Err(invalid("too many vector points"));
        }
        layers.push(VectorLayer {
            id: format!("import-{i}"),
            name,
            color: palette[i % palette.len()].into(),
            enabled: true,
            paths,
            operation: default_operation(),
        });
    }
    if layers.is_empty() {
        return Err(invalid("file contains no supported vector geometry"));
    }
    Ok(layers)
}
fn multiply(a: Transform, b: Transform) -> Transform {
    Transform::new(
        a.a * b.a + a.c * b.b,
        a.b * b.a + a.d * b.b,
        a.a * b.c + a.c * b.d,
        a.b * b.c + a.d * b.d,
        a.a * b.e + a.c * b.f + a.e,
        a.b * b.e + a.d * b.f + a.f,
    )
}
fn apply(t: Transform, p: Point) -> Point {
    Point {
        x: t.a * p.x + t.c * p.y + t.e,
        y: t.b * p.x + t.d * p.y + t.f,
    }
}
fn checked(t: Transform, p: Point) -> Result<Point> {
    let result = apply(t, p);
    if !result.x.is_finite()
        || !result.y.is_finite()
        || result.x.abs() > 1_000_000.0
        || result.y.abs() > 1_000_000.0
    {
        return Err(invalid(
            "SVG coordinate exceeds finite 1 km import envelope",
        ));
    }
    Ok(result)
}
fn length(v: &str) -> Result<f64> {
    let l: vtypes::Length = v.parse().map_err(invalid)?;
    use svgtypes::LengthUnit::*;
    let factor = match l.unit {
        None | Px => 25.4 / 96.0,
        In => 25.4,
        Cm => 10.0,
        Mm => 1.0,
        Pt => 25.4 / 72.0,
        Pc => 25.4 / 6.0,
        _ => return Err(invalid("relative SVG dimensions are unsupported")),
    };
    Ok(l.number * factor)
}
// Alias keeps the SVG length type distinct from physical millimetres.
mod vtypes {
    pub type Length = svgtypes::Length;
}
fn number(node: roxmltree::Node<'_, '_>, key: &str, default: f64) -> Result<f64> {
    let Some(s) = node.attribute(key) else {
        return Ok(default);
    };
    let l: svgtypes::Length = s.parse().map_err(invalid)?;
    if l.unit != svgtypes::LengthUnit::None {
        return Err(invalid(format!(
            "use numeric user coordinates for SVG {key}"
        )));
    }
    Ok(l.number)
}
fn svg(content: &str) -> Result<Groups> {
    let doc = roxmltree::Document::parse(content).map_err(invalid)?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err(invalid("missing SVG root"));
    }
    let view = if let Some(s) = root.attribute("viewBox") {
        Some(s.parse::<svgtypes::ViewBox>().map_err(invalid)?)
    } else {
        None
    };
    let width = root
        .attribute("width")
        .map(length)
        .transpose()?
        .unwrap_or(view.map(|v| v.w * 25.4 / 96.0).unwrap_or(100.0));
    let height = root
        .attribute("height")
        .map(length)
        .transpose()?
        .unwrap_or(view.map(|v| v.h * 25.4 / 96.0).unwrap_or(100.0));
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(invalid("invalid SVG dimensions"));
    }
    let transform = if let Some(v) = view {
        if root
            .attribute("preserveAspectRatio")
            .is_some_and(|s| s != "xMidYMid meet" && s != "none")
        {
            return Err(Error::Unsupported(
                "SVG preserveAspectRatio: use xMidYMid meet or none".into(),
            ));
        }
        let (sx, sy) = if root.attribute("preserveAspectRatio") == Some("none") {
            (width / v.w, height / v.h)
        } else {
            let s = (width / v.w).min(height / v.h);
            (s, s)
        };
        Transform::new(
            sx,
            0.0,
            0.0,
            -sy,
            (width - v.w * sx) / 2.0 - v.x * sx,
            height - (height - v.h * sy) / 2.0 + v.y * sy,
        )
    } else {
        Transform::new(25.4 / 96.0, 0.0, 0.0, -25.4 / 96.0, 0.0, height)
    };
    let mut groups = Groups::new();
    svg_node(root, transform, "SVG", &mut groups, 0)?;
    Ok(groups)
}
fn svg_node(
    node: roxmltree::Node<'_, '_>,
    parent: Transform,
    group: &str,
    groups: &mut Groups,
    depth: usize,
) -> Result<()> {
    if depth > 64 {
        return Err(invalid("SVG nesting exceeds 64 groups"));
    }
    let style = node.attribute("style").unwrap_or("");
    let property = |key: &str| {
        style
            .split(';')
            .filter_map(|s| s.split_once(':'))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim())
    };
    if property("display") == Some("none") || property("visibility") == Some("hidden") {
        return Ok(());
    }
    if ["clip-path", "mask", "transform"]
        .iter()
        .any(|k| property(k).is_some_and(|v| v != "none"))
    {
        return Err(Error::Unsupported(
            "flatten CSS geometry transforms, clipping and masks before SVG import".into(),
        ));
    }
    if node.tag_name().name() == "svg" && depth != 0 {
        return Err(Error::Unsupported(
            "flatten nested SVG viewports before import".into(),
        ));
    }
    if node.attribute("display") == Some("none") || node.attribute("visibility") == Some("hidden") {
        return Ok(());
    }
    if node.attribute("clip-path").is_some() || node.attribute("mask").is_some() {
        return Err(Error::Unsupported(
            "flatten SVG clipping and masks before import".into(),
        ));
    }
    let transform = if let Some(s) = node.attribute("transform") {
        multiply(parent, s.parse().map_err(invalid)?)
    } else {
        parent
    };
    let group = node
        .attribute(("http://www.inkscape.org/namespaces/inkscape", "label"))
        .or_else(|| node.attribute("data-layer"))
        .or_else(|| {
            if node.tag_name().name() == "g" {
                node.attribute("id")
            } else {
                None
            }
        })
        .unwrap_or(group);
    let tag = node.tag_name().name();
    let mut paths = Vec::new();
    match tag {
        "svg" | "g" | "a" => {
            for child in node.children().filter(|n| n.is_element()) {
                svg_node(child, transform, group, groups, depth + 1)?;
            }
            return Ok(());
        }
        "style" => {
            let css = node.text().unwrap_or("");
            if ["display", "visibility", "transform", "clip", "mask"]
                .iter()
                .any(|k| css.contains(k))
            {
                return Err(Error::Unsupported(
                    "flatten CSS geometry/visibility rules before SVG import".into(),
                ));
            }
            return Ok(());
        }
        "defs" | "metadata" | "title" | "desc" | "namedview" => return Ok(()),
        "rect" => {
            if number(node, "rx", 0.0)? != 0.0 || number(node, "ry", 0.0)? != 0.0 {
                return Err(Error::Unsupported(
                    "convert rounded rectangles to paths".into(),
                ));
            }
            let x = number(node, "x", 0.0)?;
            let y = number(node, "y", 0.0)?;
            let w = number(node, "width", 0.0)?;
            let h = number(node, "height", 0.0)?;
            if w <= 0.0 || h <= 0.0 {
                return Err(invalid("invalid SVG rectangle"));
            }
            paths.push(vec![
                Point { x, y },
                Point { x: x + w, y },
                Point { x: x + w, y: y + h },
                Point { x, y: y + h },
                Point { x, y },
            ]);
        }
        "line" => paths.push(vec![
            Point {
                x: number(node, "x1", 0.0)?,
                y: number(node, "y1", 0.0)?,
            },
            Point {
                x: number(node, "x2", 0.0)?,
                y: number(node, "y2", 0.0)?,
            },
        ]),
        "circle" | "ellipse" => {
            let x = number(node, "cx", 0.0)?;
            let y = number(node, "cy", 0.0)?;
            let rx = number(node, if tag == "circle" { "r" } else { "rx" }, 0.0)?;
            let ry = if tag == "circle" {
                rx
            } else {
                number(node, "ry", 0.0)?
            };
            if rx <= 0.0 || ry <= 0.0 {
                return Err(invalid("invalid SVG ellipse"));
            }
            paths.push(
                (0..=128)
                    .map(|i| {
                        let a = i as f64 * std::f64::consts::TAU / 128.0;
                        Point {
                            x: x + rx * a.cos(),
                            y: y + ry * a.sin(),
                        }
                    })
                    .collect(),
            );
            let p = paths.last_mut().unwrap();
            *p.last_mut().unwrap() = p[0];
        }
        "polyline" | "polygon" => {
            let values = svgtypes::NumberListParser::from(node.attribute("points").unwrap_or(""))
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(invalid)?;
            if values.len() < 4 || values.len() % 2 != 0 {
                return Err(invalid("invalid SVG points"));
            }
            let mut p: Polyline = values
                .chunks(2)
                .map(|c| Point { x: c[0], y: c[1] })
                .collect();
            if tag == "polygon" && p.first() != p.last() {
                p.push(p[0]);
            }
            paths.push(p);
        }
        "path" => {
            let mut bez = BezPath::new();
            for segment in svgtypes::SimplifyingPathParser::from(node.attribute("d").unwrap_or(""))
            {
                match segment.map_err(invalid)? {
                    S::MoveTo { x, y } => {
                        let p = checked(transform, Point { x, y })?;
                        bez.move_to((p.x, p.y));
                    }
                    S::LineTo { x, y } => {
                        let p = checked(transform, Point { x, y })?;
                        bez.line_to((p.x, p.y));
                    }
                    S::CurveTo {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    } => {
                        let a = checked(transform, Point { x: x1, y: y1 })?;
                        let b = checked(transform, Point { x: x2, y: y2 })?;
                        let p = checked(transform, Point { x, y })?;
                        bez.curve_to((a.x, a.y), (b.x, b.y), (p.x, p.y));
                    }
                    S::Quadratic { x1, y1, x, y } => {
                        let a = checked(transform, Point { x: x1, y: y1 })?;
                        let p = checked(transform, Point { x, y })?;
                        bez.quad_to((a.x, a.y), (p.x, p.y));
                    }
                    S::ClosePath => bez.close_path(),
                }
            }
            let mut p = Vec::new();
            kurbo::flatten(bez.iter(), 0.02, |el| match el {
                PathEl::MoveTo(pt) => {
                    if !p.is_empty() {
                        paths.push(std::mem::take(&mut p));
                    }
                    p.push(Point { x: pt.x, y: pt.y });
                }
                PathEl::LineTo(pt) => p.push(Point { x: pt.x, y: pt.y }),
                PathEl::ClosePath if !p.is_empty() && p.first() != p.last() => {
                    p.push(p[0]);
                }
                _ => {}
            });
            if !p.is_empty() {
                paths.push(p);
            }
            add(groups, group.into(), paths);
            return Ok(());
        }
        _ => {
            return Err(Error::Unsupported(format!(
                "SVG <{tag}>: convert to vector paths first"
            )))
        }
    }
    for path in &mut paths {
        for p in path {
            *p = apply(transform, *p);
        }
    }
    add(groups, group.into(), paths);
    Ok(())
}

fn dxf(content: &str) -> Result<Groups> {
    let lines: Vec<_> = content.lines().collect();
    if lines.len() % 2 != 0 {
        return Err(invalid("DXF requires group code/value pairs"));
    }
    let pairs: Vec<(i32, &str)> = lines
        .chunks(2)
        .map(|p| Ok((p[0].trim().parse().map_err(invalid)?, p[1].trim())))
        .collect::<Result<_>>()?;
    let units = pairs
        .windows(2)
        .find(|p| p[0] == (9, "$INSUNITS"))
        .map(|p| p[1].1)
        .unwrap_or("4");
    let scale = match units {
        "0" | "4" => 1.0,
        "1" => 25.4,
        _ => {
            return Err(Error::Unsupported(
                "DXF units: only millimetres or inches supported".into(),
            ))
        }
    };
    let mut groups = Groups::new();
    let mut in_entities = false;
    let mut i = 0;
    let mut legacy: Option<(String, Polyline, bool)> = None;
    while i < pairs.len() {
        if pairs[i] == (2, "ENTITIES") {
            in_entities = true;
            i += 1;
            continue;
        }
        if !in_entities {
            i += 1;
            continue;
        }
        if pairs[i] == (0, "ENDSEC") {
            break;
        }
        if pairs[i].0 != 0 {
            i += 1;
            continue;
        }
        let kind = pairs[i].1;
        i += 1;
        let start = i;
        while i < pairs.len() && pairs[i].0 != 0 {
            i += 1;
        }
        let data = &pairs[start..i];
        let text = |code| data.iter().find(|p| p.0 == code).map(|p| p.1);
        let val = |code, default: f64| -> Result<f64> {
            text(code)
                .map(|s| s.parse().map_err(invalid))
                .unwrap_or(Ok(default))
        };
        let layer = text(8).unwrap_or("DXF 0").to_string();
        if val(30, 0.0)? != 0.0
            || val(31, 0.0)? != 0.0
            || val(38, 0.0)? != 0.0
            || val(210, 0.0)? != 0.0
            || val(220, 0.0)? != 0.0
            || val(230, 1.0)? != 1.0
        {
            return Err(Error::Unsupported(
                "only planar XY DXF entities supported".into(),
            ));
        }
        if data
            .iter()
            .any(|(c, v)| *c == 42 && v.parse::<f64>().unwrap_or(f64::NAN) != 0.0)
        {
            return Err(Error::Unsupported(
                "convert DXF bulged polylines to ARC entities".into(),
            ));
        }
        match kind {
            "LINE" => add(
                &mut groups,
                layer,
                vec![vec![
                    Point {
                        x: val(10, 0.0)? * scale,
                        y: val(20, 0.0)? * scale,
                    },
                    Point {
                        x: val(11, 0.0)? * scale,
                        y: val(21, 0.0)? * scale,
                    },
                ]],
            ),
            "CIRCLE" | "ARC" => {
                let x = val(10, 0.0)? * scale;
                let y = val(20, 0.0)? * scale;
                let r = val(40, 0.0)? * scale;
                if r <= 0.0 {
                    return Err(invalid("invalid DXF radius"));
                }
                let start = if kind == "ARC" {
                    val(50, 0.0)?.to_radians()
                } else {
                    0.0
                };
                let mut sweep = if kind == "ARC" {
                    (val(51, 360.0)?.to_radians() - start).rem_euclid(std::f64::consts::TAU)
                } else {
                    std::f64::consts::TAU
                };
                if sweep == 0.0 {
                    sweep = std::f64::consts::TAU;
                }
                let mut path: Polyline = (0..=128)
                    .map(|j| {
                        let a = start + sweep * j as f64 / 128.0;
                        Point {
                            x: x + r * a.cos(),
                            y: y + r * a.sin(),
                        }
                    })
                    .collect();
                if kind == "CIRCLE" {
                    *path.last_mut().unwrap() = path[0];
                }
                add(&mut groups, layer, vec![path]);
            }
            "LWPOLYLINE" => {
                let mut p = Vec::new();
                let mut x = None;
                for &(code, v) in data {
                    match code {
                        10 => x = Some(v.parse::<f64>().map_err(invalid)?),
                        20 => {
                            let px = x.take().ok_or_else(|| invalid("DXF vertex missing X"))?;
                            p.push(Point {
                                x: px * scale,
                                y: v.parse::<f64>().map_err(invalid)? * scale,
                            });
                        }
                        _ => {}
                    }
                }
                if p.len() < 2 || x.is_some() {
                    return Err(invalid("invalid DXF polyline"));
                }
                if val(70, 0.0)? as u32 & 1 != 0 && p.first() != p.last() {
                    p.push(p[0]);
                }
                add(&mut groups, layer, vec![p]);
            }
            "POLYLINE" => {
                if legacy.is_some() {
                    return Err(invalid("nested DXF polyline"));
                }
                let flags = val(70, 0.0)? as u32;
                if flags & !1 != 0 {
                    return Err(Error::Unsupported("only 2D DXF polylines supported".into()));
                }
                legacy = Some((layer, Vec::new(), flags & 1 != 0));
            }
            "VERTEX" => {
                let (_, path, _) = legacy
                    .as_mut()
                    .ok_or_else(|| invalid("orphan DXF vertex"))?;
                path.push(Point {
                    x: val(10, 0.0)? * scale,
                    y: val(20, 0.0)? * scale,
                });
            }
            "SEQEND" => {
                let (name, mut path, closed) =
                    legacy.take().ok_or_else(|| invalid("orphan DXF SEQEND"))?;
                if closed && !path.is_empty() && path.first() != path.last() {
                    path.push(path[0]);
                }
                add(&mut groups, name, vec![path]);
            }
            _ => {
                return Err(Error::Unsupported(format!(
                    "DXF {kind}: explode/convert entity before import"
                )))
            }
        }
    }
    if legacy.is_some() {
        return Err(invalid("unterminated DXF polyline"));
    }
    Ok(groups)
}
