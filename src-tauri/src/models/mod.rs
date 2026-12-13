use crate::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControllerDialect {
    #[serde(rename = "grbl_1_1")]
    Grbl1_1,
    #[serde(rename = "grblhal")]
    GrblHal,
    #[serde(rename = "fluidnc")]
    FluidNc,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    Mm,
    Inch,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OriginCorner {
    FrontLeft,
    FrontRight,
    RearLeft,
    RearRight,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum SlaveAxis {
    Y2,
    A,
    B,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum SquaringMode {
    FirmwareAuto,
    DualSwitchManual,
    Disabled,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DualYSquaringConfig {
    pub has_dual_y: bool,
    pub slave_axis_letter: SlaveAxis,
    pub squaring_mode: SquaringMode,
    pub y1_pulloff_mm: f64,
    pub y2_pulloff_mm: f64,
    pub squaring_feed_rate: f64,
    /// Explicit acknowledgement that independent switches and firmware calibration
    /// match this profile. Never infer firmware motor settings from a dialect alone.
    pub firmware_calibration_verified: bool,
    /// Required for per-axis $HY/$HA/$HB routines on independently homable axes.
    pub independent_axis_homing_verified: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MachineOptions {
    pub laser_module: String,
    pub laser_enabled: bool,
    pub spindle_enabled: bool,
    pub has_z_axis: bool,
    pub estop_connected: bool,
    pub estop_contact: EstopContact,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum EstopContact {
    NO,
    NC,
}
impl Default for MachineOptions {
    fn default() -> Self {
        Self {
            laser_module: String::new(),
            laser_enabled: true,
            spindle_enabled: true,
            has_z_axis: true,
            estop_connected: false,
            estop_contact: EstopContact::NC,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MachineProfile {
    pub name: String,
    pub x_max: f64,
    pub y_max: f64,
    pub z_min: f64,
    pub z_max: f64,
    pub units: Units,
    pub origin_corner: OriginCorner,
    pub max_feed_rate: f64,
    pub max_rapid_rate: f64,
    pub max_spindle_rpm: u32,
    pub dialect: ControllerDialect,
    pub dual_y: DualYSquaringConfig,
    #[serde(default)]
    pub machine_options: MachineOptions,
}
impl MachineProfile {
    pub fn validate(&self) -> Result<()> {
        if self.machine_options.laser_module.len() > 96 {
            return Err(Error::Invalid("laser module identifier is too long".into()));
        }
        for (name, v) in [
            ("x_max", self.x_max),
            ("y_max", self.y_max),
            ("max_feed_rate", self.max_feed_rate),
            ("max_rapid_rate", self.max_rapid_rate),
        ] {
            positive(name, v)?;
        }
        if !self.z_min.is_finite()
            || !self.z_max.is_finite()
            || self.z_min > 0.0
            || self.z_max < 0.0
            || (self.z_min >= self.z_max
                && (self.machine_options.has_z_axis || self.z_min != 0.0 || self.z_max != 0.0))
            || self.max_spindle_rpm == 0
        {
            return Err(Error::Invalid("invalid Z range or spindle limit".into()));
        }
        let d = &self.dual_y;
        positive("squaring feed", d.squaring_feed_rate)?;
        for v in [d.y1_pulloff_mm, d.y2_pulloff_mm] {
            if !v.is_finite() || v < 0.0 || v > self.y_max {
                return Err(Error::Invalid("invalid Y pull-off".into()));
            }
        }
        if d.squaring_feed_rate > self.max_feed_rate {
            return Err(Error::Invalid("squaring feed exceeds limit".into()));
        }
        Ok(())
    }
    /// Physical machine coordinates, millimetres, independent of display units.
    pub fn check(&self, x: f64, y: f64, z: f64) -> Result<()> {
        for (axis, value, min, max) in [
            ("X", x, 0.0, self.x_max),
            ("Y", y, 0.0, self.y_max),
            ("Z", z, self.z_min, self.z_max),
        ] {
            if !value.is_finite() || value < min || value > max {
                return Err(Error::SoftLimitExceeded {
                    axis,
                    value,
                    min,
                    max,
                });
            }
        }
        Ok(())
    }
    pub fn feed(&self, value: f64) -> Result<()> {
        positive("feed", value)?;
        if value > self.max_feed_rate {
            return Err(Error::Invalid("feed exceeds profile limit".into()));
        }
        Ok(())
    }
}
pub(crate) fn positive(name: &str, v: f64) -> Result<()> {
    if !v.is_finite() || v <= 0.0 {
        Err(Error::Invalid(format!(
            "{name} must be finite and positive"
        )))
    } else {
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
pub type Polyline = Vec<Point>;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum LaserKind {
    Cut,
    Engrave,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum LaserPowerMode {
    Dynamic,
    Constant,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum KerfOffset {
    Inside,
    Outside,
    OnLine,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum CncKind {
    Contour { offset: KerfOffset },
    Profile { offset: KerfOffset },
    Pocket { stepover: f64 },
    Drill,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum OperationLayer {
    Laser {
        kind: LaserKind,
        power_percent: f64,
        speed: f64,
        passes: u32,
        z_focus_offset: f64,
        power_mode: LaserPowerMode,
    },
    Cnc {
        kind: CncKind,
        speed: f64,
        safe_z: f64,
        plunge_feed_rate: f64,
        z_step_down: f64,
        target_z_depth: f64,
        spindle_rpm: u32,
        tool_diameter: f64,
    },
}
