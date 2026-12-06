use hybrid_cam_core::{
    cam::{generate, offset_polygon},
    homing::DualYAlignmentManager,
    models::*,
    protocols::*,
    transport::*,
    Error,
};
use std::{sync::Arc, time::Duration};

fn profile() -> MachineProfile {
    serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).unwrap()
}
fn provisioned() -> MachineProfile {
    let mut p = profile();
    p.dual_y.firmware_calibration_verified = true;
    p
}
fn line() -> Vec<Polyline> {
    vec![vec![
        Point { x: 10.0, y: 10.0 },
        Point { x: 30.0, y: 10.0 },
        Point { x: 30.0, y: 30.0 },
    ]]
}
fn square() -> Polyline {
    vec![
        Point { x: 10.0, y: 10.0 },
        Point { x: 30.0, y: 10.0 },
        Point { x: 30.0, y: 30.0 },
        Point { x: 10.0, y: 30.0 },
        Point { x: 10.0, y: 10.0 },
    ]
}
fn cnc() -> OperationLayer {
    OperationLayer::Cnc {
        kind: CncKind::Contour {
            offset: KerfOffset::OnLine,
        },
        speed: 800.0,
        safe_z: 5.0,
        plunge_feed_rate: 120.0,
        z_step_down: 2.0,
        target_z_depth: -5.0,
        spindle_rpm: 12000,
        tool_diameter: 3.0,
    }
}
fn laser() -> OperationLayer {
    OperationLayer::Laser {
        kind: LaserKind::Cut,
        power_percent: 65.0,
        speed: 1200.0,
        passes: 2,
        z_focus_offset: 1.5,
        power_mode: LaserPowerMode::Dynamic,
    }
}

#[test]
fn sample_profile_roundtrip_and_unverified_default() {
    let p = profile();
    p.validate().unwrap();
    let round: MachineProfile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(round.dialect, ControllerDialect::GrblHal);
    assert!(DualYAlignmentManager::startup_sequence(&p).is_err());
}
#[test]
fn cnc_depth_passes_and_safe_retracts() {
    let g = generate(&profile(), &line(), &cnc()).unwrap().gcode();
    for z in ["Z-2.0000", "Z-4.0000", "Z-5.0000"] {
        assert!(g.contains(z));
    }
    assert!(!g.contains("Z-6.0000"));
    assert!(g.contains("F120.0000"));
    assert!(g.contains("$32=0"));
    assert!(g.contains("M3 S12000"));
    assert!(!g.contains("M4"));
    assert!(g.find("G53 G0 Z5.0000").unwrap() < g.find("X10.0000").unwrap());
    assert_eq!(g.matches("; CNC depth pass").count(), 3);
}
#[test]
fn laser_passes_power_focus_and_separation() {
    let g = generate(&profile(), &line(), &laser()).unwrap().gcode();
    assert_eq!(g.matches("; Laser pass").count(), 2);
    assert!(g.contains("$32=1"));
    assert!(g.contains("M4 S0"));
    assert!(g.contains("S650"));
    assert!(g.contains("Z1.5000"));
    assert!(!g.contains("S12000"));
    assert!(!g.contains("Z-"));
    for l in g.lines().filter(|l| l.contains("G0")) {
        assert!(!l.contains(" S"));
    }
    let mut layer = laser();
    if let OperationLayer::Laser { power_mode, .. } = &mut layer {
        *power_mode = LaserPowerMode::Constant;
    }
    assert!(generate(&profile(), &line(), &layer)
        .unwrap()
        .gcode()
        .contains("M3 S0"));
}
#[test]
fn all_axis_soft_limits_and_nonfinite_rejected() {
    let p = profile();
    for (x, y, z) in [
        (601.0, 0.0, 0.0),
        (-0.1, 0.0, 0.0),
        (0.0, 901.0, 0.0),
        (0.0, -0.1, 0.0),
        (0.0, 0.0, -101.0),
        (0.0, 0.0, 51.0),
        (f64::NAN, 0.0, 0.0),
    ] {
        assert!(matches!(
            p.check(x, y, z),
            Err(Error::SoftLimitExceeded { .. })
        ));
    }
    for pt in [Point { x: 601.0, y: 0.0 }, Point { x: 0.0, y: 901.0 }] {
        assert!(matches!(
            generate(&p, &[vec![pt]], &laser()),
            Err(Error::SoftLimitExceeded { .. })
        ));
    }
    let mut l = laser();
    if let OperationLayer::Laser { z_focus_offset, .. } = &mut l {
        *z_focus_offset = 51.0;
    }
    assert!(matches!(
        generate(&p, &line(), &l),
        Err(Error::SoftLimitExceeded { .. })
    ));
    let mut c = cnc();
    if let OperationLayer::Cnc { target_z_depth, .. } = &mut c {
        *target_z_depth = -101.0;
    }
    assert!(matches!(
        generate(&p, &line(), &c),
        Err(Error::SoftLimitExceeded { .. })
    ));
}
#[test]
fn invalid_operation_parameters_fail_closed() {
    for value in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        let mut c = cnc();
        if let OperationLayer::Cnc { z_step_down, .. } = &mut c {
            *z_step_down = value;
        }
        assert!(generate(&profile(), &line(), &c).is_err());
    }
    let mut l = laser();
    if let OperationLayer::Laser { power_percent, .. } = &mut l {
        *power_percent = 101.0;
    }
    assert!(generate(&profile(), &line(), &l).is_err());
    assert!(generate(&profile(), &[], &laser()).is_err());
    let mut c = cnc();
    if let OperationLayer::Cnc { speed, .. } = &mut c {
        *speed = 999999.0;
    }
    assert!(generate(&profile(), &line(), &c).is_err());
}
#[test]
fn offsets_are_winding_independent_and_revalidated() {
    let path = square();
    let inner = offset_polygon(&path, KerfOffset::Inside, 2.0).unwrap();
    assert_eq!(inner[0], Point { x: 12.0, y: 12.0 });
    let outer = offset_polygon(&path, KerfOffset::Outside, 2.0).unwrap();
    assert_eq!(outer[0], Point { x: 8.0, y: 8.0 });
    let mut reverse = path.clone();
    reverse.reverse();
    assert_eq!(
        offset_polygon(&reverse, KerfOffset::Inside, 2.0).unwrap()[0],
        inner[0]
    );
    assert!(offset_polygon(&path, KerfOffset::Inside, 20.0).is_err());
    assert!(offset_polygon(&line()[0], KerfOffset::Outside, 1.0).is_err());
    let boundary: Polyline = path
        .iter()
        .map(|p| Point {
            x: p.x - 10.0,
            y: p.y,
        })
        .collect();
    let mut c = cnc();
    if let OperationLayer::Cnc { kind, .. } = &mut c {
        *kind = CncKind::Profile {
            offset: KerfOffset::Outside,
        };
    }
    assert!(matches!(
        generate(&profile(), &[boundary], &c),
        Err(Error::SoftLimitExceeded { .. })
    ));
}
#[test]
fn pocket_and_drill_generate_depth_motion() {
    let mut c = cnc();
    if let OperationLayer::Cnc { kind, .. } = &mut c {
        *kind = CncKind::Pocket { stepover: 1.0 };
    }
    assert!(generate(&profile(), &[square()], &c).unwrap().lines().len() > 50);
    if let OperationLayer::Cnc { kind, .. } = &mut c {
        *kind = CncKind::Drill;
    }
    let g = generate(&profile(), &line(), &c).unwrap().gcode();
    assert_eq!(g.matches("F120.0000").count(), 9);
}
#[test]
fn dialect_commands_status_and_probe() {
    for d in [
        ControllerDialect::Grbl1_1,
        ControllerDialect::GrblHal,
        ControllerDialect::FluidNc,
    ] {
        let p = protocol(d);
        assert_eq!(p.dialect(), d);
        assert_eq!(p.home(), "$H");
        assert_eq!(p.unlock(), "$X");
        assert_eq!(p.settings(), "$$");
        assert_eq!(p.laser_mode(true), "$32=1");
        assert_eq!(p.laser_mode(false), "$32=0");
        assert_eq!(
            p.probe_z(-10.0, 100.0).unwrap(),
            "G38.2 Z-10.0000 F100.0000"
        );
        assert!(p.probe_z(10.0, 100.0).is_err());
        let s = p
            .parse_status("<Idle|MPos:10,20,-3|WCO:1,2,3|FS:0,0>")
            .unwrap();
        assert_eq!(s.work_position.unwrap(), vec![9.0, 18.0, -6.0]);
        assert_eq!(
            p.parse_status("<Run|MPos:1,2,3,4|WPos:0,1,2,3>")
                .unwrap()
                .machine_position
                .unwrap()
                .len(),
            4
        );
    }
    for malformed in [
        "Idle",
        "<>",
        "<Idle|MPos:NaN,0,0>",
        "<Idle|MPos:1,2>",
        "<Idle|MPos:x,0,0>",
        "<Idle|MPos:0,0,0|WCO:0,0,0,0>",
    ] {
        assert!(parse_status(malformed).is_err());
    }
}

#[tokio::test]
async fn firmware_dual_y_homing_and_status() {
    let p = provisioned();
    let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
    DualYAlignmentManager::execute(&p, sim.clone())
        .await
        .unwrap();
    let s = sim.snapshot();
    assert!(s.homed);
    assert_eq!(s.y1, 2.0);
    assert_eq!(s.y2, 2.15);
    sim.set_work_offset([1.0, 2.0, 3.0]).unwrap();
    sim.realtime(b'?').await.unwrap();
    let report = parse_status(&sim.read_line().await.unwrap()).unwrap();
    assert_eq!(report.machine_position.unwrap(), vec![0.0, 2.0, 0.0]);
    assert_eq!(report.work_position.unwrap(), vec![-1.0, 0.0, -3.0]);
}
#[tokio::test]
async fn manual_dual_switch_alignment_on_a_and_b() {
    for slave in [SlaveAxis::A, SlaveAxis::B] {
        let mut p = provisioned();
        p.dual_y.squaring_mode = SquaringMode::DualSwitchManual;
        p.dual_y.slave_axis_letter = slave;
        p.dual_y.independent_axis_homing_verified = true;
        let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
        DualYAlignmentManager::execute(&p, sim.clone())
            .await
            .unwrap();
        assert_eq!(sim.snapshot().y1, 2.0);
        assert_eq!(sim.snapshot().y2, 2.15);
    }
}
#[test]
fn unsupported_squaring_is_rejected() {
    let mut p = provisioned();
    p.dialect = ControllerDialect::Grbl1_1;
    assert!(DualYAlignmentManager::startup_sequence(&p).is_err());
    p.dialect = ControllerDialect::FluidNc;
    assert!(DualYAlignmentManager::startup_sequence(&p)
        .unwrap()
        .contains(&"$H".to_string()));
    p.dual_y.squaring_mode = SquaringMode::DualSwitchManual;
    assert!(DualYAlignmentManager::startup_sequence(&p).is_err());
}
#[tokio::test]
async fn character_count_streaming_and_machine_coordinates() {
    let p = provisioned();
    let sim =
        Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::from_millis(2)).unwrap());
    DualYAlignmentManager::execute(&p, sim.clone())
        .await
        .unwrap();
    sim.set_work_offset([100.0, 200.0, 10.0]).unwrap();
    let program = generate(&p, &line(), &cnc()).unwrap();
    let mut streamer = Streamer::new(sim.clone(), p).unwrap();
    streamer.stream(&program).await.unwrap();
    let s = sim.snapshot();
    assert!(s.max_rx_bytes <= 127);
    assert_eq!(s.x, 30.0);
    assert_eq!(s.y1, 30.0);
    assert!((s.y2 - 30.15).abs() < 1e-6);
    assert_eq!(s.z, 5.0);
    assert_eq!(s.output_power, 0.0);
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn immediate_reset_interrupts_a_full_rx_queue_and_latches_session() {
    let p = provisioned();
    let sim =
        Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::from_millis(20)).unwrap());
    DualYAlignmentManager::execute(&p, sim.clone())
        .await
        .unwrap();
    let mut l = laser();
    if let OperationLayer::Laser { passes, .. } = &mut l {
        *passes = 100;
    }
    let program = generate(&p, &line(), &l).unwrap();
    let mut streamer = Streamer::new(sim.clone(), p).unwrap();
    let realtime = streamer.realtime_handle();
    let task = tokio::spawn(async move {
        let result = streamer.stream(&program).await;
        (streamer, program, result)
    });
    tokio::time::sleep(Duration::from_millis(70)).await;
    let before = sim.snapshot().executed_lines;
    tokio::time::timeout(
        Duration::from_millis(100),
        realtime.send(RealtimeCommand::EmergencyStop),
    )
    .await
    .unwrap()
    .unwrap();
    let (mut streamer, program, result) = task.await.unwrap();
    assert!(matches!(
        result,
        Err(Error::Interrupted) | Err(Error::Controller(_))
    ));
    let after = sim.snapshot();
    assert!(after.reset_count >= 1);
    assert_eq!(after.output_power, 0.0);
    assert!(!after.homed);
    assert!(after.executed_lines - before < 10);
    assert!(matches!(
        streamer.stream(&program).await,
        Err(Error::Interrupted)
    ));
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn feed_hold_pauses_and_resume_continues() {
    let p = provisioned();
    let sim =
        Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::from_millis(10)).unwrap());
    DualYAlignmentManager::execute(&p, sim.clone())
        .await
        .unwrap();
    let program = generate(&p, &line(), &cnc()).unwrap();
    let mut streamer = Streamer::new(sim.clone(), p).unwrap();
    let rt = streamer.realtime_handle();
    rt.send(RealtimeCommand::FeedHold).await.unwrap();
    let before = sim.snapshot().executed_lines;
    let task = tokio::spawn(async move { streamer.stream(&program).await });
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(sim.snapshot().executed_lines, before);
    assert!(sim.snapshot().held);
    rt.send(RealtimeCommand::Resume).await.unwrap();
    task.await.unwrap().unwrap();
    assert!(!sim.snapshot().held);
}
#[tokio::test]
async fn simulator_soft_limit_alarm_and_reset() {
    let p = provisioned();
    let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
    DualYAlignmentManager::execute(&p, sim.clone())
        .await
        .unwrap();
    sim.write(b"G53 G0 X9999\n").await.unwrap();
    assert_eq!(sim.read_line().await.unwrap(), "ALARM:2");
    assert!(sim.snapshot().alarm);
    sim.realtime(0x18).await.unwrap();
    assert_eq!(sim.snapshot().reset_count, 1);
    assert!(!sim.snapshot().homed);
}
#[tokio::test]
async fn changed_profile_cannot_stream_old_program() {
    let mut p = provisioned();
    let program = generate(&p, &line(), &cnc()).unwrap();
    p.x_max = 20.0;
    let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
    let mut streamer = Streamer::new(sim, p).unwrap();
    assert!(matches!(
        streamer.stream(&program).await,
        Err(Error::Invalid(_))
    ));
}

struct Silent;
#[async_trait::async_trait]
impl MachineTransport for Silent {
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
async fn lost_acknowledgement_times_out_and_resets() {
    let p = provisioned();
    let program = generate(&p, &line(), &cnc()).unwrap();
    let mut streamer = Streamer::new(Arc::new(Silent), p).unwrap();
    streamer.set_response_timeout(Duration::from_millis(15));
    assert!(matches!(
        streamer.stream(&program).await,
        Err(Error::Timeout)
    ));
    assert!(matches!(
        streamer.stream(&program).await,
        Err(Error::Interrupted)
    ));
}

#[cfg(feature = "network")]
#[tokio::test]
async fn websocket_preserves_partial_frames_and_realtime_bytes() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{accept_async, tungstenite::Message};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(socket).await.unwrap();
        assert_eq!(
            ws.next().await.unwrap().unwrap().into_data().as_ref(),
            b"$H\n"
        );
        ws.send(Message::Text("o".into())).await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        ws.send(Message::Text("k\n<Idle|MPos:0,0,0>\n".into()))
            .await
            .unwrap();
        assert_eq!(
            ws.next().await.unwrap().unwrap().into_data().as_ref(),
            &[0x18]
        );
    });
    let client = WebSocketTransport::connect(&format!("ws://{addr}"))
        .await
        .unwrap();
    client.write(b"$H\n").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(5), client.read_line())
            .await
            .is_err()
    );
    assert_eq!(client.read_line().await.unwrap(), "ok");
    assert!(client.read_line().await.unwrap().starts_with("<Idle"));
    client.realtime(0x18).await.unwrap();
    server.await.unwrap();
}

#[cfg(feature = "network")]
#[test]
fn secure_websocket_has_a_crypto_provider() {
    // rustls integrations disable default providers; wss must not panic at runtime.
    let _builder = rustls::ClientConfig::builder();
}
