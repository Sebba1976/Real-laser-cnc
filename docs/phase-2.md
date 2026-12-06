# Phase 2: functional wireframe and IPC

The desktop binary owns `commands.rs`; it is not compiled into the reusable
`hybrid_cam_core` library. `machine.rs` owns controller sessions, `workspace.rs`
owns layer/preview generation, and `workspace/import.rs` parses vector files.
React contains presentation and interaction code, with no CAM math or protocol
streaming implementation.

## Try the simulator

```powershell
npm ci
npm run tauri dev
```

1. Import `src-tauri/tests/fixtures/square.svg` or draw a rectangle by dragging
   inside the bed. Shapes append to the selected layer; import adds named layers.
2. Select CNC in the layer table. The defaults use -5 mm target depth, 2 mm
   step-down, 5 mm safe Z and 120 mm/min plunge. Set the desired tool offset.
3. Open G-Code Preview / Export. Verify Z-2, Z-4 and Z-5. Close the dialog to
   see the generated paths; orange is cutting and dashed lines are positioning.
4. Connect to Simulator, then Home & Square Gantry. Y1/Y2 show 2.000/2.150 mm.
5. Run Job. For hold/resume/E-stop testing, choose more depth passes. E-stop
   clears motion, disables output and invalidates homing. Unlock and home again
   before running another job.
6. Jog with the step/feed selectors. Z-Probe uses negative incremental travel
   checked against machine bounds; virtual contact occurs halfway through travel.

Select/Pan drags the view; the wheel zooms, Fit bed resets it, and Tilt projects
depths in the preview. Shapes use machine coordinates in millimetres. The red
crosshair uses reported WPos; the DRO uses MPos. Independent Y2 is displayed only
when the controller reports it. Standard XYZ status frames do not reveal a
firmware-ganged second motor position, so hardware may show `—` for Y2.

Profile Load/Save and G-code Export use native file dialogs. The main import
button uses the OS file picker and sends file contents to the Rust parser. A
native Rust vector-import dialog command is also available. Profile editing is
disabled while connected; reconnect to apply changes. Changing pull-offs clears
firmware calibration verification. Simulator commissioning is confined to its
connection and is never persisted as a hardware verification flag.

## Controller ownership and safety

One reader routes controller status frames separately from command responses.
It queries status and emits `machine-status` at 8 Hz, and emits sent/received
`console-log` lines. The session rejects simultaneous normal operations. Realtime
hold/resume/reset bypass that operation lock and GRBL RX accounting. Priority
workers drain queued resets even when their streamer is dropped.

Run regenerates the validated program in Rust from the submitted layers. Preview
and Export use the same generator. Multiple layers form one program with one M2
at the end. Every motion remains in the active profile's bounds. Jobs require
successful homing and an Idle controller; a completed acknowledgement stream is
followed by a fresh Idle report before the UI reports job completion. Faults,
reset banners, missing status and disconnection invalidate homing. Reset recovery
waits for the reset banner so it cannot poison the next Unlock/Home response.
Disconnect and normal window close request reset before releasing the session.

MDI accepts `$H`, `$X`, `$$`, `M5`, `?`, `!` and `~`. Arbitrary MDI motion/modal
commands are rejected because they would bypass the validated coordinate and
operation-mode contract. Use the jog/probe/layer controls for motion. Hardware
must be commissioned with the positive X/Y machine coordinate convention in
[Phase 1](phase-1.md), correct rapid limits, laser S scaling and homing switches.
The application does not write firmware-specific calibration setting numbers.

## Import coverage and limits

SVG supports named groups, transform attributes, viewBox/physical root dimensions,
paths including curves/arcs, rectangles, circles/ellipses, lines and polylines.
SVG Y is converted from top-down to machine Y-up. Cubic/quadratic paths flatten
at 0.02 mm tolerance after transforms; circles use 128 segments. DXF supports
ASCII LINE, LWPOLYLINE, planar POLYLINE/VERTEX, CIRCLE and ARC entities grouped by
layer, in millimetres or inches (unitless DXF assumes mm). Unsupported entities,
text, references, nonplanar geometry, bulged polylines, clipping/masks and CSS
geometry rules must be converted/flattened first. They produce explicit errors.
Imports do not fetch linked files or execute content.

The Phase 1 convex contour-offset and rectangular-pocket restrictions remain.
Imports are limited to 8 MiB / 200,000 points; jobs to 128 layers / 200,000
commands. Unsupported geometry and excessive jobs fail before streaming.

## Verification

```powershell
cargo test --locked
cargo test --locked --no-default-features
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
npm run build
```

The native Playwright test attaches to the real desktop WebView, with no mocked
IPC and no browser installation required. On Windows, start a development app:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'
npm run tauri dev
```

In a second terminal run `npm run test:native`. This verifies import, CNC preview,
home, streaming, jog, hold/resume, E-stop and recovery over real IPC. Do not point
this development test at a hardware session; it requires a fresh disconnected
app and selects Simulator. Clear the debugging environment variable when done.

Development on Windows needs the native compiler prerequisites described in
Phase 1. This workstation was verified using portable GNU tools with an MSVCRT
runtime and LLVM's resource compiler wrapper; the release workflow uses MSVC.
Physical serial/WebSocket hardware still requires commissioning and testing.
No hardware motion was used for automated verification.

Phase 3 requires explicit review and confirmation.
