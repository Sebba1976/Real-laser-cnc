# AGENTS.md — Real-Laser-CNC (`Sebba1976/Real-laser-cnc`)


## Project Overview

We are building a native Windows desktop CAM & machine control application inspired by LightBurn (2D vector layout and layer-based operations) and PlanetCNC (multi-axis CNC control, Z-axis toolpaths, and dual-Y gantry squaring).

The architecture must compile cleanly to Windows, macOS, and Linux now, and remain compatible with Android and iOS later.



## Tech Stack & Architecture

- **App Framework:** Tauri v2 (Rust backend + React/TypeScript frontend).

- **Backend Core (`src-tauri/src/`):** Pure Rust library (`hybrid_cam_core`) decoupled from Tauri IPC commands so the engine can be tested via `cargo test` and reused across desktop and mobile targets.

- **Transport Abstraction:** Implement a `MachineTransport` trait supporting USB/Serial (`serialport` crate for desktop) and WebSocket/TCP (`tokio-tungstenite` for FluidNC/networked controllers, ensuring future Android/iOS compatibility).

- **Frontend (`src/` - Phase 2+):** React 18+, TypeScript (strict), Tailwind CSS, HTML5 Canvas / WebGL for 2D/3D toolpath rendering. Do NOT build UI components until Phase 1 Rust core tests pass.



## Phased Build Roadmap

- **Phase 1:** Repository/CI Setup & Rust Core Engine — GitHub Actions CI/Release workflow, Machine Profiles, Protocol Dialects, G-Code Generator, Dual-Y Homing/Squaring, Transport Layer, and Virtual Controller Simulator.

- **Phase 2:** Functional Wireframe UI — LightBurn-style 2D/3D workspace canvas, layer operations panel (Laser vs. CNC Z-depth), jog/home/square controls, and live console.

- **Phase 3:** UI/UX Polish — Dark-mode workshop theme, visual toolhead tracking, keyboard shortcuts, and ergonomic refinements.



## Hardware & Protocol Rules

1. **Supported Controller Dialects:**

   - `grbl_1_1` (Standard 3-axis GRBL 1.1f+)

   - `grblhal` (32-bit grblHAL with dual-axis auto-squaring & extended commands)

   - `fluidnc` (ESP32 FluidNC controllers over Serial or WebSocket with dual-Y homing)

2. **Dual-Y Gantry Squaring:**

   - Support independent Y1/Y2 motor configuration in `MachineProfile`.

   - Support firmware-native auto-squaring (`$H` with dual limit switches + differential pull-off calibration offsets) as well as scripted alignment routines for slaved axes (`Y` + `A`/`B`).

3. **Safety First:**

   - Validate all generated G-code against soft limits (`X`, `Y`, `Z` min/max) from the active `MachineProfile` before streaming.

   - Real-time overrides—Emergency Stop (`0x18`), Feed Hold (`!`), and Cycle Start (`~`)—must bypass the normal G-code queue immediately via a high-priority channel.

   - Enforce strict separation between **Laser Mode** (`$32=1`, `M3`/`M4` dynamic power, `S0–S1000`, fixed/focus Z) and **CNC Spindle Mode** (`$32=0`, `M3` RPM, safe Z retract height, plunge feed rates, multi-pass Z step-downs).



## Git & GitHub Workflow Rules (MANDATORY)

- **Repository:** `https://github.com/Sebba1976/Real-laser-cnc` (branch: `main`).

- **Release Publishing Policy:** GitHub Actions workflows must publish builds as an active, non-draft release tagged `latest-build` (title: `Latest Build`, `draft: false`, `prerelease: true`) so every push to `main` immediately updates the downloadable `Latest Build` on GitHub rather than leaving builds stuck as drafts.

- **Post-Task Git Instructions:** At the end of EVERY response where code or files are created or modified, you MUST output a copy-pasteable PowerShell/terminal command block with the exact `git add`, `git commit -m "..."`, and `git push origin main` commands so the user can commit and trigger the `Latest Build` workflow immediately.



## Coding Standards & Workflow

- Keep all CAM math, protocol parsing, and serial/network streaming inside a standalone Rust module with zero UI dependencies.

- Write comprehensive `cargo test` unit and integration tests for every feature before marking Phase 1 complete.

- Include a `VirtualControllerSimulator` implementing `MachineTransport` so all motion, homing, dual-Y squaring, and E-stop behaviors can be verified offline without hardware.

- Ask for confirmation before transitioning between phases.

