//! Portable laser recipes. Presets store validated parameters, never raw G-code.
//! Applying copies a recipe; editing a library never silently updates live jobs.
use crate::{cam, models::*, workspace::VectorLayer, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_LIBRARY_BYTES: usize = 1024 * 1024;
pub const MAX_PRESETS: usize = 256;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaserMode {
    Laser,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaserRecipe {
    pub mode: LaserMode,
    pub kind: LaserKind,
    pub power_percent: f64,
    pub speed: f64,
    pub passes: u32,
    pub z_focus_offset: f64,
    pub power_mode: LaserPowerMode,
}
impl LaserRecipe {
    pub fn validate(&self) -> Result<()> {
        positive("laser speed", self.speed)?;
        if !self.power_percent.is_finite()
            || !(0.0..=100.0).contains(&self.power_percent)
            || !(1..=10000).contains(&self.passes)
            || !self.z_focus_offset.is_finite()
        {
            return Err(Error::Invalid(
                "invalid laser recipe power, passes or focus".into(),
            ));
        }
        Ok(())
    }
    pub fn operation(&self) -> OperationLayer {
        OperationLayer::Laser {
            kind: self.kind,
            power_percent: self.power_percent,
            speed: self.speed,
            passes: self.passes,
            z_focus_offset: self.z_focus_offset,
            power_mode: self.power_mode,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MachineScope {
    #[serde(default)]
    pub laser_module: String,
    pub name: String,
    pub dialect: ControllerDialect,
    pub x_max: f64,
    pub y_max: f64,
    pub z_min: f64,
    pub z_max: f64,
    pub max_feed_rate: f64,
    pub has_z_axis: bool,
}
impl MachineScope {
    pub fn from_profile(p: &MachineProfile) -> Self {
        Self {
            laser_module: p.machine_options.laser_module.clone(),
            name: p.name.clone(),
            dialect: p.dialect,
            x_max: p.x_max,
            y_max: p.y_max,
            z_min: p.z_min,
            z_max: p.z_max,
            max_feed_rate: p.max_feed_rate,
            has_z_axis: p.machine_options.has_z_axis,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaserPreset {
    pub id: String,
    pub name: String,
    pub material: String,
    pub thickness_mm: Option<f64>,
    pub notes: String,
    pub color: String,
    pub machine_scope: Option<MachineScope>,
    pub operation: LaserRecipe,
}
impl LaserPreset {
    pub fn validate(&self) -> Result<()> {
        if self.id.is_empty()
            || self.id.len() > 96
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || self.name.trim().is_empty()
            || self.name.len() > 120
            || self.material.len() > 120
            || self.notes.len() > 4000
        {
            return Err(Error::Invalid(
                "invalid laser preset identifier or text length".into(),
            ));
        }
        if self.color.len() != 7
            || !self.color.starts_with('#')
            || !self.color[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Error::Invalid("preset color must be #RRGGBB".into()));
        }
        if self
            .thickness_mm
            .is_some_and(|n| !n.is_finite() || n <= 0.0)
        {
            return Err(Error::Invalid(
                "material thickness must be positive, or omitted for surface work".into(),
            ));
        }
        if let Some(scope) = &self.machine_scope {
            if scope.name.is_empty()
                || scope.name.len() > 512
                || [scope.x_max, scope.y_max, scope.max_feed_rate]
                    .iter()
                    .any(|n| !n.is_finite() || *n <= 0.0)
                || !scope.z_min.is_finite()
                || !scope.z_max.is_finite()
                || scope.z_min > 0.0
                || scope.z_max < 0.0
                || (scope.z_min >= scope.z_max
                    && (scope.has_z_axis || scope.z_min != 0.0 || scope.z_max != 0.0))
            {
                return Err(Error::Invalid(
                    "invalid machine binding in laser preset".into(),
                ));
            }
        }
        self.operation.validate()
    }
    pub fn apply(&self, profile: &MachineProfile, layer: &VectorLayer) -> Result<VectorLayer> {
        self.validate()?;
        profile.validate()?;
        if self
            .machine_scope
            .as_ref()
            .is_some_and(|scope| *scope != MachineScope::from_profile(profile))
        {
            return Err(Error::Invalid("preset belongs to another machine/profile; review it and save a new copy for this machine".into()));
        }
        if !profile.machine_options.laser_enabled {
            return Err(Error::Invalid(
                "laser is not enabled in machine settings".into(),
            ));
        }
        profile.feed(self.operation.speed)?;
        profile.check(0.0, 0.0, self.operation.z_focus_offset)?;
        if !profile.machine_options.has_z_axis && self.operation.z_focus_offset != 0.0 {
            return Err(Error::Invalid(
                "XY-only laser presets require Focus Z = 0".into(),
            ));
        }
        let mut next = layer.clone();
        next.operation = self.operation.operation();
        next.color = self.color.to_lowercase();
        if !next.paths.is_empty() {
            cam::generate(profile, &next.paths, &next.operation)?;
        }
        Ok(next)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetLibrary {
    pub schema_version: u32,
    pub presets: Vec<LaserPreset>,
}
impl Default for PresetLibrary {
    fn default() -> Self {
        Self {
            schema_version: 1,
            presets: Vec::new(),
        }
    }
}
impl PresetLibrary {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_LIBRARY_BYTES {
            return Err(Error::Invalid("laser library exceeds 1 MiB".into()));
        }
        let library: Self = serde_json::from_slice(bytes).map_err(|e| {
            Error::Invalid(format!(
                "invalid laser library JSON (LightBurn .clb files are not supported): {e}"
            ))
        })?;
        library.validate()?;
        Ok(library)
    }
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != 1 || self.presets.len() > MAX_PRESETS {
            return Err(Error::Invalid(
                "unsupported laser library version or more than 256 presets".into(),
            ));
        }
        let mut ids = HashSet::new();
        for preset in &self.presets {
            preset.validate()?;
            if !ids.insert(&preset.id) {
                return Err(Error::Invalid("duplicate laser preset identifier".into()));
            }
        }
        Ok(())
    }
    pub fn upsert(&mut self, preset: LaserPreset) -> Result<()> {
        preset.validate()?;
        if preset.id.starts_with("builtin-") {
            return Err(Error::Invalid(
                "example templates are read-only; save a new copy".into(),
            ));
        }
        let mut next = self.clone();
        if let Some(old) = next.presets.iter_mut().find(|p| p.id == preset.id) {
            *old = preset;
        } else {
            next.presets.push(preset);
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn merged(&self, incoming: Self) -> Result<Self> {
        incoming.validate()?;
        let mut next = self.clone();
        for preset in incoming.presets {
            next.upsert(preset)?;
        }
        Ok(next)
    }
    pub fn to_json(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| Error::Invalid(e.to_string()))?;
        if bytes.len() > MAX_LIBRARY_BYTES {
            return Err(Error::Invalid("laser library exceeds 1 MiB".into()));
        }
        Ok(bytes)
    }
}
pub fn examples() -> Result<PresetLibrary> {
    PresetLibrary::parse(include_bytes!("../../configs/laser-presets.json"))
}
