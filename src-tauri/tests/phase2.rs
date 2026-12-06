use hybrid_cam_core::{
    machine::{MachineEvent, MachineSession},
    models::*,
    transport::*,
    workspace::{self, VectorLayer},
    Error,
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
fn profile() -> MachineProfile {
    let mut p: MachineProfile =
        serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).unwrap();
    p.dual_y.firmware_calibration_verified = true;
    p
}
fn layers() -> Vec<VectorLayer> {
    let mut layers =
        workspace::import_vectors("test.svg", include_str!("fixtures/square.svg")).unwrap();
    layers[0].operation = OperationLayer::Cnc {
        kind: CncKind::Contour {
            offset: KerfOffset::Outside,
        },
        speed: 800.0,
        safe_z: 5.0,
        plunge_feed_rate: 100.0,
        z_step_down: 2.0,
        target_z_depth: -5.0,
        spindle_rpm: 12000,
        tool_diameter: 3.0,
    };
    layers
}
fn connect(
    latency: Duration,
) -> (
    Arc<MachineSession>,
    Arc<VirtualControllerSimulator>,
    Arc<Mutex<Vec<MachineEvent>>>,
) {
    let p = profile();
    let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), latency).unwrap());
    let events = Arc::new(Mutex::new(Vec::new()));
    let log = events.clone();
    let s = MachineSession::new(
        sim.clone(),
        p,
        "Simulator".into(),
        Arc::new(move |e| log.lock().unwrap().push(e)),
    )
    .unwrap();
    (s, sim, events)
}
#[test]
fn svg_units_transforms_curves_and_layers() {
    let layers=workspace::import_vectors("a.svg",r#"<svg width="100mm" height="100mm" viewBox="0 0 100 100"><g id="contour" transform="translate(10,20)"><path d="M0 0h20v20h-20z"/></g><g id="curve"><path d="M50 50 C50 30 70 30 70 50 Q60 70 50 50"/></g></svg>"#).unwrap();
    assert_eq!(layers.len(), 2);
    let l = layers.iter().find(|l| l.name == "contour").unwrap();
    assert_eq!(l.paths[0][0], Point { x: 10.0, y: 80.0 });
    assert_eq!(l.paths[0].first(), l.paths[0].last());
    assert!(layers.iter().find(|l| l.name == "curve").unwrap().paths[0].len() > 10);
}
#[test]
fn dxf_units_layers_entities_and_closed_paths() {
    let layers =
        workspace::import_vectors("test.dxf", include_str!("fixtures/shapes.dxf")).unwrap();
    assert_eq!(layers.len(), 2);
    let p = &layers.iter().find(|l| l.name == "Contour").unwrap().paths[0];
    assert_eq!(p.len(), 5);
    assert_eq!(p[0], Point { x: 10.0, y: 10.0 });
    assert_eq!(p.first(), p.last());
    assert_eq!(
        layers.iter().find(|l| l.name == "Hole").unwrap().paths[0].len(),
        129
    );
}
#[test]
fn unsupported_and_malformed_vectors_fail_closed() {
    for (file, text) in [
        ("a.svg", "<svg><text>CAM</text></svg>"),
        ("a.svg", "<svg><use href='x'/></svg>"),
        ("a.svg", "<svg><path d='M NaN 1'/></svg>"),
        ("a.dxf", "0\nSECTION\n2\nENTITIES\n0\nSPLINE\n0\nENDSEC\n"),
        ("a.stl", ""),
    ] {
        assert!(workspace::import_vectors(file, text).is_err());
    }
}
#[test]
fn preview_matches_validated_multilayer_program_and_offsets() {
    let mut ls = layers();
    let mut second = ls[0].clone();
    second.id = "second".into();
    second.operation = workspace::default_operation();
    ls.push(second);
    let (preview, _) = workspace::generate_job(&profile(), &ls).unwrap();
    let program = workspace::combine_job(&profile(), &ls).unwrap();
    assert_eq!(preview.gcode, program.gcode());
    assert_eq!(preview.gcode.lines().filter(|l| *l == "M2").count(), 1);
    for z in [-2.0, -4.0, -5.0] {
        assert!(preview.moves.iter().any(|m| m.to[2] == z));
    }
    assert!(preview.moves.iter().any(|m| m.to[0] == 8.5));
    assert!(preview.gcode.contains("$32=0"));
    assert!(preview.gcode.contains("$32=1"));
}
#[tokio::test]
async fn import_preview_home_run_jog_probe_and_events_end_to_end() {
    let (s, sim, events) = connect(Duration::from_millis(3));
    assert!(s.run(&layers()).await.is_err());
    s.home().await.unwrap();
    assert!(s.status().homed);
    assert_eq!(sim.snapshot().y2, 2.15);
    s.run(&layers()).await.unwrap();
    assert_eq!(s.status().state, "Idle");
    assert!(!s.status().busy);
    assert_eq!(s.status().mpos[2], 5.0);
    s.jog("X", 1.0, 500.0).await.unwrap();
    let x = s.status().mpos[0];
    assert!(x > 0.0);
    s.probe(-10.0, 100.0).await.unwrap();
    assert_eq!(s.status().mpos[2], 0.0);
    assert!(s.mdi("G0 X9999").await.is_err());
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(events
        .lock()
        .unwrap()
        .iter()
        .any(|e| matches!(e, MachineEvent::Status(_))));
    assert!(events.lock().unwrap().iter().any(
        |e| matches!(e,MachineEvent::Console(l) if l.direction=="TX"&&l.line.contains("G53"))
    ));
    s.disconnect().await.unwrap();
    assert!(!s.status().connected);
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_estop_bypasses_busy_job_and_requires_unlock_rehome() {
    let (s, sim, _) = connect(Duration::from_millis(30));
    s.home().await.unwrap();
    let mut ls = layers();
    if let OperationLayer::Cnc {
        target_z_depth,
        z_step_down,
        ..
    } = &mut ls[0].operation
    {
        *target_z_depth = -50.0;
        *z_step_down = 0.5;
    }
    let job = s.clone();
    let task = tokio::spawn(async move { job.run(&ls).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(s.status().busy);
    assert!(s.jog("X", 1.0, 500.0).await.is_err());
    tokio::time::timeout(Duration::from_millis(150), s.emergency_stop())
        .await
        .unwrap()
        .unwrap();
    assert!(task.await.unwrap().is_err());
    assert!(!s.status().homed);
    assert!(sim.snapshot().alarm);
    assert!(s.run(&layers()).await.is_err());
    s.mdi("$X").await.unwrap();
    s.home().await.unwrap();
    assert!(s.status().homed);
    s.disconnect().await.unwrap();
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn session_hold_resume_and_disconnect_interrupt() {
    let (s, sim, _) = connect(Duration::from_millis(30));
    s.home().await.unwrap();
    let mut ls = layers();
    if let OperationLayer::Cnc {
        target_z_depth,
        z_step_down,
        ..
    } = &mut ls[0].operation
    {
        *target_z_depth = -30.0;
        *z_step_down = 0.5;
    }
    let job = s.clone();
    let task = tokio::spawn(async move { job.run(&ls).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    s.realtime(RealtimeCommand::FeedHold).await.unwrap();
    let count = sim.snapshot().executed_lines;
    tokio::time::sleep(Duration::from_millis(160)).await;
    assert_eq!(sim.snapshot().executed_lines, count);
    assert_eq!(s.status().state, "Hold");
    s.realtime(RealtimeCommand::Resume).await.unwrap();
    tokio::time::sleep(Duration::from_millis(70)).await;
    assert!(sim.snapshot().executed_lines > count);
    s.disconnect().await.unwrap();
    assert!(task.await.unwrap().is_err());
    assert!(!s.status().connected);
}
#[tokio::test]
async fn session_rejects_soft_limit_jog_and_dangerous_probe() {
    let (s, _, _) = connect(Duration::ZERO);
    s.home().await.unwrap();
    assert!(matches!(
        s.jog("X", 10000.0, 500.0).await,
        Err(Error::SoftLimitExceeded { .. })
    ));
    assert!(!s.status().homed);
    s.mdi("$X").await.unwrap();
    s.home().await.unwrap();
    assert!(s.probe(-1000.0, 100.0).await.is_err());
    s.disconnect().await.unwrap();
}

struct MissingPosition(VirtualControllerSimulator);
#[async_trait::async_trait]
impl MachineTransport for MissingPosition {
    async fn write(&self, b: &[u8]) -> hybrid_cam_core::Result<()> {
        self.0.write(b).await
    }
    async fn read_line(&self) -> hybrid_cam_core::Result<String> {
        let line = self.0.read_line().await?;
        Ok(if line.starts_with('<') {
            "<Idle>".into()
        } else {
            line
        })
    }
    async fn realtime(&self, b: u8) -> hybrid_cam_core::Result<()> {
        self.0.realtime(b).await
    }
}
#[tokio::test]
async fn homing_without_coordinate_telemetry_cannot_enable_motion() {
    let p = profile();
    let raw = Arc::new(MissingPosition(
        VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap(),
    ));
    let s = MachineSession::new(raw, p, "Missing coordinates".into(), Arc::new(|_| {})).unwrap();
    assert!(s.home().await.is_err());
    assert!(!s.status().homed);
    assert!(s.run(&layers()).await.is_err());
    s.disconnect().await.unwrap();
}
