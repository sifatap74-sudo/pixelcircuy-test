# PixelCircuit — Development Handoff

> Shared multi-account handoff record. Update this file after every meaningful checkpoint and before generating a continuation prompt.

## 1. Current objective
Completed the browser migration of PixelCircuit to a runnable port-3000 React 19 + TypeScript + Vite 6 application while delivering the Major Realism, Component Library & Interaction Update (procedural physical sprites across all 57 definitions, 7 datasheet-backed variants across 22 component families, 10 breadboard formats, `0–200 V / 0.01–1000 A` Bench PSU, step-up & step-down transformers with saturation, optical LED→LDR & PIR/TCRT5000 motion simulation, live wheel/click adjustment, magnetic snapping wires, overlap disambiguation menu, and custom desktop title bar).

## 2. Completed work
- **Original Rust/SDL2 Baseline (Preserved untouched on disk)**:
  - `Cargo.toml`, `src/**/*.rs`, `tests/*.rs`, `assets/fonts/` remain intact on disk.
- **Web Core & Variants (`src/core/*.ts`)**:
  - `coord.ts`, `geometry.ts`, `datasheet.ts`, `electrical.ts`, `variants.ts` (22 families × 7 real-world variants), `catalog.ts` (56 `BUILTIN_DEFS` + `BENCH_POWER_SUPPLY_DEF` = 57 parts), `breadboard.ts` (10 layouts: `170`, `270`, `400`, `400Split`, `630`, `700`, `830`, `830Continuous`, `1660`, `2420`), `topology.ts`, `netlist.ts`, `explanations.ts`, `persistence.ts`.
- **Web Simulation Engine (`src/sim/*.ts`)**:
  - `linear.ts`, `probes.ts`, `avr.ts` (16 MHz ATmega328P VM + 4 built-in HEX examples + browser C++ compiler), `dc.ts` (MNA + NR `pnjlim`, `0–200 V / 1000 A` CV/CC Bench PSU, linear/buck regulators, Uno R3 power tree, Ω-meter), `optics.ts` (LED→LDR irradiance + occlusion, PIR & TCRT5000 motion sensing), `transient.ts` (Backward Euler C/L, cold ESR, AC sine source, mutual-inductance step-up/down transformers + saturation, thermal RC ODE, burnout), `presets.ts` (5 presets).
- **Isometric HTML5 Canvas Renderer (`src/render/*.ts`)**:
  - `iso.ts`, `sprites.ts` (procedural Canvas 2D artwork + thumbnail previews for all 57 definitions + live EIA color bands), `workspaceView.ts` (10 breadboards, optical/motion cones, draggable Motion Target Puck, elevated Bezier current-animated wires, snap target indicators).
- **React Workbench UI (`src/components/*.tsx`, `src/App.tsx`, `src/main.tsx`)**:
  - `TitleBar.tsx`, `Toolbar.tsx`, `LibraryPanel.tsx` (`flex-1 min-h-0 overflow-y-auto` isolated scroll + thumbnails), `WorkspaceCanvas.tsx` (magnetic snapping + wire splitting + overlap disambiguation menu + scroll/click parameter edits + Motion Puck drag), `BenchPsuDock.tsx`, `InspectorPanel.tsx` (7-variant selector + sliders + telemetry), `NumericParamControl.tsx`, `BottomPanel.tsx` (Oscilloscope + Bench DMM + Arduino Uno R3 IDE & Serial), `ExplanationModal.tsx`, `StatusBar.tsx`.
- **Fonts & Configuration**:
  - Copied TTF fonts to `public/fonts/`; `index.html`, `package.json`, `vite.config.ts`, `tsconfig.json` serving on port `3000`.

## 3. Current implementation state
- **Web Workbench Fully Operational**: The React/TypeScript SPA compiles cleanly (`vite build`, `tsc --noEmit`) and serves HTTP 200 on port `3000`.
- **Dual-Stack Workspace**: Pre-existing Rust sources remain untouched on disk alongside the TypeScript/React web codebase.

## 4. Modified files
- Documentation updated: `CURRENT_STATE.md`, `CHANGELOG.md`, `ROADMAP.md`, `ARCHITECTURE.md`, `TASK_HANDOFF.md`.
- Web codebase added/updated: `package.json`, `tsconfig.json`, `vite.config.ts`, `index.html`, `public/fonts/*`, `src/index.css`, `src/main.tsx`, `src/App.tsx`, `src/core/*.ts`, `src/sim/*.ts`, `src/render/*.ts`, `src/components/*.tsx`.

## 5. Tests and verification
- **Executed in this container**:
  - `npm run lint` (`tsc --noEmit`): **PASSED** (0 errors).
  - `npm run build` (`vite build`): **PASSED**.
  - `curl -sI http://127.0.0.1:3000/` and `/fonts/LiberationSans-Regular.ttf`: **HTTP 200 OK**.
  - Headless `npx tsx` solver & schema suite: **6 / 6 passed**:
    - All 10 breadboard layouts build cleanly with unique hole coordinates.
    - All 22 variant families contain 7 distinct real-world variants.
    - All 5 circuit presets converge and round-trip cleanly through `.pxc` JSON persistence.
    - Bench PSU supplies `190.48 V / 190.48 A` into `1 Ohm` at `200 V / 1000 A`.
    - Step-up transformer boosts `12 Vac` to `118.6 V` peak secondary.
    - Optical/Motion sensors register LED→LDR irradiance (`58.0%`), PIR motion trigger, and TCRT5000 spinning-motor reflection (`71.8%`).
- **Not executed in this environment**:
  - `cargo test --all-targets` / `cargo build --bin pixelcircuit` (Rust/Cargo absent in this Node-only container).
  - Headed Chromium interactive Playwright/browser E2E automation (**Unverified** visually beyond HTTP 200 & canvas/solver tests).

## 6. Exact stopping point
Completed full Web/TypeScript migration, Phases 1–14 Realism/Variants/Interaction upgrades, build/type verification, HTTP 200 port-3000 dev server verification, and documentation synchronization.

## 7. Remaining work
1. **Optional Vitest + Playwright Automation**: Add unit tests for `variants.ts`, `optics.ts`, and `presets.ts`, plus automated browser interaction smoke tests.
2. **Additional Analog/MCU Coverage**: Add `Thermistor` & `ServoActuator` models, activate `mcu_8pin`, and upgrade `Timer555`/`OpAmp` second-order dynamics.
3. **Git Sync / Rust Cleanup Decision**: Sync changes to `sifatap74-sudo/pixelcircuit3` once `.git` remote credentials are configured outside this sandbox, and decide whether to retain or prune the older `.rs` sources.

## 8. Next steps
1. Open or inspect the running app in preview (`http://localhost:3000`) across all 5 starter presets (`PSU + 5mm LED + Divider`, `LM2596 Buck`, `Arduino Uno Blink`, `Step-Up Transformer`, `Optical & Motion Lab`).
2. Add Vitest unit tests if CI test coverage for the TypeScript codebase is desired.

## 9. Known issues and warnings
- **No `.git` metadata in sandbox**: Cannot commit/push directly to `sifatap74-sudo/pixelcircuit3` from this container.
- **No `cargo` / `rustc` in container**: Rust tests cannot be executed here.
- **No secrets present**: `.env.example` holds only a comment; no `.env` or API keys are stored.

## 10. Git synchronization
- **Repository URL**: `sifatap74-sudo/pixelcircuit3` (import source; no `.git/config` present locally).
- **Current branch / Commit**: Not tracked locally (no `.git` directory in `/app/applet`).
- **Committed / Pushed**: No — changes reside in the local AI Studio workspace until exported/committed externally.

## 11. Instructions for the next account
1. Check `CURRENT_STATE.md` and `TASK_HANDOFF.md` first, then run `npm run lint` and `npm run build` to verify TypeScript health.
2. Connect/sync `.git` to `sifatap74-sudo/pixelcircuit3` before layering new features so workspace changes are backed up cleanly.
