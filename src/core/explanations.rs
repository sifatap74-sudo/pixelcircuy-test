use crate::core::catalog::ComponentDef;
use crate::core::datasheet::{capacitor_esr_provenance, ModelFidelity};
use crate::core::electrical::{
    component_ratings, format_engineering, ElectricalModelKind, ParamUnit, SimSupportLevel,
    StressMetric,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentExplanation {
    pub title: &'static str,
    pub category: &'static str,
    pub support_badge: &'static str,
    pub fidelity_badge: &'static str,
    pub part_identity: String,
    pub what_it_is: &'static str,
    pub what_it_does: &'static str,
    pub how_it_works: &'static str,
    pub applications: &'static str,
    pub terminals: Vec<String>,
    pub characteristics: Vec<String>,
    pub fidelity_notes: Vec<String>,
}

pub fn explain_component(def: &ComponentDef) -> ComponentExplanation {
    let (what_it_is, what_it_does, how_it_works, applications, extra_char) = match def.id {
        "breadboard_400" => (
            "A half-size 400-tie-point solderless prototyping board with 30 numbered columns, a center IC isolation trench, and four continuous power rails.",
            "Provides quick, reusable mechanical and electrical connections between component leads and jumper wires without soldering.",
            "Spring-loaded metal clips beneath the holes electrically connect each 5-hole vertical column (A-E on top, F-J on bottom) and bridge the full length of each + and - horizontal power rail.",
            "Ideal for compact student lab builds, sensor breakouts, LED demos, and small microcontroller circuits.",
            "Grid footprint: 30 columns (2.54 mm / 0.1 in pin spacing); center gap bridges 0.3-inch DIP ICs.",
        ),
        "breadboard_830" => (
            "A full-size 830-tie-point solderless breadboard featuring 63 columns, a central DIP isolation channel, and split left/right power rails.",
            "Connects large multi-stage circuits cleanly using internal metal contact strips while keeping opposing IC pins electrically separated.",
            "Each 5-hole strip (A-E or F-J) shorts its five holes together; the outer + and - bus strips are split at the midpoint so separate supply voltages (for example 5V and 3.3V) can share the same board if unjumpered.",
            "Suited for op-amp signal chains, 555 timer projects, logic gate arrays, and multi-rail analog/digital experiments.",
            "63 columns (0.1 in pitch) with split power rails across columns 1-30 and 33-62.",
        ),
        "bench_power_supply" => (
            "A built-in regulated laboratory DC power supply with independent voltage control, current limiting (CC/CV), and a front output enable switch.",
            "Delivers a steady, adjustable DC voltage across your circuit while automatically protecting components by folding back voltage if current hits the limit.",
            "Operates in Constant Voltage (CV) mode holding your target voltage until load current reaches I_limit, then transitions smoothly into Constant Current (CC) mode (V_out = I_limit * R_load) to prevent runaway short-circuit currents.",
            "Primary bench source for safely testing breadboard circuits, characterizing diodes/transistors, and powering ICs with protection against wiring mistakes.",
            "Output range: 0-30 V DC adjustable, current limit 0.01-5 A, red (+) and black (-) binding posts.",
        ),
        "battery_9v" => (
            "A compact 9V DC primary battery pack (PP3 style) modeled with realistic internal series resistance.",
            "Supplies portable direct-current electrical energy from its positive (+) terminal through your circuit back to its negative (-) terminal.",
            "Chemical reactions inside six series-connected cells maintain roughly 9V open-circuit potential; under heavy load current, internal resistance (R_int) causes terminal voltage to droop slightly (V = V_oc - I * R_int).",
            "Handheld prototypes, beginner breadboard LED circuits, small DC motors, and standalone op-amp or 555 timer experiments.",
            "Default 9.0 V nominal, 1.5 Ohm internal resistance, 0.5 A recommended continuous draw.",
        ),
        "dc_source" => (
            "A configurable bench DC voltage source with adjustable output voltage, internal series resistance, and automatic current limiting.",
            "Establishes a fixed potential difference between its (+) and (-) terminals to bias semiconductors and drive circuit currents.",
            "Acts as a stiff voltage source in Constant Voltage mode up to its configured current limit; exceeding the limit engages current foldback.",
            "Powering logic gates (5V), analog amplifier rails (+/-12V or 9V), and verifying Ohm's Law and Kirchhoff's circuit laws.",
            "Adjustable 0-240 V, default 5.0 V with 0.05 Ohm internal resistance and 2.0 A limit.",
        ),
        "usb_5v_source" => (
            "A regulated 5.0 V USB 2.0 host VBUS supply block modeled with a 0.08 Ohm port impedance and 500 mA unit-load current limit.",
            "Supplies external +5.0 V USB power between its (+) VBUS lead and (-) GND lead to power Arduino boards and 5V breadboard builds.",
            "Operates as a 5.0 V Constant Voltage supply up to 500 mA (USB 2.0 spec), automatically engaging current foldback above 500 mA.",
            "Powering the Arduino Uno R3 via its USB 5V terminal (Pin 29) and GND return (Pin 20), or powering 5 V logic prototypes.",
            "Nominal 5.0 V DC (4.5-5.25 V USB spec range), 0.08 Ohm internal resistance, 0.50 A current limit; connect (-) to circuit GND.",
        ),
        "ac_source" => (
            "A sinusoidal alternating-current (AC) function generator that produces time-varying voltage waves.",
            "Drives circuits with voltage that periodically reverses polarity and amplitude over time instead of staying constant.",
            "Generates V(t) = V_peak * sin(2 * pi * f * t) across its terminals in transient simulation, updating continuously as simulation time advances.",
            "Testing step-down transformers, rectifier diode circuits, RC filters, capacitor phase response, and oscilloscope probes.",
            "Configurable peak amplitude (default 12 V), frequency (default 60 Hz), and internal resistance.",
        ),
        "ground" => (
            "A 0 V nodal reference symbol establishing the electrical ground point of the circuit.",
            "Defines the common 0.0 V baseline against which all node voltages are measured and solves Kirchhoff's Current Law return paths.",
            "Pins its connected electrical net to exactly 0 V inside the MNA solver matrix; without at least one ground reference, absolute node voltages cannot be uniquely solved.",
            "Required on every simulated DC, AC, digital, or transient circuit; typically wired to the battery (-) terminal or breadboard (-) bus.",
            "Ideal 0.0 V potential reference; single terminal, zero voltage drop.",
        ),
        "reg_7805" => (
            "A Texas Instruments LM7805CT three-terminal fixed +5.0 V positive linear voltage regulator in a TO-220 package.",
            "Holds a steady +5.0 V output rail from higher unregulated DC inputs (7-25 V recommended) while sinking quiescent ground current and limiting overcurrent/overtemperature.",
            "An internal pass transistor drops excess (V_in - 5.0 V) voltage as heat (P = (V_in - 5.0) * I_out + V_in * I_q) regulated by an error amplifier and bandgap reference; requires >= ~2.0 V headroom above 5.0 V, limits at 1.5 A, and latches into recoverable thermal shutdown at T_j >= 150 C.",
            "Powering 5 V logic gates, NE555 timers, sensors, and breadboard rails from a 9 V battery or 12 V DC supply.",
            "PINOUT (L->R): 1 = IN (+Vin), 2 = GND (0V), 3 = OUT (+5V). Datasheet: 7-25 V op (35 V Abs Max), 2.0 V typ dropout, 5 mA Iq, 1.5 A limit, 23.9 C/W TO-220.",
        ),
        "reg_lm317" => (
            "A Texas Instruments LM317T three-terminal floating adjustable positive linear voltage regulator in a TO-220 package.",
            "Generates any programmable output voltage from 1.25 V up to ~37 V using two external feedback resistors (R1 from OUT to ADJ, R2 from ADJ to GND).",
            "Regulates V_OUT - V_ADJ = 1.25 V while sourcing 50 uA (I_ADJ) out of ADJ, naturally producing V_OUT = 1.25*(1 + R2/R1) + 50uA*R2 via KCL; requires >= 3.5 mA minimum load current (typically supplied by R1 = 240 Ohm) and folds current limit back at high (Vin - Vout) per SOA.",
            "Variable bench supplies, custom sensor/actuator rails (e.g. 3.3 V, 5.0 V, 6.0 V, 12 V), and constant-current LED/battery chargers.",
            "PINOUT (L->R): 1 = ADJ, 2 = OUT, 3 = IN (+Vin). NO GND PIN! Differential (Vin - Vout) 3-35 V op (40 V Abs Max), 2.0 V typ dropout, 23.5 C/W TO-220.",
        ),
        "reg_ams1117_33" => (
            "An Advanced Monolithic Systems AMS1117-3.3 low-dropout (LDO) fixed +3.3 V linear regulator in a SOT-223 package.",
            "Regulates +3.3 V rails efficiently from +4.75-12 V inputs (such as a 5 V USB or bench rail) with only 1.15 V typical dropout.",
            "Uses an NPN Darlington pass stage with a 3.30 V internal reference, 5.0 mA quiescent current, and 1.0 A current limit. Unlike 7805/LM317, datasheet loop stability strictly requires an output capacitor >= 22 uF with ESR in 0.10-22 Ohm across OUT-GND.",
            "Generating a 3.3 V logic/sensor rail from a 5.0 V supply on compact PCBs and breadboard breakouts.",
            "PINOUT (L->R): 1 = GND, 2 = OUT (+3.3V), 3 = IN (+Vin). Mandatory Cout >= 22 uF (ESR 0.1-22 Ohm). Abs Max Vin = 15 V; SOT-223 90 C/W.",
        ),
        "reg_lm2596_adj" => (
            "A Texas Instruments LM2596T-ADJ 150 kHz 3 A step-down (buck) switching voltage regulator in a 5-pin TO-220 package.",
            "Efficiently steps down higher DC inputs (4.5-40 V) to a lower adjustable voltage (1.23-37 V) using energy stored in an external inductor and output capacitor.",
            "Rapidly switches Pin 2 (OUT/SW) between VIN (minus ~1.1 V V_sat) and GND (caught by an external freewheeling diode) at 150 kHz while sensing FB against 1.230 V. PixelCircuit solves this external stage with an averaged CCM/DCM model + analytical ripple estimator (not sub-us waveforms).",
            "High-efficiency 12V/24V-to-5V or 3.3V buck rails powering motors, LED arrays, and high-current loads where linear regulators would overheat.",
            "PINOUT (L->R): 1=VIN, 2=OUT(SW), 3=GND, 4=FB(1.23V), 5=ON/OFF(<=1.3V ON). Requires external L (OUT->Vout) + Schottky diode (GND->OUT) + Cout. Averaged CCM/DCM model.",
        ),
        "resistor" => (
            "A passive axial carbon-film resistor whose color bands visually encode its resistance value in Ohms.",
            "Limits electrical current, divides voltages, and dissipates excess electrical energy safely as heat.",
            "Obeys Ohm's Law (V = I * R): for a given voltage across its leads, higher resistance reduces current proportionally. Power turned into heat is P = I^2 * R = V^2 / R.",
            "Protecting LEDs from burning out, setting transistor base bias currents, building voltage dividers, and pull-up/pull-down logic resistors.",
            "Standard 1/4 W (0.25 W) power rating (configurable up to 10 W); exceeding power rating causes thermal overload and open-circuit failure.",
        ),
        "potentiometer" => (
            "A three-terminal variable resistor divider with a mechanically adjustable rotary wiper.",
            "Splits an input voltage smoothly anywhere between End A and End B, or acts as an adjustable series resistance when only two pins are used.",
            "Internally divides total resistance R_total into two segments: R1 = R_total * (1 - wiper) from End A to Wiper, and R2 = R_total * wiper from Wiper to End B.",
            "Volume knobs, LED dimmer controls, adjustable op-amp reference thresholds, and analog sensor calibration.",
            "Total track resistance 100 Ohm to 10 MOhm (default 10 kOhm), 0.5 W rated dissipation.",
        ),
        "capacitor" => (
            "A small non-polarized ceramic disc capacitor storing energy in an electric field between two plates separated by a ceramic dielectric.",
            "Blocks steady DC once charged while passing AC signals, smoothing voltage spikes and setting timing intervals.",
            "Current flows only when the internal plate voltage changes (I = C * dV_C/dt), while real terminal voltage also includes an internal series drop I * ESR. It resists sudden voltage jumps, charging and discharging with time constant tau = (R_ext + ESR) * C.",
            "Power-supply decoupling near ICs, RC timing circuits with 555 timers, high-frequency noise filtering, and AC signal coupling.",
            "Non-polarized (can be installed either way); default 100 nF (0.1 uF), rated 50 V maximum. Default 0.05 Ohm ESR is an estimated generic X7R value (configurable).",
        ),
        "cap_electrolytic" => (
            "A polarized cylindrical aluminum electrolytic capacitor offering much larger capacitance in a compact can.",
            "Stores bulk electrical charge to smooth power supply ripple and sustain voltage during brief load surges.",
            "Uses an oxide layer formed electrically in one direction; connecting positive voltage to Anode (+) maintains the oxide film, whereas reverse voltage breaks it down. Electrolyte and foil resistance create significant ESR (V_term = V_C + I * ESR).",
            "Bulk DC power filtering after rectifiers, audio coupling stages, and long-duration RC delay circuits.",
            "POLARIZED: Red-tipped leg is Anode (+); steel leg & silver stripe mark Cathode (-). Rated 25 V DC default; default 1.0 Ohm ESR is an estimated generic value (configurable). Reverse polarity > 0.5 V damages the part.",
        ),
        "cap_elec_low_esr" => (
            "A Panasonic EEU-FR1E101 low-ESR polarized aluminum electrolytic capacitor (100 uF, 25 V) designed for switching supplies and regulator output filtering.",
            "Filters high-frequency switching ripple and transient load steps with substantially lower voltage droop than standard general-purpose electrolytics.",
            "Low-resistance electrolyte reduces internal series resistance (ESR = 0.13 Ohm max at 100 kHz / 20 C per Panasonic FR datasheet), limiting instantaneous voltage step (I * ESR) and internal ripple losses.",
            "DC-DC buck converter output bulk decoupling, linear/LDO regulator stabilization, and microcontroller power rail filtering.",
            "POLARIZED: Pin 1 (+) Anode, Pin 2 (-) Cathode. Datasheet spec: 100 uF +-20%, 25 V DC, Z/ESR = 0.13 Ohm @ 100 kHz, 455 mArms ripple rating; reverse > 0.5 V fails.",
        ),
        "inductor" => (
            "A wound copper wire coil (often over a magnetic core) that stores energy in a magnetic field.",
            "Opposes rapid changes in electric current, passing steady DC easily while impeding high-frequency AC.",
            "Changing current creates a changing magnetic flux that induces an opposing voltage (V = L * dI/dt), plus a small real voltage drop across its copper winding resistance.",
            "Switching power converters (buck/boost), LC resonant tuning tanks, choke filters, and motor/relay suppression analysis.",
            "Configurable inductance (default 10 mH) and winding resistance (default 1.0 Ohm); rated 1.5 A continuous.",
        ),
        "led_red" => (
            "A 5mm Red Light-Emitting Diode (LED) housed in a tinted epoxy lens with a red-tipped positive anode lead.",
            "Emits visible red light when forward-biased with positive current flowing from Anode (+) to Cathode (-), while blocking reverse current.",
            "When anode voltage exceeds the ~1.9-2.0 V forward threshold, electrons and holes recombine across a semiconductor junction to release red photons. Because resistance drops sharply above V_f, a series current-limiting resistor is mandatory.",
            "Power indicators, circuit debugging probes, logic-state visualizers, and beginner breadboard experiments.",
            "POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 2.0 V, nominal current 20 mA (max safe ~30 mA), max reverse voltage 5 V.",
        ),
        "led_green" => (
            "A 5mm Green Light-Emitting Diode (LED) with a higher semiconductor bandgap than red LEDs.",
            "Glows green when current flows from Anode (+) to Cathode (-) above ~2.2 V and blocks reverse conduction.",
            "Obeys the exponential Shockley diode curve once forward voltage crosses ~2.2 V; light brightness scales smoothly with forward current around its 20 mA nominal rating.",
            "Status 'OK' indicators, digital logic HIGH indicators, and color-coded breadboard prototypes.",
            "POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 2.2 V, nominal 20 mA, max safe current 1.5x I_nom.",
        ),
        "led_yellow" => (
            "A 5mm Yellow/Amber Light-Emitting Diode (LED) that converts electrical current into amber light.",
            "Indicates active signal or warning states when forward current passes from Anode (+) to Cathode (-).",
            "Conducts sharply above ~2.1 V forward drop; connecting directly across a battery without a series resistor drives excessive current and burns out the junction.",
            "Caution/standby status lights, 555 timer pulse indicators, and traffic-light logic labs.",
            "POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 2.1 V, nominal 20 mA.",
        ),
        "led_blue" => (
            "A 5mm High-Brightness Blue GaN Light-Emitting Diode requiring roughly 3.1 V to light.",
            "Produces bright blue light on forward bias while acting like an open switch in reverse polarity.",
            "Wide-bandgap nitride junction requires ~3.1 V before significant current flows, making it dim or unlit on low-voltage (<= 2.5V) supplies, and bright on 5V/9V rails with an appropriate series resistor.",
            "High-contrast indicators, 5V/9V illumination builds, and optical sensor illumination.",
            "POLARIZED: Red-tipped leg is Anode (+). Typical V_f ~ 3.1 V, nominal 20 mA, max power 0.12 W.",
        ),
        "diode" => (
            "A 1N4148 general-purpose silicon PN junction switching diode with a cathode stripe and red-tipped anode leg.",
            "Acts as a one-way electrical valve: lets current flow easily from Anode (+) to Cathode (-) while blocking reverse current.",
            "Once forward voltage reaches ~0.7 V, the depletion barrier collapses and current rises steeply; below 0.7 V or when reverse-biased, only tiny nanoamp leakage flows.",
            "Half-wave/full-wave AC-to-DC rectifiers, reverse-polarity protection, logic OR steering, and inductive flyback clamping.",
            "POLARIZED: Red-tipped leg is Anode (+); silver band is Cathode (-). V_f ~ 0.7 V, max forward current 300 mA, max 0.5 W.",
        ),
        "diode_schottky" => (
            "A high-current Vishay / ON Semi 1N5822 metal-silicon Schottky barrier rectifier diode in a thick DO-201AD axial package.",
            "Conducts up to 3 A forward current with a low ~0.45 V forward drop and ultra-fast switching, ideal as a buck converter freewheeling diode.",
            "A metal-semiconductor Schottky barrier avoids minority-carrier charge storage and lowers barrier height compared to PN silicon, reducing conduction heat in high-current freewheeling paths.",
            "Freewheeling catch diode for LM2596 buck converters, low-loss reverse polarity protection, and solar/battery OR-ing.",
            "POLARIZED: Red-tipped pin is Anode (+); gold cathode band marks Cathode (-). Datasheet 1N5822: 40 V V_RRM, 3.0 A I_F(AV), ~0.45 V @ 1 A.",
        ),
        "zener_diode" => (
            "A specialized silicon diode engineered to conduct reliably in reverse once voltage reaches its Zener breakdown threshold.",
            "Holds a nearly constant reference voltage (V_zener) across its terminals when reverse-biased through a series resistor.",
            "In forward bias it behaves like a normal ~0.7 V silicon diode; in reverse bias it blocks until reverse voltage reaches V_zener (default 5.1 V), where avalanche/Zener conduction clamps further voltage rise.",
            "Simple shunt voltage regulators, overvoltage clamping protection, and precision comparator voltage references.",
            "POLARIZED: Red-tipped leg is Anode (+); black band is Cathode (-). Reverse breakdown V_zener configurable (default 5.1 V), max 0.5 W.",
        ),
        "bjt_npn" => (
            "A 2N2222 NPN bipolar junction transistor in a compact 3-pin TO-92 plastic package.",
            "Uses a small Base-to-Emitter current to control a much larger Collector-to-Emitter current, working as an electronic switch or amplifier.",
            "When Base voltage sits ~0.65-0.7 V above Emitter, base current (I_B) flows and turns on collector current (I_C = Beta * I_B). With strong base drive, V_CE drops into saturation (~0.1-0.2 V) like a closed switch.",
            "Switching motors, relays, and LED strips from weak logic signals, plus common-emitter voltage amplifiers.",
            "NPN polarity: Current enters Base & Collector, exits Emitter. Default Beta = 100, V_CE(sat) ~ 0.2 V, max 600 mA / 0.625 W.",
        ),
        "bjt_pnp" => (
            "A 2N3906 PNP bipolar junction transistor — the complementary mirror of an NPN transistor.",
            "Switches or amplifies current on the high side of a load when Base is pulled ~0.7 V below the Emitter.",
            "Conducts from Emitter to Collector whenever Base is lower than Emitter by ~0.7 V, allowing current to exit the Base lead and turning on I_EC = Beta * I_B.",
            "High-side load switching from positive supply rails, push-pull output stages, and current mirrors.",
            "PNP polarity: Emitter connects toward higher positive rail; Base pulls lower to turn ON. Default Beta = 100, max 0.625 W.",
        ),
        "mosfet_n" => (
            "An enhancement-mode N-channel power MOSFET housed in a taller TO-220 package with a metal cooling tab.",
            "Switches high-current loads cleanly between Drain and Source using only a voltage on the insulated Gate (almost zero Gate current).",
            "When Gate-to-Source voltage (V_GS) exceeds threshold V_th (default 2.0 V), an electrostatic field creates a conductive N-channel between Drain and Source whose resistance drops as low as R_DS(on).",
            "High-efficiency DC motor drivers, PWM dimmers, solid-state switches, and battery-saving power control.",
            "Voltage-controlled Gate (MOhm/GOhm input). Default V_th = 2.0 V, R_DS(on) ~ 0.15 Ohm, max 60 V / 5 A / 2.0 W.",
        ),
        "spst_switch" => (
            "A Single-Pole Single-Throw (SPST) latching mechanical toggle switch with two terminals.",
            "Completely opens (breaks) or closes (makes) a single circuit path, staying in its toggled position until clicked again.",
            "In the CLOSED state it bridges Terminal A and B with ~10 mOhm contact resistance; in the OPEN state it isolates them with ~1 GOhm leakage resistance.",
            "Main circuit power switches, enabling/disabling subcircuits, and manual digital logic inputs.",
            "Non-polarized mechanical contact; click component in workspace or Inspector to toggle; rated 60 V / 2 A.",
        ),
        "spdt_switch" => (
            "A Single-Pole Double-Throw (SPDT) 3-terminal slide switch routing one Common pin to either of two outputs.",
            "Connects Common (COM) to either Normally Closed (NC) or Normally Open (NO), switching one signal path between two destinations.",
            "A sliding metal wiper physically bridges COM-NC in position 0, or flips to bridge COM-NO in position 1 while disconnecting the idle contact.",
            "Selecting between two supply voltages, toggling motor direction modes, or multiplexer logic routing.",
            "3 pins (COM, NC, NO); non-polarized mechanical contacts rated 60 V / 2 A.",
        ),
        "pushbutton" => (
            "A compact 2-pin momentary tactile pushbutton switch with a red/green actuator cap.",
            "Closes a circuit only while actuated (pressed/toggled), keeping the path open at rest.",
            "Internal spring dome contacts bridge Terminal A and Terminal B with very low resistance (~10 mOhm) when closed and open cleanly (~1 GOhm) when released.",
            "Reset buttons, 555 monostable trigger pulses, step-clock pulses for logic circuits, and user keypad inputs.",
            "Non-polarized 2-hole breadboard footprint; rated up to 60 V / 2 A.",
        ),
        "dip_switch_4" => (
            "A 4-channel breadboard DIP switch package containing four independent miniature slide switches across an 8-pin DIP housing.",
            "Lets you configure 4 separate binary ON/OFF jumpers cleanly across the center breadboard trench without messy loose wires.",
            "Each horizontal pin pair (Pin 1-8, 2-7, 3-6, 4-5) forms an isolated SPST contact controlled individually by sliders sw1 through sw4.",
            "Setting 4-bit binary codes on logic gates, selecting resistor banks, and configuring test configurations.",
            "Standard 0.3-inch 8-pin DIP footprint; 4 independent channels rated 60 V / 2 A per contact.",
        ),
        "voltmeter" => (
            "A panel-style DC voltmeter instrument measuring the electrical potential difference between its (+) and (-) leads.",
            "Displays live voltage across two nodes without disturbing the circuit under test.",
            "Models a very high 100 MOhm input impedance across its terminals so negligible current diverts through the meter while reporting V(+) - V(-).",
            "Verifying power rail voltages, checking resistor divider drops, and confirming forward voltage across LEDs and diodes.",
            "POLARIZED: Red-tipped (+) lead connects to higher-potential test point, steel (-) lead to reference. Input R = 100 MOhm.",
        ),
        "ammeter" => (
            "An inline DC ammeter instrument measuring electrical current flowing through a branch.",
            "Measures current in Amperes or milliamperes when inserted directly in series with the circuit path.",
            "Uses an ultra-low 1 mOhm (0.001 Ohm) precision internal shunt resistor so nearly zero voltage is lost while computing I = V_shunt / R_shunt.",
            "Measuring LED draw, verifying motor load current, and confirming current limits in series circuits.",
            "POLARIZED: Wire in SERIES (never directly across a battery!). Red-tipped (+) lead points toward incoming current. Shunt R = 1 mOhm.",
        ),
        "multimeter" => (
            "An in-circuit Bench Digital Multimeter component reporting differential voltage, branch draw, and power simultaneously.",
            "Monitors node-to-node potential difference right inside your breadboard or schematic layout.",
            "Samples its (+) and (-) terminals at high input impedance (100 MOhm) so you can watch readings update dynamically in the Inspector and floating readout.",
            "Continuous monitoring of regulated outputs, sensor divider outputs, or op-amp output voltages.",
            "POLARIZED: Red-tipped (+) probe vs steel (-) probe. High-Z 100 MOhm input.",
        ),
        "oscilloscope_probe" => (
            "A high-impedance oscilloscope probe that streams live time-domain voltage waveforms to the bottom Oscilloscope panel.",
            "Captures AC sine waves, 555 timer pulses, RC charge/discharge curves, and switching transients over time.",
            "Reads V(+) - V(-) across its 100 MOhm input without loading the circuit and records each time step into the waveform ring buffer.",
            "Inspecting astable 555 square waves, rectifier ripple, transformer secondary waveforms, and AC filter response.",
            "POLARIZED: Connect Red-tipped (+) probe to signal node and steel (-) probe to ground reference.",
        ),
        "transformer" => (
            "A magnetically coupled four-terminal AC step-down/step-up transformer with primary and secondary copper windings.",
            "Transfers AC energy magnetically from Primary to Secondary while scaling voltage by the turns ratio and providing DC isolation.",
            "Ideal AC coupling enforces V_secondary = V_primary * (Ns / Np) * coupling, while blocking pure DC (steady DC does not induce continuous secondary flux).",
            "Stepping 120V/24V AC mains down to safer low-voltage AC before bridge rectifiers and linear regulators.",
            "4 isolated terminals (P+, P-, S+, S-); configurable Turns Ratio (Np:Ns) and Coupling %, max 15 W.",
        ),
        "opamp" => (
            "A 5-terminal Operational Amplifier (Op-Amp) with differential inputs (IN+, IN-), dual power rails (V+, V-), and a single output.",
            "Amplifies the tiny voltage difference between IN+ and IN- by huge gain (A_OL ~ 100,000), enabling precision feedback circuits.",
            "With negative feedback (connecting OUT back toward IN-), the op-amp drives its output to make V(IN+) equal V(IN-), creating voltage followers, inverting amplifiers, or active filters—always clamped inside V- and V+ supply rails.",
            "Unity-gain buffers (followers), inverting/non-inverting signal amplifiers, active audio filters, and voltage comparators.",
            "Needs valid V+ > V- supply rails! Open-loop gain 100,000 V/V, 50 Ohm output impedance, max supply span 18 V.",
        ),
        "ic_555" => (
            "The classic NE555 8-pin DIP integrated timer chip containing two comparators, an SR flip-flop, an output buffer, and a discharge transistor.",
            "Generates accurate timing pulses (monostable) or continuous square-wave oscillations (astable) using external resistors and capacitors.",
            "Internal comparators watch TRIG (< 1/3 Vcc sets OUT high) and THRESH (> 2/3 Vcc resets OUT low and turns on DISCH open-drain pin to drain the timing capacitor).",
            "Blinking LED flashers, PWM motor speed controllers, tone/beeper generators, and switch debounce timers.",
            "Standard 0.3-in DIP-8 straddling breadboard trench; requires VCC (Pin 8) & GND (Pin 1), works best 4.5-16 V, max 0.6 W.",
        ),
        "gate_nand" => (
            "A 2-input CMOS 5V Digital NAND Logic Gate outputting LOW only when BOTH inputs A and B are HIGH.",
            "Performs universal Boolean NAND logic (Y = NOT (A AND B)) on digital voltage levels.",
            "Input voltages above ~2.5 V register as logic HIGH (1); below ~2.5 V register as LOW (0). Its active CMOS push-pull output drives ~5 V when HIGH and ~0 V when LOW.",
            "Universal combinational logic building blocks, SR latches, simple oscillators, and alarm interlocks.",
            "CMOS 5V logic thresholds (~2.5 V switching threshold, 5.0 V output swing, ~100 Ohm output drive).",
        ),
        "gate_and" => (
            "A 2-input CMOS 5V Digital AND Logic Gate outputting HIGH only when BOTH Input A and Input B are HIGH.",
            "Combines two digital conditions so an output device only activates when both signals agree.",
            "Evaluates A && B relative to the 2.5 V logic threshold and drives the Output Y pin cleanly toward 5 V (HIGH) or 0 V (LOW).",
            "Safety enable interlocks, gated clock signals, and beginner digital truth-table verification.",
            "CMOS 5V logic thresholds (~2.5 V input threshold, 0 V / 5 V output levels).",
        ),
        "gate_not" => (
            "A single-input CMOS 5V Digital Inverter (NOT Gate) that outputs the opposite logic level of its input.",
            "Turns a digital HIGH signal into LOW and a digital LOW signal into HIGH.",
            "When Input A crosses above 2.5 V, Output Y pulls cleanly down to 0 V; when Input A is below 2.5 V, Output Y drives to 5 V.",
            "Active-low indicator drivers, signal inversion, reset logic inversion, and buffering digital signals.",
            "2-hole footprint (Input A -> Output Y); CMOS 5V logic thresholds (~2.5 V threshold).",
        ),
        "ldr_sensor" => (
            "A Cadmium Sulfide (CdS) Light-Dependent Resistor (Photoresistor) whose electrical resistance changes dramatically with ambient light.",
            "Converts light intensity into a changing resistance that voltage dividers can turn into an analog voltage signal.",
            "In bright light, photons free charge carriers so resistance drops low (hundreds of Ohms); in darkness, carriers recombine and resistance climbs to tens or hundreds of kilo-Ohms.",
            "Automatic night-lights, dusk-to-dawn streetlamps, solar trackers, and optical tripwires.",
            "Non-polarized 2-hole footprint; adjustable Light Level (0-100%) parameter, R_dark/R_light configurable, max 0.2 W.",
        ),
        "dc_motor" => (
            "A vertically oriented small cylindrical brushed DC permanent-magnet motor with a metal housing, top bearing cap, protruding upward shaft, and two bottom electrical terminals.",
            "Converts DC electrical energy into continuous rotational motion; its operating shaft RPM scales with applied terminal voltage relative to its nominal RPM rating and reverses when polarity flips.",
            "Current flows into the bottom terminals through copper armature windings (R_armature), creating magnetic torque. As speed builds, spinning coils generate opposing back-EMF. Series resistance, low supply voltage, or current limiting reduces terminal voltage and lowers actual operating RPM below the nominal rated RPM.",
            "Small robotics drives, motorized mechanisms, conveyor actuators, and H-bridge or MOSFET PWM speed control experiments.",
            "POLARIZED for spin direction: Red-tipped bottom leg is Positive (+), steel leg is Negative (-). Default rating: 6000 RPM @ 6 V (R_arm = 3.5 Ohm, max 12 W); operating RPM varies with actual terminal voltage and stops if open/unpowered/damaged.",
        ),
        "mcu_8pin" => (
            "An 8-pin DIP microcontroller placeholder package representing a compact programmable 8-pin MCU (such as an ATtiny85).",
            "Shows physical breadboard placement across the center isolation trench and pin assignments for power, GPIO, PWM, and ADC.",
            "Currently explicitly marked UNSUPPORTED in the electrical solver because custom firmware execution is not simulated—pins are non-conducting preview anchors.",
            "Mechanical layout planning and visualizing DIP-8 breadboard wiring alongside supported discrete components.",
            "EXPLICITLY UNSUPPORTED in simulation solver (Preview Only) — does not run user code or source GPIO voltages.",
        ),
        "arduino_uno_r3" => (
            "An Arduino Uno R3 Rev3 development board housing a real 16 MHz ATmega328P AVR microcontroller, 5V/3.3V onboard regulators, USB 5V auto-switchover path, reset pull-up, and onboard D13 L LED.",
            "Executes genuine compiled ATmega328P firmware (.hex / .elf or compiled Arduino C/C++ sketches) and drives/samples connected circuit components directly in the MNA solver when genuinely powered.",
            "GPIO pins inject datasheet Thevenin Norton drivers (~28 Ohm push-pull or ~35k Ohm pull-up) into the MNA matrix while Timer0/1/2 PWM, 10-bit ADC (A0-A5), INT0/1, PCINT, and USART0 interact with solved node voltages; the MCU halts below its 2.7 V Brown-Out threshold.",
            "Embedded firmware prototyping, LED blinking/fading, sensor voltage dividers, PWM motor/RC filtering, and UART telemetry experiments.",
            "Requires closed power + GND return: USB 5V (Pin 29, 500mA polyfuse), ext +5V (Pin 19, 2.7-6.0V), or VIN (Pin 22, 7-12V rec / 20V max); 2.7V BOD, 20mA rec / 40mA abs max per GPIO.",
        ),
        _ => (
            def.description,
            "Participates in the circuit topology according to its terminal definitions.",
            "Evaluated using the component's physical footprint and electrical model.",
            "General electronics prototyping and testing.",
            "Inspect component parameters and pinout tabs for electrical details.",
        ),
    };

    let terminals: Vec<String> = if def.footprint.pins.is_empty() {
        vec!["No solderless wire terminals (mechanical breadboard substrate only).".to_string()]
    } else {
        def.footprint
            .pins
            .iter()
            .map(|pin| {
                let role = def
                    .electrical
                    .pins
                    .iter()
                    .find(|ep| ep.pin_id == pin.id)
                    .map_or("Terminal", |ep| ep.role);
                format!("Pin {} ({}) — {}", pin.id.0, pin.name, role)
            })
            .collect()
    };

    let mut characteristics = vec![extra_char.to_string()];
    let default_params: Vec<(&'static str, f64)> = def
        .electrical
        .params
        .iter()
        .map(|p| (p.key, p.default_value))
        .collect();

    if let Some(ratings) = component_ratings(
        def.electrical.model,
        &default_params,
        def.electrical.max_power_watts,
    ) {
        let mut rating_parts = Vec::new();
        if let Some(v) = ratings.max_voltage {
            rating_parts.push(format!("Max Voltage: {}", format_engineering(v, ParamUnit::Volts)));
        }
        if let Some(i) = ratings.max_current {
            rating_parts.push(format!("Max Current: {}", format_engineering(i, ParamUnit::Amps)));
        }
        if let Some(p) = ratings.max_power_watts {
            rating_parts.push(format!("Max Power: {}", format_engineering(p, ParamUnit::Watts)));
        }
        if !ratings.allow_reverse_polarity {
            rating_parts.push("Reverse-polarity sensitive (check red-tipped + leg)".to_string());
        }
        let stress_focus = match ratings.primary_metric {
            StressMetric::Power => "Power dissipation",
            StressMetric::Current => "Branch current",
            StressMetric::Voltage => "Terminal voltage",
        };
        if !rating_parts.is_empty() {
            characteristics.push(format!(
                "Primary Stress Metric: {} | {}",
                stress_focus,
                rating_parts.join(" | ")
            ));
        }
    }

    if !def.electrical.params.is_empty() {
        let param_summary: Vec<String> = def
            .electrical
            .params
            .iter()
            .filter(|p| p.unit != ParamUnit::Boolean)
            .map(|p| format!("{}: {}", p.label, format_engineering(p.default_value, p.unit)))
            .collect();
        if !param_summary.is_empty() {
            characteristics.push(format!("Default Parameters: {}", param_summary.join(", ")));
        }
    }

    if def.electrical.model.support_level() == SimSupportLevel::Unsupported {
        characteristics.push(
            "Solver Status: Explicitly unsupported in circuit simulation (layout & pinout reference only)."
                .to_string(),
        );
    }

    let ds = &def.datasheet;
    let part_identity = format!(
        "{} — {} (Ref: {})",
        ds.identity.manufacturer, ds.identity.part_number, ds.identity.datasheet_ref
    );

    if let Some(th) = ds.thermal {
        let mut th_parts = vec![format!(
            "Ambient Range: {:.0} to {:.0} C",
            th.t_ambient_min_c, th.t_ambient_max_c
        )];
        if let Some(tj) = th.t_junction_max_c {
            th_parts.push(format!("T_j max: {:.0} C", tj));
        }
        if let Some(r_ja) = th.r_theta_ja_c_per_w {
            th_parts.push(format!("R_theta_JA: {:.1} C/W", r_ja));
        }
        if let Some(c_th) = th.c_th_j_per_c {
            th_parts.push(format!("C_th: {:.3} J/C", c_th));
        }
        if let Some(tau) = th.thermal_time_constant_sec() {
            th_parts.push(format!("tau_th: {:.1} s", tau));
        }
        if let Some(tcr) = th.tcr_ppm_per_c {
            th_parts.push(format!("TCR: {:.0} ppm/C", tcr));
        }
        if let Some(kvf) = th.vf_tempco_v_per_c {
            th_parts.push(format!("dVf/dT: {:.1} mV/C", kvf * 1000.0));
        }
        characteristics.push(format!("Thermal Envelope: {}", th_parts.join(" | ")));
        characteristics.push(format!("Thermal Basis: {}", th.provenance.label()));
    }

    for tol in ds.tolerances {
        characteristics.push(format!(
            "Tolerance ({}): -{:.0}% / +{:.0}% — {}",
            tol.label, tol.minus_pct, tol.plus_pct, tol.note
        ));
    }

    let mut fidelity_notes = Vec::new();
    let fidelity_prefix = match ds.fidelity {
        ModelFidelity::DatasheetBacked => "Datasheet-Backed Model",
        ModelFidelity::BehavioralApproximation => "Behavioral Approximation",
        ModelFidelity::Ideal => "Idealized Model",
        ModelFidelity::PreviewOnly => "Preview Only (Unmodeled)",
    };
    fidelity_notes.push(format!("Accuracy Classification: {fidelity_prefix}"));
    if matches!(def.electrical.model, ElectricalModelKind::Capacitor { .. }) {
        let prov = capacitor_esr_provenance(ds.identity.part_number);
        fidelity_notes.push(format!("ESR Provenance: {}", prov.label()));
    }
    for a in ds.assumptions {
        fidelity_notes.push(format!("Model Basis: {a}"));
    }
    for l in ds.limitations {
        fidelity_notes.push(format!("Limitation: {l}"));
    }
    for f in ds.failure_modes {
        fidelity_notes.push(format!("Failure Condition: {f}"));
    }

    ComponentExplanation {
        title: def.name,
        category: def.category.label(),
        support_badge: def.electrical.model.support_level().label(),
        fidelity_badge: ds.fidelity.label(),
        part_identity,
        what_it_is,
        what_it_does,
        how_it_works,
        applications,
        terminals,
        characteristics,
        fidelity_notes,
    }
}
