use hybrid_cam_core::{
    machine::MachineSession,
    models::*,
    protocols::parse_limit_switches,
    transport::*,
    workspace::{self, VectorLayer},
    Error,
};
use std::{sync::Arc, time::Duration};
fn profile() -> MachineProfile {
    let mut p: MachineProfile =
        serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).unwrap();
    p.dual_y.firmware_calibration_verified = true;
    p
}
fn layers() -> Vec<VectorLayer> {
    vec![VectorLayer {
        id: "cut".into(),
        name: "Cut".into(),
        color: "#60a5fa".into(),
        enabled: true,
        paths: vec![vec![Point { x: 10.0, y: 10.0 }, Point { x: 20.0, y: 10.0 }]],
        operation: OperationLayer::Laser {
            kind: LaserKind::Cut,
            power_percent: 20.0,
            speed: 600.0,
            passes: 2,
            z_focus_offset: 0.0,
            power_mode: LaserPowerMode::Dynamic,
        },
    }]
}
#[test]
fn runtime_uses_wire_feeds_and_omits_unknown_initial_travel() {
    let (p, _) = workspace::generate_job(&profile(), &layers()).unwrap();
    assert!((p.estimated_seconds - 2.1).abs() < 1e-6);
    assert_eq!(p.z_bounds, [0.0, 0.0]);
    assert_eq!(p.modes, vec!["LASER"]);
    assert!(p.soft_limits_validated);
    assert!(p
        .moves
        .iter()
        .all(|m| m.from[0] >= 10.0 && m.from[1] >= 10.0));
}
#[test]
fn cnc_depth_bounds_include_retracts_plunges_and_all_passes() {
    let mut ls = layers();
    ls[0].operation = OperationLayer::Cnc {
        kind: CncKind::Contour {
            offset: KerfOffset::OnLine,
        },
        speed: 600.0,
        safe_z: 5.0,
        plunge_feed_rate: 100.0,
        z_step_down: 2.0,
        target_z_depth: -5.0,
        spindle_rpm: 12000,
        tool_diameter: 3.0,
    };
    let (p, _) = workspace::generate_job(&profile(), &ls).unwrap();
    assert_eq!(p.z_bounds, [-5.0, 5.0]);
    assert_eq!(p.modes, vec!["CNC SPINDLE"]);
    assert!(p.estimated_seconds > 3.0);
    for z in [-2.0, -4.0, -5.0] {
        assert!(p.moves.iter().any(|m| m.to[2] == z));
    }
    assert!(p.moves.iter().any(|m| m.rapid && m.to[2] == 5.0));
}
#[test]
fn limit_parser_never_invents_independent_motor_or_missing_pin_capability() {
    let unknown = parse_limit_switches("<Idle|MPos:0,0,0>", SlaveAxis::Y2).unwrap();
    assert_eq!(unknown.x, None);
    assert_eq!(unknown.y2, None);
    let shared = parse_limit_switches("<Idle|Pn:XY>", SlaveAxis::Y2).unwrap();
    assert_eq!(shared.x, Some(true));
    assert_eq!(shared.y1, Some(true));
    assert_eq!(shared.z, Some(false));
    assert_eq!(shared.y2, None);
    assert_eq!(
        parse_limit_switches("<Idle|Pn:A>", SlaveAxis::A)
            .unwrap()
            .y2,
        Some(true)
    );
    assert_eq!(
        parse_limit_switches("<Idle|Lim:0101>", SlaveAxis::Y2)
            .unwrap()
            .y2,
        Some(false)
    );
    assert!(parse_limit_switches("<Idle|Lim:01x1>", SlaveAxis::Y2).is_err());
}
#[test]
fn derived_status_coordinates_cannot_overflow_into_ui_telemetry() {
    assert!(
        hybrid_cam_core::protocols::parse_status("<Idle|MPos:1e308,0,0|WCO:-1e308,0,0>").is_err()
    );
}
async fn wait_for(
    session: &MachineSession,
    predicate: impl Fn(&hybrid_cam_core::machine::MachineStatus) -> bool,
) {
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if predicate(&session.status()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(3)).await;
        }
    })
    .await
    .unwrap();
}
#[tokio::test]
async fn setup_inputs_are_live_and_preflight_still_requires_home_and_released_inputs() {
    let p = profile();
    let raw = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
    let session = MachineSession::new(raw, p, "Simulator".into(), Arc::new(|_| {})).unwrap();
    assert!(session.preflight(&layers()).is_err());
    wait_for(&session, |s| s.limits.x == Some(false)).await;
    for axis in ["X", "Y1", "Y2", "Z"] {
        session.set_simulated_limit(axis, true).await.unwrap();
        wait_for(&session,|s|match axis {"X"=>s.limits.x,"Y1"=>s.limits.y1,"Y2"=>s.limits.y2,_=>s.limits.z}==Some(true)).await;
        session.set_simulated_limit(axis, false).await.unwrap();
        wait_for(&session, |s| !s.limits.any_triggered()).await;
    }
    session.home().await.unwrap();
    assert!(session.preflight(&layers()).unwrap().soft_limits_validated);
    session.set_simulated_limit("Y2", true).await.unwrap();
    wait_for(&session, |s| s.limits.y2 == Some(true)).await;
    assert!(session.preflight(&layers()).is_err());
    assert!(session.jog("X", 1.0, 500.0).await.is_err());
    assert!(session.run(&layers()).await.is_err());
    assert!(session.home().await.is_err());
    assert!(!session.status().homed);
    session.set_simulated_limit("Y2", false).await.unwrap();
    session.disconnect().await.unwrap();
}
struct Hardware;
#[async_trait::async_trait]
impl MachineTransport for Hardware {
    async fn write(&self, _: &[u8]) -> hybrid_cam_core::Result<()> {
        Ok(())
    }
    async fn read_line(&self) -> hybrid_cam_core::Result<String> {
        std::future::pending().await
    }
    async fn realtime(&self, _: u8) -> hybrid_cam_core::Result<()> {
        Ok(())
    }
}
#[tokio::test]
async fn hardware_transport_cannot_accept_virtual_switch_injection() {
    assert!(matches!(
        Hardware.set_simulated_limit("Y2", true).await,
        Err(Error::Unsupported(_))
    ));
}
