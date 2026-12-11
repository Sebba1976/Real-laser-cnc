use hybrid_cam_core::{
    cam::{self, laser_assist::*},
    controller_settings::ControllerSettings,
    machine::MachineSession,
    models::*,
    transport::*,
    workspace::VectorLayer,
    Error, Result,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

fn profile() -> MachineProfile {
    let mut p: MachineProfile =
        serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).unwrap();
    p.dialect = ControllerDialect::Grbl1_1;
    p.dual_y.squaring_mode = SquaringMode::Disabled;
    p.machine_options.has_z_axis = false;
    p.machine_options.spindle_enabled = false;
    p
}
fn layers() -> Vec<VectorLayer> {
    vec![VectorLayer {
        id: "one".into(),
        name: "One".into(),
        color: "#fff".into(),
        enabled: true,
        paths: vec![
            vec![Point { x: 10.0, y: 10.0 }, Point { x: 20.0, y: 15.0 }],
            vec![Point { x: 30.0, y: 30.0 }, Point { x: 40.0, y: 35.0 }],
        ],
        operation: OperationLayer::Laser {
            kind: LaserKind::Cut,
            power_percent: 10.0,
            speed: 600.0,
            passes: 1,
            z_focus_offset: 0.0,
            power_mode: LaserPowerMode::Dynamic,
        },
    }]
}
fn request(mode: FrameMode) -> FrameRequest {
    FrameRequest {
        selected_ids: None,
        selected_items: None,
        mode,
        power_percent: 1.0,
        feed: 600.0,
    }
}
fn connect() -> (Arc<MachineSession>, Arc<VirtualControllerSimulator>) {
    let p = profile();
    let raw = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
    let s = MachineSession::new(raw.clone(), p, "Simulator".into(), Arc::new(|_| {})).unwrap();
    (s, raw)
}

#[test]
fn old_profiles_get_compatible_options_and_wiring_is_not_inferred() {
    let p: MachineProfile =
        serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).unwrap();
    assert!(
        p.machine_options.has_z_axis
            && p.machine_options.laser_enabled
            && p.machine_options.spindle_enabled
    );
    assert!(!p.machine_options.estop_connected);
    assert_eq!(p.machine_options.estop_contact, EstopContact::NC);
}
#[test]
fn readback_maps_only_reported_values_without_inventing_motor_or_z_configuration() {
    let mut settings = ControllerSettings::default();
    for line in [
        "$130=300.000",
        "$131=400",
        "$110=1200",
        "$111=1000",
        "$30=1000",
        "$32=1",
        "[VER:1.1h:laser]",
    ] {
        settings.absorb(line);
    }
    let p = settings.suggested_profile(&profile()).unwrap();
    assert_eq!(p.x_max, 300.0);
    assert_eq!(p.y_max, 400.0);
    assert_eq!(p.max_feed_rate, 1000.0);
    assert_eq!(p.dialect, ControllerDialect::Grbl1_1);
    assert_eq!(p.dual_y.squaring_mode, SquaringMode::Disabled);
    assert!(!p.machine_options.has_z_axis);
    assert!(!p.dual_y.firmware_calibration_verified);
    assert!(settings.verify_laser_scale().is_err());
    settings.absorb("$13=0");
    settings.absorb("$31=0");
    assert!(settings.verify_laser_scale().is_ok());
    settings.absorb("$30=24000");
    assert!(settings.verify_laser_scale().is_err());
}
#[test]
fn xy_laser_never_generates_z_motion_and_cnc_is_rejected() {
    let p = profile();
    let l = layers();
    let program = cam::generate(&p, &l[0].paths, &l[0].operation).unwrap();
    assert!(program
        .lines()
        .iter()
        .filter(|l| l.starts_with("G53"))
        .all(|l| !l.contains(" Z")));
    let mut laser = l[0].operation.clone();
    if let OperationLayer::Laser { z_focus_offset, .. } = &mut laser {
        *z_focus_offset = 1.0;
    }
    assert!(cam::generate(&p, &l[0].paths, &laser).is_err());
    let cnc:OperationLayer=serde_json::from_value(serde_json::json!({"mode":"cnc","kind":{"Contour":{"offset":"OnLine"}},"speed":600,"safe_z":5,"plunge_feed_rate":100,"z_step_down":1,"target_z_depth":-2,"spindle_rpm":1000,"tool_diameter":3})).unwrap();
    assert!(cam::generate(&p, &l[0].paths, &cnc).is_err());
    let mut spindle = p.clone();
    spindle.machine_options.has_z_axis = true;
    assert!(cam::generate(&spindle, &l[0].paths, &cnc).is_err());
    spindle.machine_options.spindle_enabled = true;
    assert!(cam::generate(&spindle, &l[0].paths, &cnc).is_ok());
}
#[test]
fn frames_validate_all_points_bound_power_duration_and_honour_item_selection() {
    let p = profile();
    let l = layers();
    let mut r = request(FrameMode::Rectangle);
    let bounds = generate(&p, &l, &r, [0.0; 3]).unwrap().gcode();
    assert!(bounds.contains("X40.0000 Y35.0000"));
    assert!(bounds.contains("M4 S10"));
    assert!(!bounds.contains(" Z"));
    r.mode = FrameMode::Outlines;
    r.selected_items = Some(vec![FrameItem {
        layer_id: "one".into(),
        path_index: 0,
    }]);
    let selected = generate(&p, &l, &r, [0.0; 3]).unwrap().gcode();
    assert!(!selected.contains("X30.0000"));
    assert!(selected.contains("X20.0000 Y15.0000"));
    assert!(selected.ends_with("M5\n"));
    r.power_percent = 5.1;
    assert!(generate(&p, &l, &r, [0.0; 3]).is_err());
    r.power_percent = 1.0;
    r.feed = 0.001;
    assert!(generate(&p, &l, &r, [0.0; 3]).is_err());
    r.feed = 600.0;
    r.selected_items = Some(vec![]);
    assert!(generate(&p, &l, &r, [0.0; 3]).is_err());
    r.selected_items = None;
    let mut bad = l;
    bad[0].paths[0][0].x = -0.1;
    assert!(matches!(
        generate(&p, &bad, &r, [0.0; 3]),
        Err(Error::SoftLimitExceeded { .. })
    ));
}
#[tokio::test]
async fn read_settings_is_read_only_and_pulse_and_frame_finish_with_output_off() {
    let (s, sim) = connect();
    let settings = s.read_settings().await.unwrap();
    assert_eq!(settings.number("30"), Some(1000.0));
    assert_eq!(sim.snapshot().reset_count, 0);
    assert!(!s.status().homed);
    s.home().await.unwrap();
    assert!(s.jog("Z", 1.0, 100.0).await.is_err());
    assert!(s.probe(-1.0, 100.0).await.is_err());
    s.laser_assist(&[], None, 1.0, 0.1).await.unwrap();
    assert_eq!(sim.snapshot().output_power, 0.0);
    s.laser_assist(&layers(), Some(&request(FrameMode::Rectangle)), 1.0, 1.0)
        .await
        .unwrap();
    assert_eq!(sim.snapshot().output_power, 0.0);
    assert!(s.status().homed);
    s.disconnect().await.unwrap();
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn priority_estop_interrupts_a_stationary_centering_pulse() {
    let (s, sim) = connect();
    s.home().await.unwrap();
    let job = s.clone();
    let pulse = tokio::spawn(async move { job.laser_assist(&[], None, 1.0, 5.0).await });
    tokio::time::timeout(Duration::from_secs(2), async {
        while sim.snapshot().output_power == 0.0 {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_millis(150), s.emergency_stop())
        .await
        .unwrap()
        .unwrap();
    assert!(pulse.await.unwrap().is_err());
    assert_eq!(sim.snapshot().output_power, 0.0);
    assert!(!s.status().homed);
    s.disconnect().await.unwrap();
}

struct QuietHoming {
    sim: VirtualControllerSimulator,
    until: Mutex<Option<tokio::time::Instant>>,
    pending: Mutex<Option<String>>,
    closed: AtomicBool,
}
#[async_trait::async_trait]
impl MachineTransport for QuietHoming {
    async fn write(&self, b: &[u8]) -> Result<()> {
        if b == b"$H\n" {
            *self.until.lock().unwrap() =
                Some(tokio::time::Instant::now() + Duration::from_secs(6));
        }
        self.sim.write(b).await
    }
    async fn read_line(&self) -> Result<String> {
        loop {
            let pending = self.pending.lock().unwrap().take();
            let line = match pending {
                Some(line) => line,
                None => self.sim.read_line().await?,
            };
            let until = *self.until.lock().unwrap();
            if let Some(until) = until.filter(|until| *until > tokio::time::Instant::now()) {
                *self.pending.lock().unwrap() = Some(line);
                tokio::time::sleep_until(until).await;
            } else {
                return Ok(line);
            }
        }
    }
    async fn realtime(&self, b: u8) -> Result<()> {
        let quiet = self
            .until
            .lock()
            .unwrap()
            .is_some_and(|until| until > tokio::time::Instant::now());
        if b == b'?' && quiet {
            Ok(())
        } else {
            self.sim.realtime(b).await
        }
    }
    async fn close(&self) -> Result<()> {
        self.closed.store(true, Ordering::SeqCst);
        Ok(())
    }
}
#[tokio::test]
async fn homing_silence_does_not_trigger_normal_watchdog_and_disconnect_closes_transport() {
    let p = profile();
    let raw = Arc::new(QuietHoming {
        sim: VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap(),
        until: Mutex::new(None),
        pending: Mutex::new(None),
        closed: AtomicBool::new(false),
    });
    let s = MachineSession::new(raw.clone(), p, "Quiet GRBL".into(), Arc::new(|_| {})).unwrap();
    s.home().await.unwrap();
    assert!(s.status().connected && s.status().homed);
    s.disconnect().await.unwrap();
    assert!(raw.closed.load(Ordering::SeqCst));
}

struct DeniedSettings {
    sim: VirtualControllerSimulator,
    denied: AtomicBool,
}
#[async_trait::async_trait]
impl MachineTransport for DeniedSettings {
    async fn write(&self, b: &[u8]) -> Result<()> {
        if b == b"$$\n" {
            self.denied.store(true, Ordering::SeqCst);
            Ok(())
        } else {
            self.sim.write(b).await
        }
    }
    async fn read_line(&self) -> Result<String> {
        if self.denied.swap(false, Ordering::SeqCst) {
            return Ok("error:9".into());
        }
        self.sim.read_line().await
    }
    async fn realtime(&self, b: u8) -> Result<()> {
        self.sim.realtime(b).await
    }
}
#[tokio::test]
async fn denied_read_does_not_reset_or_drop_connection() {
    let p = profile();
    let raw = Arc::new(DeniedSettings {
        sim: VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap(),
        denied: AtomicBool::new(false),
    });
    let s =
        MachineSession::new(raw.clone(), p, "Denied settings".into(), Arc::new(|_| {})).unwrap();
    assert!(matches!(s.read_settings().await, Err(Error::Controller(_))));
    assert!(s.status().connected);
    assert!(!s.status().busy);
    assert_eq!(raw.sim.snapshot().reset_count, 0);
    s.disconnect().await.unwrap();
}

#[tokio::test]
async fn invalid_frame_is_rejected_without_reset_or_output() {
    let (s, sim) = connect();
    s.home().await.unwrap();
    let mut r = request(FrameMode::Outlines);
    r.selected_items = Some(vec![]);
    assert!(s.laser_assist(&layers(), Some(&r), 1.0, 1.0).await.is_err());
    assert_eq!(sim.snapshot().output_power, 0.0);
    assert_eq!(sim.snapshot().reset_count, 0);
    assert!(s.status().homed && !s.status().busy);
    s.disconnect().await.unwrap();
}

#[cfg(feature = "network")]
#[tokio::test]
async fn websocket_accepts_complete_status_and_ack_without_newlines() {
    use futures_util::SinkExt;
    use tokio_tungstenite::tungstenite::Message;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
        ws.send(Message::Text("<Idle|MPos:0,0,0>".into()))
            .await
            .unwrap();
        ws.send(Message::Text("ok".into())).await.unwrap();
    });
    let client = WebSocketTransport::connect(&format!("ws://{address}"))
        .await
        .unwrap();
    assert_eq!(client.read_line().await.unwrap(), "<Idle|MPos:0,0,0>");
    assert_eq!(client.read_line().await.unwrap(), "ok");
    server.await.unwrap();
}
