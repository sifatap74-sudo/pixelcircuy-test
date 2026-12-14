# PixelCircuit

Native, cross-platform educational electronics laboratory written in **Rust**, **SDL2**, and **SDL2_ttf**.

## Requirements (antiX / Debian Linux)

Install Rust and the SDL2 development libraries:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libsdl2-dev libsdl2-ttf-dev
```

If Rust is not yet installed:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Build, Test, and Run

Run headless tests (geometry, rotation, breadboard connectivity, netlist compilation, nonlinear/DC/transient simulation, persistence):

```bash
cargo test
```

Run the native SDL2 desktop application:

```bash
cargo run
```

## Implemented Laboratory Features

- **Persistent Circuit Workspace**: Multi-component placement, multi-select (`Ctrl+Click` / box marquee), drag-to-move, rotate (`R`), duplicate (`Ctrl+D`), copy/paste (`Ctrl+C`/`Ctrl+V`), delete (`Del`), and undo/redo (`Ctrl+Z`/`Ctrl+Y`).
- **400-Point & 830-Point Breadboards**: Accurate 5-hole vertical strips isolated across the central 0.3" trench, continuous (400-pt) or split (830-pt) `+`/`-` power rails, automatic component lead insertion when placed on holes, hover/probe connectivity highlighting, and hole voltage inspection.
- **Interactive Wiring & Junctions**: Multi-segment wire routing (`W`) between component terminals, breadboard holes, and existing wires (auto-splitting into junctions with degree-2 healing on delete) plus 7 selectable wire insulation colors.
- **Electrical Simulation Engine**:
  - **Full DC & Nonlinear (`Newton-Raphson` + `pnjlim`)**: Batteries & DC supplies (with `r_internal` and over-current limits), Ground, Resistors (dynamic 4-band sprites), Potentiometers, Diodes, Zener diodes, Red/Green/Yellow/Blue LEDs (with live brightness), SPST/Pushbutton/SPDT/DIP4 switches, Voltmeter, Ammeter, Multimeter, and Oscilloscope Probe.
  - **Simplified Transient (`Backward Euler`)**: Capacitors, Inductors, and Photoresistors (LDR) feeding the live bottom-panel `V(t)` Oscilloscope.
  - **Preview / Topology Only (explicitly marked `PREV`)**: AC source, Transformer, Op-Amp, BJTs, MOSFET, 555 Timer, Logic Gates, DC Motor, and 8-Pin MCU.
- **Engineering-Unit Inspector & Project Persistence**: Clickable parameter boxes parsing engineering suffixes (`4.7k`, `220uF`, `10nF`, `500mA`, `9V`) and versioned `.pxc` project save/load (`Ctrl+S` / `Ctrl+O`).
