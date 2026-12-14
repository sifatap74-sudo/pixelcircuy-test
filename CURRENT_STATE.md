# PixelCircuit — Current Development State

> **Quick-update snapshot** for all Google Antigravity accounts. Update this file at the end of every development session.

- **Last Updated**: `2026-12-12` (Web/TypeScript Migration + Realism, Variants & Interaction Update)
- **Version**: `0.1.0` (`package.json` / `Cargo.toml`)
- **Verified Web Toolchain**: `node v22.23.5`, `npm` (`vite 6.1.1`, `typescript 5.7.3`, `tailwindcss 4.0.9`, `react 19.0.0`)
- **Baseline Rust Toolchain**: `rustc 1.100.1` / `cargo 1.100.1` *(not installed in this Node-only container; Rust sources remain preserved untouched on disk)*
- **Version Control Status**: **No `.git` repository initialized** in `/app/applet`.
- **Active / Claimed Work**: *None currently claimed — free to pick up Next Logical Development Task below.*

---

## 1. Verified Build & Test Baseline

### Web / TypeScript Application (Verified in Current Container)
- **Type Check (`npm run lint` -> `tsc --noEmit`)**: **PASSED** (0 errors).
- **Production Bundle (`npm run build` -> `vite build`)**: **PASSED** cleanly.
- **Dev Server (`port 3000`)**: **Serving HTTP 200** on `/` and static font assets (`/fonts/LiberationSans-Regular.ttf`, etc.).
- **Headless Simulation Verification (`npx tsx`)**: **6 / 6 checks passed**:
  1. All 10 breadboard layouts build with unique coordinates and valid electrical tie-point/rail strips.
  2. All 22 variant-enabled component families provide 7 distinct physical variants each.
  3. All 5 built-in presets (`led_breadboard_demo`, `lm2596_buck_5v`, `arduino_uno_blink`, `stepup_transformer_ac`, `optical_motion_lab`) converge and pass `.pxc` JSON persistence round-trips.
  4. Built-in Lab Bench PSU (`0–200 V`, `0.01–1000 A`) delivers `190.48 V / 190.48 A` into `1 Ohm` at `200 V / 1000 A`.
  5. Step-up transformer boosts `12 Vac` to `118.6 V` peak secondary in transient mode.
  6. Optical/motion simulation triggers `LDR` flux coupling (`58.0%` from LED), `PIR` motion detection, and `TCRT5000` reflective detection from spinning DC motors.
- **Unverified Interactive Checks**: Live pointer/keyboard interaction in a headed Chromium browser session was not automated here (**Unverified** visually beyond build, type-check, HTTP 200 serving, and headless solver runs).

### Original Rust/SDL2 Baseline (Pre-existing on Disk, Not Re-run Here)
- Rust sources (`Cargo.toml`, `src/**/*.rs`, `tests/*.rs`) remain untouched on disk; `cargo` / `rustc` are not installed in this container, so `cargo test --all-targets` (recorded as `85 / 85` passing previously) was **not executed** in this session.

---

## 2. Currently Working Features (Web Workbench on Port 3000)

- **Browser Isometric Workbench (`src/App.tsx`, `src/components/`, `src/render/`)**:
  - Custom window title bar (presets dropdown, Undo/Redo, `.pxc` Open/Save, Reset Workspace, Maximize Workspace / collapse sidebars, Fullscreen toggle), Toolbar, docked Library drawer (`flex-1 min-h-0 overflow-y-auto` with wheel isolation), Bench PSU Dock (`0–200 V`, `0.01–1000 A` CV/CC), Inspector Panel, Bottom Panel (Oscilloscope, Bench Multimeter, Arduino Uno R3 C++ editor + Serial Monitor), Explanation Modal, and Status Bar.
  - **Procedural Hardware Sprites (`src/render/sprites.ts`, `src/render/workspaceView.ts`)**: All 57 catalog parts (`56 BUILTIN_DEFS + BENCH_POWER_SUPPLY_DEF`) rendered with real-world package silhouettes, live EIA resistor color bands, transparent/diffused LED domes + directional emission cones, capacitor/inductor/regulator/transistor packages, rotary potentiometer shafts, transformer laminated/toroidal cores with polarity dots & saturation badges, sensors (`LDR`, `HC-SR501`, `TCRT5000`), Arduino Uno R3 PCB with live `ON` and `L` LEDs, and spinning DC motor shafts.
- **7 Real-World Component Variants (`src/core/variants.ts`)**:
  - 22 component families each offer 7 datasheet-backed physical variants (distinct part numbers, dimensions, footprints/pin spans, electrical ratings, thermal `R_th`/`C_th`/`T_jmax`, and optical emission profiles). Legacy `size_scale` loads map cleanly to the nearest variant.
- **10 Solderless Breadboard Layouts (`src/core/breadboard.ts`)**:
  - `170`, `270`, `400`, `400 Split-Rail`, `630`, `700`, `830`, `830 Continuous`, `1660` (ZY-204 class), and `2420` (ZY-206 class) with center trench isolation, split-rail gaps, and live shared-net group highlighting.
- **Interactive Circuit Controls & Smart Wiring (`src/components/WorkspaceCanvas.tsx`, `src/components/NumericParamControl.tsx`)**:
  - Linear/log sliders + `-`/`+` steppers + engineering-notation inputs in Inspector & PSU Dock.
  - Live mouse scroll-wheel adjustment over resistors/pots/PSU/sources/capacitors/inductors/sensors and single-click toggling for switches/pushbuttons/DIP switches/PIR motion triggers.
  - Screen-space magnetic snapping (`20 px` snap radius) to pins, breadboard holes, junctions, and wire midpoints (auto-splitting wires), plus an overlapping-component disambiguation menu (`1–9` / hover highlight / click / `Esc`).
- **Simulation Engine (`src/sim/dc.ts`, `src/sim/transient.ts`, `src/sim/optics.ts`, `src/sim/avr.ts`)**:
  - Nonlinear MNA + Newton-Raphson (`pnjlim`), Backward Euler reactive C/L + cold-ESR, coupled lumped thermal RC ODE + cumulative burnout/repair, linear & averaged switching (`LM2596`) regulators, time-domain `AcVoltageSource` + mutual-inductance step-up/step-down transformers with saturation telemetry, directional optical LED→LDR coupling, PIR & TCRT5000 motion sensing (including draggable Motion Target Puck and spinning DC motors), and ATmega328P Uno R3 co-simulation (4 built-in HEX firmwares + browser C++ subset compiler).

---

## 3. Known Limitations & Outstanding Issues

1. **Dual-Stack Repository Footprint**: Original Rust files (`Cargo.toml`, `src/**/*.rs`, `tests/*.rs`) remain alongside the TypeScript/React web codebase (`src/**/*.ts`, `src/**/*.tsx`). Future updates to either stack must keep them clear and separate.
2. **External AVR Compilation (`arduino-cli` / `avr-gcc`)**: Browser mode uses the built-in ATmega328P VM + browser Arduino C++ sketch interpreter/compiler (`compileUnoSketchSource`) rather than external `avr-gcc`. Complex C++ libraries (`SPI`, `Wire`, dynamic allocation) remain unsupported.
3. **Preview-Only / Approximate Parts**:
   - `mcu_8pin` remains `PreviewOnly` (`SimSupportLevel::Unsupported` footprint).
   - `OpAmp`, `Timer555`, `DigitalGate`, `SwitchingRegulator` (`LM2596` averaged CCM/DCM), `AcVoltageSource`, `Transformer` (linearized magnetizing + saturation clamping), and optical/motion ray cones are behavioral models optimized for interactive browser stepping.
4. **High-Hole-Count Breadboard Labels**: `Board1660` (`ZY-204` label) models 1,560 simulated holes (2×630 strips + 3×100 split rail holes) and `Board2420` (`ZY-206` label) models 2,290 simulated holes (3×630 strips + 4×100 split rail holes) cleanly without duplicate coordinates.
5. **No Automated Browser E2E Suite Yet**: Verification relies on `tsc --noEmit`, `vite build`, HTTP serving checks, and headless `npx tsx` simulation runs.

---

## 4. Next Logical Development Task

- **Interactive Browser QA & Automated Smoke Tests**:
  1. Run an automated headless browser check (Playwright/Puppeteer) or manual QA pass verifying canvas pan/zoom, magnetic wire snapping, overlap menu selection, slider scrubbing, Motion Target Puck dragging, and full preset oscilloscopes at various window sizes.
  2. Port/expand automated unit tests in Vitest covering `variants.ts`, `breadboard.ts` (all 10 layouts), `optics.ts`, `dc.ts`, `transient.ts`, and `.pxc` round-trip serialization.
  3. Optionally archive/clean up duplicate unused Rust sources once dual-stack retention is no longer needed, and sync `README.md`.

---

## 5. Session Update Template (Copy/Edit After Each Session)

```markdown
- **Last Updated**: YYYY-MM-DD (Account / Session note)
- **Active / Claimed Work**: [None | Module/Files claimed]
- **Changes Verified**: `npm run lint`, `npm run build`, runtime tests
- **Significant Decisions**: Context -> Choice -> Affected files
- **New Limitations / Next Task**: ...
```
