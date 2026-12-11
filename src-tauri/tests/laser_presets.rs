use hybrid_cam_core::{
    laser_presets::*,
    models::*,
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
fn layer() -> VectorLayer {
    workspace::import_vectors("square.svg", include_str!("fixtures/square.svg"))
        .unwrap()
        .remove(0)
}
fn preset() -> LaserPreset {
    let mut p = examples().unwrap().presets.remove(2);
    p.id = "custom-engrave".into();
    p.name = "Test engraving".into();
    p.material = "Test stock".into();
    p
}

#[test]
fn bundled_examples_are_valid_explicit_laser_recipes() {
    let library = examples().unwrap();
    assert_eq!(library.presets.len(), 4);
    for p in library.presets {
        p.validate().unwrap();
        assert!(p.machine_scope.is_none());
        assert!(p.name.contains("example"));
        assert!(p.notes.len() > 30);
    }
}
#[test]
fn assignment_copies_parameters_and_color_without_mutating_geometry_or_source() {
    let source = layer();
    let recipe = preset();
    let mut applied = recipe.apply(&profile(), &source).unwrap();
    assert_eq!(applied.id, source.id);
    assert_eq!(applied.name, source.name);
    assert_eq!(applied.paths, source.paths);
    assert_eq!(applied.enabled, source.enabled);
    assert_eq!(applied.color, "#38bdf8");
    if let OperationLayer::Laser {
        power_percent,
        speed,
        passes,
        kind,
        ..
    } = &mut applied.operation
    {
        assert_eq!(*power_percent, 10.0);
        assert_eq!(*speed, 1500.0);
        assert_eq!(*passes, 1);
        assert!(matches!(kind, LaserKind::Engrave));
        *power_percent = 99.0;
    } else {
        panic!("expected laser");
    }
    assert_eq!(recipe.operation.power_percent, 10.0);
}
#[test]
fn material_thickness_is_only_metadata_and_never_a_focus_offset() {
    let mut recipe = preset();
    recipe.thickness_mm = Some(12.0);
    let applied = recipe.apply(&profile(), &layer()).unwrap();
    let (preview, _) = workspace::generate_job(&profile(), &[applied]).unwrap();
    assert_eq!(preview.z_bounds, [0.0, 0.0]);
    assert!(!preview.gcode.contains("Z12.0000"));
}
#[test]
fn actual_machine_bounds_feed_and_installed_tools_are_enforced_on_apply() {
    let p = profile();
    let base = preset();
    let mut r = base.clone();
    r.operation.speed = p.max_feed_rate + 1.0;
    assert!(r.apply(&p, &layer()).is_err());
    r = base.clone();
    r.operation.z_focus_offset = p.z_max + 1.0;
    assert!(matches!(
        r.apply(&p, &layer()),
        Err(Error::SoftLimitExceeded { .. })
    ));
    let mut bad = layer();
    bad.paths[0][0].x = p.x_max + 1.0;
    assert!(base.apply(&p, &bad).is_err());
    let mut xy = p.clone();
    xy.machine_options.has_z_axis = false;
    r = base.clone();
    r.operation.z_focus_offset = 1.0;
    assert!(r.apply(&xy, &layer()).is_err());
    xy.machine_options.laser_enabled = false;
    assert!(base.apply(&xy, &layer()).is_err());
}
#[test]
fn machine_restrictions_survive_json_and_do_not_depend_on_simulator_verification_flags() {
    let p = profile();
    let mut recipe = preset();
    recipe.machine_scope = Some(MachineScope::from_profile(&p));
    let mut lib = PresetLibrary::default();
    lib.upsert(recipe).unwrap();
    let read = PresetLibrary::parse(&lib.to_json().unwrap()).unwrap();
    let mut same = p.clone();
    same.dual_y.firmware_calibration_verified = false;
    assert!(read.presets[0].apply(&same, &layer()).is_ok());
    let mut other = p;
    other.name = "Other machine".into();
    assert!(read.presets[0].apply(&other, &layer()).is_err());
}
#[test]
fn invalid_recipe_and_unsupported_modes_never_get_silently_approximated() {
    let library = PresetLibrary {
        schema_version: 1,
        presets: vec![preset()],
    };
    let good = serde_json::to_value(&library).unwrap();
    for (key, value) in [
        ("power_percent", serde_json::json!(101)),
        ("passes", serde_json::json!(0)),
        ("speed", serde_json::json!(0)),
        ("mode", serde_json::json!("cnc")),
        ("kind", serde_json::json!("Fill")),
        ("line_interval", serde_json::json!(0.1)),
        ("gcode", serde_json::json!("M3 S1000")),
    ] {
        let mut bad = good.clone();
        bad["presets"][0]["operation"][key] = value;
        assert!(
            PresetLibrary::parse(&serde_json::to_vec(&bad).unwrap()).is_err(),
            "accepted {key}"
        );
    }
    for (key, value) in [
        ("color", serde_json::json!("red")),
        ("thickness_mm", serde_json::json!(-1)),
        ("name", serde_json::json!(" ")),
    ] {
        let mut bad = good.clone();
        bad["presets"][0][key] = value;
        assert!(PresetLibrary::parse(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    assert!(PresetLibrary::parse(b"<LightBurnLibrary/>").is_err());
}
#[test]
fn library_merge_is_validated_and_does_not_mutate_on_failure() {
    let mut library = PresetLibrary::default();
    let mut r = preset();
    library.upsert(r.clone()).unwrap();
    r.operation.speed = 1200.0;
    let incoming = PresetLibrary {
        schema_version: 1,
        presets: vec![r.clone()],
    };
    let merged = library.merged(incoming).unwrap();
    assert_eq!(merged.presets.len(), 1);
    assert_eq!(merged.presets[0].operation.speed, 1200.0);
    assert_eq!(library.presets[0].operation.speed, 1500.0);
    let duplicate = PresetLibrary {
        schema_version: 1,
        presets: vec![r.clone(), r],
    };
    assert!(duplicate.validate().is_err());
    let before = library.to_json().unwrap();
    let bad = examples().unwrap().presets.remove(0);
    assert!(library.upsert(bad).is_err());
    assert_eq!(library.to_json().unwrap(), before);
    let mut over = PresetLibrary::default();
    for index in 0..257 {
        let mut r = preset();
        r.id = format!("p-{index}");
        over.presets.push(r);
    }
    assert!(over.validate().is_err());
    assert!(PresetLibrary::parse(&vec![b' '; MAX_LIBRARY_BYTES + 1]).is_err());
}
#[test]
fn ordered_engrave_and_cut_copies_generate_distinct_power_feed_and_passes() {
    let p = profile();
    let source = layer();
    let library = examples().unwrap();
    let engrave = library.presets[2].apply(&p, &source).unwrap();
    let mut cut = library.presets[1].apply(&p, &source).unwrap();
    cut.id = "cut-copy".into();
    let (preview, _) = workspace::generate_job(&p, &[engrave, cut]).unwrap();
    let first = preview.gcode.find("F1500.0000 S100").unwrap();
    let second = preview.gcode.find("F600.0000 S250").unwrap();
    assert!(first < second);
    assert!(preview.gcode.contains("Laser pass 3/3"));
    assert_eq!(
        preview.gcode.lines().filter(|line| *line == "M2").count(),
        1
    );
}
#[tokio::test]
async fn applied_recipes_remain_compatible_with_validated_simulator_streaming() {
    let p = profile();
    let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
    hybrid_cam_core::homing::DualYAlignmentManager::execute(&p, sim.clone())
        .await
        .unwrap();
    let applied = preset().apply(&p, &layer()).unwrap();
    let program = workspace::combine_job(&p, &[applied]).unwrap();
    let mut stream = Streamer::new(sim.clone(), p).unwrap();
    stream.stream(&program).await.unwrap();
    assert_eq!(sim.snapshot().output_power, 0.0);
    assert!(sim.snapshot().max_rx_bytes <= 127);
}
