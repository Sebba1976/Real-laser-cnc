# Real Laser CNC — Operator Manual

Machine setup, daily operation and troubleshooting

Edition: 13 December 2026. Covers the current Phase 3 desktop application. Start with the simulator walkthrough in section 3. Commission physical equipment using section 4 before running a job.

This manual describes the implemented controls. It does not supply machine-specific wiring, feeds, spindle calibration or laser exposure settings. Keep the machine manufacturer's instructions and the controller configuration backup with this guide.

## Contents

1. Safety and current operating limits
2. Installation and workspace
3. First job in the simulator
4. Set up a new physical machine
5. Dual-Y calibration and switch checks
6. Import artwork and configure operations
7. Preview, run, pause and stop
8. Jogging, probing and the console
9. Troubleshooting
10. Machine setup record and daily checklist
11. Application updates
12. References and technical notes

## 1. Safety and current operating limits

### Stop controls

**For a hazardous situation, use the machine's physical emergency stop.** The application's E-STOP sends the controller's `0x18` soft reset through the priority channel. It depends on a working computer, connection and controller; it is not an independent safety circuit or a guaranteed removal of spindle/laser power.

| Control | Intended use | What to do next |
| --- | --- | --- |
| Pause (!) | Request a controlled feed hold. Do not assume it turns the laser/spindle off. | Wait for Hold and assess the machine before Resume. |
| Resume (~) | Continue a held job when the situation is safe. | Monitor motion. It cannot recover a reset or disconnected job. |
| E-STOP | Request an immediate controller soft reset, cancelling the stream. | Investigate, restore a safe machine, unlock if appropriate, then home again. |
| Disconnect / close | End the session; the application requests a reset. | Treat the job as interrupted. Do not use disconnect as pause. |

Keep independent guards, interlocks and emergency isolation operational. Secure work and tools, provide suitable extraction and fire precautions, and use the machine/laser manufacturer's required protection. Do not leave an operating machine unattended. Keep people outside moving axes and beam paths, including during homing and probing.

### Coordinates: read this before hardware use

**Generated jobs use absolute machine coordinates in millimetres (`G53`), not a stock-relative work zero.** The header selects `G21 G90` and cancels tool-length compensation with `G49`. Setting G54/work zero elsewhere does not relocate these jobs. The origin-corner selector is layout metadata and does not mirror, translate or reverse coordinates. The profile's units field does not convert machining values to inches.

The allowed tool-centre envelope is X = 0 to X max, Y = 0 to Y max, and Z = Z min to Z max. CNC Safe Z must be nonnegative; Target Z must be negative. Z min must be at or below zero and Z max at or above zero. These numerical checks do not establish where the real tool tip, stock or fixtures are.

Standard GRBL commonly uses negative machine coordinates after homing. See the [GRBL coordinate-system explanation](https://github.com/gnea/grbl/wiki/Frequently-Asked-Questions#why-is-all-of-the-machine-space-in-negative-space). That convention may be incompatible with this application's positive X/Y envelope and nonnegative Safe Z. **Do not run hardware until a qualified operator has verified compatibility.** Do not disable limits, reverse wiring or redefine a datum simply to suppress an application error. Some machines need coordinate-mapping functionality that this version does not provide.

**CNC step-downs begin at machine Z = 0.** A target of −5 with a step-down of 2 produces −2, −4, −5 mm. It does not mean “5 mm below whichever surface I touched.” If the surface is at machine Z = −20 and the intended bottom is −23, a target of −23 with a 1 mm step-down produces 23 depth passes from −1 through −23, including air passes. If the surface is above machine Z = 0, the first negative-Z plunge can cross more material than the requested step-down. Stop and resolve the coordinate strategy before machining.

Laser Focus Z is also an **absolute machine Z coordinate**, despite the JSON field name `z_focus_offset`. Probe contact does not automatically establish stock zero, plate thickness or tool length. Changing a cutter's stick-out can invalidate the physical tip reference even when the displayed coordinates are unchanged.

Soft-limit validation checks coordinates and generated offsets. It does not detect clamps, collisions along a rapid, cutter-body clearance, missing steps, stock thickness, laser focus, or physical gantry squareness. Allow room for the entire cutter, not only its centre.

### Output power and mixed modes

Laser jobs use `$32=1`, `M4` or `M3`, and S0–S1000. The controller must be commissioned for that laser scale (`$30=1000` on compatible GRBL configurations). CNC jobs use `$32=0` and `M3 S…` with spindle RPM. The app does not automatically reconfigure `$30`, spindle drivers, relays or tool selection between modes. Firmware output scaling is described in [GRBL configuration](https://github.com/gnea/grbl/wiki/Grbl-v1.1-Configuration#30---max-spindle-speed-rpm).

Use separate laser and CNC jobs unless the controller's mode-specific scaling, output routing and physical tool arrangement have been verified for the entire sequence. A valid mode banner alone does not prove the correct physical device is enabled. This version has no automatic tool change or spindle spin-up dwell configuration.

## 2. Installation and workspace

Download the Windows installer from [Latest Build](https://github.com/Sebba1976/Real-laser-cnc/releases/tag/latest-build), install it and launch Real Laser CNC. Latest Build is a prerelease; retain a known working version and back up profiles before updating. Inspect a new build in the simulator first.

For a source checkout with the documented development prerequisites already installed, run `npm ci`, then `npm run tauri dev` from the repository folder. See `docs/phase-1.md` for build prerequisites. A plain `npm run dev` browser window does not provide the native Rust machine controls.

| Workspace area | Main functions |
| --- | --- |
| Top toolbar | SVG/DXF import; Select / Pan and drawing tools; profile Load/Edit/Save; connection; preview/export; Machine Setup. |
| Centre workspace | Bed grid, geometry, selected vertex handles, generated paths and live WPos crosshair; 2D/3D inspection. |
| Cuts / Layers | Enable layers, select Laser or CNC, edit operation settings, names and colours. |
| Machine control | MPos DRO, WPos, jog pad, home/square, unlock, run, hold/resume, E-STOP, probe and console. |

Idle is green, Run blue, Hold amber and Alarm red. Read the state text as well as its colour. The main DRO is MPos: X, Y1, Y2 and Z. A dash for Y2 means independent telemetry is unavailable; it does not prove a motor is stationary or aligned. WPos is displayed separately and drives the crosshair. With nonzero controller work offsets, that marker is not the same coordinate reference as the generated G53 job.

**Saving a profile saves machine JSON only.** This version has no project save/reopen facility for the current geometry and layer settings. Keep original SVG/DXF files and record operation settings before closing or reloading. G-code export is not an editable project backup.

## 3. First job in the simulator

The following values are a software demonstration, not feeds or depths approved for hardware. Select **Simulator** explicitly before connecting; check that the connected machine reads Simulator.

1. Launch the desktop app. Keep the default dual-Y grblHAL sample profile (600 × 900 mm; Z −100 to +50 mm).
2. Select Simulator and click Connect. Open Machine Setup → Limit inputs. Press and release each simulated X, Y1, Y2 and Z switch using its buttons. Each card should show a completed press/release check; leave every switch released.
3. Open Gantry squaring and click Run test squaring cycle. Expect Passed, Idle and Homed. The simulator provisions its own virtual calibration acknowledgements; this does not commission or save verification for hardware. Close the dialog.
4. Import a simple rectangle SVG with known millimetre dimensions, or choose Rectangle and drag a rectangle well inside the bed. To make a reproducible import, save the small SVG below as `simulator-rectangle.svg` and import it.
5. Select its layer. Switch Mode to CNC; choose Contour and On line. Set tool diameter 3 mm, Speed 600 mm/min, Target Z −5 mm, Z step-down 2 mm, Safe Z 5 mm, Plunge 100 mm/min and Spindle 12000 RPM. These values fit the sample profile.
6. Click G-Code Preview / Export. Inspect absolute G53 moves, safe-height retracts, and depth passes at −2, −4 and −5 mm. Use 3D Isometric and leave Rapids visible. Close the preview when finished.
7. Click Run Job. Review the mode, Z range and soft-limit result. Read and select both acknowledgement boxes, then Start validated job. Watch Run and changing positions; successful completion returns to Idle and logs Job complete.
8. Run again and try Pause, then Resume while a job is active. For an E-stop exercise, use enough passes or a longer path to keep the simulator busy, start it and click E-STOP. The job must be interrupted, not merely held; homing is invalidated. Release any simulated inputs, resolve the alarm, unlock if needed and home before another job.
9. For a laser comparison, switch the layer to Laser (this resets its operation values). Set Cut, Speed 1000, Max power 10%, Passes 2, Focus Z 0 and M4 dynamic. Preview `$32=1`, laser passes and S100. Run only in Simulator for this exercise.

```xml
<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
  <rect x="20" y="20" width="40" height="30" fill="none" stroke="black"/>
</svg>
```

The simulator verifies application workflows, virtual switches, limits and reset handling. It does not validate real wiring, motor direction, acceleration, torque, cutter loads, spindle speed, beam output or network reliability.

## 4. Set up a new physical machine

### 4.1 Commission the controller first

Have a competent person commission the hardware using the machine and controller documentation, with the tool output safely isolated as the manufacturer requires. Back up the original firmware settings/configuration. Record board model, firmware version, axis assignments, measured travel, steps per millimetre, direction, homing order, switch polarity, motion limits and output routing.

Verify the physical emergency stop, guards, spindle/laser shutdown and probe circuit independently of this application. Confirm both Y motors move together and that each homing input belongs to the correct motor. Use the controller's supported commissioning tools for firmware settings; the app's MDI deliberately rejects arbitrary configuration and motion commands.

The controller must report coordinates in millimetres (for standard GRBL, `$13=0`; check the equivalent for your firmware). Configure compatible real-time position/status reporting. Verify the actual machine-coordinate range, with the installed tool reference, against section 1. A profile cannot correct firmware direction, travel, output scaling or coordinate conventions.

The app reads `$$` and `$I` after connection. In Machine Setup, use **Read controller settings** to refresh these actual stored settings. A rejected read displays the controller error without automatically resetting an otherwise idle connection. To import the values, disconnect, open Machine profile and choose **Use read settings in profile**. Review the proposed X/Y travel, feed/rapid ceiling, S maximum and detected dialect, then Apply profile, Save and reconnect. Missing values retain previous fields. No controller settings are overwritten.

Readback does not infer coordinate origins, installed Z hardware, motor cloning, independent switches, E-stop wiring or squaring calibration. Numeric travel size is not proof of compatible machine coordinates. Set those installation choices manually and retain the commissioning checks above.

### 4.2 Create a distinct profile

Start with **Machine family / model → Use machine starter** in Machine profile. The catalog provides common GRBL, grblHAL and FluidNC arrangements and nominal Genmitsu/Ortur models, with source links and a list of installation-specific checks. Guided mode hides inactive settings; **Show all machine settings** restores them. Generic travel/rate values are retained placeholders until readback or measurement, and named models still require revision/coordinate verification. See [Common machine and material starters](starter-presets.md).

Set **Installed laser module** to the actual supported module, or leave Other for an unidentified/different module. Do not use a CH340 USB bridge name or electrical input wattage as the optical-module identity. For XY-only starters the inactive Z envelope is zero; fitting Z later requires entering its actual travel/reference.

1. Disconnect before editing. Load `configs/default_hybrid_cnc.json` as a starting structure or edit the selected profile. Give the profile a unique machine name.
2. Open Edit → Machine profile. Select the actual dialect: grblHAL, FluidNC or GRBL 1.1. Do not select grblHAL simply to enable dual-Y features on stock GRBL.
3. Enter measured usable tool-centre limits with a conservative margin from physical stops. Confirm X/Y begin at machine zero, not an arbitrary work origin. Enter the verified Z envelope and suitable feed, rapid and spindle ceilings.
4. Configure the actual motor arrangement and squaring method (section 5). Leave verification boxes clear until the stated hardware checks have actually been completed.
5. Click Apply profile. Then click toolbar Save and choose a descriptive JSON filename. Apply selects the edited profile in the app; Save writes it to disk. Keep the firmware backup alongside it.
6. Reconnect with this selected profile. After changing limits, dialect, tool reference or calibration, regenerate previews and home again before running.

| Profile field | Meaning and setup requirement |
| --- | --- |
| Bed X max / Bed Y max | Positive upper machine-coordinate bounds in mm; lower bounds are fixed at 0. Not a stock-size field. |
| Z min / Z max | Absolute machine-coordinate envelope; must include zero. A nonnegative Safe Z must be physically achievable and clear of obstructions. |
| Max feed | Upper permitted cutting, plunge, jog and squaring feed in mm/min. Select from verified machine capabilities. |
| Max rapid | Nominal rapid rate used for estimates. G0 speed is controlled by firmware; this value does not clamp actual rapids. |
| Max spindle | Upper allowed requested spindle RPM. It does not calibrate the spindle drive or S-output scale. |
| Origin corner | Layout metadata only. Does not transform job placement or firmware homing. |
| Dual Y / slave axis | The real arrangement: native second motor Y2, or independently homable linear A/B. A/B must not represent a rotary axis for the manual routine. |
| Pull-offs / squaring feed | Verified distances and feed for the selected method; not generic settings to copy from the sample. |

The sample's 2.00/2.15 mm pull-offs, dimensions and rates are examples only. The sample JSON intentionally starts with both hardware verification flags false. Profile JSON `units` should remain `mm` for this workflow.

### XY laser machines and installed equipment

For a GRBL 1.1 machine with a laser, shared Y drive and no Z motor, select **Use GRBL 1.1 XY laser preset** in Machine profile. It enables Laser module fitted, disables Spindle fitted and Z axis fitted, and selects ordinary homing with independent squaring Disabled. Review actual dimensions from controller readback. Without Z hardware, CNC, Z jog and probing are rejected; Focus Z must be zero and generated laser motion omits Z words.

Firmware must itself support XY-only homing. The preset cannot change a GRBL build that would otherwise seek a missing Z switch. Two switches at opposite ends of X may share one reported X input. A single Y switch and cloned Y motors do not permit independent Y1/Y2 squaring.

For this preset, the main homing button reads **Home machine ($H)**. Home & Square Gantry is used when an independent squaring method is configured.

Tick **Laser module fitted** and/or **Spindle fitted** to describe commissioned equipment. Set **Physical E-stop connected** and **Physical E-stop contact: NO/NC** manually. These save installation records; they do not invert pins, disable alarms or prove the safety circuit. Standard GRBL has no universal runtime E-stop polarity setting. Verify the board's Reset/power-isolation circuit separately. For grblHAL, consult its driver-specific input masks rather than copying another board's settings. Unticking E-stop connected never bypasses an active alarm or disables the application's soft-reset button.

### 4.3 Connect safely

For **Serial**, select Serial, refresh ports, select the correct port and enter the controller's configured baud rate. The UI starts at 115200; verify it for your controller. Close other senders that may own the port. Install the controller manufacturer's USB driver if required. Click Connect and confirm fresh, plausible status before motion.

For **WebSocket**, select WebSocket and enter the controller's actual G-code endpoint, including its scheme, port and path. The displayed `ws://192.168.1.100:81/` is a placeholder, not a discovered address. A controller's web configuration page is not necessarily its G-code socket. Use a trusted local network and confirm controller-compatible text/status framing. This application does not provide an authentication configuration dialog or a generic raw-TCP connection selector.

For either connection, verify switch inputs while stationary (section 5), then perform the guarded homing/squaring checks. Do not move merely because Connect succeeded. Unknown or implausible coordinates must be resolved before use.

### 4.4 Acceptance before the first cut

1. Verify repeatable homing and physically measure gantry squareness. Confirm all switches release after pull-off and the app reports Homed and Idle.
2. With the cutting output safely isolated, verify small 0.1 mm jogs in each permitted direction, then measured distances within clear travel. Confirm direction, scale, bounds and tool reference using independent measurements.
3. Document the stock surface and intended bottom in **machine coordinates**, tool stick-out, fixture heights and all retract/travel clearances. Check the full Z-from-zero pass sequence, not only the final depth.
4. Preview a simple job. Perform a controlled dry run with outputs isolated and a verified clear path. The app has no automatic safe “air cut” transformation; do not assume a preview or output-off job changes the commanded Z travel.
5. Verify laser/spindle routing, commanded scale, shutdown and any required spin-up procedure according to the machine manufacturer. Recommission when changing between laser and spindle operation.
6. Only after these checks pass, run a supervised test in suitable scrap using proven machine/tool/material settings. Stop on unexpected motion, output or sound and investigate before restarting.

Do not sign off a machine solely from a green soft-limit banner or a successful simulator test.

## 5. Dual-Y calibration and switch checks

### Select a supported method

**FirmwareAuto** delegates independent motor homing/squaring to the controller using `$H`. Provision and verify the real Y1/Y2 switch assignments and pull-offs in firmware first. Enter matching profile values and acknowledge Firmware Y1/Y2 calibration verified on hardware only after that work is complete. Saving/applying profile offsets does not write controller calibration. For controller-specific behaviour, consult [grblHAL configuration](https://github.com/grblHAL/core/wiki) and [FluidNC homing and limit switches](https://github.com/bdring/fluidnc-wiki-content/blob/main/config/homing_and_limit_switches.md).

**DualSwitchManual** requires verified independently homable Y plus linear A or B, with independent switches and controller support for the selected per-axis homing commands. The routine sends M5, `$H`, `$HY`, `$HA` or `$HB`, establishes absolute millimetre modes, then commands a G53 Y/A-or-B pull-off move at squaring feed. Those final pull-off numbers are absolute machine coordinates. They must match the verified controller reference; they are not arbitrary incremental nudges. A generic cloned Y output is insufficient. Select the Independent Y + A/B switch homing verified checkbox only when this exact arrangement is proven.

**Disabled** performs ordinary homing without the app's squaring routine. Stock GRBL 1.1 cannot use this app's independent dual-Y alignment sequence. Disabling squaring does not make an unverified dual-motor gantry square.

### Check each switch

1. Open Machine Setup → Limit inputs with a stationary machine and fresh telemetry. Follow the manufacturer's procedure for safe access; do not reach into energised hazards.
2. Actuate X, Y1, Y2 and Z inputs one at a time where safe. Verify that the intended card changes to TRIGGERED, then RELEASED after release. A completed check requires that order within this session.
3. In Simulator, use Press/Release buttons instead of physical switches. On hardware there are no virtual switch-injection buttons.
4. If a card remains UNREPORTED, independently verify the input at the controller. Shared Y reporting cannot prove two independent Y switches. The Unreported inputs checked at the controller acknowledgement permits a test after that external check; it does not turn missing telemetry into verified data.
5. Leave all inputs released. On Gantry squaring, click Run test squaring cycle only with clear travel, fresh status, Idle and the correct connected profile. A Passed result means the routine completed and returned homed/Idle; measure physical squareness separately.

Known asserted inputs block the test. Freshness is checked against recent status (750 ms); data loss is not a switch release. Reset, alarms or a changed connection require renewed checks. Changing offsets clears the displayed cycle result.

On some hardware, manually actuating a switch raises a hard-limit alarm and clears the wizard's session proof. Follow that controller's safe recovery procedure and record the input test independently. Do not disable hard-limit protection just to retain a green wizard indicator.

### Refine squareness

Use the manufacturer's mechanical measurement method, for example a suitable reference square or independently measured test pattern. The diagram exaggerates the pull-off difference and is not a sensor reading. Do not assume the sign of a correction without verifying which side moves and in which direction.

Change calibration only while disconnected. For FirmwareAuto, update and verify the corresponding firmware configuration using its supported tools, then enter matching values and renew the acknowledgement. Apply, save, reconnect and repeat homing and measurements. Make small controlled corrections appropriate to the machine; never copy the sample offset difference as a universal calibration.

## 6. Import artwork and configure operations

### Geometry and placement

Use Import SVG / DXF for vector files. Confirm known dimensions and placement on the bed before previewing. The import is not an automatic fit-to-bed or work-origin alignment operation. There is no arbitrary numerical translate/scale dialog; prepare accurately placed geometry in the source editor or edit available vertex handles in 2D. Preserve original artwork.

SVG supports supported geometric elements and paths, transforms, and root size/viewBox scaling. Convert text to paths and flatten unsupported constructs before export. Embedded images, reusable `use` objects, clipping/masks, nested viewports and geometry supplied through unsupported CSS are rejected rather than silently approximated. Engrave follows vector paths; it is not bitmap raster engraving or automatic area hatching.

DXF import supports ASCII LINE, LWPOLYLINE, POLYLINE/VERTEX, CIRCLE and ARC. Supported unit information is mm/inch; unitless drawings are assumed mm. Export unsupported splines/blocks as supported planar geometry; bulged and nonplanar entities are rejected. Import is limited to 8 MiB and 200,000 points. Curves become line segments, so inspect the result and simplify excessive detail in the source editor.

Rectangle, Circle and Line tools create geometry by dragging in 2D. A new path is appended to the selected layer, or creates a new laser layer if none is selected. Check the layer after drawing; primitives do not automatically get separate machining settings. Select / Pan lets you select a shape or drag vertex handles. Grid snapping and endpoint snapping affect placement/editing, not the real machine's position accuracy.

### Laser profile library and preset layers

Use **Laser profile library** in Cuts / Layers to apply and save reusable laser recipes. The palette provides shortcuts to saved profiles and four example templates: line cut, multi-pass cut, vector engrave and score/mark. Their warm/cool colors distinguish starting operation types and remain editable. Examples are not calibrated material recipes.

Select imported artwork's layer and choose **Apply to selected layer** to copy recipe settings and color without changing its name or geometry. **New preset layer** creates an empty layer for drawing; it starts disabled and enables when the first shape is drawn. **Copy geometry to preset layer** makes a separate operation from existing paths. Use **Earlier/Later** to set the real output order, for example engraving before a final cut.

Configure tested layer settings, then use **Create from selected layer** and **Save as new profile**. Store a name, material, optional thickness and notes. Thickness is descriptive metadata, not a Z command. A machine restriction can prevent accidentally applying another machine's recipe. Removing that restriction or saving for another machine requires reviewing the actual settings first.

**Update stored profile** changes the saved recipe without changing existing job layers. Layer edits do not update the saved recipe either. Custom profiles are saved automatically and survive restart. Export/import library JSON to transfer them to another computer; import merges matching recipe identifiers. This is separate from the machine-profile file and does not save project geometry. Built-in templates are read-only; save a new copy to customize them.

All speeds are mm/min. Multiply mm/s values from another application by 60 before entering them here. Vector engraving follows outlines; it does not provide LightBurn Fill, Offset Fill or image raster engraving. LightBurn `.clb` files are not accepted as this app's library JSON. See [Laser profiles and LightBurn workflow research](laser-presets-and-lightburn.md) for the researched options and supported workflow.

Expand **Manufacturer material starters** for sourced line-cut recipes matched to the configured laser module, or a generic diode test-mark starting point. **Use and review starter settings** fills the supported process fields while preserving Focus Z. Review the source conditions, test an offcut and save a named custom copy. Source/module notes are retained. A changed module invalidates old saved-recipe bindings; existing job layers keep their copied numbers and must also be reviewed for the new hardware.

### Laser layer settings

Enable the layer, choose Laser, then Cut or Engrave. Set Speed in mm/min, Max power from 0–100%, integer Passes, absolute Focus Z, and M4 dynamic or M3 constant power as supported by the commissioned controller. Both operations follow the supplied vector paths. Confirm power scaling, focus and safe material settings independently. The generator turns output off for positioning and ends paths with M5; this does not replace physical interlocks.

### CNC layers

Choose CNC and an operation. Switching Laser/CNC loads that mode's defaults, so recheck every value. Set tool diameter, Speed, negative absolute Target Z, positive Z step-down, nonnegative Safe Z, Plunge rate and Spindle RPM. Feed requests must fit the profile. Preview before changing to another layer or mode.

Rust requires both Spindle fitted and Z axis fitted for CNC, and Laser module fitted for laser operations, including layers imported before those machine settings changed.

| Operation | Supported use and restrictions |
| --- | --- |
| Contour, On line | Tool centre follows supplied paths, including supported open paths. No radius compensation. |
| Contour, Inside / Outside | Tool-radius compensation for simple, closed, strictly convex polygons. Concave/self-intersecting/open compensated geometry is rejected. Check clearance after offset. |
| Pocket | Raster/finishing paths for axis-aligned rectangles. Set positive stepover appropriate to the actual cutter and inspect coverage. It is not general polygon pocketing. |
| Drill | Drills supplied geometry points with depth passes and clearance moves. Every supplied point is a drilling location; a circle perimeter is not interpreted as one centre hole. |

For Drill, inspect the full hole count and positions. A line contains two endpoint locations and a tessellated circle contains many vertices. Do not assign Drill to a circle expecting a single hole. If the available geometry cannot represent the required locations safely, do not run that job.

### Low-power centering and framing

The **Laser alignment & frame** panel appears when Laser module fitted is enabled. Expand **Center / frame controls** to use it. Home, position the head with validated jog controls, and wait for Idle. Verify the physical output, guarded area and material, then select the safety acknowledgement. Low power is not eye-safe and can still mark or ignite material.

Set Alignment power to 0.1–5% (default 1%). **Center beam pulse** fires at the current position for the selected 0.1–5 seconds, with timed firmware shutdown queued automatically. Jog with the beam off and pulse again to check centering. Every assist operation reads actual output scaling and requires `$13=0`, `$30=1000` and `$31=0`. It does not silently change those values; commission them using the controller's supported configuration tool first.

Choose **Bounding rectangle** or **Actual outlines**, and **Whole enabled project** or **Selected items**. For selected framing, tick individual path items or use **Use selected layer** to select that layer's paths. Click Frame project or Frame selected items. Frames follow source geometry, not CNC cutter offsets, for one pass at the chosen feed and current machine Z. They do not change focus height or automatically return to the starting position. Output is off between separate paths and at completion. Empty selections, unsafe coordinates and estimated frame motion over 120 seconds are rejected before output is enabled.

**Stop beam / reset** uses the priority soft-reset channel and invalidates homing. Use the physical emergency stop for hazards. Feed Hold does not guarantee beam shutdown. After reset, investigate and home again before further alignment or machining.

## 7. Preview, run, pause and stop

### Inspect a generated job

Click G-Code Preview / Export after editing enabled layers. Invalid geometry, unsafe coordinates or invalid settings produce an error and must be corrected. Geometry outside the bed is rejected even if you expected compensation to move it back inside.

Use Fit bed to orient yourself or Fit job for detail. In 2D, drag empty space to pan and use the wheel or pinch to zoom. In 3D Isometric, drag to orbit, Shift-drag to pan, and wheel/pinch to zoom. For touch use pinch/pan gestures; use 2D for geometry editing. Depth display ×1/×2/×4/×8 changes vertical exaggeration only, not G-code. Solid layer-coloured paths are cuts; dashed G0 paths are rapid travel. Keep Rapids visible when checking clearance.

Check the entire sequence: initial vertical clearance, XY positioning, plunges, depth passes, return travel and transitions between layers. CNC starts with a vertical move to Safe Z at the machine's current XY; that initial location must also be safe. Laser focus positioning is not a CNC clearance routine. A 3D line display does not model stock or the cutter body.

The runtime is an approximate motion estimate. It excludes unknown initial positioning, acceleration, spindle spin-up and operator time; firmware rapid settings and controller behaviour affect actual duration. It is not a completion guarantee.

Use Export in the preview to save G-code. Treat an exported file as a specific snapshot; regenerate it after editing. Editing or sending that file elsewhere falls outside this app's validated job workflow. There is no arbitrary G-code-file import/resume feature here.

### Run a reviewed job

1. Confirm the correct machine/profile and physical tool mode. Home & Square Gantry; wait for Homed and Idle. Verify workholding, output controls, coordinate mapping, tool reference and clear travel.
2. Click Run Job. Rust preflight regenerates the enabled layers against the connected profile. Review ACTIVE MODE, Z TRAVEL, soft-limit status and estimated motion time.
3. Check I reviewed the active mode, tool/focus and Z travel, and Work area, material and tooling are ready for motion, only after completing those checks. Click Start validated job.
4. Monitor the machine and console. During the run, editing and ordinary motion actions are locked. Hold, Resume and E-STOP use the real-time control path.
5. Treat the job as finished after the controller returns Idle and the console reports completion. Verify output is off and moving parts have stopped before approaching the work.

Pause requests Hold; wait for the state response before intervention. Resume is for the same held session only. After E-stop, power loss, reset, a fault or disconnect, do not attempt to continue from an arbitrary line. Resolve the cause, inspect tool/work/position, unlock if needed and home. Decide whether a complete rerun would double-cut, drill twice or cross damaged material before generating a new job.

## 8. Jogging, probing and the console

### Jogging and keys

Jogging requires connected, homed, Idle and no other operation. Select 0.1 / 1 / 10 / 50 mm step and a verified Jog feed, then click X±, Y± or Z±. Begin at 0.1 mm when commissioning. The app validates the destination against the profile, but cannot see nearby obstacles.

| Key | Action |
| --- | --- |
| Left / Right | X− / X+ jog by the selected step. |
| Up / Down | Y+ / Y− jog by the selected step. |
| PageUp / PageDown | Z+ / Z− jog by the selected step. |
| Space | Feed Hold or Resume according to state. |
| Escape | Controller soft-reset E-stop. |

Shortcuts are suppressed while typing in form controls or editable text; do not depend on Escape while an input has focus. Jog keys are also guarded during modal dialogs and busy operations. Use the visible E-STOP button or the physical emergency stop as appropriate. Keys are discrete steps, not continuous hold-to-jog commands.

### Z probing

Expand Z-Probe. Set a negative Probe travel and positive Probe feed, both appropriate to the verified probe circuit and available clear travel. Ensure the entire potential probe stroke is within limits and cannot hit an obstacle if contact fails. Click Z-Probe and monitor contact; remove the plate/clip safely afterwards.

This is a contact move, not an automatic work-zero or tool-length setup wizard. It does not account for plate thickness or modify the job's G53 coordinates. The simulator reports contact halfway through the requested travel; that behaviour is not a physical probe validation. A probe failure invalidates normal operation until investigated.

### Console and manual commands

Expand Controller console to inspect sent, received, application and error lines. Only the latest 500 lines are retained; copy relevant lines promptly when troubleshooting. The MDI input accepts the restricted set `$H`, `$X`, `$$`, `M5`, `?`, `!` and `~`, subject to session safety gates. Use Home & Square Gantry for the commissioned startup sequence. `$X` clears an alarm lock when appropriate; it does not fix the cause or make the machine homed.

Use the validated jog, probe and job controls for motion. Rejected configuration commands or arbitrary G-code are intentional protection, not a broken terminal. Use the controller's supported configuration tool while the app is disconnected when firmware changes are necessary.

## 9. Troubleshooting

If motion or output is hazardous, make the machine safe first. Preserve the exact error, state, profile, firmware version and recent console lines. Do not repeatedly unlock or rerun while the cause is unknown.

| Symptom | Check and corrective action |
| --- | --- |
| Controls show a Rust engine / desktop-app notice | Launch the installed desktop app or `npm run tauri dev`. A browser-only Vite session cannot operate the native backend. |
| No serial ports / cannot open port | Verify controller power, USB cable, manufacturer driver and port refresh. Close other senders. Check the selected port and baud. Reconnect only after the machine is safe. |
| Access denied opening COM port | Close other CNC senders, serial monitors and duplicate app instances. Disconnect now waits for the serial reader and releases its handle. If the problem persists, check the selected port/driver and reconnect the powered controller safely. |
| Settings read rejected / access not allowed | Inspect the exact controller error, alarm/input state and firmware permissions. Critical alarms may restrict commands. The app does not auto-unlock or invert E-stop inputs to force a successful read. |
| WebSocket will not connect | Verify IP, network, scheme, port and G-code socket path against the controller configuration. Check firewall/service availability. A web page URL may be the wrong endpoint. |
| Connected but stale/implausible coordinates | Stop. Verify reporting units, status format and firmware coordinate convention. Never compensate by enlarging profile limits blindly. |
| Run Job or jog is disabled | Require connected, Homed, Idle, no active operation and, for a job, an enabled layer. Clear a Hold/Alarm appropriately; reset or reconnect requires homing again. |
| Review dialog will not start | Check both acknowledgements and live controller eligibility. A changed job/profile requires a new review. Resolve validation errors; checkboxes cannot bypass them. |
| SoftLimitExceeded on X or Y | Inspect negative/out-of-bed source points, incorrect import units and tool-radius offsets crossing the envelope. Correct placement/geometry or use a genuinely compatible commissioned machine. |
| SoftLimitExceeded on Z / invalid CNC depth | Check absolute Focus/Target/Safe Z against physical machine coordinates and the profile. CNC target must be negative, Safe Z nonnegative and step-down positive. Stock work zero does not relocate G53 moves. |
| Shape size or location is wrong | Check SVG root size/viewBox or DXF units; unitless DXF is mm. Origin corner does not transform geometry. Correct the source drawing; changing bed dimensions is not scaling. |
| SVG/DXF rejected | Convert text to paths, simplify supported planar geometry and remove unsupported constructs. Use ASCII DXF. Check the 8 MiB / point limits and the exact importer error. |
| Offset / pocket generation rejected | Use supported convex closed contours for compensation or axis-aligned rectangular pockets. Do not bypass by changing limits. Use On line only if centreline machining is actually intended. |
| Unexpected holes / excessive drill time | Drill treats vertices as locations. Inspect point count; do not use a circle outline as a single hole. Correct geometry and preview every location. |
| Excessive passes / preview too large | Recheck machine-Z target versus stock surface, step-down and laser pass count. Simplify geometry or split the job. Do not increase step-down beyond proven tool/material capability merely to reduce commands. |
| Firmware calibration verification required | Provision and measure actual controller pull-offs, enter matching profile values and acknowledge only completed hardware verification. The sample's false flags are intentional. |
| Manual dual-Y alignment unsupported | Confirm grblHAL/FluidNC support, independent Y plus linear A/B switches, per-axis homing and verification. Native Y2 or a cloned output does not satisfy this scripted method. |
| Y2 DRO is a dash / switch UNREPORTED | Independent telemetry may be unavailable. Check motor/switch status using the controller's tools. Absence of data is not evidence of alignment or a released switch. |
| Test squaring cycle is disabled | Require fresh data, Idle and all known inputs released. Check unknown inputs independently before acknowledging them. Complete profile edits with Apply while disconnected, then reconnect. |
| Homing fails / switch remains triggered | Make safe; inspect obstruction, switch polarity/wiring, correct motor assignment, pull-off clearance and firmware homing setup. In Simulator, release injected inputs. Do not force repeated cycles. |
| XY laser seeks missing Z / independent squaring error | Apply the GRBL 1.1 XY laser preset and correct installed-axis choices. Configure firmware for XY-only homing using the board's supported procedure. Shared Y motors cannot use independent squaring. |
| Centering/frame rejected | Enable the laser, home, wait for Idle, verify controller scale and select the safety acknowledgement. Check enabled item selection, bounds and feed. Frames use current machine Z and are capped at 120 seconds. |
| Diagram looks square but work is not | The diagram displays configured offset difference, not a measurement. Check mechanical alignment, independent switching, repeatability and actual firmware calibration. |
| G54 zero or probe does not move the job | Expected for this version's G53 generation. No stock-relative origin/plate compensation workflow is implemented. Resolve machine-coordinate compatibility before machining. |
| Laser power / spindle speed is wrong | Stop the output safely. Verify physical tool routing, mode and firmware S scaling. App mode changes do not change `$30` or calibrate a drive. Never experiment with live output at high power. |
| Feed Hold seems slow / output remains on | Hold is a controller deceleration request, not independent power isolation. Use physical emergency stop for a hazard; investigate firmware and machine behaviour. |
| Escape does nothing while editing a value | Keyboard shortcuts are suppressed in inputs. Use the visible E-STOP; use the physical emergency stop for hazards. |
| Reset / stream interrupted / controller timeout | Make safe. Inspect connection, controller reboot/fault, status and command responses. Copy logs. Jobs are not automatically resumed. Investigate slow/missing acknowledgements before retrying; there is no operator timeout setting in the UI. |
| Unlock succeeds but Run is still disabled | Unlock is not homing. Resolve the original fault and perform Home & Square again. |
| Profile changes do not affect the connection | Disconnect, Apply the intended profile, Save it, then reconnect. Editing a file on disk alone does not update an existing machine session. |
| Artwork/settings disappeared after restart | The app currently has no project persistence. Reimport original vectors and recreate recorded layer settings. Profile JSON does not contain the job. |
| Laser recipe will not apply | Check machine restriction, fitted Laser/Z choices, speed ceiling, focus and geometry bounds. Applying validates against the active profile. Review a recipe before saving a copy for a different machine. |
| Laser library import rejected | Use this app's versioned JSON library, maximum 1 MiB / 256 custom profiles. Unsupported modes/options, invalid parameters and LightBurn `.clb` files are rejected. Keep the original library and transfer supported settings manually. |
| Saved recipe changed but a layer did not | Expected: recipes are copied, not linked. Explicitly apply the updated profile, then regenerate the preview. Library persistence does not save project geometry. |
| Console stopped showing an earlier error | The console is bounded to 500 lines. Reproduce safely in Simulator when possible and copy relevant lines before they roll out. |

When reporting a problem, include the build/version, operating system, connection kind, controller board/firmware, sanitized profile JSON, smallest failing SVG/DXF, enabled layer settings, exact steps, expected/actual result and console excerpt. State whether it reproduces in Simulator. Remove credentials or private network details before publishing logs.

## 10. Machine setup record and daily checklist

Complete one record for each physical machine and output configuration. These blanks are operator records, not application fields. Keep the record with the profile and firmware backup.

| Record | Verified value / evidence |
| --- | --- |
| Machine name, serial number, operator and date | ______________________________ |
| Application build and controller board/firmware | ______________________________ |
| Profile filename and firmware backup location | ______________________________ |
| Connection port/baud or socket endpoint | ______________________________ |
| Actual MPos X/Y/Z envelope and reporting units | ______________________________ |
| Tool tip reference, stick-out and compensation strategy | ______________________________ |
| Measured stock surface/bottom and fixture-clearance Z | ______________________________ |
| Verified feed/rapid limits and output RPM/power scale | ______________________________ |
| Y1/Y2 motor and switch assignments; squaring method | ______________________________ |
| Firmware and profile pull-offs; measured squareness | ______________________________ |
| Emergency stop, guards, probe and output-isolation checks | ______________________________ |
| Switch press/release, homing repeatability and dry-run evidence | ______________________________ |

Before each job:

1. Confirm the machine, profile, firmware/output configuration and intended Laser or CNC tool.
2. Check guards, physical stop, extraction, workholding, tool condition and a clear travel envelope.
3. Verify switches and home/square; confirm fresh plausible coordinates, Homed and Idle.
4. Recheck the machine-coordinate tool reference, stock surface, target bottom, Safe Z/focus and full step-down sequence, especially after a tool change.
5. Review enabled layers, offsets, output scale and 2D/3D preview with rapid moves visible.
6. Complete the pre-run review, stay at the machine, and monitor until Idle and output shutdown.

After a job, verify motion/output have stopped, make the machine safe for access and save any changed profile. Preserve source geometry and operation records before closing. Back up both profile and firmware configuration after an approved calibration change.

## 11. Application updates

The desktop app checks the repository's Latest Build when it starts. An update
notice does not stop your job or install anything. Choose **Review update** to
read the version and release notes, or **Later** to keep working. Use **Check for
updates** to retry an offline/failed check or check again during a session.

Before installing, finish your job, turn off output, save/export your geometry
and settings, and **Disconnect** the machine. Choose **Download, install &
restart** to confirm. The app downloads and verifies a signed installer, then
closes for installation. Allow any operating system permission prompt and reopen
the app if it does not restart automatically. Reconnect deliberately after the
update; the app does not resume a job automatically. Unsaved workspace geometry
is not preserved across restart.

If the download or signature verification fails, nothing is installed. Retry
after the publishing workflow finishes or check your internet connection. Never
bypass verification. If installation fails, close other copies and use the
Latest Build setup installer manually. Older releases without an updater need
one manual installation of an updater-enabled setup build. Developers must
complete the [signing-secret setup](updater-maintenance.md) before publishing.

## 12. References and technical notes

The application behaviour in this edition was checked against `src/App.tsx`, `src/SetupWizard.tsx`, `src/MachinePanel.tsx`, `src/LayerEditor.tsx`, `src/Canvas.tsx`, `src/PreRunChecklist.tsx`, `src/useWorkshopKeys.ts`, and the Rust models, CAM, homing, import, session and transport code. The repository's phase documents describe implementation and development checks; this manual is the operator workflow.

Controller references are linked where used. Always consult the documentation for the installed firmware/board version before changing settings; numeric settings and motor calibration differ between firmware families and drivers. Firmware changes should be made with Real Laser CNC disconnected.

The streamer accounts for the GRBL-family 128-byte receive buffer and has a priority path for `!`, `~` and `0x18`. It does not make communication loss safe by itself. Normal command-response and status deadlines can interrupt a job when controller responses disappear; homing uses a longer deadline. No automatic reconnect-and-resume or arbitrary restart-line recovery is provided.

Normal acknowledgements now have a 30-second deadline. Status supervision allows startup time and a separate bounded homing deadline because some GRBL builds suppress reports during homing. Serial disconnect explicitly releases hardware handles. These changes do not justify ignoring actual communication loss, active alarms or incorrect firmware homing setup.

To print: open `user-manual.html` in a browser, use its Print manual button or Ctrl+P, and choose a printer or Save as PDF. The HTML is self-contained and can be copied with the application documentation. The Markdown copy is the editable repository source.
