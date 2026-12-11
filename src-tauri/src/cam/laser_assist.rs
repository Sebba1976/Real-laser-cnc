//! Bounded low-power framing. Geometry and serialized coordinates are validated
//! before any output is enabled. Laser output is off between separate outlines.
use super::{move_to, ValidatedProgram};
use crate::{models::*, workspace::VectorLayer, Error, Result};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameMode {
    Rectangle,
    Outlines,
}
#[derive(Clone, Debug, Deserialize)]
pub struct FrameItem {
    pub layer_id: String,
    pub path_index: usize,
}
#[derive(Clone, Debug, Deserialize)]
pub struct FrameRequest {
    pub selected_ids: Option<Vec<String>>,
    pub selected_items: Option<Vec<FrameItem>>,
    pub mode: FrameMode,
    pub power_percent: f64,
    pub feed: f64,
}
pub fn check_power(profile: &MachineProfile, power: f64) -> Result<u32> {
    if !profile.machine_options.laser_enabled {
        return Err(Error::Invalid(
            "enable laser in machine settings first".into(),
        ));
    }
    if !power.is_finite() || !(0.1..=5.0).contains(&power) {
        return Err(Error::Invalid(
            "alignment power must be 0.1–5%; even low power can burn or damage eyes".into(),
        ));
    }
    Ok((power * 10.0).round() as u32)
}
pub fn generate(
    profile: &MachineProfile,
    layers: &[VectorLayer],
    request: &FrameRequest,
    start: [f64; 3],
) -> Result<ValidatedProgram> {
    let power = check_power(profile, request.power_percent)?;
    profile.validate()?;
    profile.feed(request.feed)?;
    profile.check(start[0], start[1], start[2])?;
    if layers.len() > 128 {
        return Err(Error::Invalid("too many layers".into()));
    }
    if request.selected_ids.as_ref().is_some_and(|ids| {
        ids.is_empty() || ids.iter().any(|id| !layers.iter().any(|l| l.id == *id))
    }) {
        return Err(Error::Invalid(
            "select at least one existing item to frame".into(),
        ));
    }
    if request.selected_items.as_ref().is_some_and(|items| {
        items.is_empty()
            || items.iter().any(|item| {
                !layers
                    .iter()
                    .any(|l| l.enabled && l.id == item.layer_id && item.path_index < l.paths.len())
            })
    }) {
        return Err(Error::Invalid(
            "select existing items from enabled layers".into(),
        ));
    }
    let mut paths: Vec<Polyline> = layers
        .iter()
        .filter(|l| {
            l.enabled
                && request
                    .selected_ids
                    .as_ref()
                    .is_none_or(|ids| ids.contains(&l.id))
        })
        .flat_map(|l| {
            l.paths
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    request.selected_items.as_ref().is_none_or(|items| {
                        items
                            .iter()
                            .any(|item| item.layer_id == l.id && item.path_index == *index)
                    })
                })
                .map(|(_, p)| p.clone())
        })
        .collect();
    let count: usize = paths.iter().map(Vec::len).sum();
    if count == 0 || count > 200000 {
        return Err(Error::Invalid(
            "frame needs 1–200,000 points from enabled items".into(),
        ));
    }
    for p in paths.iter().flatten() {
        profile.check(p.x, p.y, start[2])?;
    }
    if matches!(request.mode, FrameMode::Rectangle) {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in paths.iter().flatten() {
            lo[0] = lo[0].min(p.x);
            lo[1] = lo[1].min(p.y);
            hi[0] = hi[0].max(p.x);
            hi[1] = hi[1].max(p.y);
        }
        paths = vec![vec![
            Point { x: lo[0], y: lo[1] },
            Point { x: hi[0], y: lo[1] },
            Point { x: hi[0], y: hi[1] },
            Point { x: lo[0], y: hi[1] },
            Point { x: lo[0], y: lo[1] },
        ]];
    }
    let mut lines = vec![
        "M5".into(),
        "G21 G90 G94 G17 G40 G49 G80".into(),
        "$32=1".into(),
    ];
    let mut previous = Point {
        x: start[0],
        y: start[1],
    };
    let mut seconds = 0.0;
    for path in paths.iter().filter(|p| !p.is_empty()) {
        lines.push("M5".into());
        // Feed-controlled positioning also bounds frame duration; never traverse
        // between outlines with the alignment beam on. No Z moves on XY machines.
        seconds += (path[0].x - previous.x).hypot(path[0].y - previous.y) / request.feed * 60.0;
        move_to(
            &mut lines,
            profile,
            "G1",
            path[0],
            start[2],
            Some(request.feed),
        )?;
        // Dynamic power limits emission to motion on GRBL-family laser firmware.
        // Stationary centering deliberately uses a separately bounded M3 pulse.
        lines.push(format!("M4 S{power}"));
        previous = path[0];
        for point in path.iter().skip(1) {
            seconds += (point.x - previous.x).hypot(point.y - previous.y) / request.feed * 60.0;
            move_to(
                &mut lines,
                profile,
                "G1",
                *point,
                start[2],
                Some(request.feed),
            )?;
            previous = *point;
        }
        lines.push("M5".into());
    }
    if !seconds.is_finite() || seconds > 120.0 {
        return Err(Error::Invalid(
            "frame exceeds 120 seconds; reduce scope or use an appropriate faster feed".into(),
        ));
    }
    Ok(ValidatedProgram {
        lines,
        profile_json: serde_json::to_string(profile).map_err(|e| Error::Invalid(e.to_string()))?,
    })
}
