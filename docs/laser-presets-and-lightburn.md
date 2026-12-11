# Laser profiles and LightBurn workflow research

Reviewed 11 December 2026 against LightBurn's current 2.2 user guide. This change adds reusable laser layer profiles to Real Laser CNC; it does not claim file-format or feature parity with LightBurn.

## What LightBurn provides

LightBurn uses layer colors to identify processing groups, rather than the color of the finished engraving. Its users assign settings to those groups. There is no universal rule that every red layer must cut or every blue layer must engrave. [Colors and Layers](https://docs.lightburnsoftware.com/latest/GetStarted/ColorsAndLayers/)

Two mechanisms are relevant to presets. Device-specific layer defaults retain settings for individual palette colors. A separate material library organizes recipes with material and thickness or surface-operation labels. Library assignment copies settings; linking keeps a layer synchronized with subsequent library changes. Users can build entries from an existing layer and move libraries between computers. [Default Layer Settings](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/WorkingWithDefaults/), [Material Library](https://docs.lightburnsoftware.com/latest/Reference/MaterialLibrary/)

| LightBurn option | Purpose | Real Laser CNC in this change |
| --- | --- | --- |
| Layer colors and output switch | Identify processing groups and include/exclude their output. | Editable layer/preset colors, operation badges, Use checkbox and a quick profile palette. |
| Reusable material recipes | Keep multiple settings for different materials and operations. | Searchable laser profile library with material, optional thickness, notes, machine restriction and color. |
| Assignment versus linking | Choose a settings copy or an ongoing association. | Explicit copies. Saved-profile edits leave current layers unchanged. No automatic links. |
| Per-color defaults | Remember a palette color's settings for a device. | Saved recipes appear in the palette; applying them is explicit. This version does not auto-restore settings simply because a color matches. |
| Sub-layers | Give the same geometry several sequential operations. | Copy geometry to another preset layer and move layers Earlier/Later. No hidden linked sub-layers. |
| Portable material libraries | Move or share saved recipes. | Export/import this application's versioned JSON library. LightBurn `.clb` import is not implemented. |

LightBurn sub-layers keep several independent process settings attached to the same geometry. The explicit duplicate-layer workflow here serves the common engrave-then-cut case while keeping the output sequence visible. [Sub-Layers](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/SubLayers/)

## Laser modes and settings worth distinguishing

| Mode or setting | What the LightBurn option does | Current support here |
| --- | --- | --- |
| Line | Traces vector paths; settings determine cutting or marking. | Line cut and vector engraving/scoring, with distinct recipes and colors. |
| Fill | Sweeps parallel lines across closed areas. | Not implemented. Selecting Engrave still follows outlines. |
| Offset Fill | Fills an area using contour-following paths. | Not implemented; this is different from CNC cutter compensation. |
| Image | Processes pixels using image-specific engraving settings. | Not implemented; SVG/DXF import supplies vectors. |
| Speed, power, output, M3/M4 | Control movement, emission and whether a layer runs. | Existing GRBL-family settings are included in each recipe; speeds are mm/min. |
| Pass count and focus | Repeat an operation and set its focus reference. | Pass count and absolute machine Focus Z are saved. No per-pass Z increment. |
| Fill interval, scan direction/angle, cross-hatch and overscan | Control scan spacing, direction and off-shape acceleration travel. | Require a tested fill-path generator and additional soft-limit validation before they can be offered. |
| Air assist | Controls a supported machine accessory. | No recipe switch until output mapping and shutdown behavior are supported. |
| Galvo and DSP-specific settings | Configure controller-specific timing/output behavior. | Outside the current GRBL 1.1 / grblHAL / FluidNC core. |

Sources: [Line Mode](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/LineMode/), [Fill Mode](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/FillMode/), [Offset Fill](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/OffsetFillMode/), [Image Mode](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/ImageMode/), [Shared Settings](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/SharedSettings/).

LightBurn can display different speed units. When transferring a tested value, convert mm/s to this app's mm/min by multiplying by 60; for example, 20 mm/s is 1200 mm/min. M4 dynamic and M3 constant behavior also needs to match the original recipe. A DSP minimum-power setting does not translate directly into a second GRBL S value. [Shared Settings](https://docs.lightburnsoftware.com/latest/Reference/CutSettingsEditor/SharedSettings/)

## Using the implemented library

1. Import vectors or select an existing layer. Open **Laser profile library** in Cuts / Layers.
2. Select an example or search a saved profile by material, thickness, name or notes. Review speed, power, passes, focus and power mode.
3. **Apply to selected layer** copies the displayed settings and color while retaining the selected layer's name, geometry and output state.
4. **New preset layer** creates a selected, empty layer. It starts with output disabled, and is enabled when its first shape is drawn. Imported files create their own layers; import first and assign a profile when using imported artwork.
5. **Copy geometry to preset layer** creates another operation using a copy of the selected layer's paths. Use **Earlier/Later** to arrange the actual run order. For an engrave/cut pair, put engraving before the final cut.
6. Regenerate the G-code preview and perform the existing pre-run review. Applying a profile never starts the machine.

The four bundled templates are line cutting, multi-pass cutting, vector engraving and scoring. They are clearly marked examples, not calibrated material recipes. Their speeds, power and passes differ to demonstrate the workflow. Establish real values on the actual laser/material and save those values under your own names. Warm/cool colors are this application's starting convention; users can choose other colors. The operation badge always identifies the actual mode.

### Save recipes from tested work

Select a laser layer and use **Create from selected layer**. Enter a recognizable name, material, optional thickness and useful notes, then **Save as new profile**. Record the laser/module, material source, focus method, air-assist arrangement and test result in Notes when relevant. A thickness label does not change focus, Z limits or pass depth.

Machine restrictions are enabled when capturing a layer. They retain the machine name, dialect, bed/Z envelope, feed ceiling and fitted-Z choice. A mismatch blocks application; review the recipe and save a copy for the current machine, or explicitly remove the restriction. This is an installation association, not proof that a material process is safe or that the laser's optical power is known. Module changes or output recalibration still require retesting.

**Update stored profile** changes only the recipe. Existing layers keep their settings until an explicit reapplication. Editing a layer likewise does not edit the library. Built-in examples are read-only; create a copy to customize them. Deletion asks for confirmation and leaves existing job layers intact.

### Move the library to the laptop

Custom recipes are automatically saved in the application's per-user configuration directory as `laser-presets.json`. They survive restarts. **Export custom library** writes a portable JSON file through the native save dialog. Copy it to the other computer, then use **Import library JSON** there. Import merges recipes by identifier; matching entries are updated without modifying existing job layers. Example templates are bundled with the app and are not included in the custom export.

Use this app's JSON format, not a renamed LightBurn `.clb` file. To transfer a LightBurn recipe manually, select its corresponding supported vector operation, convert speed units, and copy only parameters with matching semantics. Fill/image, overscan, accessory routing and other unsupported options must not be silently discarded and treated as a working equivalent.

Presets do not save project geometry. Preserve source vectors and operation/order records before closing the app; the separate machine-profile JSON and laser-library JSON serve different purposes.

## Architecture and verification

`src-tauri/src/laser_presets.rs` owns the versioned recipe schema, limits, merge behavior, machine restrictions and safe application. Recipes contain typed laser parameters, not executable command strings. Unknown recipe options and unsupported modes are rejected on import. Applying to existing geometry calls the real CAM generator, preserving feed, coordinate, fitted-axis and command-count checks.

Tauri commands provide per-user persistence and native export. The frontend never modifies a controller setting when saving or applying a recipe. Connected-machine application uses the session's profile. Existing Rust preflight, stream priority overrides and simulator remain authoritative when the resulting job runs.

The tests cover schema rejection, bounds/tool checks, immutable assignments, metadata-only thickness, machine binding, portable serialization/merge, ordered G-code and simulated streaming. Native UI verification covers creating/saving recipes, reloading persisted settings, import, color application, geometry copies, order, preview and simulator execution.
