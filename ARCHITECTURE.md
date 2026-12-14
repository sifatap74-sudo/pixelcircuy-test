# PixelCircuit — System Architecture

> Audited directly against `Cargo.toml`, `src/`, `assets/`, and `tests/`. Build output (`target/`) and generated artifacts are excluded.

---

## 1. High-Level Overview & Execution Model

**PixelCircuit** (`0.1.0`) now runs primarily as an **in-browser React 19 + TypeScript + Vite 6 single-page application** served on **port `3000`** (`package.json`, `index.html`, `src/main.tsx`, `src/App.tsx`), ported from and coexisting alongside the original native Rust + SDL2 desktop codebase (`Cargo.toml`, `src/**/*.rs`, `tests/*.rs`).

### Browser Execution Model (`src/main.tsx`, `src/App.tsx`)
- **In-Process Client Simulation**: All netlist compilation (`src/core/netlist.ts`), nonlinear MNA + transient/thermal solving (`src/sim/dc.ts`, `src/sim/transient.ts`), optical/motion field coupling (`src/sim/optics.ts`), and ATmega328P AVR emulation (`src/sim/avr.ts`) execute directly inside the browser tab with zero backend server dependency.
- **Render Loop**: `WorkspaceCanvas.tsx` and `src/render/workspaceView.ts` drive HTML5 Canvas 2D isometric hardware sprites (`src/render/sprites.ts`) using `IsoCamera` (`src/render/iso.ts`), paired with React workbench panels (`src/components/*.tsx`).
- **Original Rust Crate (`src/lib.rs`, `src/main.rs`)**: Remains preserved on disk as the headless/SDL2 reference implementation (`pub mod core; pub mod sim;` + `tests/*.rs`).

---

## 2. Tech Stack & Dependencies

- **Web Runtime (Active Port-3000 App)**:
  - **Frameworks**: React `19.0.0`, Vite `6.1.1`, TypeScript `5.7.3`, Tailwind CSS `4.0.9` (`@tailwindcss/vite`), `lucide-react` icons.
  - **Public Static Fonts (`public/fonts/`)**: `JetBrainsMono-Regular/Bold.ttf`, `LiberationSans-Regular/Bold.ttf` (sourced from `assets/fonts/`).
- **Original Native Runtime (Preserved on Disk)**:
  - Rust (2021 edition, `sdl2 = "0.37"` with `ttf`), compiled natively via Cargo when Rust & SDL2 system libraries are installed.

---

## 3. Repository & Module Structure

```text
/
├── index.html                  # Web entry HTML (SEO/OpenGraph metadata + root mount)
├── package.json                # Vite dev/build/lint scripts (port 3000) & React/Tailwind deps
├── vite.config.ts              # Vite 6 + React + Tailwind CSS 4 configuration
├── tsconfig.json               # Strict TypeScript config
├── public/fonts/               # Web-served TTF fonts
├── Cargo.toml                  # Preserved original Rust crate manifest
├── assets/fonts/               # Original SDL2 TTF font assets
├── src/
│   ├── main.tsx                # React 19 entry point
│   ├── App.tsx                 # Workbench state, Undo/Redo, simulation ticker, presets, `.pxc` I/O
│   ├── index.css               # Tailwind CSS 4 entry & custom font/scroll utility styles
│   ├── core/                   # Domain model & netlist compiler (TypeScript + preserved .rs)
│   │   ├── coord.ts            # GridPos, GridRect ({ minX, minY, maxX, maxY }), Rotation
│   │   ├── geometry.ts         # PinGeometry, PhysicalFootprint, world pin coordinates & hitboxes
│   │   ├── datasheet.ts        # Datasheet specs, thermal ratings, capacitor cold-ESR & regulator curves
│   │   ├── electrical.ts       # Categories, PinDomain, ParamUnit, engineering formatting/parsing
│   │   ├── variants.ts         # 22 component families × 7 real-world datasheet variants + optical/thermal overrides
│   │   ├── catalog.ts          # 56 BUILTIN_DEFS + BENCH_POWER_SUPPLY_DEF (57 total parts)
│   │   ├── breadboard.ts       # 10 solderless breadboard layouts (170..2420 tie-point specs)
│   │   ├── topology.ts         # TopologyStore, components (incl. variantIndex), wires, junctions, auto hole snapping
│   │   ├── netlist.ts          # Union-Find nets, CircuitIsland detection, auto GND datum, diagnostics
│   │   ├── persistence.ts      # `.pxc` JSON save/load (preserves variantIndex, legacy size_scale mapping, mcu_programs)
│   │   └── explanations.ts     # Plain-language circuit diagnosis & component explanation generator
│   ├── sim/                    # Electrical, thermal, optical & AVR engines (TypeScript + preserved .rs)
│   │   ├── linear.ts           # Dense Gaussian elimination with partial pivoting (`A*x = z`)
│   │   ├── dc.ts               # Nonlinear MNA + NR (`pnjlim`), 0-200V/1000A Bench PSU, regulators, Uno power tree, Ω-meter
│   │   ├── transient.ts        # Backward Euler C/L, AC sine sources, mutual-inductance step-up/down transformers, thermal RC
│   │   ├── optics.ts           # LED directional beam→LDR irradiance, PIR motion cones, TCRT5000 motor/target reflection
│   │   ├── probes.ts           # Oscilloscope ring buffer (Vpp, Vrms) & AC RMS probe telemetry
│   │   ├── avr.ts              # 16 MHz ATmega328P VM, 4 built-in HEX firmwares, browser C++ sketch compiler
│   │   └── presets.ts          # 5 built-in interactive demo circuits
│   ├── render/                 # Canvas 2D Isometric Hardware Renderer (TypeScript + preserved .rs)
│   │   ├── iso.ts              # IsoCamera world↔screen projection & zoom (0.40x–3.00x)
│   │   ├── sprites.ts          # Procedural hardware sprites & catalog previews across all 57 definitions
│   │   └── workspaceView.ts    # Layered workbench render (breadboards, net highlights, cones, motion puck, wires, snap rings)
│   ├── components/             # React Workbench UI Components
│   │   ├── TitleBar.tsx        # Window header, preset selector, Undo/Redo, `.pxc` Open/Save, Maximize/Fullscreen
│   │   ├── Toolbar.tsx         # Tool modes (Select/Wire/Probe/Pan), 7 wire colors, Sim Run/Step/Reset, Speed, Tamb, Puck
│   │   ├── LibraryPanel.tsx    # Scrollable component drawer w/ category filters, search, Canvas thumbnails, drag-drop
│   │   ├── WorkspaceCanvas.tsx # Isometric interactive canvas, magnetic snap wiring, overlap disambiguation, scroll/click edits
│   │   ├── BenchPsuDock.tsx    # 0–200 V / 0.01–1000 A CV/CC bench power supply instrument dock
│   │   ├── InspectorPanel.tsx  # Designator, stress badge, 7-variant selector, NumericParamControl sliders, live telemetry
│   │   ├── BottomPanel.tsx     # Oscilloscope Canvas, Bench DMM, Arduino Uno R3 sketch IDE & Serial monitor
│   │   ├── NumericParamControl.tsx # Slider (linear/log) + `-`/`+` steppers + engineering-notation input
│   │   ├── ExplanationModal.tsx# Plain-language circuit explanation window
│   │   └── StatusBar.tsx       # Zoom, FPS, cursor coords, hovered wire/part readout
│   ├── app/, ui/, main.rs, lib.rs # Preserved original Rust SDL2 desktop sources
└── tests/                      # 17 preserved Rust integration test suites
```

---

## 4. Core Data & Simulation Pipeline

### Step 1: Topology, Variants & Netlist Compilation (`src/core/topology.ts`, `src/core/variants.ts`, `src/core/netlist.ts`)
1. `TopologyStore` holds breadboards (10 formats from `170` to `2420`), components (`ComponentInstance` with `variantIndex` + `legacyScale` fallback, `params`, `temp_c`, `damage`, `damaged`), wires, junctions, `ambient_temp_c`, and `mcu_programs`.
2. `applyVariantFootprint` and `applyVariantThermal` resolve active pin spacing, thermal `R_th`/`C_th`, and electrical rating overrides per selected variant.
3. `compile_netlist` maps terminals and breadboard holes into Union-Find nets, identifies connected `CircuitIsland`s, selects a mathematical `0 V` reference per floating island (`GroundRef` -> `BenchPowerSupply (-)` -> `DcVoltageSource`/`Battery (-)` -> fallback), and emits diagnostics.

### Step 2: MNA Formulation & Nonlinear Solve (`src/sim/dc.ts`, `src/sim/linear.ts`)
- Dense $N \times N$ MNA matrix inside `SolverWorkspace` with `pnjlim`-damped Newton-Raphson for diodes, Schottky, Zeners, LEDs (`vf_tempco_v_per_c`), NPN/PNP BJTs, and N-MOSFETs.
- Supports `0–200 V / 0.01–1000 A` Bench PSU CV/CC foldback, `LM7805` / `LM317` / `AMS1117-3.3` linear regulators, `LM2596-ADJ` averaged CCM/DCM buck regulator, coupled mutual-inductance transformers (`transformer` & `transformer_stepup` with clamping saturation), and power-off `Ohm` metering.

### Step 3: Transient, Optical/Motion, Thermal & AVR Co-Simulation (`src/sim/transient.ts`, `src/sim/optics.ts`, `src/sim/avr.ts`)
Each `TransientEngine::step(netlist, topology, dt_sec, motionTarget)` advances:
1. **Temperature-Adjusted Parameters & Backward Euler Reactives**: Resistor TCR (`effective_resistance_at_temp`), Panasonic `EEU-FR1E101` cold-ESR capacitors, Backward Euler C/L companions, and time-domain `AcVoltageSource` sine stepping.
2. **Optical & Motion Field Coupling (`src/sim/optics.ts`)**: Computes distance/cone attenuation & body occlusion from glowing LEDs onto `LDR` cells, plus workspace motion target & spinning DC motor shaft detection for `PIR (HC-SR501)` and `TCRT5000` optical sensors.
3. **Arduino Uno R3 Co-Simulation (`src/sim/avr.ts`)**: Enforces real Uno power routing (`usb_5v_source` + polyfuse, `+5V`, `VIN` LDOs, `2.7 V` BOD) and advances the 16 MHz ATmega328P core driving MNA-coupled GPIO/PWM/ADC/USART pins.
4. **Lumped Thermal RC & Cumulative Damage**: Integrates `C_th * dT/dt = P - (T - T_amb) / R_th` via exact ZOH exponentials, computes derating, and updates open-circuit burnout damage & live `ProbeTelemetry` waveforms.

---

## 5. Catalog Fidelity & Support Matrix

Verified across `src/core/catalog.ts` (`56 BUILTIN_DEFS + BENCH_POWER_SUPPLY_DEF = 57 parts`), with 22 component families carrying 7 variants each in `src/core/variants.ts`:

| `SimSupportLevel` | `ModelFidelity` Tiers Used | Representative Catalog Parts |
|---|---|---|
| **Full** (`Supported`) | `DatasheetBacked`, `BehavioralApproximation`, `Ideal` | `ground`, `battery_9v`, `dc_source`, `bench_power_supply`, `usb_5v_source`, `ac_source` (sine transient), `reg_7805`, `reg_lm317`, `reg_ams1117_33`, `resistor`, `potentiometer`, `diode`, `diode_schottky`, `zener_diode`, `led_*`, `bjt_npn`, `bjt_pnp`, `mosfet_n`, switches/pushbuttons, `voltmeter`, `ammeter`, `multimeter`, `oscilloscope_probe`, `arduino_uno_r3` |
| **Simplified** (`Behavioral`) | `DatasheetBacked`, `BehavioralApproximation` | `capacitor`, `cap_electrolytic`, `cap_elec_low_esr`, `inductor`, `reg_lm2596_adj`, `transformer`, `transformer_stepup`, `opamp`, `ic_555`, `gate_nand`/`and`/`not`, `ldr_sensor`, `pir_sensor`, `optical_motion_sensor`, `dc_motor` |
| **Unsupported** (`Preview Only`) | `Ideal`, `PreviewOnly` | `breadboard_*` (10 physical carriers), `mcu_8pin` (DIP-8 footprint/pinout preview only) |

---

## 6. Persistence Format (`src/core/persistence.ts`)

- **Format**: UTF-8 JSON (`"format": "pixelcircuit-project"`, `"version": 1`).
- **Persisted State**: `ambient_temp_c`, `breadboards` (all 10 `BreadboardKind` variants), `components` (`params`, `variantIndex`, `size_scale`, `temp_c`, `damage`, `damaged`), `wires`, `junctions`, and `mcu_programs`. Legacy `.pxc` saves without `variantIndex` map automatically via `legacyScaleToVariantIndex`.
