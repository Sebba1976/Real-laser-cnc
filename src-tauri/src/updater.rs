//! Desktop-only update adapter. No updater permissions are exposed to JavaScript:
//! installation always passes the same lock used to establish machine connections.
use crate::commands::AppState;
use hybrid_cam_core::update_policy::authorize_install;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

#[derive(Default)]
pub struct UpdateState {
    cached: Mutex<Option<Update>>,
}

#[derive(Serialize)]
pub struct UpdateInfo {
    current_version: String,
    version: Option<String>,
    notes: Option<String>,
}

#[derive(Clone, Serialize)]
struct Progress {
    phase: &'static str,
    downloaded: u64,
    total: Option<u64>,
}

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    state: State<'_, UpdateState>,
) -> Result<UpdateInfo, String> {
    // Serialize checks and installation; a failed check invalidates stale offers.
    let mut cached = state.cached.lock().await;
    *cached = None;
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| {
        format!("Could not check Latest Build. Check your internet connection or try again after publishing finishes. {e}")
    })?;
    if let Some(ref update) = update {
        // Only accept installers hosted by this repository, even if metadata changes.
        let url = &update.download_url;
        if url.scheme() != "https"
            || url.host_str() != Some("github.com")
            || !url
                .path()
                .starts_with("/Sebba1976/Real-laser-cnc/releases/download/latest-build/")
        {
            return Err("Update package is outside the configured repository".into());
        }
    }
    let info = UpdateInfo {
        current_version: app.package_info().version.to_string(),
        version: update.as_ref().map(|u| u.version.clone()),
        notes: update.as_ref().and_then(|u| u.body.clone()),
    };
    *cached = update;
    Ok(info)
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    machines: State<'_, AppState>,
    updates: State<'_, UpdateState>,
    version: String,
    confirmed: bool,
) -> Result<(), String> {
    // Hold through verification and installer launch: connect cannot race installation.
    let _connection = machines.connection_lock.lock().await;
    let connected = machines.session.lock().unwrap().as_ref().is_some_and(|s| {
        let status = s.status();
        status.connected || status.busy
    });
    authorize_install(confirmed, connected).map_err(str::to_owned)?;
    let cached = updates.cached.lock().await;
    let update = cached
        .as_ref()
        .ok_or("Check for updates again before installing")?;
    if update.version != version {
        return Err("The offered update changed. Review it again before installing".into());
    }
    let mut downloaded = 0;
    let mut last = Instant::now() - Duration::from_secs(1);
    // Use a longer timeout for installer downloads than metadata checks.
    let mut update = update.clone();
    update.timeout = Some(Duration::from_secs(600));
    let bytes = update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                if last.elapsed() >= Duration::from_millis(125) {
                    let _ = app.emit(
                        "update-progress",
                        Progress {
                            phase: "downloading",
                            downloaded,
                            total,
                        },
                    );
                    last = Instant::now();
                }
            },
            || {},
        )
        .await
        .map_err(|e| {
            format!("Download or signature verification failed; nothing was installed. {e}")
        })?;
    let _ = app.emit(
        "update-progress",
        Progress {
            phase: "installing",
            downloaded,
            total: Some(downloaded),
        },
    );
    // Tauri verifies the signature again before starting the installer.
    update
        .install(bytes)
        .map_err(|e| format!("Update installation failed: {e}"))?;
    #[cfg(not(target_os = "windows"))]
    app.restart();
    Ok(())
}
