use crate::{models::*, Error, Result};
pub mod laser_assist;

/// Constructible only by this generator: validated absolute machine coordinates,
/// G21 millimetres, no user-supplied raw G-code or mutable line access.
#[derive(Clone, Debug)]
pub struct ValidatedProgram {
    pub(crate) lines: Vec<String>,
    pub(crate) profile_json: String,
}
impl ValidatedProgram {
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
    pub fn gcode(&self) -> String {
        format!("{}\n", self.lines.join("\n"))
    }
}

fn move_to(
    lines: &mut Vec<String>,
    p: &MachineProfile,
    kind: &str,
    point: Point,
    z: f64,
    feed: Option<f64>,
) -> Result<()> {
    p.check(point.x, point.y, z)?;
    // Validate the actual serialized coordinate too: rounding at a non-integral
    // machine boundary must never move the wire command outside that boundary.
    let rounded = |v: f64| (v * 10000.0).round() / 10000.0;
    p.check(rounded(point.x), rounded(point.y), rounded(z))?;
    // G53 prevents a stale work offset from invalidating the machine-space bounds.
    if !p.machine_options.has_z_axis && z != 0.0 {
        return Err(Error::Invalid(
            "this machine has no Z axis; focus must be zero".into(),
        ));
    }
    let mut line = format!("G53 {kind} X{:.4} Y{:.4}", point.x, point.y);
    if p.machine_options.has_z_axis {
        line.push_str(&format!(" Z{z:.4}"));
    }
    if let Some(f) = feed {
        p.feed(f)?;
        positive("serialized feed", rounded(f))?;
        line.push_str(&format!(" F{f:.4}"));
    }
    lines.push(line);
    Ok(())
}

pub fn generate(
    profile: &MachineProfile,
    paths: &[Polyline],
    layer: &OperationLayer,
) -> Result<ValidatedProgram> {
    profile.validate()?;
    match layer {
        OperationLayer::Laser { .. } if !profile.machine_options.laser_enabled => {
            return Err(Error::Invalid(
                "laser is not enabled in machine settings".into(),
            ))
        }
        OperationLayer::Cnc { .. }
            if !profile.machine_options.spindle_enabled || !profile.machine_options.has_z_axis =>
        {
            return Err(Error::Invalid(
                "CNC requires an enabled spindle and a fitted Z axis".into(),
            ))
        }
        _ => {}
    }
    if paths.is_empty() || paths.iter().any(|p| p.is_empty()) {
        return Err(Error::Invalid("empty geometry".into()));
    }
    // Reject the input as well as every generated/offset coordinate.
    for point in paths.iter().flatten() {
        profile.check(point.x, point.y, 0.0)?;
    }
    let mut lines = vec![
        "; Hybrid CAM: absolute machine coordinates in mm".into(),
        "M5".into(),
        "G21 G90 G94 G17 G40 G49 G80".into(),
    ];
    match layer {
        OperationLayer::Laser {
            power_percent,
            speed,
            passes,
            z_focus_offset,
            power_mode,
            ..
        } => {
            profile.feed(*speed)?;
            if !power_percent.is_finite()
                || !(0.0..=100.0).contains(power_percent)
                || !(1..=10000).contains(passes)
            {
                return Err(Error::Invalid("invalid laser power or passes".into()));
            }
            profile.check(0.0, 0.0, *z_focus_offset)?;
            let power = (power_percent * 10.0).round() as u32;
            if paths
                .iter()
                .map(|p| p.len() + 4)
                .sum::<usize>()
                .saturating_mul(*passes as usize)
                > 200000
            {
                return Err(Error::Invalid("laser job exceeds 200,000 commands".into()));
            }
            lines.extend([
                "; Laser mode, S0..S1000; controller $30 must equal 1000".into(),
                "$32=1".into(),
            ]);
            for pass in 1..=*passes {
                lines.push(format!("; Laser pass {pass}/{passes}"));
                for path in paths {
                    lines.push("M5".into());
                    move_to(&mut lines, profile, "G0", path[0], *z_focus_offset, None)?;
                    lines.push(format!(
                        "{} S0",
                        match power_mode {
                            LaserPowerMode::Dynamic => "M4",
                            LaserPowerMode::Constant => "M3",
                        }
                    ));
                    // S is set only on cutting moves; never on focus/positioning rapids.
                    for pt in path.iter().skip(1) {
                        move_to(
                            &mut lines,
                            profile,
                            "G1",
                            *pt,
                            *z_focus_offset,
                            Some(*speed),
                        )?;
                        lines.last_mut().unwrap().push_str(&format!(" S{power}"));
                    }
                    lines.push("M5".into());
                }
            }
        }
        OperationLayer::Cnc {
            kind,
            speed,
            safe_z,
            plunge_feed_rate,
            z_step_down,
            target_z_depth,
            spindle_rpm,
            tool_diameter,
        } => {
            profile.feed(*speed)?;
            profile.feed(*plunge_feed_rate)?;
            positive("step-down", *z_step_down)?;
            positive("tool diameter", *tool_diameter)?;
            if !safe_z.is_finite()
                || *safe_z < 0.0
                || !target_z_depth.is_finite()
                || *target_z_depth >= 0.0
                || *spindle_rpm == 0
                || *spindle_rpm > profile.max_spindle_rpm
            {
                return Err(Error::Invalid("invalid CNC depth/clearance/spindle".into()));
            }
            profile.check(0.0, 0.0, *safe_z)?;
            profile.check(0.0, 0.0, *target_z_depth)?;
            profile.check(0.0, 0.0, (safe_z * 10000.0).round() / 10000.0)?;
            if *z_step_down < 0.0001 || target_z_depth.abs() < 0.0001 {
                return Err(Error::Invalid("depth resolution is 0.0001 mm".into()));
            }
            let pass_count = (target_z_depth.abs() / z_step_down).ceil();
            if pass_count > 10000.0 {
                return Err(Error::Invalid("too many depth passes".into()));
            }
            let cut_paths = match kind {
                CncKind::Contour { offset } | CncKind::Profile { offset } => paths
                    .iter()
                    .map(|p| offset_polygon(p, *offset, *tool_diameter / 2.0))
                    .collect::<Result<Vec<_>>>()?,
                CncKind::Drill => paths
                    .iter()
                    .flat_map(|p| p.iter().map(|p| vec![*p]))
                    .collect(),
                CncKind::Pocket { stepover } => {
                    positive("pocket stepover", *stepover)?;
                    if *stepover > *tool_diameter {
                        return Err(Error::Invalid("stepover exceeds tool diameter".into()));
                    }
                    let mut result = Vec::new();
                    for path in paths {
                        result.extend(rectangular_pocket(path, *tool_diameter / 2.0, *stepover)?);
                    }
                    result
                }
            };
            if cut_paths
                .iter()
                .map(|p| p.len() + 3)
                .sum::<usize>()
                .saturating_mul(pass_count as usize)
                > 200000
            {
                return Err(Error::Invalid("CNC job exceeds 200,000 commands".into()));
            }
            lines.extend(["; CNC mode".into(), "$32=0".into()]);
            // Retract vertically before any XY move, from an unknown starting XY.
            lines.push(format!("G53 G0 Z{safe_z:.4}"));
            lines.push(format!("M3 S{spindle_rpm}"));
            for pass in 1..=pass_count as u32 {
                let z = (-(f64::from(pass) * z_step_down)).max(*target_z_depth);
                lines.push(format!("; CNC depth pass {pass}: Z{z:.4}"));
                for path in &cut_paths {
                    move_to(&mut lines, profile, "G0", path[0], *safe_z, None)?;
                    move_to(
                        &mut lines,
                        profile,
                        "G1",
                        path[0],
                        z,
                        Some(*plunge_feed_rate),
                    )?;
                    for pt in path.iter().skip(1) {
                        move_to(&mut lines, profile, "G1", *pt, z, Some(*speed))?;
                    }
                    move_to(
                        &mut lines,
                        profile,
                        "G0",
                        *path.last().unwrap(),
                        *safe_z,
                        None,
                    )?;
                }
            }
        }
    }
    lines.extend(["M5".into(), "M2".into()]);
    Ok(ValidatedProgram {
        lines,
        profile_json: serde_json::to_string(profile).map_err(|e| Error::Invalid(e.to_string()))?,
    })
}

fn cross(a: Point, b: Point) -> f64 {
    a.x * b.y - a.y * b.x
}
fn sub(a: Point, b: Point) -> Point {
    Point {
        x: a.x - b.x,
        y: a.y - b.y,
    }
}
/// Miter offset for strictly convex closed polygons. Concave/self-intersecting
/// geometry is rejected rather than emitting an unverified toolpath.
pub fn offset_polygon(path: &[Point], offset: KerfOffset, radius: f64) -> Result<Polyline> {
    if offset == KerfOffset::OnLine {
        return Ok(path.to_vec());
    }
    positive("offset radius", radius)?;
    let (vertices, orientation) = convex_polygon(path)?;
    let distance = if offset == KerfOffset::Inside {
        radius
    } else {
        -radius
    };
    let n = vertices.len();
    let mut out = Vec::new();
    for i in 0..n {
        let prev = vertices[(i + n - 1) % n];
        let at = vertices[i];
        let next = vertices[(i + 1) % n];
        let a = sub(at, prev);
        let b = sub(next, at);
        let al = a.x.hypot(a.y);
        let bl = b.x.hypot(b.y);
        let p = Point {
            x: at.x - orientation * a.y / al * distance,
            y: at.y + orientation * a.x / al * distance,
        };
        let q = Point {
            x: at.x - orientation * b.y / bl * distance,
            y: at.y + orientation * b.x / bl * distance,
        };
        let t = cross(sub(q, p), b) / cross(a, b);
        out.push(Point {
            x: p.x + t * a.x,
            y: p.y + t * a.y,
        });
    }
    // An inward offset must satisfy every original half plane at radius distance;
    // otherwise the tool is too large and the polygon has collapsed.
    if offset == KerfOffset::Inside {
        for pt in &out {
            for i in 0..n {
                let edge = sub(vertices[(i + 1) % n], vertices[i]);
                if orientation * cross(edge, sub(*pt, vertices[i])) / edge.x.hypot(edge.y)
                    < radius - 1e-7
                {
                    return Err(Error::Invalid("tool does not fit polygon".into()));
                }
            }
        }
    }
    out.push(out[0]);
    convex_polygon(&out)?;
    Ok(out)
}
fn convex_polygon(path: &[Point]) -> Result<(&[Point], f64)> {
    if path.len() < 4 || path.first() != path.last() {
        return Err(Error::Unsupported(
            "offsets require a closed convex polygon".into(),
        ));
    }
    let v = &path[..path.len() - 1];
    if v.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return Err(Error::Invalid("non-finite polygon".into()));
    }
    let area: f64 = (0..v.len())
        .map(|i| cross(v[i], v[(i + 1) % v.len()]))
        .sum();
    if area.abs() < 1e-9 {
        return Err(Error::Invalid("degenerate polygon".into()));
    }
    let sign = area.signum();
    // Every other vertex must lie strictly inside each directed edge. This also
    // excludes self intersections (a turn-only check would admit star polygons).
    for i in 0..v.len() {
        for j in 0..v.len() {
            if j == i || j == (i + 1) % v.len() {
                continue;
            }
            if sign * cross(sub(v[(i + 1) % v.len()], v[i]), sub(v[j], v[i])) <= 1e-9 {
                return Err(Error::Unsupported(
                    "only strictly convex simple polygons supported".into(),
                ));
            }
        }
    }
    Ok((v, sign))
}
fn rectangular_pocket(path: &[Point], radius: f64, step: f64) -> Result<Vec<Polyline>> {
    let (v, _) = convex_polygon(path)?;
    if v.len() != 4
        || (0..4).any(|i| {
            let e = sub(v[(i + 1) % 4], v[i]);
            e.x.abs() > 1e-8 && e.y.abs() > 1e-8
        })
    {
        return Err(Error::Unsupported(
            "Phase 1 pockets require axis-aligned rectangles".into(),
        ));
    }
    let x0 = v.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) + radius;
    let x1 = v.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) - radius;
    let y0 = v.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) + radius;
    let y1 = v.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) - radius;
    if x0 >= x1 || y0 >= y1 {
        return Err(Error::Invalid("tool does not fit pocket".into()));
    }
    let count = ((y1 - y0) / step).ceil();
    if count > 100000.0 {
        return Err(Error::Invalid("too many pocket rows".into()));
    }
    let mut raster = vec![Point { x: x0, y: y0 }];
    for i in 0..=count as usize {
        let y = (y0 + i as f64 * step).min(y1);
        let (start, end) = if i % 2 == 0 { (x0, x1) } else { (x1, x0) };
        raster.extend([Point { x: start, y }, Point { x: end, y }]);
    }
    // Finish the perimeter after the raster to clear the entire rectangular floor.
    Ok(vec![
        raster,
        vec![
            Point { x: x0, y: y0 },
            Point { x: x1, y: y0 },
            Point { x: x1, y: y1 },
            Point { x: x0, y: y1 },
            Point { x: x0, y: y0 },
        ],
    ])
}
