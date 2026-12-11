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
