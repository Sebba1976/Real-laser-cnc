# Common machine and material starters

Catalog reviewed 12 December 2026. Open **Edit → Machine profile → Start with a common machine** to choose a family/model. Select **Use machine starter**, check the listed installation-specific details, then Apply and save your machine profile. Selecting a starter never uploads firmware settings, homes an axis or enables output.

## Included machine configurations

| Starter | What is filled | What remains installation-specific |
| --- | --- | --- |
| Generic GRBL 1.1 XY diode laser | Laser fitted, no spindle/Z, ordinary homing. | Actual travel/rates, optical module, switches and coordinate origin. |
| GRBL 1.1 XY laser, shared Y | The XY laser arrangement with mechanically paired Y motors. | Travel, module and wiring. A shared Y signal cannot independently square two motors. |
| Genmitsu 3018-PRO spindle | Manufacturer nominal travel and feed ceiling; spindle/Z equipment. | Machine revision, real usable limits, homing-switch upgrades, coordinate/Z reference and spindle scaling. |
| Ortur Laser Master 2 Pro S2 | Nominal stock frame, XY laser equipment. | Module variant, frame extensions, controller limits, focus and wiring. |
| Generic GRBL 1.1 XYZ router | Spindle/Z equipment and GRBL dialect. | Dimensions, actual Z reference, rates and spindle control. |
| grblHAL dual-Y hybrid | Hybrid outputs, XYZ, native dual-Y squaring configuration. | Driver mapping, independent switches and measured pull-offs. Verification flags are cleared. |
| FluidNC networked hybrid | FluidNC dialect, hybrid outputs and XYZ. | Board/YAML configuration, axes, actual travel and serial/WebSocket endpoint. |

Manufacturer references: [Genmitsu 3018-PRO specifications](https://www.sainsmart.com/collections/genmitsu-cnc/products/sainsmart-genmitsu-cnc-router-3018-pro-diy-kit), [Ortur OLM2 Pro S2 support](https://ortur.net/pages/support-olm2-pro-s2). Family references: [GRBL configuration](https://github.com/gnea/grbl/wiki/Grbl-v1.1-Configuration), [grblHAL first-run settings](https://github.com/grblHAL/core/wiki/First-Run-Grbl-Settings), [FluidNC](https://github.com/bdring/FluidNC/wiki).

The manufacturer figures are nominal, not a measurement of the connected machine. Generic starters keep existing X/Y limits and rates as placeholders until controller readback or measurement replaces them. Moving from XY to a generic XYZ profile uses a conservative 1 mm Z placeholder if no Z range exists; enter the real envelope before machining. The 3018 Z travel is represented provisionally below machine zero and must be checked against the actual tool reference. Factory spindle RPM is not guessed.

Model/revision matters: the 3018-PRO template is not the PROVer, PROVer V2, REX or Mach3 version. Some stock routers also lack the homing hardware required by this application's motion gates. Do not bypass those gates to make a starter work. The app still requires compatible absolute machine coordinates; selecting a model does not translate negative GRBL coordinates into the canvas's positive XY range.

## Adjust only the relevant settings

After using a starter, the guided view hides inactive Z and spindle fields and unnecessary independent-Y calibration controls. **Show all machine settings** restores the complete editor. The switch-check page shows the axes relevant to the chosen arrangement; active reported controller inputs still block unsafe motion regardless of which cards are shown.

Use **Read controller settings**, disconnect, then **Use read settings in profile** to replace provisional travel/rate values with the machine's stored configuration. Check the coordinate reference separately: travel size alone does not identify where machine zero is. Set the actual port or WebSocket endpoint in the connection toolbar.

Choose **Installed laser module** once in Machine Setup. This is an optical-module identity, not the USB bridge chip or advertised electrical input wattage. CH340 identifies the serial adapter and cannot identify a laser's optical output. Known module choices are supplied for the sourced Ortur recipes; leave Other for an unidentified/different module and use the generic test starter or your own tested recipes.

E-stop connected/NO/NC choices remain installation records. Starters clear those assumptions and all squaring verification acknowledgements. They never invert firmware inputs, disable a controller alarm or certify physical safety hardware.

## Included material starting points

In **Laser profile library**, expand **Manufacturer material starters**. Choose a material/thickness entry and click **Use and review starter settings**. The recipe fills the supported speed, power, pass count, vector operation and power mode. It retains the focus height already shown in the editor. Review, apply or save a named copy as usual.

The catalog contains six plywood line-cut entries for the named Ortur optical modules, covering two published thicknesses across three module classes. These are transcribed from the manufacturer's vector-cut table, retaining its constant-power mode and pass count. A matching installed module is required before those entries can be loaded. The source link and review date are shown in the app and retained in recipe notes. [Ortur Materials Reference](https://ortur.net/pages/materials-reference)

There is also a generic vector test-mark starter based on the cautious starting recommendation in Sculpfun's guide. Its single vector pass and dynamic-power mode are this application's explicit defaults; it is not a manufacturer-tested filled-engraving process. It remains available for an unidentified diode module. [Sculpfun settings guide](https://www.sculpfun.com/blogs/blog/settings-guide)

Published values are starting points, not validation on your machine. Check the actual module, material composition/thickness, focus, workholding, extraction/air arrangement and controller output scaling. The app's laser generator uses S0–S1000; changing a machine profile does not set the controller's S scale. Test on a suitable offcut and save the successful values for your installation. Material thickness remains a label and never changes Focus Z automatically.

Fill/raster reference tables were excluded because the current CAM engine follows vector outlines. Their scan interval, pixel handling and overscan cannot be replaced by copying speed/power into a line engraving operation. CNC cutter feeds/depths likewise need tool, material, stick-out and workholding information and are not invented from a router model name.

## Reuse and portability

Saved recipe bindings now include the selected laser module. Changing the module makes the old saved recipe inapplicable until it is reviewed and copied/rebound. Existing job layers remain snapshots of their applied parameters; after changing machines/modules, review every layer and regenerate the preview before running. Nothing silently adapts laser power between modules.

Export the custom recipe library and save the machine-profile JSON separately to move them to the laptop. The manufacturer's source information is preserved in copied recipe notes. Built-in starters are bundled with the app and need no download after installation.

Curated data lives in `configs/starter-catalog.json`; maintain it through `scripts/build-starter-catalog.mjs`. `src-tauri/src/starter_catalog.rs` instantiates and validates settings without UI dependencies. New manufacturer entries should include the exact model/module, source, units and operating-mode semantics. Prefer missing/explicitly provisional values to fabricated calibration data.
