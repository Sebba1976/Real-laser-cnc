# Real Laser CNC

Cross-platform hybrid laser/CNC CAM and controller engine, built with Rust and an
optional Tauri v2 desktop shell. Phase 1 implements the core and automated builds;
the React/TypeScript frontend is an empty scaffold pending Phase 2 approval.

```powershell
cargo test --locked
npm ci
npm run build
```

See [Phase 1 architecture, commissioning and build instructions](docs/phase-1.md)
and the [default grblHAL dual-Y profile](configs/default_hybrid_cnc.json).

Successful pushes to `main` publish an active prerelease named
[Latest Build](https://github.com/Sebba1976/Real-laser-cnc/releases/tag/latest-build).
The Windows installer currently opens an empty shell; machine-control UI follows
in Phase 2. Hardware configuration verification is required before homing.
