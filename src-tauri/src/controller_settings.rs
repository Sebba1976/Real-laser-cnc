//! Readback of firmware configuration. No guessed wiring or silent firmware writes.
use crate::{models::*, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ControllerSettings {
    pub values: BTreeMap<String, String>,
    pub firmware: Vec<String>,
    pub warnings: Vec<String>,
}
impl ControllerSettings {
    pub fn absorb(&mut self, line: &str) {
        if let Some((key, value)) = line.strip_prefix('$').and_then(|v| v.split_once('=')) {
            if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) {
                self.values.insert(key.into(), value.trim().into());
            }
        } else if line.starts_with('[') || line.starts_with("Grbl") {
            self.firmware.push(line.into());
        }
    }
    pub fn number(&self, key: &str) -> Option<f64> {
        self.values
            .get(key)?
            .split_whitespace()
            .next()?
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
    }
    pub fn verify_laser_scale(&self) -> Result<()> {
        if self.number("13") != Some(0.0)
            || self.number("30") != Some(1000.0)
            || self.number("31") != Some(0.0)
        {
            return Err(Error::Invalid("laser assist requires verified controller $13=0 (mm), $30=1000 and $31=0; configure output scaling with the controller tool first".into()));
        }
        Ok(())
    }
    pub fn suggested_profile(&self, current: &MachineProfile) -> Result<MachineProfile> {
        let mut p = current.clone();
        for (key, target) in [("130", &mut p.x_max), ("131", &mut p.y_max)] {
            if let Some(n) = self.number(key).filter(|n| *n > 0.0) {
                *target = n;
            }
        }
        let feeds: Vec<f64> = ["110", "111", "112"]
            .iter()
            .filter_map(|key| self.number(key))
            .filter(|n| *n > 0.0)
            .collect();
        if let Some(n) = feeds.into_iter().reduce(f64::min) {
            p.max_feed_rate = n;
            p.max_rapid_rate = n;
        }
        if let Some(n) = self
            .number("30")
            .filter(|n| *n >= 1.0 && *n <= u32::MAX as f64)
        {
            p.max_spindle_rpm = n as u32;
        }
        let identity = self.firmware.join(" ").to_lowercase();
        if identity.contains("grblhal") {
            p.dialect = ControllerDialect::GrblHal;
        } else if identity.contains("fluidnc") {
            p.dialect = ControllerDialect::FluidNc;
        } else if identity.contains("1.1") {
            p.dialect = ControllerDialect::Grbl1_1;
        }
        if self.number("32") == Some(1.0) {
            p.machine_options.laser_enabled = true;
        }
        if self.number("13") == Some(1.0) {
            return Err(Error::Unsupported("controller reports inches ($13=1); configure millimetre reporting before importing into the mm machine profile".into()));
        }
        // Travel size does not reveal a coordinate origin, installed Z, tool routing,
        // independent Y motor switches or E-stop wiring. Preserve these local choices.
        p.dual_y.squaring_feed_rate = p.dual_y.squaring_feed_rate.min(p.max_feed_rate);
        p.dual_y.firmware_calibration_verified = false;
        p.dual_y.independent_axis_homing_verified = false;
        if p.dialect == ControllerDialect::Grbl1_1 {
            p.dual_y.squaring_mode = SquaringMode::Disabled;
        }
        p.validate()?;
        Ok(p)
    }
}
