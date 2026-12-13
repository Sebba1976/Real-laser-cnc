use hybrid_cam_core::{laser_presets::MachineScope, models::*, starter_catalog::*, workspace};
fn profile() -> MachineProfile {
    serde_json::from_str(include_str!("../../configs/default_hybrid_cnc.json")).unwrap()
}
#[test]
fn all_machine_starters_are_valid_and_never_inherit_verification_or_unknown_wiring() {
    let mut p = profile();
    p.dual_y.firmware_calibration_verified = true;
    p.dual_y.independent_axis_homing_verified = true;
    p.machine_options.estop_connected = true;
    p.machine_options.laser_module = "old-laser".into();
    let c = catalog().unwrap();
    assert_eq!(c.machines.len(), 7);
    for entry in c.machines {
        let next = machine_profile(&entry.id, &p).unwrap();
        next.validate().unwrap();
        assert!(!next.dual_y.firmware_calibration_verified);
        assert!(!next.dual_y.independent_axis_homing_verified);
        assert!(!next.machine_options.estop_connected);
        assert!(next.machine_options.laser_module.is_empty());
        assert!(entry.source_url.starts_with("https://"));
        assert!(!entry.adjustments.is_empty());
    }
}
#[test]
fn nominal_model_dimensions_and_generic_readback_placeholders_are_distinguished() {
    let mut p = profile();
    p.x_max = 345.0;
    p.y_max = 456.0;
    let generic = machine_profile("grbl-xy-shared", &p).unwrap();
    assert_eq!((generic.x_max, generic.y_max), (345.0, 456.0));
    assert_eq!((generic.z_min, generic.z_max), (0.0, 0.0));
    assert!(!generic.machine_options.has_z_axis);
    assert_eq!(generic.dual_y.squaring_mode, SquaringMode::Disabled);
    let ortur = machine_profile("ortur-olm2-pro-s2", &p).unwrap();
    assert_eq!((ortur.x_max, ortur.y_max), (400.0, 400.0));
    let cnc = machine_profile("3018-pro", &p).unwrap();
    assert_eq!(
        (cnc.x_max, cnc.y_max, cnc.z_min, cnc.z_max),
        (300.0, 180.0, -45.0, 0.0)
    );
    assert_eq!(cnc.max_feed_rate, 1200.0);
    assert!(cnc.machine_options.spindle_enabled);
    assert!(!cnc.machine_options.laser_enabled);
    assert!(machine_profile("unknown", &p).is_err());
}
#[test]
fn inactive_z_has_a_zero_envelope_but_real_z_cannot_have_zero_travel() {
    let mut p = machine_profile("grbl-xy", &profile()).unwrap();
    assert!(p.check(0.0, 0.0, 0.0).is_ok());
    assert!(p.check(0.0, 0.0, 0.001).is_err());
    p.machine_options.has_z_axis = true;
    assert!(p.validate().is_err());
}
#[test]
fn module_specific_source_recipes_preserve_exact_source_values_and_focus() {
    let c = catalog().unwrap();
    assert_eq!(c.materials.len(), 7);
    for entry in c.materials.iter().filter(|s| !s.module_id.is_empty()) {
        let mut p = machine_profile("ortur-olm2-pro-s2", &profile()).unwrap();
        assert!(material_preset(&entry.id, &p, 0.0).is_err());
        p.machine_options.laser_module = entry.module_id.clone();
        let preset = material_preset(&entry.id, &p, 0.0).unwrap();
        assert_eq!(preset.operation.speed, entry.speed);
        assert_eq!(preset.operation.power_percent, 100.0);
        assert_eq!(preset.operation.passes, 1);
        assert!(matches!(
            preset.operation.power_mode,
            LaserPowerMode::Constant
        ));
        assert_eq!(preset.thickness_mm, entry.thickness_mm);
        assert!(preset.notes.contains(&entry.source_url));
        assert_eq!(
            preset.machine_scope.as_ref().unwrap().laser_module,
            entry.module_id
        );
        assert!(material_preset(&entry.id, &p, 1.0).is_err());
    }
    let mut p = profile();
    p.machine_options.laser_module = "ortur-lu2-4".into();
    let preset = material_preset("ortur-plywood-1p6-ortur-lu2-4", &p, 3.0).unwrap();
    assert_eq!(preset.operation.z_focus_offset, 3.0);
}
#[test]
fn generic_test_mark_is_not_presented_as_a_specific_module_cut() {
    let p = machine_profile("grbl-xy", &profile()).unwrap();
    let preset = material_preset("generic-diode-test-mark", &p, 0.0).unwrap();
    assert_eq!(preset.operation.speed, 1000.0);
    assert_eq!(preset.operation.power_percent, 10.0);
    assert!(matches!(preset.operation.kind, LaserKind::Engrave));
    assert!(matches!(
        preset.operation.power_mode,
        LaserPowerMode::Dynamic
    ));
    assert!(preset.thickness_mm.is_none());
    assert!(preset.notes.contains("test mark"));
}
#[test]
fn module_changes_break_the_binding_and_real_cam_still_revalidates_the_recipe() {
    let mut p = machine_profile("ortur-olm2-pro-s2", &profile()).unwrap();
    p.machine_options.laser_module = "ortur-lu2-4".into();
    let preset = material_preset("ortur-plywood-1p6-ortur-lu2-4", &p, 0.0).unwrap();
    let layer = workspace::import_vectors(
        "shape.svg",
        "<svg><rect x='10' y='10' width='10' height='10'/></svg>",
    )
    .unwrap()
    .remove(0);
    let applied = preset.apply(&p, &layer).unwrap();
    let (preview, _) = workspace::generate_job(&p, &[applied]).unwrap();
    assert_eq!(preview.z_bounds, [0.0, 0.0]);
    assert!(!preview.moves.is_empty());
    assert!(preview.estimated_seconds > 0.0);
    assert!(preview.gcode.contains("M3 S0"));
    assert!(preview.gcode.contains("F300.0000 S1000"));
    assert!(!preview.gcode.contains(" Z"));
    let original = MachineScope::from_profile(&p);
    p.machine_options.laser_module = "ortur-lu2-10a".into();
    assert_ne!(original, MachineScope::from_profile(&p));
    assert!(preset.apply(&p, &layer).is_err());
}
#[test]
fn old_saved_profiles_and_recipe_scopes_remain_readable() {
    let p = profile();
    assert!(p.machine_options.laser_module.is_empty());
    let mut value = serde_json::to_value(MachineScope::from_profile(&p)).unwrap();
    value.as_object_mut().unwrap().remove("laser_module");
    let scope: MachineScope = serde_json::from_value(value).unwrap();
    assert!(scope.laser_module.is_empty());
}
