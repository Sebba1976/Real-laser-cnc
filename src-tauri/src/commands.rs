//! Thin Tauri adapter. Geometry, validation and controller ownership live in core.
use hybrid_cam_core::laser_presets::{self, LaserPreset, MachineScope, PresetLibrary};
use hybrid_cam_core::{
    machine::{MachineEvent, MachineSession, MachineStatus},
    models::MachineProfile,
    transport::*,
    workspace::{self, JobPreview, VectorLayer},
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Default)]
pub struct AppState {
    pub(crate) session: Mutex<Option<Arc<MachineSession>>>,
    pub(crate) connection_lock: AsyncMutex<()>,
    library_lock: Mutex<()>,
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
#[tauri::command]
pub fn starter_catalog() -> Result<hybrid_cam_core::starter_catalog::StarterCatalog, String> {
    hybrid_cam_core::starter_catalog::catalog().map_err(error)
}
#[tauri::command]
pub fn profile_from_starter(
    state: State<'_, AppState>,
    id: String,
    profile: MachineProfile,
) -> Result<MachineProfile, String> {
    if state
        .session
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|s| s.status().connected)
    {
        return Err("Disconnect before changing the machine starter".into());
    }
    hybrid_cam_core::starter_catalog::machine_profile(&id, &profile).map_err(error)
}
#[tauri::command]
pub fn laser_preset_from_starter(
    id: String,
    profile: MachineProfile,
    focus_z: f64,
) -> Result<LaserPreset, String> {
    hybrid_cam_core::starter_catalog::material_preset(&id, &profile, focus_z).map_err(error)
}
fn session(state: &AppState) -> Result<Arc<MachineSession>, String> {
    state
        .session
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Connect a machine first".into())
}
pub async fn shutdown(state: &AppState) {
    let old = state.session.lock().unwrap().take();
    if let Some(old) = old {
        let _ = old.disconnect().await;
    }
}
#[derive(Serialize)]
pub struct SerialPort {
    name: String,
    kind: String,
}
#[tauri::command]
pub fn list_serial_ports() -> Result<Vec<SerialPort>, String> {
    #[cfg(feature = "serial")]
    {
        serialport::available_ports()
            .map(|ports| {
                ports
                    .into_iter()
                    .map(|p| SerialPort {
                        name: p.port_name,
                        kind: format!("{:?}", p.port_type),
                    })
                    .collect()
            })
            .map_err(error)
    }
    #[cfg(not(feature = "serial"))]
    {
        Ok(Vec::new())
    }
}
#[tauri::command]
pub fn default_profile() -> Result<MachineProfile, String> {
    serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).map_err(error)
}
#[tauri::command]
pub fn machine_status(state: State<'_, AppState>) -> MachineStatus {
    session(&state).map(|s| s.status()).unwrap_or_default()
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConnectionRequest {
    Simulator,
    Serial { port: String, baud: u32 },
    Websocket { url: String },
}
#[tauri::command]
pub async fn connect_machine(
    app: AppHandle,
    state: State<'_, AppState>,
    connection: ConnectionRequest,
    mut profile: MachineProfile,
) -> Result<MachineStatus, String> {
    let _guard = state.connection_lock.lock().await;
    let stale = {
        let mut current = state.session.lock().unwrap();
        if current.as_ref().is_some_and(|s| s.status().connected) {
            return Err("Disconnect before switching connections or profiles".into());
        }
        current.take()
    };
    if let Some(old) = stale {
        let _ = old.disconnect().await;
    }
    profile.validate().map_err(error)?;
    let (raw, label): (Arc<dyn MachineTransport>, String) = match connection {
        ConnectionRequest::Simulator => {
            // Only the virtual firmware is provisioned automatically. Never turn
            // a simulated calibration acknowledgement into a hardware profile flag.
            profile.dual_y.firmware_calibration_verified = true;
            profile.dual_y.independent_axis_homing_verified = true;
            (
                Arc::new(
                    VirtualControllerSimulator::new(
                        profile.clone(),
                        std::time::Duration::from_millis(35),
                    )
                    .map_err(error)?,
                ),
                "Simulator".into(),
            )
        }
        ConnectionRequest::Serial { port, baud } => {
            #[cfg(feature = "serial")]
            {
                let label = format!("Serial {port}");
                let transport =
                    tokio::task::spawn_blocking(move || SerialTransport::open(&port, baud))
                        .await
                        .map_err(error)?
                        .map_err(error)?;
                (Arc::new(transport), label)
            }
            #[cfg(not(feature = "serial"))]
            {
                let _ = (port, baud);
                return Err("Serial feature disabled".into());
            }
        }
        ConnectionRequest::Websocket { url } => {
            #[cfg(feature = "network")]
            {
                (
                    Arc::new(WebSocketTransport::connect(&url).await.map_err(error)?),
                    format!("WebSocket {url}"),
                )
            }
            #[cfg(not(feature = "network"))]
            {
                let _ = url;
                return Err("Network feature disabled".into());
            }
        }
    };
    let sink = Arc::new(move |event| match event {
        MachineEvent::Status(s) => {
            let _ = app.emit("machine-status", s);
        }
        MachineEvent::Console(line) => {
            let _ = app.emit("console-log", line);
        }
    });
    let connected = MachineSession::new(raw, profile, label, sink).map_err(error)?;
    let status = connected.status();
    *state.session.lock().unwrap() = Some(connected);
    Ok(status)
}
#[tauri::command]
pub async fn disconnect_machine(state: State<'_, AppState>) -> Result<(), String> {
    let _guard = state.connection_lock.lock().await;
    let old = state.session.lock().unwrap().take();
    if let Some(old) = old {
        old.disconnect().await.map_err(error)?;
    }
    Ok(())
}
#[tauri::command]
pub async fn home_square(state: State<'_, AppState>) -> Result<(), String> {
    session(&state)?.home().await.map_err(error)
}
#[tauri::command]
pub async fn read_controller_settings(
    state: State<'_, AppState>,
) -> Result<hybrid_cam_core::controller_settings::ControllerSettings, String> {
    session(&state)?.read_settings().await.map_err(error)
}
#[tauri::command]
pub fn profile_from_controller_settings(
    profile: MachineProfile,
    settings: hybrid_cam_core::controller_settings::ControllerSettings,
) -> Result<MachineProfile, String> {
    settings.suggested_profile(&profile).map_err(error)
}
#[tauri::command]
pub async fn laser_assist(
    state: State<'_, AppState>,
    layers: Vec<VectorLayer>,
    request: Option<hybrid_cam_core::cam::laser_assist::FrameRequest>,
    power_percent: f64,
    seconds: f64,
    acknowledged: bool,
) -> Result<(), String> {
    if !acknowledged {
        return Err(
            "Confirm laser output scale, guarded area and material before alignment".into(),
        );
    }
    session(&state)?
        .laser_assist(&layers, request.as_ref(), power_percent, seconds)
        .await
        .map_err(error)
}
#[tauri::command]
pub async fn jog_machine(
    state: State<'_, AppState>,
    axis: String,
    distance: f64,
    feed: f64,
) -> Result<(), String> {
    session(&state)?
        .jog(&axis, distance, feed)
        .await
        .map_err(error)
}
#[tauri::command]
pub async fn probe_z(state: State<'_, AppState>, travel: f64, feed: f64) -> Result<(), String> {
    session(&state)?.probe(travel, feed).await.map_err(error)
}
#[tauri::command]
pub async fn start_stream(
    state: State<'_, AppState>,
    layers: Vec<VectorLayer>,
) -> Result<(), String> {
    session(&state)?.run(&layers).await.map_err(error)
}
#[tauri::command]
pub async fn realtime_control(state: State<'_, AppState>, action: String) -> Result<(), String> {
    let s = session(&state)?;
    match action.as_str() {
        "estop" => s.emergency_stop().await,
        "hold" => s.realtime(RealtimeCommand::FeedHold).await,
        "resume" => s.realtime(RealtimeCommand::Resume).await,
        _ => return Err("Unknown real-time action".into()),
    }
    .map_err(error)
}
#[tauri::command]
pub async fn send_mdi(state: State<'_, AppState>, line: String) -> Result<(), String> {
    session(&state)?.mdi(&line).await.map_err(error)
}
#[tauri::command]
pub fn preview_job(
    profile: MachineProfile,
    layers: Vec<VectorLayer>,
) -> Result<JobPreview, String> {
    workspace::generate_job(&profile, &layers)
        .map(|(p, _)| p)
        .map_err(error)
}
#[tauri::command]
pub fn preflight_job(
    state: State<'_, AppState>,
    layers: Vec<VectorLayer>,
) -> Result<JobPreview, String> {
    session(&state)?.preflight(&layers).map_err(error)
}
#[tauri::command]
pub async fn set_simulator_limit(
    state: State<'_, AppState>,
    axis: String,
    triggered: bool,
) -> Result<(), String> {
    session(&state)?
        .set_simulated_limit(&axis, triggered)
        .await
        .map_err(error)
}
#[tauri::command]
pub fn parse_vectors(filename: String, content: String) -> Result<Vec<VectorLayer>, String> {
    workspace::import_vectors(&filename, &content).map_err(error)
}
#[tauri::command]
pub async fn import_vector_file() -> Result<Option<Vec<VectorLayer>>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Vector geometry", &["svg", "dxf"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let bytes = file.read().await;
    let content = String::from_utf8(bytes).map_err(error)?;
    workspace::import_vectors(&file.file_name(), &content)
        .map(Some)
        .map_err(error)
}
#[tauri::command]
pub async fn load_profile() -> Result<Option<MachineProfile>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Machine profile", &["json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let bytes = file.read().await;
    if bytes.len() > 1024 * 1024 {
        return Err("Profile exceeds 1 MiB".into());
    }
    let profile: MachineProfile = serde_json::from_slice(&bytes).map_err(error)?;
    profile.validate().map_err(error)?;
    Ok(Some(profile))
}
#[tauri::command]
pub async fn save_profile(profile: MachineProfile) -> Result<bool, String> {
    profile.validate().map_err(error)?;
    let json = serde_json::to_vec_pretty(&profile).map_err(error)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("hybrid_cnc.json")
        .add_filter("Machine profile", &["json"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    file.write(&json).await.map_err(error)?;
    Ok(true)
}
#[tauri::command]
pub fn update_calibration(
    mut profile: MachineProfile,
    y1_pulloff_mm: f64,
    y2_pulloff_mm: f64,
) -> Result<MachineProfile, String> {
    profile.dual_y.y1_pulloff_mm = y1_pulloff_mm;
    profile.dual_y.y2_pulloff_mm = y2_pulloff_mm;
    profile.dual_y.firmware_calibration_verified = false;
    profile.validate().map_err(error)?;
    Ok(profile)
}
#[tauri::command]
pub async fn export_gcode(
    profile: MachineProfile,
    layers: Vec<VectorLayer>,
) -> Result<bool, String> {
    let (preview, _) = workspace::generate_job(&profile, &layers).map_err(error)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("hybrid_job.nc")
        .add_filter("G-code", &["nc", "gcode"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    file.write(preview.gcode.as_bytes()).await.map_err(error)?;
    Ok(true)
}

fn library_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(error)?
        .join("laser-presets.json"))
}
fn read_library(app: &AppHandle) -> Result<PresetLibrary, String> {
    let path = library_path(app)?;
    if std::fs::metadata(&path)
        .map(|m| m.len() > laser_presets::MAX_LIBRARY_BYTES as u64)
        .unwrap_or(false)
    {
        return Err("Stored laser library exceeds 1 MiB".into());
    }
    match std::fs::read(path) {
        Ok(bytes) => PresetLibrary::parse(&bytes).map_err(error),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(PresetLibrary::default()),
        Err(e) => Err(error(e)),
    }
}
fn write_library(app: &AppHandle, library: &PresetLibrary) -> Result<(), String> {
    let bytes = library.to_json().map_err(error)?;
    let path = library_path(app)?;
    let directory = path.parent().ok_or("No app configuration directory")?;
    std::fs::create_dir_all(directory).map_err(error)?;
    let temporary = directory.join(format!("laser-presets-{}.tmp", std::process::id()));
    std::fs::write(&temporary, bytes).map_err(error)?;
    if let Err(e) = std::fs::rename(&temporary, &path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error(e));
    }
    Ok(())
}
fn all_presets(library: PresetLibrary) -> Result<Vec<LaserPreset>, String> {
    let mut presets = laser_presets::examples().map_err(error)?.presets;
    presets.extend(library.presets);
    Ok(presets)
}
#[tauri::command]
pub fn list_laser_presets(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<LaserPreset>, String> {
    let _guard = state.library_lock.lock().unwrap();
    all_presets(read_library(&app)?)
}
#[tauri::command]
pub fn save_laser_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    mut preset: LaserPreset,
    bind_profile: Option<MachineProfile>,
) -> Result<Vec<LaserPreset>, String> {
    if let Some(p) = bind_profile {
        p.validate().map_err(error)?;
        preset.machine_scope = Some(MachineScope::from_profile(&p));
    } else {
        preset.machine_scope = None;
    }
    let _guard = state.library_lock.lock().unwrap();
    let mut library = read_library(&app)?;
    library.upsert(preset).map_err(error)?;
    write_library(&app, &library)?;
    all_presets(library)
}
#[tauri::command]
pub fn delete_laser_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<LaserPreset>, String> {
    if id.starts_with("builtin-") {
        return Err("Example templates cannot be deleted".into());
    }
    let _guard = state.library_lock.lock().unwrap();
    let mut library = read_library(&app)?;
    library.presets.retain(|p| p.id != id);
    write_library(&app, &library)?;
    all_presets(library)
}
#[tauri::command]
pub fn import_laser_library(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<Vec<LaserPreset>, String> {
    let incoming = PresetLibrary::parse(content.as_bytes()).map_err(error)?;
    let _guard = state.library_lock.lock().unwrap();
    let library = read_library(&app)?.merged(incoming).map_err(error)?;
    write_library(&app, &library)?;
    all_presets(library)
}
#[tauri::command]
pub async fn export_laser_library(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let bytes = {
        let _guard = state.library_lock.lock().unwrap();
        read_library(&app)?.to_json().map_err(error)?
    };
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("laser-presets.json")
        .add_filter("Laser preset library", &["json"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    file.write(&bytes).await.map_err(error)?;
    Ok(true)
}
#[tauri::command]
pub fn apply_laser_preset(
    state: State<'_, AppState>,
    profile: MachineProfile,
    layer: VectorLayer,
    preset: LaserPreset,
) -> Result<VectorLayer, String> {
    let active = state.session.lock().unwrap().clone();
    if active.as_ref().is_some_and(|s| s.status().busy) {
        return Err("Finish the current machine operation before applying a preset".into());
    }
    let profile = active
        .as_ref()
        .filter(|s| s.status().connected)
        .map(|s| &s.profile)
        .unwrap_or(&profile);
    preset.apply(profile, &layer).map_err(error)
}
