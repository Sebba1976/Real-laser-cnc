# Phase 3: workshop interface and inspection

The workshop theme uses charcoal/slate panels, explicit borders, tabular monospace
DRO/G-code values, and emerald/sky/amber/crimson Idle/Run/Hold/Alarm indicators.
Jog, Home/Square, Pause and E-stop controls have large hit areas and tactile states.
An emergency-stop button stays in the application header; modal workflows have
their own stop control. Below 850 px the layout stacks for tablet inspection.

## Inspect a job

Import geometry and configure layers as before. Generate G-Code Preview to see
the validated mode list, Z range and estimated motion time. Close the code dialog
and select **3D Isometric**, then **Fit job**, to inspect plunge moves, safe-Z
returns and individual depth passes. Drag to orbit; Shift-drag or middle-drag pans.
Wheel or two-finger pinch zooms around the gesture position. **Fit bed** resets
the view around the full machine envelope.

The camera is an orthographic 3D projection of Rust-generated XYZ segments. Depth
display defaults to Z ×4 and can be changed to ×1/×2/×4/×8. This is clearly marked
visual exaggeration; it never changes geometry, the profile or G-code. Rapids are
dashed neutral lines; cutting/engraving paths are solid layer colors. SVG/DXF
curves are flattened into G1 segments by the existing Rust importer/generator.

In **2D Plan**, select a layer to expose vertex handles. Drag a handle to edit
layout geometry; closing points remain joined. Grid sizes are 0.1/1/5/10 mm;
object snapping chooses the nearest enabled-layer vertex inside the screen-space
snap radius. A marker identifies the active snap. Dense paths expose up to 256
handles at a time. Geometry edits invalidate the preview and require new Rust
validation. The 3D view is for inspection, not geometry editing.

Runtime uses the actual serialized XYZ motion distances, modal feed rates,
plunge rates and profile rapid limit. It excludes unknown initial positioning,
acceleration, spindle spin-up, tool changes and operator time. It is a motion
estimate, not a controller execution-time prediction. The simulator intentionally
uses artificial acknowledgement latency instead of real-time motion timing.

## Machine Setup & Dual-Y Calibration

The setup modal has three steps: profile, live limit inputs and gantry calibration.
Connect using the selected toolbar connection, then press and release each input
with the machine stationary. X/Y1/Y2/Z cards track both observed transitions.
Samples older than 750 ms are shown as unreported. Simulated input buttons exist
only for Simulator connections, and hardware transports reject input injection.
The simulator rejects homing with a switch left asserted.

Standard GRBL `Pn:` reports asserted input pins and may be disabled in firmware.
The session therefore treats pin capability as unknown until it observes a pin
report. It then interprets absent standard XYZ pins as released. Independent Y2
remains unknown unless an explicitly mapped A/B pin has been observed, or explicit
four-input telemetry is supplied. See the upstream
[GRBL status-report specification](https://github.com/gnea/grbl/wiki/Grbl-v1.1-Interface#real-time-status-reports).
The simulator supplies an explicit `Lim:0000` extension in X/Y1/Y2/Z bit order. The UI never
uses motor position as a proxy for a switch. Reset clears capability history.

If hardware cannot report an input, check it at the controller and explicitly
acknowledge that in the calibration step. This does not turn an unreported input
into a verified telemetry reading. The existing firmware calibration and
independent-homing verification flags remain required by the Rust homing manager.
The test cycle requires fresh telemetry, no reported asserted input, Idle state
and a clear path. It runs the existing Home & Square command and reports success
only after the controller returns homed and Idle.

Disconnect to edit pull-offs, apply the profile, and reconnect before retesting.
The diagram exaggerates the difference in offsets and is not a measurement of
physical gantry squareness. Saving a profile does not write firmware-specific
settings; provision and verify controller calibration separately. Simulator
provisioning is confined to the virtual connection and never persisted as a
hardware commissioning acknowledgement.

## Shortcuts and pre-run review

| Key | Action |
| --- | --- |
| Arrow keys | One X/Y jog at the selected step and feed |
| PageUp / PageDown | One Z+/Z− jog |
| Space | Feed Hold / Resume |
| Escape | E-stop / controller soft reset |

Shortcuts ignore key repeats, modified key chords, form inputs and editable text.
Jog keys require connected, homed, Idle, no active operation and no open modal.
Hold/resume/reset continue to use the existing immediate-priority IPC controls.
While typing, use the visible E-stop button rather than Escape. Dialogs contain
keyboard focus; keyboard motion is suppressed during setup and review.

**Run Job** now requests a preflight preview from the *connected session's* Rust
profile. The checklist summarizes LASER/CNC SPINDLE mode, minimum/maximum Z,
validated soft limits and motion time. Two explicit acknowledgements are required
before **Start validated job**. Alarm, lost homing or disconnection invalidate the
acknowledgements. Changes to geometry/profile invalidate the review. Start still
calls the original `start_stream` command with the reviewed layer snapshot, and
Rust regenerates and validates the program again. Reported asserted limit inputs
also block preflight, streaming and jogging. E-stop remains unconfirmed/immediate.

## Compatibility and verification

Existing connection, motion, file and streaming IPC names/arguments are unchanged.
`preflight_job` and `set_simulator_limit` are additive commands. Preview results add
runtime, Z bounds, modes and validation metadata; status adds nullable limit inputs
and their sample timestamp. The core stays independent of Tauri/React.

```powershell
cargo test --locked
cargo test --locked --no-default-features
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
npm ci
npm run build
npm run tauri dev
```

The native Playwright suite attaches to a running Tauri WebView using the
[Phase 2 debugging setup](phase-2.md#verification). `npm run test:native` covers
legacy workflows plus 3D inspection, runtime/depth review, keyboard jog and typing
guards, E-stop during review, four-input diagnostics, test squaring, calibration,
vertex snapping and tablet layout. No physical machine is exercised by these
tests. The release workflow retains the active, non-draft `latest-build` policy.
