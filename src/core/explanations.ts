import { ComponentDef } from './catalog';
import {
  ModelFidelity,
  capacitorEsrProvenance,
  esrProvenanceLabel,
  thermalProvenanceLabel,
  thermalTimeConstantSec,
} from './datasheet';
import {
  ParamUnit,
  SimSupportLevel,
  StressMetric,
  categoryLabel,
  componentRatings,
  formatEngineering,
  modelSupportLevel,
  simSupportLabel,
} from './electrical';

export interface ComponentExplanation {
  title: string;
  category: string;
  supportBadge: string;
  fidelityBadge: string;
  partIdentity: string;
  whatItIs: string;
  whatItDoes: string;
  howItWorks: string;
  applications: string;
  terminals: string[];
  characteristics: string[];
  fidelityNotes: string[];
}

export function explainComponent(def: ComponentDef): ComponentExplanation {
  let whatItIs: string;
  let whatItDoes: string;
  let howItWorks: string;
  let applications: string;
  let extraChar: string;

  switch (def.id) {
    case 'breadboard_400':
      whatItIs =
        'A half-size 400-tie-point solderless prototyping board with 30 numbered columns, a center IC isolation trench, and four continuous power rails.';
      whatItDoes =
        'Provides quick, reusable mechanical and electrical connections between component leads and jumper wires without soldering.';
      howItWorks =
        'Spring-loaded metal clips beneath the holes electrically connect each 5-hole vertical column (A-E on top, F-J on bottom) and bridge the full length of each + and - horizontal power rail.';
      applications =
        'Ideal for compact student lab builds, sensor breakouts, LED demos, and small microcontroller circuits.';
      extraChar =
        'Grid footprint: 30 columns (2.54 mm / 0.1 in pin spacing); center gap bridges 0.3-inch DIP ICs.';
      break;
    case 'breadboard_830':
      whatItIs =
        'A full-size 830-tie-point solderless breadboard featuring 63 columns, a central DIP isolation channel, and split left/right power rails.';
      whatItDoes =
        'Connects large multi-stage circuits cleanly using internal metal contact strips while keeping opposing IC pins electrically separated.';
      howItWorks =
        'Each 5-hole strip (A-E or F-J) shorts its five holes together; the outer + and - bus strips are split at the midpoint so separate supply voltages (for example 5V and 3.3V) can share the same board if unjumpered.';
      applications =
        'Suited for op-amp signal chains, 555 timer projects, logic gate arrays, and multi-rail analog/digital experiments.';
      extraChar =
        '63 columns (0.1 in pitch) with split power rails across columns 1-30 and 33-62.';
      break;
    case 'breadboard_170':
    case 'breadboard_270':
    case 'breadboard_400_split':
    case 'breadboard_630':
    case 'breadboard_700':
    case 'breadboard_830_cont':
    case 'breadboard_1660':
    case 'breadboard_2420':
      whatItIs = def.description;
      whatItDoes =
        'Connects inserted component leads and jumper wires across spring-clip columns and horizontal power bus rails.';
      howItWorks =
        'Rows A-E and F-J form isolated 5-hole vertical tie strips separated by a 0.3-inch DIP trench; horizontal bus strips distribute power rails (split or continuous per board specification).';
      applications =
        'Prototyping single- or multi-stage analog, digital, and microcontroller circuits across compact to triple-deck lab layouts.';
      extraChar = `Board spec: ${def.name} (${def.datasheet.identity.partNumber}).`;
      break;
    case 'bench_power_supply':
      whatItIs =
        'A built-in regulated laboratory DC power supply with independent voltage control (0-200V), current limiting (0.01-1000A CC/CV), and a front output enable switch.';
      whatItDoes =
        'Delivers a steady, adjustable DC voltage across your circuit while automatically protecting components by folding back voltage if current hits the limit.';
      howItWorks =
        'Operates in Constant Voltage (CV) mode holding your target voltage until load current reaches I_limit, then transitions smoothly into Constant Current (CC) mode (V_out = I_limit * R_load) to prevent runaway short-circuit currents.';
      applications =
        'Primary bench source for testing breadboard circuits, high-power loads, diodes/transistors, and powering ICs with protection against wiring mistakes.';
      extraChar =
        'Output range: 0-200 V DC adjustable, current limit 0.01-1000 A, red (+) and black (-) binding posts.';
      break;
    case 'battery_9v':
      whatItIs =
        'A compact 9V DC primary battery pack (PP3 style) modeled with realistic internal series resistance.';
      whatItDoes =
        'Supplies portable direct-current electrical energy from its positive (+) terminal through your circuit back to its negative (-) terminal.';
      howItWorks =
        'Chemical reactions inside six series-connected cells maintain roughly 9V open-circuit potential; under heavy load current, internal resistance (R_int) causes terminal voltage to droop slightly (V = V_oc - I * R_int).';
      applications =
        'Handheld prototypes, beginner breadboard LED circuits, small DC motors, and standalone op-amp or 555 timer experiments.';
      extraChar =
        'Default 9.0 V nominal, 1.5 Ohm internal resistance, 0.5 A recommended continuous draw.';
      break;
    case 'dc_source':
      whatItIs =
        'A configurable bench DC voltage source with adjustable output voltage, internal series resistance, and automatic current limiting.';
      whatItDoes =
        'Establishes a fixed potential difference between its (+) and (-) terminals to bias semiconductors and drive circuit currents.';
      howItWorks =
        'Acts as a stiff voltage source in Constant Voltage mode up to its configured current limit; exceeding the limit engages current foldback.';
      applications =
        "Powering logic gates (5V), analog amplifier rails (+/-12V or 9V), and verifying Ohm's Law and Kirchhoff's circuit laws.";
      extraChar =
        'Adjustable 0-240 V, default 5.0 V with 0.05 Ohm internal resistance and 2.0 A limit.';
      break;
    case 'usb_5v_source':
      whatItIs =
        'A regulated 5.0 V USB 2.0 host VBUS supply block modeled with a 0.08 Ohm port impedance and 500 mA unit-load current limit.';
      whatItDoes =
        'Supplies external +5.0 V USB power between its (+) VBUS lead and (-) GND lead to power Arduino boards and 5V breadboard builds.';
      howItWorks =
        'Operates as a 5.0 V Constant Voltage supply up to 500 mA (USB 2.0 spec), automatically engaging current foldback above 500 mA.';
      applications =
        'Powering the Arduino Uno R3 via its USB 5V terminal (Pin 29) and GND return (Pin 20), or powering 5 V logic prototypes.';
      extraChar =
        'Nominal 5.0 V DC (4.5-5.25 V USB spec range), 0.08 Ohm internal resistance, 0.50 A current limit; connect (-) to circuit GND.';
      break;
    case 'ac_source':
      whatItIs =
        'A sinusoidal alternating-current (AC) function generator that produces time-varying voltage waves.';
      whatItDoes =
        'Drives circuits with voltage that periodically reverses polarity and amplitude over time instead of staying constant.';
      howItWorks =
        'Generates V(t) = V_peak * sin(2 * pi * f * t) across its terminals in transient simulation, updating continuously as simulation time advances.';
      applications =
        'Testing step-down transformers, rectifier diode circuits, RC filters, capacitor phase response, and oscilloscope probes.';
      extraChar =
        'Configurable peak amplitude (default 12 V), frequency (default 60 Hz), and internal resistance.';
      break;
    case 'ground':
      whatItIs =
        'A 0 V nodal reference symbol establishing the electrical ground point of the circuit.';
      whatItDoes =
        "Defines the common 0.0 V baseline against which all node voltages are measured and solves Kirchhoff's Current Law return paths.";
      howItWorks =
        'Pins its connected electrical net to exactly 0 V inside the MNA solver matrix; without at least one ground reference, absolute node voltages cannot be uniquely solved.';
      applications =
        'Required on every simulated DC, AC, digital, or transient circuit; typically wired to the battery (-) terminal or breadboard (-) bus.';
      extraChar = 'Ideal 0.0 V potential reference; single terminal, zero voltage drop.';
      break;
    case 'reg_7805':
      whatItIs =
        'A Texas Instruments LM7805CT three-terminal fixed +5.0 V positive linear voltage regulator in a TO-220 package.';
      whatItDoes =
        'Holds a steady +5.0 V output rail from higher unregulated DC inputs (7-25 V recommended) while sinking quiescent ground current and limiting overcurrent/overtemperature.';
      howItWorks =
        'An internal pass transistor drops excess (V_in - 5.0 V) voltage as heat (P = (V_in - 5.0) * I_out + V_in * I_q) regulated by an error amplifier and bandgap reference; requires >= ~2.0 V headroom above 5.0 V, limits at 1.5 A, and latches into recoverable thermal shutdown at T_j >= 150 C.';
      applications =
        'Powering 5 V logic gates, NE555 timers, sensors, and breadboard rails from a 9 V battery or 12 V DC supply.';
      extraChar =
        'PINOUT (L->R): 1 = IN (+Vin), 2 = GND (0V), 3 = OUT (+5V). Datasheet: 7-25 V op (35 V Abs Max), 2.0 V typ dropout, 5 mA Iq, 1.5 A limit, 23.9 C/W TO-220.';
      break;
    case 'reg_lm317':
      whatItIs =
        'A Texas Instruments LM317T three-terminal floating adjustable positive linear voltage regulator in a TO-220 package.';
      whatItDoes =
        'Generates any programmable output voltage from 1.25 V up to ~37 V using two external feedback resistors (R1 from OUT to ADJ, R2 from ADJ to GND).';
      howItWorks =
        'Regulates V_OUT - V_ADJ = 1.25 V while sourcing 50 uA (I_ADJ) out of ADJ, naturally producing V_OUT = 1.25*(1 + R2/R1) + 50uA*R2 via KCL; requires >= 3.5 mA minimum load current (typically supplied by R1 = 240 Ohm) and folds current limit back at high (Vin - Vout) per SOA.';
      applications =
        'Variable bench supplies, custom sensor/actuator rails (e.g. 3.3 V, 5.0 V, 6.0 V, 12 V), and constant-current LED/battery chargers.';
      extraChar =
        'PINOUT (L->R): 1 = ADJ, 2 = OUT, 3 = IN (+Vin). NO GND PIN! Differential (Vin - Vout) 3-35 V op (40 V Abs Max), 2.0 V typ dropout, 23.5 C/W TO-220.';
      break;
    case 'reg_ams1117_33':
      whatItIs =
        'An Advanced Monolithic Systems AMS1117-3.3 low-dropout (LDO) fixed +3.3 V linear regulator in a SOT-223 package.';
      whatItDoes =
        'Regulates +3.3 V rails efficiently from +4.75-12 V inputs (such as a 5 V USB or bench rail) with only 1.15 V typical dropout.';
      howItWorks =
        'Uses an NPN Darlington pass stage with a 3.30 V internal reference, 5.0 mA quiescent current, and 1.0 A current limit. Unlike 7805/LM317, datasheet loop stability strictly requires an output capacitor >= 22 uF with ESR in 0.10-22 Ohm across OUT-GND.';
      applications =
        'Generating a 3.3 V logic/sensor rail from a 5.0 V supply on compact PCBs and breadboard breakouts.';
      extraChar =
        'PINOUT (L->R): 1 = GND, 2 = OUT (+3.3V), 3 = IN (+Vin). Mandatory Cout >= 22 uF (ESR 0.1-22 Ohm). Abs Max Vin = 15 V; SOT-223 90 C/W.';
      break;
    case 'reg_lm2596_adj':
      whatItIs =
        'A Texas Instruments LM2596T-ADJ 150 kHz 3 A step-down (buck) switching voltage regulator in a 5-pin TO-220 package.';
      whatItDoes =
        'Efficiently steps down higher DC inputs (4.5-40 V) to a lower adjustable voltage (1.23-37 V) using energy stored in an external inductor and output capacitor.';
      howItWorks =
        'Rapidly switches Pin 2 (OUT/SW) between VIN (minus ~1.1 V V_sat) and GND (caught by an external freewheeling diode) at 150 kHz while sensing FB against 1.230 V. PixelCircuit solves this external stage with an averaged CCM/DCM model + analytical ripple estimator (not sub-us waveforms).';
      applications =
        'High-efficiency 12V/24V-to-5V or 3.3V buck rails powering motors, LED arrays, and high-current loads where linear regulators would overheat.';
      extraChar =
        'PINOUT (L->R): 1=VIN, 2=OUT(SW), 3=GND, 4=FB(1.23V), 5=ON/OFF(<=1.3V ON). Requires external L (OUT->Vout) + Schottky diode (GND->OUT) + Cout. Averaged CCM/DCM model.';
      break;
    case 'resistor':
      whatItIs =
        'A passive axial carbon-film resistor whose color bands visually encode its resistance value in Ohms.';
      whatItDoes =
        'Limits electrical current, divides voltages, and dissipates excess electrical energy safely as heat.';
      howItWorks =
        "Obeys Ohm's Law (V = I * R): for a given voltage across its leads, higher resistance reduces current proportionally. Power turned into heat is P = I^2 * R = V^2 / R.";
      applications =
        'Protecting LEDs from burning out, setting transistor base bias currents, building voltage dividers, and pull-up/pull-down logic resistors.';
      extraChar =
        'Standard 1/4 W (0.25 W) power rating (configurable up to 10 W); exceeding power rating causes thermal overload and open-circuit failure.';
      break;
    case 'potentiometer':
      whatItIs =
        'A three-terminal variable resistor divider with a mechanically adjustable rotary wiper.';
      whatItDoes =
        'Splits an input voltage smoothly anywhere between End A and End B, or acts as an adjustable series resistance when only two pins are used.';
      howItWorks =
        'Internally divides total resistance R_total into two segments: R1 = R_total * (1 - wiper) from End A to Wiper, and R2 = R_total * wiper from Wiper to End B.';
      applications =
        'Volume knobs, LED dimmer controls, adjustable op-amp reference thresholds, and analog sensor calibration.';
      extraChar = 'Total track resistance 100 Ohm to 10 MOhm (default 10 kOhm), 0.5 W rated dissipation.';
      break;
    case 'capacitor':
      whatItIs =
        'A small non-polarized ceramic disc capacitor storing energy in an electric field between two plates separated by a ceramic dielectric.';
      whatItDoes =
        'Blocks steady DC once charged while passing AC signals, smoothing voltage spikes and setting timing intervals.';
      howItWorks =
        'Current flows only when the internal plate voltage changes (I = C * dV_C/dt), while real terminal voltage also includes an internal series drop I * ESR. It resists sudden voltage jumps, charging and discharging with time constant tau = (R_ext + ESR) * C.';
      applications =
        'Power-supply decoupling near ICs, RC timing circuits with 555 timers, high-frequency noise filtering, and AC signal coupling.';
      extraChar =
        'Non-polarized (can be installed either way); default 100 nF (0.1 uF), rated 50 V maximum. Default 0.05 Ohm ESR is an estimated generic X7R value (configurable).';
      break;
    case 'cap_electrolytic':
      whatItIs =
        'A polarized cylindrical aluminum electrolytic capacitor offering much larger capacitance in a compact can.';
      whatItDoes =
        'Stores bulk electrical charge to smooth power supply ripple and sustain voltage during brief load surges.';
      howItWorks =
        'Uses an oxide layer formed electrically in one direction; connecting positive voltage to Anode (+) maintains the oxide film, whereas reverse voltage breaks it down. Electrolyte and foil resistance create significant ESR (V_term = V_C + I * ESR).';
      applications =
        'Bulk DC power filtering after rectifiers, audio coupling stages, and long-duration RC delay circuits.';
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+); steel leg & silver stripe mark Cathode (-). Rated 25 V DC default; default 1.0 Ohm ESR is an estimated generic value (configurable). Reverse polarity > 0.5 V damages the part.';
      break;
    case 'cap_elec_low_esr':
      whatItIs =
        'A Panasonic EEU-FR1E101 low-ESR polarized aluminum electrolytic capacitor (100 uF, 25 V) designed for switching supplies and regulator output filtering.';
      whatItDoes =
        'Filters high-frequency switching ripple and transient load steps with substantially lower voltage droop than standard general-purpose electrolytics.';
      howItWorks =
        'Low-resistance electrolyte reduces internal series resistance (ESR = 0.13 Ohm max at 100 kHz / 20 C per Panasonic FR datasheet), limiting instantaneous voltage step (I * ESR) and internal ripple losses.';
      applications =
        'DC-DC buck converter output bulk decoupling, linear/LDO regulator stabilization, and microcontroller power rail filtering.';
      extraChar =
        'POLARIZED: Pin 1 (+) Anode, Pin 2 (-) Cathode. Datasheet spec: 100 uF +-20%, 25 V DC, Z/ESR = 0.13 Ohm @ 100 kHz, 455 mArms ripple rating; reverse > 0.5 V fails.';
      break;
    case 'inductor':
      whatItIs =
        'A wound copper wire coil (often over a magnetic core) that stores energy in a magnetic field.';
      whatItDoes =
        'Opposes rapid changes in electric current, passing steady DC easily while impeding high-frequency AC.';
      howItWorks =
        'Changing current creates a changing magnetic flux that induces an opposing voltage (V = L * dI/dt), plus a small real voltage drop across its copper winding resistance.';
      applications =
        'Switching power converters (buck/boost), LC resonant tuning tanks, choke filters, and motor/relay suppression analysis.';
      extraChar = 'Configurable inductance (default 10 mH) and winding resistance (default 1.0 Ohm); rated 1.5 A continuous.';
      break;
    case 'led_red':
      whatItIs =
        'A 5mm Red Light-Emitting Diode (LED) housed in a tinted epoxy lens with a red-tipped positive anode lead.';
      whatItDoes =
        'Emits visible red light when forward-biased with positive current flowing from Anode (+) to Cathode (-), while blocking reverse current.';
      howItWorks =
        'When anode voltage exceeds the ~1.9-2.0 V forward threshold, electrons and holes recombine across a semiconductor junction to release red photons. Because resistance drops sharply above V_f, a series current-limiting resistor is mandatory.';
      applications =
        'Power indicators, circuit debugging probes, logic-state visualizers, and beginner breadboard experiments.';
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 2.0 V, nominal current 20 mA (max safe ~30 mA), max reverse voltage 5 V.';
      break;
    case 'led_green':
      whatItIs =
        'A 5mm Green Light-Emitting Diode (LED) with a higher semiconductor bandgap than red LEDs.';
      whatItDoes =
        'Glows green when current flows from Anode (+) to Cathode (-) above ~2.2 V and blocks reverse conduction.';
      howItWorks =
        'Obeys the exponential Shockley diode curve once forward voltage crosses ~2.2 V; light brightness scales smoothly with forward current around its 20 mA nominal rating.';
      applications =
        "Status 'OK' indicators, digital logic HIGH indicators, and color-coded breadboard prototypes.";
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 2.2 V, nominal 20 mA, max safe current 1.5x I_nom.';
      break;
    case 'led_yellow':
      whatItIs =
        'A 5mm Yellow/Amber Light-Emitting Diode (LED) that converts electrical current into amber light.';
      whatItDoes =
        'Indicates active signal or warning states when forward current passes from Anode (+) to Cathode (-).';
      howItWorks =
        'Conducts sharply above ~2.1 V forward drop; connecting directly across a battery without a series resistor drives excessive current and burns out the junction.';
      applications =
        'Caution/standby status lights, 555 timer pulse indicators, and traffic-light logic labs.';
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 2.1 V, nominal 20 mA.';
      break;
    case 'led_blue':
      whatItIs =
        'A 5mm High-Brightness Blue GaN Light-Emitting Diode requiring roughly 3.1 V to light.';
      whatItDoes =
        'Produces bright blue light on forward bias while acting like an open switch in reverse polarity.';
      howItWorks =
        'Wide-bandgap nitride junction requires ~3.1 V before significant current flows, making it dim or unlit on low-voltage (<= 2.5V) supplies, and bright on 5V/9V rails with an appropriate series resistor.';
      applications =
        'High-contrast indicators, 5V/9V illumination builds, and optical sensor illumination.';
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 3.1 V, nominal 20 mA, max power 0.12 W.';
      break;
    case 'diode':
      whatItIs =
        'A 1N4148 general-purpose silicon PN junction switching diode with a cathode stripe and red-tipped anode leg.';
      whatItDoes =
        'Acts as a one-way electrical valve: lets current flow easily from Anode (+) to Cathode (-) while blocking reverse current.';
      howItWorks =
        'Once forward voltage reaches ~0.7 V, the depletion barrier collapses and current rises steeply; below 0.7 V or when reverse-biased, only tiny nanoamp leakage flows.';
      applications =
        'Half-wave/full-wave AC-to-DC rectifiers, reverse-polarity protection, logic OR steering, and inductive flyback clamping.';
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+); silver band is Cathode (-). V_f ~ 0.7 V, max forward current 300 mA, max 0.5 W.';
      break;
    case 'diode_schottky':
      whatItIs =
        'A high-current Vishay / ON Semi 1N5822 metal-silicon Schottky barrier rectifier diode in a thick DO-201AD axial package.';
      whatItDoes =
        'Conducts up to 3 A forward current with a low ~0.45 V forward drop and ultra-fast switching, ideal as a buck converter freewheeling diode.';
      howItWorks =
        'A metal-semiconductor Schottky barrier avoids minority-carrier charge storage and lowers barrier height compared to PN silicon, reducing conduction heat in high-current freewheeling paths.';
      applications =
        'Freewheeling catch diode for LM2596 buck converters, low-loss reverse polarity protection, and solar/battery OR-ing.';
      extraChar =
        'POLARIZED: Red-tipped pin is Anode (+); gold cathode band marks Cathode (-). Datasheet 1N5822: 40 V V_RRM, 3.0 A I_F(AV), ~0.45 V @ 1 A.';
      break;
    case 'zener_diode':
      whatItIs =
        'A specialized silicon diode engineered to conduct reliably in reverse once voltage reaches its Zener breakdown threshold.';
      whatItDoes =
        'Holds a nearly constant reference voltage (V_zener) across its terminals when reverse-biased through a series resistor.';
      howItWorks =
        'In forward bias it behaves like a normal ~0.7 V silicon diode; in reverse bias it blocks until reverse voltage reaches V_zener (default 5.1 V), where avalanche/Zener conduction clamps further voltage rise.';
      applications =
        'Simple shunt voltage regulators, overvoltage clamping protection, and precision comparator voltage references.';
      extraChar =
        'POLARIZED: Red-tipped leg is Anode (+); black band is Cathode (-). Reverse breakdown V_zener configurable (default 5.1 V), max 0.5 W.';
      break;
    case 'bjt_npn':
      whatItIs =
        'A silicon NPN Bipolar Junction Transistor or Darlington family part (PN2222A, 2N3904, BC547B, BC548B, 2N2222A TO-18 metal can, MMBT3904 SOT-23, SS8050, BD139, TIP31C, TIP120).';
      whatItDoes =
        'Uses a small Base-to-Emitter current (IB) to control a larger Collector-to-Emitter current (IC) for switching or amplification.';
      howItWorks =
        'Cutoff when VBE < ~0.45 V; Forward-Active above VBE(on) (~0.66–0.75 V, or ~1.4 V for TIP120 twin-junction Darlington) with Ic- and temperature-dependent hFE; Saturation when VBC forward-biases so VCE drops to ~0.1–0.25 V (discrete) or ~1.1 V (TIP120 Darlington, which also includes ~8.1 kOhm B-E shunt resistors).';
      applications =
        'Low-side switching of LEDs, relays, and motors from GPIO outputs, signal amplification, and Darlington high-current driver stages.';
      extraChar =
        'PINOUTS VARY BY PACKAGE: 2N3904/PN2222A/SS8050 TO-92 are E-B-C; BC547B/BC548B TO-92 are C-B-E; BD139 TO-126 is E-C-B; TIP31C/TIP120 TO-220 are B-C-E; 2N2222A TO-18 tab=E; MMBT3904 SOT-23 is 1:B 2:E 3:C.';
      break;
    case 'bjt_pnp':
      whatItIs =
        'A silicon PNP Bipolar Junction Transistor or Darlington family part (2N3906, PN2907A, BC557B, BC558B, 2N2907A TO-18 metal can, SS8550, BD140, TIP32C, TIP125, TIP127).';
      whatItDoes =
        'Conducts Emitter-to-Collector current when the Base is pulled below the Emitter (high-side switching and complementary push-pull stages).';
      howItWorks =
        'Complementary to NPN: Emitter connects to the higher positive rail, Base current flows out of the Base when VE - VB exceeds ~0.66–0.76 V (or ~1.4 V for TIP125/TIP127 Darlingtons), driving current from Emitter out through Collector.';
      applications =
        'High-side positive rail switching, complementary Class-AB/H-bridge pairs with NPN transistors, and current mirrors.';
      extraChar =
        'PINOUTS VARY BY PACKAGE: 2N3906/PN2907A/SS8550 TO-92 are E-B-C; BC557B/BC558B TO-92 are C-B-E; BD140 TO-126 is E-C-B; TIP32C/TIP125/TIP127 TO-220 are B-C-E; 2N2907A TO-18 tab=E.';
      break;
    case 'mosfet_n':
      whatItIs =
        'An enhancement-mode N-Channel MOSFET family including signal devices (2N7000, BS170) and power switches (IRFZ44N, IRLZ44N, STP55NF06L, IRF540N, IRFP250N).';
      whatItDoes =
        'Controls Drain-to-Source conduction electrostatically via Gate-to-Source voltage (VGS) with virtually zero DC gate current and an intrinsic Source-to-Drain body diode.';
      howItWorks =
        'VGS(th) is ONLY the onset threshold (~250 uA subthreshold transition), NOT full turn-on. Standard-gate parts (IRFZ44N, IRF540N, IRFP250N, 2N7000, BS170) require VGS = 10 V for rated RDS(on), whereas logic-level parts (IRLZ44N, STP55NF06L) reach rated RDS(on) at 4.5–5 V. Exceeding |VGS_max| (±16 V IRLZ44N, ±20 V IRFZ44N) damages the gate oxide.';
      applications =
        'High-efficiency low-side motor/LED PWM switching, DC-DC power stages, and logic-level microcontroller load drivers.';
      extraChar =
        'PINOUTS DIFFER: 2N7000 TO-92 is S-G-D; BS170 TO-92 is D-G-S; TO-220/TO-247 power FETs are G-D(tab)-S. Body diode conducts S -> D when VS > VD + Vf.';
      break;
    case 'mosfet_p':
      whatItIs =
        'An enhancement-mode P-Channel MOSFET family including BS250P (TO-92), IRF9540N (TO-220), FQP27P06 (TO-220), and IRLML6402 (SOT-23 logic-level SMD).';
      whatItDoes =
        'Provides low-loss high-side switching when the Gate is pulled sufficiently negative relative to Source (VGS < -|VGS(th)|).';
      howItWorks =
        'Source connects toward the positive supply rail and current flows Source-to-Drain when VGS is strongly negative (e.g. -10 V for IRF9540N/FQP27P06/BS250P, or -4.5 V for logic-level IRLML6402 which has a strict ±12 V VGS_max oxide limit). Intrinsic body diode conducts D -> S if Drain exceeds Source.';
      applications =
        'High-side positive supply switches, reverse-polarity protection, battery power-path multiplexers, and complementary H-bridges.';
      extraChar =
        'PINOUTS: BS250P TO-92 is D-G-S; IRF9540N & FQP27P06 TO-220 are G-D(tab)-S; IRLML6402 SOT-23 is 1:G 2:S 3:D. Body diode conducts D -> S.';
      break;
    case 'spst_switch':
      whatItIs =
        'A Single-Pole Single-Throw (SPST) latching mechanical toggle switch with two terminals.';
      whatItDoes =
        'Completely opens (breaks) or closes (makes) a single circuit path, staying in its toggled position until clicked again.';
      howItWorks =
        'In the CLOSED state it bridges Terminal A and B with ~10 mOhm contact resistance; in the OPEN state it isolates them with ~1 GOhm leakage resistance.';
      applications =
        'Main circuit power switches, enabling/disabling subcircuits, and manual digital logic inputs.';
      extraChar =
        'Non-polarized mechanical contact; click component in workspace or Inspector to toggle; rated 60 V / 2 A.';
      break;
    case 'spdt_switch':
      whatItIs =
        'A Single-Pole Double-Throw (SPDT) 3-terminal slide switch routing one Common pin to either of two outputs.';
      whatItDoes =
        'Connects Common (COM) to either Normally Closed (NC) or Normally Open (NO), switching one signal path between two destinations.';
      howItWorks =
        'A sliding metal wiper physically bridges COM-NC in position 0, or flips to bridge COM-NO in position 1 while disconnecting the idle contact.';
      applications =
        'Selecting between two supply voltages, toggling motor direction modes, or multiplexer logic routing.';
      extraChar = '3 pins (COM, NC, NO); non-polarized mechanical contacts rated 60 V / 2 A.';
      break;
    case 'pushbutton':
      whatItIs =
        'A compact 2-pin momentary tactile pushbutton switch with a red/green actuator cap.';
      whatItDoes =
        'Closes a circuit only while actuated (pressed/toggled), keeping the path open at rest.';
      howItWorks =
        'Internal spring dome contacts bridge Terminal A and Terminal B with very low resistance (~10 mOhm) when closed and open cleanly (~1 GOhm) when released.';
      applications =
        'Reset buttons, 555 monostable trigger pulses, step-clock pulses for logic circuits, and user keypad inputs.';
      extraChar = 'Non-polarized 2-hole breadboard footprint; rated up to 60 V / 2 A.';
      break;
    case 'dip_switch_4':
      whatItIs =
        'A 4-channel breadboard DIP switch package containing four independent miniature slide switches across an 8-pin DIP housing.';
      whatItDoes =
        'Lets you configure 4 separate binary ON/OFF jumpers cleanly across the center breadboard trench without messy loose wires.';
      howItWorks =
        'Each horizontal pin pair (Pin 1-8, 2-7, 3-6, 4-5) forms an isolated SPST contact controlled individually by sliders sw1 through sw4.';
      applications =
        'Setting 4-bit binary codes on logic gates, selecting resistor banks, and configuring test configurations.';
      extraChar = 'Standard 0.3-inch 8-pin DIP footprint; 4 independent channels rated 60 V / 2 A per contact.';
      break;
    case 'voltmeter':
      whatItIs =
        'A panel-style DC voltmeter instrument measuring the electrical potential difference between its (+) and (-) leads.';
      whatItDoes =
        'Displays live voltage across two nodes without disturbing the circuit under test.';
      howItWorks =
        'Models a very high 100 MOhm input impedance across its terminals so negligible current diverts through the meter while reporting V(+) - V(-).';
      applications =
        'Verifying power rail voltages, checking resistor divider drops, and confirming forward voltage across LEDs and diodes.';
      extraChar =
        'POLARIZED: Red-tipped (+) lead connects to higher-potential test point, steel (-) lead to reference. Input R = 100 MOhm.';
      break;
    case 'ammeter':
      whatItIs =
        'An inline DC ammeter instrument measuring electrical current flowing through a branch.';
      whatItDoes =
        'Measures current in Amperes or milliamperes when inserted directly in series with the circuit path.';
      howItWorks =
        'Uses an ultra-low 1 mOhm (0.001 Ohm) precision internal shunt resistor so nearly zero voltage is lost while computing I = V_shunt / R_shunt.';
      applications =
        'Measuring LED draw, verifying motor load current, and confirming current limits in series circuits.';
      extraChar =
        'POLARIZED: Wire in SERIES (never directly across a battery!). Red-tipped (+) lead points toward incoming current. Shunt R = 1 mOhm.';
      break;
    case 'multimeter':
      whatItIs =
        'An in-circuit Bench Digital Multimeter component reporting differential voltage, branch draw, and power simultaneously.';
      whatItDoes =
        'Monitors node-to-node potential difference right inside your breadboard or schematic layout.';
      howItWorks =
        'Samples its (+) and (-) terminals at high input impedance (100 MOhm) so you can watch readings update dynamically in the Inspector and floating readout.';
      applications =
        'Continuous monitoring of regulated outputs, sensor divider outputs, or op-amp output voltages.';
      extraChar = 'POLARIZED: Red-tipped (+) probe vs steel (-) probe. High-Z 100 MOhm input.';
      break;
    case 'oscilloscope_probe':
      whatItIs =
        'A high-impedance oscilloscope probe that streams live time-domain voltage waveforms to the bottom Oscilloscope panel.';
      whatItDoes =
        'Captures AC sine waves, 555 timer pulses, RC charge/discharge curves, and switching transients over time.';
      howItWorks =
        'Reads V(+) - V(-) across its 100 MOhm input without loading the circuit and records each time step into the waveform ring buffer.';
      applications =
        'Inspecting astable 555 square waves, rectifier ripple, transformer secondary waveforms, and AC filter response.';
      extraChar = 'POLARIZED: Connect Red-tipped (+) probe to signal node and steel (-) probe to ground reference.';
      break;
    case 'transformer':
    case 'transformer_stepup':
      whatItIs =
        def.id === 'transformer_stepup'
          ? 'A magnetically coupled four-terminal AC step-up transformer that boosts primary AC voltage to a higher secondary AC voltage.'
          : 'A magnetically coupled four-terminal AC step-down transformer with primary and secondary copper windings.';
      whatItDoes =
        'Transfers AC energy magnetically from Primary to Secondary while scaling voltage by the turns ratio (Ns/Np) and providing DC isolation.';
      howItWorks =
        'Enforces Backward Euler magnetizing inductance L_mag (so steady DC cannot continuously sustain flux) alongside primary/secondary copper resistance, coupling factor k, and VA core saturation limits.';
      applications =
        def.id === 'transformer_stepup'
          ? 'Inverter voltage boost (e.g. 12V AC -> 120V/240V AC), trigger coils, and high-voltage isolation experiments.'
          : 'Stepping 120V/24V AC mains down to safer low-voltage AC before bridge rectifiers and linear regulators.';
      extraChar =
        '4 isolated terminals (P+, P-, S+, S-); models turns_ratio (Np:Ns), coupling %, r_primary, r_secondary, L_mag, and VA rating.';
      break;
    case 'opamp':
      whatItIs =
        'A 5-terminal Operational Amplifier (Op-Amp) with differential inputs (IN+, IN-), dual power rails (V+, V-), and a single output.';
      whatItDoes =
        'Amplifies the tiny voltage difference between IN+ and IN- by huge gain (A_OL ~ 100,000), enabling precision feedback circuits.';
      howItWorks =
        'With negative feedback (connecting OUT back toward IN-), the op-amp drives its output to make V(IN+) equal V(IN-), creating voltage followers, inverting amplifiers, or active filters—always clamped inside V- and V+ supply rails.';
      applications =
        'Unity-gain buffers (followers), inverting/non-inverting signal amplifiers, active audio filters, and voltage comparators.';
      extraChar = 'Needs valid V+ > V- supply rails! Open-loop gain 100,000 V/V, 50 Ohm output impedance, max supply span 18 V.';
      break;
    case 'ic_555':
      whatItIs =
        'The classic NE555 8-pin DIP integrated timer chip containing two comparators, an SR flip-flop, an output buffer, and a discharge transistor.';
      whatItDoes =
        'Generates accurate timing pulses (monostable) or continuous square-wave oscillations (astable) using external resistors and capacitors.';
      howItWorks =
        'Internal comparators watch TRIG (< 1/3 Vcc sets OUT high) and THRESH (> 2/3 Vcc resets OUT low and turns on DISCH open-drain pin to drain the timing capacitor).';
      applications =
        'Blinking LED flashers, PWM motor speed controllers, tone/beeper generators, and switch debounce timers.';
      extraChar = 'Standard 0.3-in DIP-8 straddling breadboard trench; requires VCC (Pin 8) & GND (Pin 1), works best 4.5-16 V, max 0.6 W.';
      break;
    case 'gate_nand':
      whatItIs =
        'A 2-input CMOS 5V Digital NAND Logic Gate outputting LOW only when BOTH inputs A and B are HIGH.';
      whatItDoes = 'Performs universal Boolean NAND logic (Y = NOT (A AND B)) on digital voltage levels.';
      howItWorks =
        'Input voltages above ~2.5 V register as logic HIGH (1); below ~2.5 V register as LOW (0). Its active CMOS push-pull output drives ~5 V when HIGH and ~0 V when LOW.';
      applications =
        'Universal combinational logic building blocks, SR latches, simple oscillators, and alarm interlocks.';
      extraChar = 'CMOS 5V logic thresholds (~2.5 V switching threshold, 5.0 V output swing, ~100 Ohm output drive).';
      break;
    case 'gate_and':
      whatItIs =
        'A 2-input CMOS 5V Digital AND Logic Gate outputting HIGH only when BOTH Input A and Input B are HIGH.';
      whatItDoes =
        'Combines two digital conditions so an output device only activates when both signals agree.';
      howItWorks =
        'Evaluates A && B relative to the 2.5 V logic threshold and drives the Output Y pin cleanly toward 5 V (HIGH) or 0 V (LOW).';
      applications =
        'Safety enable interlocks, gated clock signals, and beginner digital truth-table verification.';
      extraChar = 'CMOS 5V logic thresholds (~2.5 V input threshold, 0 V / 5 V output levels).';
      break;
    case 'gate_not':
      whatItIs =
        'A single-input CMOS 5V Digital Inverter (NOT Gate) that outputs the opposite logic level of its input.';
      whatItDoes = 'Turns a digital HIGH signal into LOW and a digital LOW signal into HIGH.';
      howItWorks =
        'When Input A crosses above 2.5 V, Output Y pulls cleanly down to 0 V; when Input A is below 2.5 V, Output Y drives to 5 V.';
      applications =
        'Active-low indicator drivers, signal inversion, reset logic inversion, and buffering digital signals.';
      extraChar = '2-hole footprint (Input A -> Output Y); CMOS 5V logic thresholds (~2.5 V threshold).';
      break;
    case 'ldr_sensor':
      whatItIs =
        'A Cadmium Sulfide (CdS) Light-Dependent Resistor (Photoresistor) whose electrical resistance changes dramatically with ambient light and nearby workspace LEDs.';
      whatItDoes =
        'Converts optical light flux into a changing resistance that voltage dividers can turn into an analog voltage signal.';
      howItWorks =
        'In bright light or direct LED illumination, photons free charge carriers so resistance drops low (hundreds of Ohms); in darkness or when an obstacle blocks the beam, resistance climbs to tens or hundreds of kilo-Ohms.';
      applications =
        'Automatic night-lights, opto-isolator bridges, dusk-to-dawn streetlamps, and optical tripwires.';
      extraChar =
        'Non-polarized 2-hole footprint; combines Ambient Light % + directional flux from active LEDs (with beam cone and occlusion).';
      break;
    case 'pir_sensor':
      whatItIs =
        'An HC-SR501 passive infrared pyroelectric motion sensor module with a Fresnel dome lens.';
      whatItDoes =
        'Outputs a 3.3 V logic HIGH pulse on OUT whenever a warm body/target moves inside its configured detection cone.';
      howItWorks =
        'Dual pyroelectric elements detect differential infrared radiation through the multi-facet Fresnel lens; internal BISS0001 logic drives OUT HIGH (~3.3 V through 100 Ohm) while drawing ~50 uA quiescent from VCC.';
      applications =
        'Motion-activated security lights, Arduino occupancy alarms, and automated smart lighting.';
      extraChar = '3 pins: VCC (4.5-20V), OUT (3.3V HIGH when triggered), GND (0V). Move workspace target or toggle Motion Trigger.';
      break;
    case 'optical_motion_sensor':
      whatItIs =
        'A TCRT5000 reflective IR optical & tachometer motion sensor with both digital comparator (DO) and analog reflectance (AO) outputs.';
      whatItDoes =
        'Detects moving targets or nearby spinning DC motor shafts inside its forward IR sensing cone.';
      howItWorks =
        'An IR emitter illuminates the front cone while an IR phototransistor measures reflected flux onto AO (0..VCC) and an LM393 comparator pulls DO HIGH/LOW against the trip threshold.';
      applications =
        'Motor RPM tachometers, line followers, conveyor object counters, and proximity triggers.';
      extraChar = '4 pins: VCC (3.3-5.5V), DO (Digital Detect), AO (Analog Reflectance), GND (0V).';
      break;
    case 'dc_motor':
      whatItIs =
        'A vertically oriented small cylindrical brushed DC permanent-magnet motor with a metal housing, top bearing cap, protruding upward shaft, and two bottom electrical terminals.';
      whatItDoes =
        'Converts DC electrical energy into continuous rotational motion; its operating shaft RPM scales with applied terminal voltage relative to its nominal RPM rating and reverses when polarity flips.';
      howItWorks =
        'Current flows into the bottom terminals through copper armature windings (R_armature), creating magnetic torque. As speed builds, spinning coils generate opposing back-EMF. Series resistance, low supply voltage, or current limiting reduces terminal voltage and lowers actual operating RPM below the nominal rated RPM.';
      applications =
        'Small robotics drives, motorized mechanisms, conveyor actuators, and H-bridge or MOSFET PWM speed control experiments.';
      extraChar =
        'POLARIZED for spin direction: Red-tipped bottom leg is Positive (+), steel leg is Negative (-). Default rating: 6000 RPM @ 6 V (R_arm = 3.5 Ohm, max 12 W); operating RPM varies with actual terminal voltage and stops if open/unpowered/damaged.';
      break;
    case 'mcu_8pin':
      whatItIs =
        'An 8-pin DIP microcontroller placeholder package representing a compact programmable 8-pin MCU (such as an ATtiny85).';
      whatItDoes =
        'Shows physical breadboard placement across the center isolation trench and pin assignments for power, GPIO, PWM, and ADC.';
      howItWorks =
        'Currently explicitly marked UNSUPPORTED in the electrical solver because custom firmware execution is not simulated—pins are non-conducting preview anchors.';
      applications =
        'Mechanical layout planning and visualizing DIP-8 breadboard wiring alongside supported discrete components.';
      extraChar =
        'EXPLICITLY UNSUPPORTED in simulation solver (Preview Only) — does not run user code or source GPIO voltages.';
      break;
    case 'arduino_uno_r3':
      whatItIs =
        'An Arduino Uno R3 Rev3 development board housing a real 16 MHz ATmega328P AVR microcontroller, 5V/3.3V onboard regulators, USB 5V auto-switchover path, reset pull-up, and onboard D13 L LED.';
      whatItDoes =
        'Executes genuine compiled ATmega328P firmware (.hex / .elf or compiled Arduino C/C++ sketches) and drives/samples connected circuit components directly in the MNA solver when genuinely powered.';
      howItWorks =
        'GPIO pins inject datasheet Thevenin Norton drivers (~28 Ohm push-pull or ~35k Ohm pull-up) into the MNA matrix while Timer0/1/2 PWM, 10-bit ADC (A0-A5), INT0/1, PCINT, and USART0 interact with solved node voltages; the MCU halts below its 2.7 V Brown-Out threshold.';
      applications =
        'Embedded firmware prototyping, LED blinking/fading, sensor voltage dividers, PWM motor/RC filtering, and UART telemetry experiments.';
      extraChar =
        'Requires closed power + GND return: USB 5V (Pin 29, 500mA polyfuse), ext +5V (Pin 19, 2.7-6.0V), or VIN (Pin 22, 7-12V rec / 20V max); 2.7V BOD, 20mA rec / 40mA abs max per GPIO.';
      break;
    default:
      whatItIs = def.description;
      whatItDoes = 'Participates in the circuit topology according to its terminal definitions.';
      howItWorks = "Evaluated using the component's physical footprint and electrical model.";
      applications = 'General electronics prototyping and testing.';
      extraChar = 'Inspect component parameters and pinout tabs for electrical details.';
      break;
  }

  const terminals: string[] =
    def.footprint.pins.length === 0
      ? ['No solderless wire terminals (mechanical breadboard substrate only).']
      : def.footprint.pins.map((pin) => {
          const ep = def.electrical.pins.find((p) => p.pinId === pin.id);
          const role = ep ? ep.role : 'Terminal';
          return `Pin ${pin.id} (${pin.name}) — ${role}`;
        });

  const characteristics: string[] = [extraChar];
  const defaultParams: Record<string, number> = {};
  for (const p of def.electrical.params) {
    defaultParams[p.key] = p.defaultValue;
  }

  const ratings = componentRatings(
    def.electrical.model,
    defaultParams,
    def.electrical.maxPowerWatts
  );
  if (ratings) {
    const ratingParts: string[] = [];
    if (ratings.maxVoltage !== null) {
      ratingParts.push(`Max Voltage: ${formatEngineering(ratings.maxVoltage, ParamUnit.Volts)}`);
    }
    if (ratings.maxCurrent !== null) {
      ratingParts.push(`Max Current: ${formatEngineering(ratings.maxCurrent, ParamUnit.Amps)}`);
    }
    if (ratings.maxPowerWatts !== null) {
      ratingParts.push(`Max Power: ${formatEngineering(ratings.maxPowerWatts, ParamUnit.Watts)}`);
    }
    if (!ratings.allowReversePolarity) {
      ratingParts.push('Reverse-polarity sensitive (check red-tipped + leg)');
    }
    const stressFocus =
      ratings.primaryMetric === StressMetric.Power
        ? 'Power dissipation'
        : ratings.primaryMetric === StressMetric.Current
        ? 'Branch current'
        : 'Terminal voltage';
    if (ratingParts.length > 0) {
      characteristics.push(
        `Primary Stress Metric: ${stressFocus} | ${ratingParts.join(' | ')}`
      );
    }
  }

  if (def.electrical.params.length > 0) {
    const paramSummary = def.electrical.params
      .filter((p) => p.unit !== ParamUnit.Boolean)
      .map((p) => `${p.label}: ${formatEngineering(p.defaultValue, p.unit)}`);
    if (paramSummary.length > 0) {
      characteristics.push(`Default Parameters: ${paramSummary.join(', ')}`);
    }
  }

  if (modelSupportLevel(def.electrical.model) === SimSupportLevel.Unsupported) {
    characteristics.push(
      'Solver Status: Explicitly unsupported in circuit simulation (layout & pinout reference only).'
    );
  }

  const ds = def.datasheet;
  const partIdentity = `${ds.identity.manufacturer} — ${ds.identity.partNumber} (Ref: ${ds.identity.datasheetRef})`;

  if (ds.thermal) {
    const th = ds.thermal;
    const thParts = [
      `Ambient Range: ${th.tAmbientMinC.toFixed(0)} to ${th.tAmbientMaxC.toFixed(0)} C`,
    ];
    if (th.tJunctionMaxC !== null) thParts.push(`T_j max: ${th.tJunctionMaxC.toFixed(0)} C`);
    if (th.rThetaJaCPerW !== null) thParts.push(`R_theta_JA: ${th.rThetaJaCPerW.toFixed(1)} C/W`);
    if (th.cThJPerC !== null) thParts.push(`C_th: ${th.cThJPerC.toFixed(3)} J/C`);
    const tau = thermalTimeConstantSec(th);
    if (tau !== null) thParts.push(`tau_th: ${tau.toFixed(1)} s`);
    if (th.tcrPpmPerC !== null) thParts.push(`TCR: ${th.tcrPpmPerC.toFixed(0)} ppm/C`);
    if (th.vfTempcoVPerC !== null) {
      thParts.push(`dVf/dT: ${(th.vfTempcoVPerC * 1000.0).toFixed(1)} mV/C`);
    }
    characteristics.push(`Thermal Envelope: ${thParts.join(' | ')}`);
    characteristics.push(`Thermal Basis: ${thermalProvenanceLabel(th.provenance)}`);
  }

  for (const tol of ds.tolerances) {
    characteristics.push(
      `Tolerance (${tol.label}): -${tol.minusPct.toFixed(0)}% / +${tol.plusPct.toFixed(0)}% — ${tol.note}`
    );
  }

  const fidelityNotes: string[] = [];
  const fidelityPrefix =
    ds.fidelity === ModelFidelity.DatasheetBacked
      ? 'Datasheet-Backed Model'
      : ds.fidelity === ModelFidelity.BehavioralApproximation
      ? 'Behavioral Approximation'
      : ds.fidelity === ModelFidelity.Ideal
      ? 'Idealized Model'
      : 'Preview Only (Unmodeled)';
  fidelityNotes.push(`Accuracy Classification: ${fidelityPrefix}`);
  if (def.electrical.model.kind === 'Capacitor') {
    const prov = capacitorEsrProvenance(ds.identity.partNumber);
    fidelityNotes.push(`ESR Provenance: ${esrProvenanceLabel(prov)}`);
  }
  for (const a of ds.assumptions) fidelityNotes.push(`Model Basis: ${a}`);
  for (const l of ds.limitations) fidelityNotes.push(`Limitation: ${l}`);
  for (const f of ds.failureModes) fidelityNotes.push(`Failure Condition: ${f}`);

  return {
    title: def.name,
    category: categoryLabel(def.category),
    supportBadge: simSupportLabel(modelSupportLevel(def.electrical.model)),
    fidelityBadge:
      ds.fidelity === ModelFidelity.DatasheetBacked
        ? 'Datasheet-Backed Model'
        : ds.fidelity === ModelFidelity.BehavioralApproximation
        ? 'Behavioral Approximation'
        : ds.fidelity === ModelFidelity.Ideal
        ? 'Idealized Abstraction'
        : 'Preview Only (No Electrical Model)',
    partIdentity,
    whatItIs,
    whatItDoes,
    howItWorks,
    applications,
    terminals,
    characteristics,
    fidelityNotes,
  };
}
