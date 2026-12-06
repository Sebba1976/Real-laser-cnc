# Real Laser CNC

Cross-platform hybrid laser/CNC CAM and controller engine, built with Rust and an
Tauri v2 desktop application. Phase 2 adds a functional React/TypeScript wireframe
and Rust IPC bridge for vector import, layer CAM, preview and machine control.

```powershell
cargo test --locked
npm ci
npm run build
npm run tauri dev
```

See [Phase 1 architecture, commissioning and build instructions](docs/phase-1.md)
and the [default grblHAL dual-Y profile](configs/default_hybrid_cnc.json).
See [Phase 2 workflows, IPC safety and native UI tests](docs/phase-2.md).

Successful pushes to `main` publish an active prerelease named
[Latest Build](https://github.com/Sebba1976/Real-laser-cnc/releases/tag/latest-build).
The Windows installer includes the functional wireframe. Start with the Simulator
to verify workflows. Hardware configuration verification is required before homing.
