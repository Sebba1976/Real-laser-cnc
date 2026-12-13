//! File geometry and preview generation. No UI or filesystem dependencies.
use crate::{cam, models::*, Error, Result};
use serde::{Deserialize, Serialize};
mod import;
pub use import::import_vectors;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VectorLayer {
    pub id: String,
    pub name: String,
    pub color: String,
    pub enabled: bool,
    pub paths: Vec<Polyline>,
    pub operation: OperationLayer,
}
pub fn default_operation() -> OperationLayer {
    OperationLayer::Laser {
        kind: LaserKind::Cut,
        power_percent: 25.0,
        speed: 1000.0,
        passes: 1,
        z_focus_offset: 0.0,
        power_mode: LaserPowerMode::Dynamic,
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct ToolpathMove {
    pub layer_id: String,
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub rapid: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct JobPreview {
    pub gcode: String,
    pub moves: Vec<ToolpathMove>,
    pub line_count: usize,
    pub estimated_seconds: f64,
    pub z_bounds: [f64; 2],
    pub modes: Vec<String>,
    pub soft_limits_validated: bool,
}
pub fn generate_job(
    profile: &MachineProfile,
    layers: &[VectorLayer],
) -> Result<(JobPreview, Vec<cam::ValidatedProgram>)> {
    if layers.len() > 128
        || layers
            .iter()
            .flat_map(|l| &l.paths)
            .map(Vec::len)
            .sum::<usize>()
            > 200000
    {
        return Err(Error::Invalid(
            "job exceeds 128 layers or 200,000 vector points".into(),
        ));
    }
    let mut programs = Vec::new();
    let mut moves = Vec::new();
    let mut gcode = String::new();
    // XY-only programs deliberately contain no Z words. Their preview plane is
    // zero, without inventing a physical axis or changing the emitted commands.
    let mut known: [Option<f64>; 3] = [
        None,
        None,
        (!profile.machine_options.has_z_axis).then_some(0.0),
    ];
    let mut estimated_seconds = 0.0;
    let mut z_min = if profile.machine_options.has_z_axis {
        f64::INFINITY
    } else {
        0.0
    };
    let mut z_max = if profile.machine_options.has_z_axis {
        f64::NEG_INFINITY
    } else {
        0.0
    };
    let mut modes = Vec::new();
    let mut feed = profile.max_feed_rate;
    for layer in layers.iter().filter(|l| l.enabled) {
        if layer.paths.is_empty() {
            return Err(Error::Invalid(format!("{} has no geometry", layer.name)));
        }
        let program = cam::generate(profile, &layer.paths, &layer.operation)?;
        if programs
            .iter()
            .map(|p: &cam::ValidatedProgram| p.lines.len())
            .sum::<usize>()
            + program.lines.len()
            > 200000
        {
            return Err(Error::Invalid("job exceeds 200,000 commands".into()));
        }
        let mode = match layer.operation {
            OperationLayer::Laser { .. } => "LASER",
            OperationLayer::Cnc { .. } => "CNC SPINDLE",
        }
        .to_string();
        if !modes.contains(&mode) {
            modes.push(mode);
        }
        // Preview is derived from the validated wire coordinates, including offsets
        // and depth passes. No independent frontend CAM implementation.
        for line in program.lines() {
            if !line.starts_with("G53 ") {
                continue;
            }
            let previous = match known {
                [Some(x), Some(y), Some(z)] => Some([x, y, z]),
                _ => None,
            };
            for (i, key) in ['X', 'Y', 'Z'].iter().enumerate() {
                if let Some(v) = line
                    .split_whitespace()
                    .find_map(|s| s.strip_prefix(*key).and_then(|s| s.parse::<f64>().ok()))
                {
                    known[i] = Some(v);
                    if i == 2 {
                        z_min = z_min.min(v);
                        z_max = z_max.max(v);
                    }
                }
            }
            if let Some(f) = line
                .split_whitespace()
                .find_map(|s| s.strip_prefix('F').and_then(|s| s.parse::<f64>().ok()))
            {
                feed = f;
            }
            if let (Some(from), [Some(x), Some(y), Some(z)]) = (previous, known) {
                let next = [x, y, z];
                let rapid = line.contains(" G0 ");
                let distance = from
                    .iter()
                    .zip(next)
                    .map(|(a, b)| (b - a).powi(2))
                    .sum::<f64>()
                    .sqrt();
                estimated_seconds +=
                    distance / if rapid { profile.max_rapid_rate } else { feed } * 60.0;
                moves.push(ToolpathMove {
                    layer_id: layer.id.clone(),
                    from,
                    to: next,
                    rapid,
                });
            }
        }
        // M2 ends a program in real controllers. Keep it only at the end of the
        // complete job, otherwise later layers would be skipped/reset by firmware.
        for line in program.lines().iter().filter(|s| s.as_str() != "M2") {
            gcode.push_str(line);
            gcode.push('\n');
        }
        programs.push(program);
    }
    if programs.is_empty() {
        return Err(Error::Invalid("enable at least one layer".into()));
    }
    gcode.push_str("M2\n");
    let line_count = gcode.lines().filter(|l| !l.starts_with(';')).count();
    Ok((
        JobPreview {
            gcode,
            moves,
            line_count,
            estimated_seconds,
            z_bounds: [z_min, z_max],
            modes,
            soft_limits_validated: true,
        },
        programs,
    ))
}

/// One validated job with a single M2, created from individually validated layers.
pub fn combine_job(
    profile: &MachineProfile,
    layers: &[VectorLayer],
) -> Result<cam::ValidatedProgram> {
    let (_, programs) = generate_job(profile, layers)?;
    let mut lines = Vec::new();
    for p in programs {
        lines.extend(p.lines.into_iter().filter(|s| s != "M2"));
    }
    lines.push("M2".into());
    Ok(cam::ValidatedProgram {
        lines,
        profile_json: serde_json::to_string(profile).map_err(|e| Error::Invalid(e.to_string()))?,
    })
}
