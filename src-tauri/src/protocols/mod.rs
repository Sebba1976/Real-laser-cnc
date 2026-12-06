use crate::models::SlaveAxis;
use crate::{models::ControllerDialect, Error, Result};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct LimitSwitches {
    pub x: Option<bool>,
    pub y1: Option<bool>,
    pub y2: Option<bool>,
    pub z: Option<bool>,
}
impl LimitSwitches {
    pub fn any_triggered(&self) -> bool {
        [self.x, self.y1, self.y2, self.z]
            .into_iter()
            .any(|v| v == Some(true))
    }
}
/// Standard GRBL Pn is present only when inputs are asserted. Motor Y2 is
/// unknown unless independently mapped to a reported A/B input. Lim is the
/// simulator's explicit four-input extension, never inferred on real hardware.
pub fn parse_limit_switches(line: &str, slave: SlaveAxis) -> Result<LimitSwitches> {
    let fields = line.trim().trim_start_matches('<').trim_end_matches('>');
    if let Some(bits) = fields.split('|').find_map(|s| s.strip_prefix("Lim:")) {
        if bits.len() != 4 || !bits.bytes().all(|v| v == b'0' || v == b'1') {
            return Err(Error::Invalid("invalid limit telemetry".into()));
        }
        let b = bits.as_bytes();
        return Ok(LimitSwitches {
            x: Some(b[0] == b'1'),
            y1: Some(b[1] == b'1'),
            y2: Some(b[2] == b'1'),
            z: Some(b[3] == b'1'),
        });
    }
    let Some(pins) = fields.split('|').find_map(|s| s.strip_prefix("Pn:")) else {
        return Ok(LimitSwitches::default());
    };
    Ok(LimitSwitches {
        x: Some(pins.contains('X')),
        y1: Some(pins.contains('Y')),
        z: Some(pins.contains('Z')),
        y2: match slave {
            SlaveAxis::A => pins.contains('A').then_some(true),
            SlaveAxis::B => pins.contains('B').then_some(true),
            SlaveAxis::Y2 => None,
        },
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusReport {
    pub state: String,
    /// Controller axis ordering XYZ[A[B[C]]], not motor Y1/Y2 ordering.
    pub machine_position: Option<Vec<f64>>,
    pub work_position: Option<Vec<f64>>,
    pub work_offset: Option<Vec<f64>>,
}
pub trait ControllerProtocol: Send + Sync {
    fn dialect(&self) -> ControllerDialect;
    fn home(&self) -> &'static str {
        "$H"
    }
    fn unlock(&self) -> &'static str {
        "$X"
    }
    fn settings(&self) -> &'static str {
        "$$"
    }
    fn laser_mode(&self, laser: bool) -> &'static str {
        if laser {
            "$32=1"
        } else {
            "$32=0"
        }
    }
    fn probe_z(&self, travel: f64, feed: f64) -> Result<String> {
        if !travel.is_finite() || travel >= 0.0 {
            return Err(Error::Invalid("probe travel must be negative".into()));
        }
        crate::models::positive("probe feed", feed)?;
        Ok(format!("G38.2 Z{travel:.4} F{feed:.4}"))
    }
    fn parse_status(&self, line: &str) -> Result<StatusReport> {
        parse_status(line)
    }
}
pub struct Grbl11;
pub struct GrblHal;
pub struct FluidNc;
impl ControllerProtocol for Grbl11 {
    fn dialect(&self) -> ControllerDialect {
        ControllerDialect::Grbl1_1
    }
}
impl ControllerProtocol for GrblHal {
    fn dialect(&self) -> ControllerDialect {
        ControllerDialect::GrblHal
    }
}
impl ControllerProtocol for FluidNc {
    fn dialect(&self) -> ControllerDialect {
        ControllerDialect::FluidNc
    }
}
pub fn protocol(dialect: ControllerDialect) -> Box<dyn ControllerProtocol> {
    match dialect {
        ControllerDialect::Grbl1_1 => Box::new(Grbl11),
        ControllerDialect::GrblHal => Box::new(GrblHal),
        ControllerDialect::FluidNc => Box::new(FluidNc),
    }
}
pub fn parse_status(line: &str) -> Result<StatusReport> {
    let content = line
        .trim()
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .ok_or_else(|| Error::Invalid("malformed status frame".into()))?;
    let mut fields = content.split('|');
    let state = fields.next().unwrap_or("");
    if state.is_empty() {
        return Err(Error::Invalid("missing controller state".into()));
    }
    let mut result = StatusReport {
        state: state.into(),
        machine_position: None,
        work_position: None,
        work_offset: None,
    };
    for field in fields {
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        let dest = match key {
            "MPos" => &mut result.machine_position,
            "WPos" => &mut result.work_position,
            "WCO" => &mut result.work_offset,
            _ => continue,
        };
        let coords: Vec<f64> = value
            .split(',')
            .map(str::parse)
            .collect::<std::result::Result<_, _>>()
            .map_err(|_| Error::Invalid("invalid status coordinate".into()))?;
        if !(3..=6).contains(&coords.len())
            || coords.iter().any(|v| !v.is_finite())
            || dest.is_some()
        {
            return Err(Error::Invalid(
                "invalid status axis count/coordinate".into(),
            ));
        }
        *dest = Some(coords);
    }
    let lengths: Vec<usize> = [
        &result.machine_position,
        &result.work_position,
        &result.work_offset,
    ]
    .into_iter()
    .filter_map(|v| v.as_ref().map(Vec::len))
    .collect();
    if lengths.windows(2).any(|p| p[0] != p[1]) {
        return Err(Error::Invalid("status axis mismatch".into()));
    }
    match (
        &result.machine_position,
        &result.work_position,
        &result.work_offset,
    ) {
        (Some(m), None, Some(offset)) => {
            result.work_position = Some(m.iter().zip(offset).map(|(m, o)| m - o).collect())
        }
        (None, Some(w), Some(offset)) => {
            result.machine_position = Some(w.iter().zip(offset).map(|(w, o)| w + o).collect())
        }
        _ => {}
    }
    if [
        &result.machine_position,
        &result.work_position,
        &result.work_offset,
    ]
    .into_iter()
    .flatten()
    .flatten()
    .any(|v| !v.is_finite())
    {
        return Err(Error::Invalid(
            "non-finite derived status coordinate".into(),
        ));
    }
    Ok(result)
}
