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
        let mut previous: Option<[f64; 3]> = None;
        // Preview is derived from the validated wire coordinates, including offsets
        // and depth passes. No independent frontend CAM implementation.
        for line in program.lines() {
            if !line.starts_with("G53 ") {
                continue;
            }
            let mut next = previous.unwrap_or([0.0; 3]);
            for (i, key) in ['X', 'Y', 'Z'].iter().enumerate() {
                if let Some(v) = line
                    .split_whitespace()
                    .find_map(|s| s.strip_prefix(*key).and_then(|s| s.parse::<f64>().ok()))
                {
                    next[i] = v;
                }
            }
            if let Some(from) = previous {
                moves.push(ToolpathMove {
                    layer_id: layer.id.clone(),
                    from,
                    to: next,
                    rapid: line.contains(" G0 "),
                });
            }
            previous = Some(next);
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
