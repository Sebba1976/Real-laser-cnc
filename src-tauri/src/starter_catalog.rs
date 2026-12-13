//! Sourced starter configurations. Selection proposes local settings only;
//! calibration acknowledgements and physical wiring are never inferred.
use crate::{
    laser_presets::{LaserMode, LaserPreset, LaserRecipe, MachineScope},
    models::*,
    Error, Result,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MachineStarter {
    pub id: String,
    pub name: String,
    pub source_url: String,
    pub notes: String,
    pub adjustments: Vec<String>,
    pub dialect: ControllerDialect,
    pub laser: bool,
    pub spindle: bool,
    pub z_axis: bool,
    pub dual_y: bool,
    pub squaring: SquaringMode,
    pub x_mm: Option<f64>,
    pub y_mm: Option<f64>,
    pub z_travel_mm: Option<f64>,
    pub max_feed: Option<f64>,
    pub spindle_rpm: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LaserModule {
    pub id: String,
    pub name: String,
    pub optical_watts: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaterialStarter {
    pub id: String,
    pub name: String,
    pub module_id: String,
    pub material: String,
    pub thickness_mm: Option<f64>,
    pub speed: f64,
    pub power_percent: f64,
    pub passes: u32,
    pub kind: LaserKind,
    pub power_mode: LaserPowerMode,
    pub source_url: String,
    pub notes: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StarterCatalog {
    pub reviewed: String,
    pub machines: Vec<MachineStarter>,
    pub modules: Vec<LaserModule>,
    pub materials: Vec<MaterialStarter>,
}
pub fn catalog() -> Result<StarterCatalog> {
    serde_json::from_slice(include_bytes!("../../configs/starter-catalog.json"))
        .map_err(|e| Error::Invalid(e.to_string()))
}
pub fn machine_profile(id: &str, current: &MachineProfile) -> Result<MachineProfile> {
    current.validate()?;
    let c = catalog()?;
    let starter = c
        .machines
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| Error::Invalid("unknown machine starter".into()))?;
    let mut p = current.clone();
    p.name = starter.name.clone();
    p.dialect = starter.dialect;
    if let Some(x) = starter.x_mm {
        p.x_max = x;
    }
    if let Some(y) = starter.y_mm {
        p.y_max = y;
    }
    if let Some(z) = starter.z_travel_mm {
        p.z_min = -z;
        p.z_max = 0.0;
    }
    if !starter.z_axis {
        p.z_min = 0.0;
        p.z_max = 0.0;
    } else if p.z_min == p.z_max {
        p.z_min = -1.0;
        p.z_max = 0.0;
    }
    if let Some(feed) = starter.max_feed {
        p.max_feed_rate = feed;
        p.max_rapid_rate = feed;
    }
    if let Some(rpm) = starter.spindle_rpm {
        p.max_spindle_rpm = rpm;
    }
    p.units = Units::Mm;
    p.origin_corner = OriginCorner::FrontLeft;
    p.machine_options = MachineOptions {
        laser_module: String::new(),
        laser_enabled: starter.laser,
        spindle_enabled: starter.spindle,
        has_z_axis: starter.z_axis,
        estop_connected: false,
        estop_contact: EstopContact::NC,
    };
    p.dual_y.has_dual_y = starter.dual_y;
    p.dual_y.squaring_mode = starter.squaring;
    p.dual_y.slave_axis_letter = SlaveAxis::Y2;
    p.dual_y.y1_pulloff_mm = 0.0;
    p.dual_y.y2_pulloff_mm = 0.0;
    p.dual_y.squaring_feed_rate = p.max_feed_rate.min(150.0);
    p.dual_y.firmware_calibration_verified = false;
    p.dual_y.independent_axis_homing_verified = false;
    p.validate()?;
    Ok(p)
}
pub fn material_preset(id: &str, profile: &MachineProfile, focus_z: f64) -> Result<LaserPreset> {
    let c = catalog()?;
    let starter = c
        .materials
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| Error::Invalid("unknown material starter".into()))?;
    if !starter.module_id.is_empty() && profile.machine_options.laser_module != starter.module_id {
        return Err(Error::Invalid("select the matching installed laser module in Machine Setup before using this manufacturer recipe".into()));
    }
    let module = c
        .modules
        .iter()
        .find(|m| m.id == starter.module_id)
        .map(|m| m.name.as_str())
        .unwrap_or("Generic diode test; identify your optical module");
    let preset=LaserPreset{id:format!("starter-{}",starter.id),name:starter.name.clone(),material:starter.material.clone(),thickness_mm:starter.thickness_mm,color:if matches!(starter.kind,LaserKind::Cut){"#f87171"}else{"#38bdf8"}.into(),machine_scope:Some(MachineScope::from_profile(profile)),
        notes:format!("Sourced starting point, not calibrated on your machine. Module: {}. Source: {} (reviewed {}). {} Verify material, focus, extraction/air arrangement and controller $30=1000/$31=0. Test on an offcut before a job.",module,starter.source_url,c.reviewed,starter.notes),
        operation:LaserRecipe{mode:LaserMode::Laser,kind:starter.kind,power_percent:starter.power_percent,speed:starter.speed,passes:starter.passes,z_focus_offset:focus_z,power_mode:starter.power_mode}};
    // Reuse the exact same installed-tool, feed and focus checks as saved presets.
    let empty = crate::workspace::VectorLayer {
        id: "starter".into(),
        name: String::new(),
        color: preset.color.clone(),
        enabled: false,
        paths: vec![],
        operation: preset.operation.operation(),
    };
    preset.apply(profile, &empty)?;
    Ok(preset)
}
