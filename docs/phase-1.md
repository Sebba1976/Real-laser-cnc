# Phase 1: core and build automation

The Cargo workspace at the repository root contains `hybrid_cam_core` in
`src-tauri`. Its library has no UI dependency. Tauri and its build script are
optional behind `desktop-app`; `src-tauri/src/main.rs` is the empty desktop shell.
React, TypeScript strict mode, Vite and Tailwind are configured for Phase 2. No
React components or machine-control IPC have been implemented.

## Build and verification

Install stable Rust and the native platform linker. Windows MSVC builds require
Visual Studio C++ Build Tools and the Windows SDK. Tauri also needs WebView2 on
Windows and the platform prerequisites documented at
https://v2.tauri.app/start/prerequisites/ on Linux/macOS.

```powershell
cargo test --locked
cargo test --locked --no-default-features
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
npm ci
npm run build
npm run tauri build -- --locked
```

Default library features include desktop serial and portable WebSocket networking.
Serial code is excluded on Android/iOS; use `--no-default-features --features network`
for a network-only engine. Mobile app packaging is reserved for later phases.
The CI test matrix runs on Windows, Ubuntu and macOS. Packaging currently targets
Windows NSIS and the plain executable. The shell is intentionally empty.

## Coordinate and operation contract

All profile dimensions, geometry, focus offsets, calibration distances and feeds
are expressed in millimetres and mm/min. `units` and `origin_corner` are display
metadata for Phase 2. CAM accepts **absolute machine coordinates** with X/Y minima
of zero and the profile's Z limits. It emits `G21`, `G90`, and `G53` on each motion
so a stale G54 work offset cannot invalidate bounds. A controller configured with
negative machine coordinates must have its profile/coordinate mapping adapted
before use; do not treat layout coordinates as machine coordinates.

Each operation explicitly selects laser (`$32=1`) or spindle (`$32=0`) mode, starts
with M5, and ends with M5/M2. Laser S values assume firmware `$30=1000`. For CNC,
max spindle RPM comes from the profile. Firmware rapid limits must be provisioned
at or below `max_rapid_rate`; G0 rates are governed by firmware, not F words.
The controller must be homed, idle and configured for this coordinate convention
before running a program. Tool-length compensation is cancelled (G49).

`generate` checks input and generated coordinates and returns a private-field
`ValidatedProgram`. Streaming only accepts this type and rejects a different
profile. Lines include the trailing newline in RX accounting; at most 127 of the
128 GRBL buffer bytes may be outstanding. `ok` consumes a pending line, whereas
status reports do not. Errors, alarms, banners and missing acknowledgements abort
and reset the session. A reset latches the session; create a new session and home
again before running another job. Never mix external writes with a Streamer.

The high-priority worker sends reset (0x18), feed hold (!) and resume (~) without
waiting for G-code acknowledgements or RX capacity. A normal transport write is at
most one line. Serial uses a separate reader handle with a 25 ms OS timeout;
WebSocket writes have a 250 ms bound. Transport congestion can still delay a byte
already in the OS/network. Ctrl-X is the controller's software reset; a physical
emergency-stop circuit remains a separate hardware function.

Contour/profile radius compensation currently supports closed, strictly convex
simple polygons using miter offsets. Concave, degenerate, self-intersecting and
collapsed offsets are rejected. On-line paths can be open. Pocketing supports
axis-aligned rectangles with raster clearing and a finishing perimeter. Drill
layers drill each supplied point with a full safe-Z retract between depth passes.
General polygon pocketing and more advanced cutter geometry remain future work.
Soft limits cover the commanded tool centre, not the cutter/fixture envelope.

## Dual-Y commissioning

The sample JSON defaults both verification flags to **false**. A firmware name
does not prove motor mapping, homing switch independence or calibration values.
Before enabling `firmware_calibration_verified`, provision and verify Y1/Y2
pull-offs in the actual grblHAL driver configuration or FluidNC motor YAML.
The manager records those values in the sequence and issues firmware-native $H;
it deliberately does not invent cross-firmware setting numbers. See the upstream
grblHAL settings definitions and FluidNC machine configuration for the hardware's
specific firmware version. The simulator models those provisioned values.

Manual alignment requires independently homable linear Y and A/B axes, separate
switches, and `independent_axis_homing_verified`. It homes the machine, homes each
Y/slave axis, then applies bounded absolute differential pull-offs. Firmware
still needs to implement and configure the per-axis homing behaviour and slaving
for normal coordinated motion. Y2 is a motor name, not a G-code axis, so manual
Y2 commands and stock GRBL dual-Y configurations are rejected. The manager waits
for each acknowledgement and final Idle status. It never automatically unlocks
an alarm. Simulator motor positions are available independently in snapshots;
standard status XYZ remains XYZ, with a simulator Y2 extension.

## Rolling release

Every push to main, or manual dispatch on main, runs tests and frontend build.
Only successful tests permit publication. The workflow builds the Windows
installer first, moves `latest-build` to the tested commit, removes previous
assets (including old version filenames), and publishes `Latest Build` with
`releaseDraft: false` and `prerelease: true`. Publication is serialized. Repository
Actions must be enabled with a writable GITHUB_TOKEN; `contents: write` is set.
The first successful push is required to verify hosted runners and release access.

Phase 2 requires explicit user confirmation.
