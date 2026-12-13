//! UI-independent CAM engine. All internal distances and feeds use millimetres.
pub mod cam;
pub mod controller_settings;
pub mod homing;
pub mod laser_presets;
pub mod machine;
pub mod models;
pub mod protocols;
pub mod starter_catalog;
pub mod transport;
pub mod update_policy;
pub mod workspace;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("soft limit exceeded: {axis}={value} outside [{min}, {max}]")]
    SoftLimitExceeded {
        axis: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("unsupported configuration: {0}")]
    Unsupported(String),
    #[error("controller: {0}")]
    Controller(String),
    #[error("stream interrupted by reset")]
    Interrupted,
    #[error("transport: {0}")]
    Transport(String),
    #[error("controller response timed out")]
    Timeout,
}
pub type Result<T> = std::result::Result<T, Error>;
