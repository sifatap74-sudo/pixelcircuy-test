# PixelCircuit — Development Roadmap

> Audited directly against `src/` and all 17 test suites in `tests/` (85 total tests). Note: `README.md` is stale and does not reflect several completed milestones below.

---

## Completed Milestones (Verified in Source & Tests)

### Foundation: Workspace, Topology, Persistence & Diagnostics
- **Interactive Isometric Circuit Canvas & Breadboards** (`src/render/`, `src/core/breadboard.rs`, `tests/breadboard_tests.rs`, `tests/geometry_tests.rs`):
  - Pan/zoom isometric camera, 400-pt & 830-pt breadboards with 5-hole terminal strips, center trench isolation, and continuous/split power rails.
  - Multi-select, marquee box selection, drag-move, 90° rotation, lock/unlock, component `size_scale`, undo/redo (`CommandHistory`), copy/paste/duplicate.
- **Wire Routing & Netlist Compiler** (`src/core/topology.rs`, `src/core/netlist.rs`, `tests/connectivity_tests.rs`):
  - Multi-segment wire routing with 7 insulation colors, automatic breadboard hole lead insertion, auto-splitting wires at junctions, and degree-2 wire healing on delete.
- **Datasheet & Plain-Language Explanation System** (`src/core/datasheet.rs`, `src/core/explanations.rs`, `src/ui/explanation_window.rs`, `tests/fidelity_foundation_tests.rs`):
  - Structured part datasheets distinguishing `ModelFidelity`, `ThermalRatings` (`ThermalProvenance`), tolerances, assumptions, limitations, and failure modes.
  - Engineering-unit inspector parser (`4.7k`, `220uF`, `500mA`, etc.) and "Explain This Circuit" modal.
- **Versioned `.pxc` Persistence** (`src/core/persistence.rs`, `tests/persistence_tests.rs`):
  - Project save/load (`format: "pixelcircuit-project"`, `version: 1`) preserving breadboards, components, thermal/damage state, wires, junctions, `ambient_temp_c`, and Uno `mcu_programs`.

### Electrical, Thermal & Power Simulation Engine
- **Linear & Nonlinear DC MNA Solver** (`src/sim/linear.rs`, `src/sim/dc.rs`, `tests/dc_solver_tests.rs`, `tests/refinements_tests.rs`, `tests/upgrade_tests.rs`):
  - Gaussian elimination with partial pivoting, Newton-Raphson + `pnjlim` damping for Diodes, Schottky, Zeners, LEDs, NPN/PNP BJTs, and N-MOSFETs, plus CV/CC Lab Bench Power Supply foldback.
  - Built-in Voltmeter, Ammeter, Oscilloscope Probe, and draggable Floating Multimeter (`V DC`, `V AC`, `A`, and power-off `Ohm` measurement).
- **Automatic Multi-Island Ground Reference** (`src/core/netlist.rs`, `tests/auto_ground_tests.rs`):
  - Connected circuit island detection (`CircuitIsland`) with automatic per-island mathematical `0 V` reference selection (`GroundRef` priority -> PSU COM -> source negative -> deterministic fallback) without creating false physical shorts.
- **Reactive Transient & Cold-ESR Capacitors** (`src/sim/transient.rs`, `src/core/datasheet.rs`, `tests/capacitor_esr_tests.rs`):
  - Backward Euler Capacitor (`C` + temperature-dependent ESR calibrated to Panasonic `EEU-FR1E101`) and Inductor (`L` + winding resistance) models feeding live oscilloscope waveforms (`src/sim/probes.rs`).
- **Coupled Lumped Thermal RC & Component Damage** (`src/sim/transient.rs`, `src/core/datasheet.rs`, `tests/thermal_simulation_tests.rs`):
  - Exact zero-order-hold RC thermal ODE (`C_th * dT/dt = P - (T - T_amb)/R_th`), ambient power derating, resistor TCR, semiconductor $V_f$ tempco, cumulative damage/open-circuit burnout, and repair actions.
- **Linear & Switching Voltage Regulators**:
  - Linear regulators (`reg_7805`, `reg_lm317`, `reg_ams1117_33`) with dropout, $I_q$/$I_{adj}$, current limiting, thermal shutdown hysteresis, and output-capacitor ESR stability checks (`tests/linear_regulator_tests.rs`).
  - TI `LM2596T-ADJ` (`reg_lm2596_adj`) averaged CCM/DCM buck converter modeling 150 kHz switching, external inductor/diode/capacitor/feedback network detection, ON/OFF pin, current limit, thermal shutdown, efficiency, and estimated output ripple (`tests/buck_lm2596_tests.rs`).
- **Brushed DC Motor Behavioral Model** (`src/core/catalog.rs`, `src/sim/dc.rs`, `tests/dc_motor_tests.rs`):
  - Armature resistance + speed-proportional back-EMF + thermal winding heating and animated shaft rotation.

### Real Arduino Uno R3 & ATmega328P Co-Simulation
- **ATmega328P Hardware Emulator** (`src/sim/avr/`, `tests/avr_atmega328p_tests.rs`):
  - 16 MHz AVR instruction execution engine (32 KB Flash, 2 KB SRAM, 1 KB EEPROM), Timer0/1/2 PWM, 10-bit ADC, USART0 RX/TX serial, INT0/1 & PCINT interrupts, Intel HEX & ELF32 loaders, built-in `AvrAsm`, and 4 runnable example sketches.
- **Electrical Uno R3 Power Architecture & Co-Simulation** (`src/sim/dc.rs`, `src/sim/avr/mod.rs`, `tests/uno_r3_cosim_tests.rs`):
  - Enforces real power paths (`usb_5v_source` via `Pin 29` `FDN340P` + 500 mA polyfuse, external `+5V` `Pin 19`, or `VIN` `Pin 22` -> `NCP1117ST50T3G` + `LP2985-33DBVR` `3.3V` + `U5A` auto-switchover at 6.6 V, requiring GND return and enforcing `2.7 V` BOD reset).
- **Integrated Multi-Line Uno Sketch Editor & External Toolchain Bridge** (`src/app/sketch_editor.rs`, `src/sim/mcu_toolchain.rs`, `src/ui/bottom_panel.rs`):
  - Multi-line cursor/selection/clipboard/undo C/C++ sketch editor, HEX path loader, serial monitor, and non-blocking `arduino-cli` / `avr-gcc` compilation hook.

- **Web/Browser Electronics Workbench & Realism Update (Verified in TypeScript/React + Vite on Port 3000)**:
  - **Custom Desktop-Grade UI (`src/App.tsx`, `src/components/*`)**: Custom Title Bar (presets, `.pxc` file Open/Save, Maximize Workspace, Fullscreen), scrollable Library Drawer, CV/CC Bench PSU Dock (`0–200 V` / `0.01–1000 A`), Inspector with 7-variant picker & numeric sliders (`NumericParamControl`), live Oscilloscope/DMM/Arduino IDE Bottom Panel, and Explanation Modal.
  - **Procedural Hardware Sprites (`src/render/sprites.ts`, `src/render/workspaceView.ts`)**: Recognizable isometric physical artwork across all 57 catalog components, live resistor EIA color bands, optical cones, LED halos, spinning motor shafts, and elevated current-animated Bezier wires.
  - **22×7 Datasheet-Backed Component Variants (`src/core/variants.ts`)**: 7 genuine physical/electrical/thermal variants for 22 component families with legacy `size_scale` migration.
  - **10 Solderless Breadboard Layouts (`src/core/breadboard.ts`)**: `170`, `270`, `400`, `400 Split-Rail`, `630`, `700`, `830`, `830 Continuous`, `1660` (`ZY-204`), and `2420` (`ZY-206`).
  - **Time-Domain AC, Step-Up/Step-Down Transformers & Optical/Motion Simulation (`src/sim/dc.ts`, `src/sim/transient.ts`, `src/sim/optics.ts`, `src/sim/presets.ts`)**: Sinusoidal AC source stamping, mutual-inductance transformers (including `transformer_stepup` variants & saturation), directional LED→LDR coupling, HC-SR501 PIR & TCRT5000 reflective sensors, draggable Motion Target Puck, and 5 built-in presets.
  - **Smart Interaction & Wiring (`src/components/WorkspaceCanvas.tsx`)**: Magnetic `20 px` pin/hole/wire-midpoint snapping, overlap disambiguation menu (`1–9` / hover / `Esc`), scroll-wheel parameter adjustment, and click-to-toggle switches.

---

## 2. In Progress / Partial Coverage (Implemented as Simplified or Incomplete)

These items exist partially in the codebase today (`SimSupportLevel::Simplified` / `Unsupported` or pending parity/polish):

| Area | Current State in Code | Remaining Gap |
|---|---|---|
| **8-Pin Microcontroller (`mcu_8pin`)** | Catalog footprint + DIP-8 pinout (`ModelFidelity::PreviewOnly`, `SimSupportLevel::Unsupported`). | Wire into AVR core (e.g., ATtiny85 subset or configurable AVR profile) instead of preview-only no-op. |
| **Transducer Enum Variants (`Thermistor`, `ServoActuator`)** | Declared in `TransducerKind`; `Photoresistor`, `PirMotion`, and `OpticalMotion` are now fully simulated in TS (`optics.ts`). | Add `Thermistor` (coupled thermal resistance) and `ServoActuator` (1–2 ms PWM angle decoding) catalog parts & solver models. |
| **Simplified Behavioral Analog/Digital ICs** | Time-domain `AcVoltageSource` & mutual-inductance `Transformer` (step-down & step-up) are implemented in TS `transient.ts`; `OpAmp`, `Timer555`, `DigitalGate` remain behavioral shortcuts. | Upgrade `OpAmp` (slew rate / GBW), `Timer555` (RC threshold latch hysteresis), and `DigitalGate` (CMOS propagation/thresholds), and back-port TS AC/Transformer/Optics upgrades to Rust `src/*.rs` if Rust parity is maintained. |
| **Uno R3 AVR Peripherals & External Sketches** | Browser ATmega328P VM runs 4 built-in HEX firmwares + built-in C++ subset compiler (`compileUnoSketchSource`). | Add SPI & TWI (`I2C`) hardware transactions and optional cycle-accurate sub-step PWM waveforms. |
| **Repository Documentation (`README.md`)** | Describes only early desktop prototype feature set. | Sync `README.md` with current Web Workbench and Rust simulator capabilities when requested. |

---

## 3. Planned / Proposed Future Improvements

*(Not yet implemented; proposed next phases preserving existing architecture.)*

1. **Automated Browser E2E & Vitest Unit Suite**:
   - Add Vitest unit tests covering `variants.ts`, `breadboard.ts`, `optics.ts`, `dc.ts`, `transient.ts`, and `.pxc` compatibility, plus Playwright interaction verification (wiring, disambiguation menu, scroll-adjust, preset waveforms).
2. **Complete Transducers & Generic 8-Pin MCU**:
   - Add NTC/PTC **Thermistor** (coupled to thermal RC node temperature) and **Servo Actuator** (1–2 ms PWM pulse decoding from Uno pins).
   - Enable `mcu_8pin` simulation backed by the existing AVR engine.
3. **Additional Component Families & Package Fidelity**:
   - Upgrade `Timer555` astable/monostable dynamic threshold latch and `OpAmp` bandwidth/clipping; expand curated `.pxc` examples.
4. **Rust/Web Parity Decision**:
   - Either port TS additions (variants, 10 breadboards, `optics.ts`, step-up transformer transient stamps) back into Rust `src/*.rs` or archive deprecated Rust sources cleanly.
