# Real Laser CNC

Cross-platform hybrid laser/CNC CAM and controller engine, built with Rust and an
Tauri v2 desktop application with a workshop dark theme, 2D/isometric toolpath
inspection, a dual-Y setup wizard and validated Rust machine-control IPC.

```powershell
cargo test --locked
npm ci
npm run build
npm run tauri dev
```

See [Phase 1 architecture, commissioning and build instructions](docs/phase-1.md)
and the [default grblHAL dual-Y profile](configs/default_hybrid_cnc.json).
See [Phase 2 workflows, IPC safety and native UI tests](docs/phase-2.md).
See [Phase 3 workshop controls, calibration and inspection](docs/phase-3.md).

For signed startup updates and the one-time GitHub signing-secret setup, see
[Updater maintenance](docs/updater-maintenance.md).

For everyday use, read the [Operator Manual](docs/user-manual.md), covering
simulator practice, new-machine commissioning, dual-Y calibration, job operation
and troubleshooting. A [printable manual](docs/user-manual.html) can be opened
locally in a browser and printed or saved as PDF.
After editing the Markdown manual, rebuild the printable copy with
`node scripts/build-manual.mjs`.

Successful pushes to `main` publish an active prerelease named
[Latest Build](https://github.com/Sebba1976/Real-laser-cnc/releases/tag/latest-build).
The Windows installer includes the workshop interface. Start with the Simulator
to verify workflows. Hardware configuration verification is required before homing.

Machine Setup can read the controller's stored `$$` / `$I` settings and propose a
profile update for review while disconnected. Installed laser/spindle, Z-axis and
physical E-stop wiring choices are explicit profile settings. The GRBL 1.1 XY
laser preset supports shared Y motors without independent squaring. Laser alignment
offers bounded centering pulses and rectangle/outline frames of all or selected
items, with firmware power-scale checks. See the Operator Manual for commissioning
requirements and the distinction between recorded E-stop wiring and firmware setup.

The [laser profile library and LightBurn workflow notes](docs/laser-presets-and-lightburn.md)
cover color-coded cut/engrave recipes, create-from-layer, machine restrictions,
portable JSON libraries and explicit operation ordering. Profiles are copied into
layers; editing a saved recipe never silently modifies a job. Current engraving
is vector-outline engraving; fill/image modes require additional CAM support.

Use the [common machine and material starter catalog](docs/starter-presets.md)
to begin with a known machine family/model, review only installation-specific
settings, and load sourced module-specific cutting starters. Sources and required
adjustments are displayed in the app. Starters do not write firmware or certify
limits, wiring, coordinate references or material settings.
