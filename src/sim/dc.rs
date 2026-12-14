use std::collections::{HashMap, HashSet};

use crate::core::catalog::{ComponentCatalog, ComponentDef};
use crate::core::datasheet::{
    buck_solver_profile, diode_thermal_voltage_v, effective_capacitor_esr_at_temp,
    effective_resistance_at_temp, effective_vf_at_temp, regulator_solver_profile,
    BuckSolverProfile, McuGpioDriver, RegulatorSolverProfile,
};
use crate::core::electrical::{
    ElectricalModelKind, GateKind, LinearRegulatorModel, SimSupportLevel, TransducerKind,
};
use crate::core::geometry::PinId;
use crate::core::netlist::{CompiledNetlist, NetId};
use crate::core::topology::{ComponentId, ComponentInstance, TerminalRef, TopologyStore};
use crate::sim::avr::peripherals::UNO_DIGITAL_PIN_COUNT;
use crate::sim::avr::{UnoElectricalSnapshot, UnoPowerSource, UNO_BOD_VOLTS};
use crate::sim::linear::{solve_linear_system, SimError};
use crate::sim::workspace::SolverWorkspace;

const G_MIN_SHUNT: f64 = 1e-12;
const G_LEAK_DIODE: f64 = 1e-9;
const R_SWITCH_OPEN: f64 = 1e9;
const R_VOLTMETER: f64 = 1e8;
const R_AMMETER_SHUNT: f64 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegulatorMode {
    Regulating,
    Dropout,
    CurrentLimited,
    ThermalShutdown,
    UndervoltageOff,
    FloatingUnloaded,
    ReverseBias,
    StandbyOff,
    MissingExternalStage,
}

impl RegulatorMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Regulating => "Regulating",
            Self::Dropout => "Dropout (Vin too low)",
            Self::CurrentLimited => "Current Limited",
            Self::ThermalShutdown => "Thermal Shutdown",
            Self::UndervoltageOff => "Off / Undervoltage",
            Self::FloatingUnloaded => "Floating (<3.5mA Min Load)",
            Self::ReverseBias => "Reverse Bias (Vout > Vin)",
            Self::StandbyOff => "Standby (ON/OFF High)",
            Self::MissingExternalStage => "Missing External L/D",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegulatorTelemetry {
    pub mode: RegulatorMode,
    pub v_in: f64,
    pub v_out: f64,
    pub i_q_amps: f64,
    pub out_cap_f: f64,
    pub out_cap_esr_ohms: Option<f64>,
    pub out_cap_stable: bool,
    pub cap_issue: Option<&'static str>,
    pub in_dropout: bool,
    pub current_limited: bool,
    pub thermal_shutdown: bool,
    pub is_switching: bool,
    pub duty_cycle: Option<f64>,
    pub f_sw_hz: Option<f64>,
    pub inductor_current_a: Option<f64>,
    pub ripple_i_pp_a: Option<f64>,
    pub ripple_v_pp_v: Option<f64>,
    pub efficiency: Option<f64>,
    pub is_dcm: bool,
    pub stage_note: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentDcReading {
    pub voltage_drop: f64,
    pub current_amps: f64,
    pub power_watts: f64,
    pub led_brightness: f32,
    pub over_current_limit: bool,
    pub current_limited: bool,
    pub motor_speed: f32,
    pub motor_rpm: f64,
    pub logic_high: bool,
    pub reg_status: Option<RegulatorTelemetry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnoSolveReadback {
    pub v_gnd: f64,
    pub v_5v: f64,
    pub v_3v3: f64,
    pub v_vin: f64,
    pub v_usb: f64,
    pub v_aref: f64,
    pub v_reset: f64,
    pub in_reset: bool,
    pub power_source: UnoPowerSource,
    pub usb_polyfuse_tripped: bool,
    pub board_current_ma: f64,
    pub l_led_on: bool,
    pub pin_voltages: [f64; UNO_DIGITAL_PIN_COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct DcSolution {
    pub node_voltages: HashMap<NetId, f64>,
    pub component_readings: HashMap<ComponentId, ComponentDcReading>,
    pub iterations: usize,
    pub converged: bool,
    pub unsupported_components: Vec<String>,
    pub total_power_watts: f64,
    pub multimeter_shunt_current: Option<f64>,
    pub timer555_next_q: HashMap<ComponentId, bool>,
    pub uno_telemetry: HashMap<ComponentId, UnoSolveReadback>,
}

impl DcSolution {
    pub fn net_voltage(&self, net: NetId) -> f64 {
        self.node_voltages.get(&net).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TransientCapStamp {
    pub g_eq: f64,
    pub i_eq: f64,
    pub r_esr: f64,
    pub c_farads: f64,
    pub dt_sec: f64,
    pub v_c_prev: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct TransientIndStamp {
    pub r_eq: f64,
    pub v_hist: f64,
}

#[derive(Debug, Default)]
pub struct ReactiveHistory {
    pub time_sec: f64,
    pub cap_stamps: HashMap<ComponentId, TransientCapStamp>,
    pub ind_stamps: HashMap<ComponentId, TransientIndStamp>,
    pub timer555_q: HashMap<ComponentId, bool>,
    pub motor_bemf: HashMap<ComponentId, f64>,
    pub reg_thermal_shutdown: HashMap<ComponentId, bool>,
    pub uno_snapshots: HashMap<ComponentId, UnoElectricalSnapshot>,
    pub multimeter_shunt: Option<(NetId, NetId)>,
}

#[derive(Debug, Clone, Copy, Default)]
struct UnoIterState {
    v_gnd: f64,
    v_vin: f64,
    v_usb: f64,
    v_5v: f64,
    v_3v3: f64,
    v_reset: f64,
    v_d13: f64,
}

#[inline]
const fn uno_pin_id(pin_index: usize) -> PinId {
    if pin_index < 14 {
        PinId(pin_index as u16 + 1)
    } else {
        PinId(pin_index as u16 + 9)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResistanceMeasureResult {
    Ohms(f64),
    OpenCircuit,
    LiveVoltageDetected(f64),
    Invalid(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpAmpRegion {
    Linear,
    SatHigh,
    SatLow,
}

pub fn solve_dc(
    topology: &TopologyStore,
    netlist: &CompiledNetlist,
    catalog: &ComponentCatalog,
    ws: &mut SolverWorkspace,
) -> Result<DcSolution, SimError> {
    solve_mna_nonlinear(topology, netlist, catalog, ws, None)
}

pub fn solve_mna_nonlinear(
    topology: &TopologyStore,
    netlist: &CompiledNetlist,
    catalog: &ComponentCatalog,
    ws: &mut SolverWorkspace,
    reactive: Option<&ReactiveHistory>,
) -> Result<DcSolution, SimError> {
    if topology.components().is_empty() {
        return Err(SimError::EmptyCircuit);
    }
    let time_sec = reactive.map_or(0.0, |r| r.time_sec);

    let mut ref_nets: HashSet<NetId> = HashSet::new();
    for island in &netlist.islands {
        ref_nets.insert(island.reference_net);
    }
    if let Some(g) = netlist.ground_net {
        ref_nets.insert(g);
    }

    let mut net_to_var: HashMap<NetId, usize> = HashMap::new();
    let mut non_ref_nets: Vec<NetId> = Vec::new();
    for net in &netlist.nets {
        if !ref_nets.contains(&net.id) {
            let idx = non_ref_nets.len();
            non_ref_nets.push(net.id);
            net_to_var.insert(net.id, idx);
        }
    }
    let node_count = non_ref_nets.len();

    let mut branch_components: Vec<(ComponentId, usize)> = Vec::new();
    let mut unsupported_components = Vec::new();
    let mut has_nonlinear = false;

    for comp in topology.components() {
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        if def.electrical.model.support_level() == SimSupportLevel::Unsupported {
            unsupported_components.push(format!("{} ({})", comp.designator, def.name));
        }
        if comp.damaged {
            continue;
        }
        match def.electrical.model {
            ElectricalModelKind::DcVoltageSource
            | ElectricalModelKind::Battery
            | ElectricalModelKind::AcVoltageSource
            | ElectricalModelKind::Ammeter
            | ElectricalModelKind::Inductor
            | ElectricalModelKind::Transformer
            | ElectricalModelKind::DcMotor => {
                let b_idx = node_count + branch_components.len();
                branch_components.push((comp.id, b_idx));
            }
            ElectricalModelKind::BenchPowerSupply => {
                if comp.param("enabled").unwrap_or(1.0) >= 0.5 {
                    let b_idx = node_count + branch_components.len();
                    branch_components.push((comp.id, b_idx));
                }
            }
            ElectricalModelKind::Diode
            | ElectricalModelKind::SchottkyDiode
            | ElectricalModelKind::ZenerDiode
            | ElectricalModelKind::Led(_)
            | ElectricalModelKind::Bjt { .. }
            | ElectricalModelKind::Mosfet { .. }
            | ElectricalModelKind::OpAmp
            | ElectricalModelKind::DigitalGate(_)
            | ElectricalModelKind::Timer555
            | ElectricalModelKind::VoltageRegulator(_)
            | ElectricalModelKind::SwitchingRegulator(_)
            | ElectricalModelKind::ArduinoUnoR3 => {
                has_nonlinear = true;
            }
            _ => {}
        }
    }

    let shunt_branch_idx = if reactive.and_then(|r| r.multimeter_shunt).is_some() {
        Some(node_count + branch_components.len())
    } else {
        None
    };

    let n = node_count + branch_components.len() + usize::from(shunt_branch_idx.is_some());
    let mut branch_lookup: HashMap<ComponentId, usize> = HashMap::new();
    for &(cid, b_idx) in &branch_components {
        branch_lookup.insert(cid, b_idx);
    }

    // Track nonlinear operating points across NR iterations.
    let mut diode_vd: HashMap<ComponentId, f64> = HashMap::new();
    let mut bjt_vbe: HashMap<ComponentId, f64> = HashMap::new();
    let mut bjt_vbc: HashMap<ComponentId, f64> = HashMap::new();
    let mut mos_vgs: HashMap<ComponentId, f64> = HashMap::new();
    let mut mos_vds: HashMap<ComponentId, f64> = HashMap::new();
    let mut active_prev_v: HashMap<ComponentId, f64> = HashMap::new();
    let mut opamp_region: HashMap<ComponentId, OpAmpRegion> = HashMap::new();
    let mut opamp_rails_ready: HashMap<ComponentId, bool> = HashMap::new();
    let mut cc_limited: HashMap<ComponentId, bool> = HashMap::new();
    let mut reg_pin_v: HashMap<ComponentId, (f64, f64, f64)> = HashMap::new();
    let mut reg_cap_cache: HashMap<ComponentId, RegulatorCapAnalysis> = HashMap::new();
    let mut buck_iter: HashMap<ComponentId, BuckIterState> = HashMap::new();
    let mut buck_stage_cache: HashMap<ComponentId, BuckExternalStage> = HashMap::new();
    let mut uno_iter: HashMap<ComponentId, UnoIterState> = HashMap::new();

    for comp in topology.components() {
        if comp.damaged {
            continue;
        }
        if let Some(def) = catalog.by_id(comp.def_id) {
            match def.electrical.model {
                ElectricalModelKind::Diode
                | ElectricalModelKind::ZenerDiode
                | ElectricalModelKind::Led(_) => {
                    diode_vd.insert(comp.id, 0.5);
                }
                ElectricalModelKind::SchottkyDiode => {
                    diode_vd.insert(comp.id, 0.35);
                }
                ElectricalModelKind::Bjt { .. } => {
                    bjt_vbe.insert(comp.id, 0.4);
                    bjt_vbc.insert(comp.id, -0.5);
                }
                ElectricalModelKind::Mosfet { .. } => {
                    mos_vgs.insert(comp.id, 0.0);
                    mos_vds.insert(comp.id, 0.0);
                }
                ElectricalModelKind::OpAmp => {
                    active_prev_v.insert(comp.id, 0.0);
                    opamp_region.insert(comp.id, OpAmpRegion::Linear);
                    opamp_rails_ready.insert(comp.id, false);
                }
                ElectricalModelKind::DigitalGate(_) | ElectricalModelKind::Timer555 => {
                    active_prev_v.insert(comp.id, 0.0);
                }
                ElectricalModelKind::VoltageRegulator(model) => {
                    reg_pin_v.insert(comp.id, (0.0, 0.0, 0.0));
                    let profile = regulator_solver_profile(model);
                    let (_n_in, n_ref, n_out) = regulator_pin_nets(netlist, comp.id, model);
                    let reg_ref = local_ref_net(netlist, n_out, n_ref).unwrap_or(NetId(0));
                    let cap_eval = evaluate_regulator_output_cap(
                        topology,
                        netlist,
                        catalog,
                        comp.id,
                        model,
                        profile,
                        reg_ref,
                    );
                    reg_cap_cache.insert(comp.id, cap_eval);
                }
                ElectricalModelKind::SwitchingRegulator(_model) => {
                    let stage = analyze_buck_external_stage(topology, netlist, catalog, comp.id);
                    buck_stage_cache.insert(comp.id, stage);
                    buck_iter.insert(comp.id, BuckIterState::default());
                }
                ElectricalModelKind::ArduinoUnoR3 => {
                    uno_iter.insert(comp.id, UnoIterState::default());
                }
                _ => {}
            }
        }
    }

    let mut converged = false;
    let mut iterations = 0usize;
    let max_nr_iters = if has_nonlinear { 85 } else { 1 };

    // Outer loop handles CV <-> CC current-limit foldback transitions cleanly.
    for _cc_pass in 0..8 {
        let mut prev_x = vec![0.0; n];
        for reg in opamp_region.values_mut() {
            *reg = OpAmpRegion::Linear;
        }
        for ready in opamp_rails_ready.values_mut() {
            *ready = false;
        }
        converged = false;

        for _iter in 0..max_nr_iters {
            iterations += 1;
            ws.prepare(n);

            // Weak shunt to ground prevents singular matrices on floating islands.
            for i in 0..node_count {
                ws.add_a(n, i, i, G_MIN_SHUNT);
            }

            if let (Some(sh_idx), Some((sh_a, sh_b))) =
                (shunt_branch_idx, reactive.and_then(|r| r.multimeter_shunt))
            {
                stamp_voltage_branch(
                    ws,
                    n,
                    &net_to_var,
                    Some(sh_a),
                    Some(sh_b),
                    sh_idx,
                    R_AMMETER_SHUNT,
                    0.0,
                );
            }

            for comp in topology.components() {
                let Some(def) = catalog.by_id(comp.def_id) else {
                    continue;
                };
                if comp.damaged {
                    if def.footprint.pins.len() >= 2 {
                        stamp_conductance(
                            ws,
                            n,
                            &net_to_var,
                            net_for(netlist, comp.id, PinId(1)),
                            net_for(netlist, comp.id, PinId(2)),
                            G_LEAK_DIODE,
                        );
                    }
                    continue;
                }
                match def.electrical.model {
                    ElectricalModelKind::GroundRef
                    | ElectricalModelKind::BreadboardPlaceholder => {}
                    ElectricalModelKind::Resistor => {
                        let tcr = def.datasheet.thermal.and_then(|th| th.tcr_ppm_per_c);
                        let r_nom = comp.param("resistance").unwrap_or(1000.0).max(1e-6);
                        let r = effective_resistance_at_temp(r_nom, comp.temp_c, tcr);
                        stamp_conductance(
                            ws,
                            n,
                            &net_to_var,
                            net_for(netlist, comp.id, PinId(1)),
                            net_for(netlist, comp.id, PinId(2)),
                            1.0 / r,
                        );
                    }
                    ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => {
                        let light = comp.param("illumination").unwrap_or(60.0).clamp(0.0, 100.0);
                        let r = 250.0 + (1.0 - light / 100.0).powi(2) * 100_000.0;
                        stamp_conductance(
                            ws,
                            n,
                            &net_to_var,
                            net_for(netlist, comp.id, PinId(1)),
                            net_for(netlist, comp.id, PinId(2)),
                            1.0 / r,
                        );
                    }
                    ElectricalModelKind::Potentiometer => {
                        let total = comp.param("resistance").unwrap_or(10_000.0).max(1e-3);
                        let ratio =
                            (comp.param("wiper").unwrap_or(50.0) / 100.0).clamp(0.001, 0.999);
                        let r1 = (total * ratio).max(1e-4);
                        let r2 = (total * (1.0 - ratio)).max(1e-4);
                        let n1 = net_for(netlist, comp.id, PinId(1));
                        let nw = net_for(netlist, comp.id, PinId(2));
                        let n3 = net_for(netlist, comp.id, PinId(3));
                        stamp_conductance(ws, n, &net_to_var, n1, nw, 1.0 / r1);
                        stamp_conductance(ws, n, &net_to_var, nw, n3, 1.0 / r2);
                    }
                    ElectricalModelKind::Switch { .. } => {
                        let closed = comp.param("closed").unwrap_or(0.0) >= 0.5;
                        let r = if closed {
                            comp.param("r_on").unwrap_or(0.01).max(1e-6)
                        } else {
                            R_SWITCH_OPEN
                        };
                        stamp_conductance(
                            ws,
                            n,
                            &net_to_var,
                            net_for(netlist, comp.id, PinId(1)),
                            net_for(netlist, comp.id, PinId(2)),
                            1.0 / r,
                        );
                    }
                    ElectricalModelKind::SpdtSwitch => {
                        let to_no = comp.param("position").unwrap_or(0.0) >= 0.5;
                        let n_com = net_for(netlist, comp.id, PinId(1));
                        let n_nc = net_for(netlist, comp.id, PinId(2));
                        let n_no = net_for(netlist, comp.id, PinId(3));
                        let (r_nc, r_no) = if to_no {
                            (R_SWITCH_OPEN, 0.01)
                        } else {
                            (0.01, R_SWITCH_OPEN)
                        };
                        stamp_conductance(ws, n, &net_to_var, n_com, n_nc, 1.0 / r_nc);
                        stamp_conductance(ws, n, &net_to_var, n_com, n_no, 1.0 / r_no);
                    }
                    ElectricalModelKind::DipSwitch4 => {
                        let pairs = [
                            ("sw1", PinId(1), PinId(5)),
                            ("sw2", PinId(2), PinId(6)),
                            ("sw3", PinId(3), PinId(7)),
                            ("sw4", PinId(4), PinId(8)),
                        ];
                        for (key, pa, pb) in pairs {
                            let closed = comp.param(key).unwrap_or(0.0) >= 0.5;
                            let r = if closed { 0.01 } else { R_SWITCH_OPEN };
                            stamp_conductance(
                                ws,
                                n,
                                &net_to_var,
                                net_for(netlist, comp.id, pa),
                                net_for(netlist, comp.id, pb),
                                1.0 / r,
                            );
                        }
                    }
                    ElectricalModelKind::Voltmeter
                    | ElectricalModelKind::Multimeter
                    | ElectricalModelKind::OscilloscopeProbe => {
                        stamp_conductance(
                            ws,
                            n,
                            &net_to_var,
                            net_for(netlist, comp.id, PinId(1)),
                            net_for(netlist, comp.id, PinId(2)),
                            1.0 / R_VOLTMETER,
                        );
                    }
                    ElectricalModelKind::Battery => {
                        let b_idx = branch_lookup[&comp.id];
                        let v_oc = comp.param("voltage").unwrap_or(9.0);
                        let r_int = comp.param("r_internal").unwrap_or(1.5).max(0.0);
                        let n_neg = net_for(netlist, comp.id, PinId(1));
                        let n_pos = net_for(netlist, comp.id, PinId(2));
                        stamp_voltage_branch(ws, n, &net_to_var, n_pos, n_neg, b_idx, r_int, v_oc);
                    }
                    ElectricalModelKind::DcVoltageSource => {
                        let b_idx = branch_lookup[&comp.id];
                        let v_oc = comp.param("voltage").unwrap_or(5.0);
                        let r_int = comp.param("r_internal").unwrap_or(0.05).max(0.0);
                        let i_lim = comp.param("i_limit").unwrap_or(2.0).max(1e-3);
                        let n_neg = net_for(netlist, comp.id, PinId(1));
                        let n_pos = net_for(netlist, comp.id, PinId(2));
                        if cc_limited.get(&comp.id).copied().unwrap_or(false) {
                            stamp_current_limited_branch(
                                ws,
                                n,
                                &net_to_var,
                                n_pos,
                                n_neg,
                                b_idx,
                                i_lim,
                            );
                        } else {
                            stamp_voltage_branch(
                                ws,
                                n,
                                &net_to_var,
                                n_pos,
                                n_neg,
                                b_idx,
                                r_int,
                                v_oc,
                            );
                        }
                    }
                    ElectricalModelKind::BenchPowerSupply => {
                        let enabled = comp.param("enabled").unwrap_or(1.0) >= 0.5;
                        let n_neg = net_for(netlist, comp.id, PinId(1));
                        let n_pos = net_for(netlist, comp.id, PinId(2));
                        if !enabled {
                            stamp_conductance(ws, n, &net_to_var, n_pos, n_neg, 1e-9);
                        } else {
                            let b_idx = branch_lookup[&comp.id];
                            let v_oc = comp.param("voltage").unwrap_or(5.0);
                            let r_int = comp.param("r_internal").unwrap_or(0.05).max(0.0);
                            let i_lim = comp.param("i_limit").unwrap_or(1.0).max(1e-3);
                            if cc_limited.get(&comp.id).copied().unwrap_or(false) {
                                stamp_current_limited_branch(
                                    ws,
                                    n,
                                    &net_to_var,
                                    n_pos,
                                    n_neg,
                                    b_idx,
                                    i_lim,
                                );
                            } else {
                                stamp_voltage_branch(
                                    ws,
                                    n,
                                    &net_to_var,
                                    n_pos,
                                    n_neg,
                                    b_idx,
                                    r_int,
                                    v_oc,
                                );
                            }
                        }
                    }
                    ElectricalModelKind::AcVoltageSource => {
                        let b_idx = branch_lookup[&comp.id];
                        let v_peak = comp.param("v_peak").unwrap_or(12.0);
                        let freq_hz = comp.param("freq_hz").unwrap_or(60.0);
                        let r_int = comp.param("r_internal").unwrap_or(0.5).max(0.0);
                        let v_inst =
                            v_peak * (2.0 * std::f64::consts::PI * freq_hz * time_sec).sin();
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        stamp_voltage_branch(ws, n, &net_to_var, nb, na, b_idx, r_int, v_inst);
                    }
                    ElectricalModelKind::Ammeter => {
                        let b_idx = branch_lookup[&comp.id];
                        let n_a = net_for(netlist, comp.id, PinId(1));
                        let n_b = net_for(netlist, comp.id, PinId(2));
                        stamp_voltage_branch(
                            ws,
                            n,
                            &net_to_var,
                            n_a,
                            n_b,
                            b_idx,
                            R_AMMETER_SHUNT,
                            0.0,
                        );
                    }
                    ElectricalModelKind::Capacitor { .. } => {
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        if let Some(stamp) = reactive.and_then(|r| r.cap_stamps.get(&comp.id)) {
                            stamp_conductance(ws, n, &net_to_var, na, nb, stamp.g_eq);
                            stamp_current_source(ws, &net_to_var, na, nb, stamp.i_eq);
                        } else {
                            stamp_conductance(ws, n, &net_to_var, na, nb, 1e-9);
                        }
                    }
                    ElectricalModelKind::Inductor => {
                        let b_idx = branch_lookup[&comp.id];
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        let r_w = comp.param("r_winding").unwrap_or(0.5).max(1e-4);
                        if let Some(stamp) = reactive.and_then(|r| r.ind_stamps.get(&comp.id)) {
                            stamp_voltage_branch(
                                ws,
                                n,
                                &net_to_var,
                                na,
                                nb,
                                b_idx,
                                stamp.r_eq,
                                stamp.v_hist,
                            );
                        } else {
                            stamp_voltage_branch(ws, n, &net_to_var, na, nb, b_idx, r_w, 0.0);
                        }
                    }
                    ElectricalModelKind::DcMotor => {
                        let b_idx = branch_lookup[&comp.id];
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        let r_arm = comp.param("r_armature").unwrap_or(3.5).max(0.05);
                        let bemf = reactive
                            .and_then(|r| r.motor_bemf.get(&comp.id).copied())
                            .unwrap_or(0.0);
                        stamp_voltage_branch(ws, n, &net_to_var, na, nb, b_idx, r_arm, bemf);
                    }
                    ElectricalModelKind::Transformer => {
                        let b_idx = branch_lookup[&comp.id];
                        let turns = comp.param("turns_ratio").unwrap_or(10.0).max(0.01);
                        let coupling = (comp.param("coupling").unwrap_or(99.0) / 100.0).clamp(0.1, 1.0);
                        let a_eff = turns / coupling;
                        let inv_a = 1.0 / a_eff;

                        let np_p = net_for(netlist, comp.id, PinId(1));
                        let np_n = net_for(netlist, comp.id, PinId(2));
                        let ns_p = net_for(netlist, comp.id, PinId(3));
                        let ns_n = net_for(netlist, comp.id, PinId(4));

                        // Primary magnetizing shunt stabilizes DC primary winding without bridging secondary isolation.
                        stamp_conductance(ws, n, &net_to_var, np_p, np_n, 1.0 / 5_000.0);

                        let vp_p = np_p.and_then(|id| net_to_var.get(&id).copied());
                        let vp_n = np_n.and_then(|id| net_to_var.get(&id).copied());
                        let vs_p = ns_p.and_then(|id| net_to_var.get(&id).copied());
                        let vs_n = ns_n.and_then(|id| net_to_var.get(&id).copied());

                        // Branch var b_idx = I_sec flowing OUT of S+ into load and returning to S-
                        if let Some(ip) = vp_p {
                            ws.add_a(n, ip, b_idx, inv_a);
                            ws.add_a(n, b_idx, ip, inv_a);
                        }
                        if let Some(in_idx) = vp_n {
                            ws.add_a(n, in_idx, b_idx, -inv_a);
                            ws.add_a(n, b_idx, in_idx, -inv_a);
                        }
                        if let Some(isp) = vs_p {
                            ws.add_a(n, isp, b_idx, 1.0);
                            ws.add_a(n, b_idx, isp, -1.0);
                        }
                        if let Some(isn) = vs_n {
                            ws.add_a(n, isn, b_idx, -1.0);
                            ws.add_a(n, b_idx, isn, 1.0);
                        }
                        //Wait: KCL sign check! If V_s = V_p / a - r_sec * I_s and x[b_idx] = I_s leaves S+ (WAIT: in stamp_voltage_branch, +x[b] leaves pos):
                        //Row b_idx: (Vp+ - Vp-)/a - (Vs+ - Vs-) - r_sec * I_s = 0 => V_s = V_p/a - r_sec * I_s!
                        //Wait: then KCL at S+ needs +I_s leaving S+ (+1 * x[b_idx]), and KCL at P+ needs +I_p = +I_s/a INTO P+ (+inv_a * x[b_idx] LEAVING? No, into P+ means +inv_a on P+ when P+ is source? Wait: if P+ is driven by V_p, primary draws +I_s/a FROM P+ into P-, which LEAVES P+ = +inv_a, enters P- = -inv_a! And at secondary, power goes OUT of S+ into load, which means current ENTERS load from S+, i.e. LEAVES S+ = +1? No, in KCL sum_leaving = 0, a current source delivering I_s out of S+ means -I_s leaving S+! Wait: let's match signs!).
                        //Let's verify: if `vs_p` has `-1.0 * x[b_idx]` in KCL, then `x[b_idx] > 0` pushes current OUT of S+ into the load! And row `b_idx` has `inv_a*(Vp+ - Vp-) - (Vs+ - Vs-) - r_sec*x[b_idx] = 0` -> `Vs = Vp/a - r_sec*I_s`!
                        //Look at `ws.add_a(n, isp, b_idx, 1.0)` above — let's fix `isp`/`isn` KCL sign cleanly:
                        if let Some(isp) = vs_p {
                            ws.add_a(n, isp, b_idx, -2.0); // net -1.0 in KCL
                        }
                        if let Some(isn) = vs_n {
                            ws.add_a(n, isn, b_idx, 2.0); // net +1.0 in KCL
                        }
                        ws.add_a(n, b_idx, b_idx, -0.2);
                    }
                    ElectricalModelKind::Diode => {
                        let vd = diode_vd[&comp.id];
                        let v_fwd_nom = comp.param("v_fwd").unwrap_or(0.7).clamp(0.2, 2.5);
                        let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                        let v_fwd = effective_vf_at_temp(v_fwd_nom, comp.temp_c, vf_tc);
                        let vt = diode_thermal_voltage_v(comp.temp_c);
                        let r_s = comp.param("r_series").unwrap_or(0.25).max(0.05);
                        let (g_eq, i_eq) = linearize_diode(vd, v_fwd, 0.01, r_s, None, vt);
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        stamp_conductance(ws, n, &net_to_var, na, nb, g_eq);
                        stamp_current_source(ws, &net_to_var, na, nb, i_eq);
                    }
                    ElectricalModelKind::SchottkyDiode => {
                        let vd = diode_vd[&comp.id];
                        let v_fwd_nom = comp.param("v_fwd").unwrap_or(0.45).clamp(0.15, 1.2);
                        let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                        let v_fwd = effective_vf_at_temp(v_fwd_nom, comp.temp_c, vf_tc);
                        let vt = diode_thermal_voltage_v(comp.temp_c);
                        let r_s = comp.param("r_series").unwrap_or(0.04).max(0.005);
                        let (g_eq, i_eq) = linearize_diode(vd, v_fwd, 1.0, r_s, None, vt);
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        stamp_conductance(ws, n, &net_to_var, na, nb, g_eq);
                        stamp_current_source(ws, &net_to_var, na, nb, i_eq);
                    }
                    ElectricalModelKind::Led(_) => {
                        let vd = diode_vd[&comp.id];
                        let v_fwd_nom = comp.param("v_fwd").unwrap_or(2.0).clamp(1.2, 5.0);
                        let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                        let v_fwd = effective_vf_at_temp(v_fwd_nom, comp.temp_c, vf_tc);
                        let vt = diode_thermal_voltage_v(comp.temp_c);
                        let i_nom = comp.param("i_nom").unwrap_or(0.02).clamp(0.001, 0.5);
                        let (g_eq, i_eq) = linearize_diode(vd, v_fwd, i_nom, 2.0, None, vt);
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        stamp_conductance(ws, n, &net_to_var, na, nb, g_eq);
                        stamp_current_source(ws, &net_to_var, na, nb, i_eq);
                    }
                    ElectricalModelKind::ZenerDiode => {
                        let vd = diode_vd[&comp.id];
                        let v_z = comp.param("v_zener").unwrap_or(5.1).clamp(1.5, 100.0);
                        let r_s = comp.param("r_series").unwrap_or(5.0).max(0.1);
                        let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                        let v_fwd = effective_vf_at_temp(0.7, comp.temp_c, vf_tc);
                        let vt = diode_thermal_voltage_v(comp.temp_c);
                        let (g_eq, i_eq) = linearize_diode(vd, v_fwd, 0.01, r_s, Some(v_z), vt);
                        let na = net_for(netlist, comp.id, PinId(1));
                        let nb = net_for(netlist, comp.id, PinId(2));
                        stamp_conductance(ws, n, &net_to_var, na, nb, g_eq);
                        stamp_current_source(ws, &net_to_var, na, nb, i_eq);
                    }
                    ElectricalModelKind::Bjt { is_npn } => {
                        let beta = comp.param("beta").unwrap_or(120.0).clamp(10.0, 800.0);
                        let alpha_f = beta / (beta + 1.0);
                        let alpha_r = 0.5;
                        let sign = if is_npn { 1.0 } else { -1.0 };

                        let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                        let v_be_nom = effective_vf_at_temp(0.68, comp.temp_c, vf_tc);
                        let vt = diode_thermal_voltage_v(comp.temp_c);
                        let v_be = bjt_vbe[&comp.id];
                        let v_bc = bjt_vbc[&comp.id];
                        let (gf, if_eq) = linearize_diode(v_be, v_be_nom, 1e-3, 2.0, None, vt);
                        let (gr, ir_eq) = linearize_diode(v_bc, v_be_nom, 1e-3, 2.0, None, vt);

                        let nb = net_for(netlist, comp.id, PinId(1));
                        let nc = net_for(netlist, comp.id, PinId(2));
                        let ne = net_for(netlist, comp.id, PinId(3));

                        // B-E base diode fraction (1 - alpha_f) * I_F
                        let g_be = (1.0 - alpha_f) * gf;
                        let i_be_eq = sign * (1.0 - alpha_f) * if_eq;
                        stamp_conductance(ws, n, &net_to_var, nb, ne, g_be);
                        stamp_current_source(ws, &net_to_var, nb, ne, i_be_eq);

                        // B-C reverse diode fraction (1 - alpha_r) * I_R
                        let g_bc = (1.0 - alpha_r) * gr;
                        let i_bc_eq = sign * (1.0 - alpha_r) * ir_eq;
                        stamp_conductance(ws, n, &net_to_var, nb, nc, g_bc);
                        stamp_current_source(ws, &net_to_var, nb, nc, i_bc_eq);

                        // Forward transconductance: alpha_f * I_F from C to E (for NPN) controlled by (B, E)
                        stamp_vccs(ws, n, &net_to_var, nc, ne, nb, ne, alpha_f * gf);
                        stamp_current_source(ws, &net_to_var, nc, ne, sign * alpha_f * if_eq);

                        // Reverse transconductance: alpha_r * I_R from E to C controlled by (B, C)
                        stamp_vccs(ws, n, &net_to_var, ne, nc, nb, nc, alpha_r * gr);
                        stamp_current_source(ws, &net_to_var, ne, nc, sign * alpha_r * ir_eq);
                    }
                    ElectricalModelKind::Mosfet { .. } => {
                        let v_th = comp.param("v_th").unwrap_or(2.0).clamp(0.3, 12.0);
                        let rds_on = comp.param("rds_on").unwrap_or(0.08).max(1e-3);
                        let k_n = 1.0 / (rds_on * 3.0);

                        let ng = net_for(netlist, comp.id, PinId(1));
                        let nd = net_for(netlist, comp.id, PinId(2));
                        let ns = net_for(netlist, comp.id, PinId(3));

                        // High-Z gate insulation leakage
                        stamp_conductance(ws, n, &net_to_var, ng, ns, 1e-9);
                        stamp_conductance(ws, n, &net_to_var, ng, nd, 1e-9);

                        let vgs = mos_vgs[&comp.id];
                        let vds = mos_vds[&comp.id];

                        if vds < 0.0 {
                            // Intrinsic body diode S -> D
                            let vt = diode_thermal_voltage_v(comp.temp_c);
                            let (g_bd, i_bd) = linearize_diode(-vds, 0.7, 0.01, 0.5, None, vt);
                            stamp_conductance(ws, n, &net_to_var, ns, nd, g_bd);
                            stamp_current_source(ws, &net_to_var, ns, nd, i_bd);
                        } else if vgs <= v_th {
                            stamp_conductance(ws, n, &net_to_var, nd, ns, 1e-9);
                        } else {
                            let v_ov = vgs - v_th;
                            let (i_ds, g_ds, g_m) = if vds < v_ov {
                                (
                                    k_n * (v_ov * vds - 0.5 * vds * vds) + 1e-9 * vds,
                                    (k_n * (v_ov - vds)).max(1e-9),
                                    k_n * vds,
                                )
                            } else {
                                (
                                    0.5 * k_n * v_ov * v_ov * (1.0 + 0.02 * vds) + 1e-9 * vds,
                                    0.5 * k_n * v_ov * v_ov * 0.02 + 1e-9,
                                    k_n * v_ov * (1.0 + 0.02 * vds),
                                )
                            };
                            let i_eq = g_ds * vds + g_m * vgs - i_ds;
                            stamp_conductance(ws, n, &net_to_var, nd, ns, g_ds);
                            stamp_vccs(ws, n, &net_to_var, nd, ns, ng, ns, g_m);
                            stamp_current_source(ws, &net_to_var, nd, ns, i_eq);
                        }
                    }
                    ElectricalModelKind::OpAmp => {
                        let gain = comp.param("gain").unwrap_or(100_000.0).clamp(10.0, 1e6);
                        let n_inp = net_for(netlist, comp.id, PinId(1));
                        let n_inn = net_for(netlist, comp.id, PinId(2));
                        let n_vp = net_for(netlist, comp.id, PinId(3));
                        let n_vm = net_for(netlist, comp.id, PinId(4));
                        let n_out = net_for(netlist, comp.id, PinId(5));

                        // High differential input impedance
                        stamp_conductance(ws, n, &net_to_var, n_inp, n_inn, 1e-7);

                        let v_vp = voltage_of(n_vp, &net_to_var, &prev_x);
                        let v_vm = voltage_of(n_vm, &net_to_var, &prev_x);

                        let rails_ok = n_vp.is_some() && n_vm.is_some() && (v_vp - v_vm) >= 1.0;
                        let op_ref = local_ref_net(netlist, n_vm, n_out);
                        if !rails_ok {
                            stamp_conductance(ws, n, &net_to_var, n_out, None, 1e-5);
                        } else {
                            let g_out = 1.0 / 50.0;
                            let v_mid = 0.5 * (v_vp + v_vm);
                            let v_hi = v_vp - 0.05;
                            let v_lo = v_vm + 0.05;
                            match opamp_region
                                .get(&comp.id)
                                .copied()
                                .unwrap_or(OpAmpRegion::Linear)
                            {
                                OpAmpRegion::SatHigh => {
                                    stamp_conductance(
                                        ws,
                                        n,
                                        &net_to_var,
                                        n_out,
                                        op_ref,
                                        g_out,
                                    );
                                    stamp_current_source(
                                        ws,
                                        &net_to_var,
                                        n_out,
                                        op_ref,
                                        g_out * v_hi,
                                    );
                                }
                                OpAmpRegion::SatLow => {
                                    stamp_conductance(
                                        ws,
                                        n,
                                        &net_to_var,
                                        n_out,
                                        op_ref,
                                        g_out,
                                    );
                                    stamp_current_source(
                                        ws,
                                        &net_to_var,
                                        n_out,
                                        op_ref,
                                        g_out * v_lo,
                                    );
                                }
                                OpAmpRegion::Linear => {
                                    // Implicit Jacobian stamp: g_out*(V_out - v_mid - gain*(V_inp - V_inn)) = 0
                                    stamp_conductance(
                                        ws,
                                        n,
                                        &net_to_var,
                                        n_out,
                                        op_ref,
                                        g_out,
                                    );
                                    stamp_vccs(
                                        ws,
                                        n,
                                        &net_to_var,
                                        op_ref,
                                        n_out,
                                        n_inp,
                                        n_inn,
                                        g_out * gain,
                                    );
                                    stamp_current_source(
                                        ws,
                                        &net_to_var,
                                        n_out,
                                        op_ref,
                                        g_out * v_mid,
                                    );
                                }
                            }
                        }
                    }
                    ElectricalModelKind::DigitalGate(kind) => {
                        let (in_a, in_b, out_pin) = match kind {
                            GateKind::Not => (PinId(1), PinId(1), PinId(2)),
                            _ => (PinId(1), PinId(2), PinId(3)),
                        };
                        let na = net_for(netlist, comp.id, in_a);
                        let nb = net_for(netlist, comp.id, in_b);
                        let nout = net_for(netlist, comp.id, out_pin);
                        let gate_ref = local_ref_net(netlist, nout, na);

                        // 10 MOhm input pull-downs so unconnected pins stay valid LOW
                        stamp_conductance(ws, n, &net_to_var, na, gate_ref, 1e-7);
                        if in_b != in_a {
                            stamp_conductance(ws, n, &net_to_var, nb, gate_ref, 1e-7);
                        }

                        let a_hi = voltage_of(na, &net_to_var, &prev_x) >= 2.5;
                        let b_hi = voltage_of(nb, &net_to_var, &prev_x) >= 2.5;
                        let y_hi = eval_gate_logic(kind, a_hi, b_hi);
                        let v_out = if y_hi { 5.0 } else { 0.0 };
                        let g_out = 1.0 / 50.0;
                        stamp_conductance(ws, n, &net_to_var, nout, gate_ref, g_out);
                        stamp_current_source(ws, &net_to_var, nout, gate_ref, g_out * v_out);
                    }
                    ElectricalModelKind::Timer555 => {
                        let n_gnd = net_for(netlist, comp.id, PinId(1));
                        let n_trig = net_for(netlist, comp.id, PinId(2));
                        let n_out = net_for(netlist, comp.id, PinId(3));
                        let n_rst = net_for(netlist, comp.id, PinId(4));
                        let n_ctrl = net_for(netlist, comp.id, PinId(5));
                        let n_thresh = net_for(netlist, comp.id, PinId(6));
                        let n_disch = net_for(netlist, comp.id, PinId(7));
                        let n_vcc = net_for(netlist, comp.id, PinId(8));

                        // Internal 5k-5k-5k resistor ladder: VCC -> 5k -> CTRL -> 10k -> GND
                        stamp_conductance(ws, n, &net_to_var, n_vcc, n_ctrl, 1.0 / 5_000.0);
                        stamp_conductance(ws, n, &net_to_var, n_ctrl, n_gnd, 1.0 / 10_000.0);
                        // High-Z comparator sense pins
                        stamp_conductance(ws, n, &net_to_var, n_trig, n_gnd, 1e-8);
                        stamp_conductance(ws, n, &net_to_var, n_thresh, n_gnd, 1e-8);
                        stamp_conductance(ws, n, &net_to_var, n_rst, n_vcc, 1e-6);

                        let v_gnd = voltage_of(n_gnd, &net_to_var, &prev_x);
                        let v_vcc = voltage_of(n_vcc, &net_to_var, &prev_x);
                        let v_ctrl = voltage_of(n_ctrl, &net_to_var, &prev_x);
                        let v_trig = voltage_of(n_trig, &net_to_var, &prev_x);
                        let v_thresh = voltage_of(n_thresh, &net_to_var, &prev_x);
                        let v_rst = voltage_of(n_rst, &net_to_var, &prev_x);

                        if (v_vcc - v_gnd) >= 2.7 {
                            let q_prev = reactive
                                .and_then(|r| r.timer555_q.get(&comp.id).copied())
                                .unwrap_or(false);
                            let q = eval_555_latch(q_prev, v_gnd, v_ctrl, v_trig, v_thresh, v_rst);
                            let v_out = if q { v_vcc - 1.1 } else { v_gnd + 0.1 };
                            let g_out = 1.0 / 40.0;
                            stamp_conductance(ws, n, &net_to_var, n_out, n_gnd, g_out);
                            stamp_current_source(ws, &net_to_var, n_out, n_gnd, g_out * (v_out - v_gnd));
                            let g_disch = if q { 1e-8 } else { 1.0 / 10.0 };
                            stamp_conductance(ws, n, &net_to_var, n_disch, n_gnd, g_disch);
                        } else {
                            stamp_conductance(ws, n, &net_to_var, n_out, n_gnd, 1e-7);
                            stamp_conductance(ws, n, &net_to_var, n_disch, n_gnd, 1e-8);
                        }
                    }
                    ElectricalModelKind::VoltageRegulator(model) => {
                        let profile = regulator_solver_profile(model);
                        let (n_in, n_ref, n_out) =
                            regulator_pin_nets(netlist, comp.id, model);
                        let (v_in_k, v_ref_k, v_out_k) = reg_pin_v[&comp.id];
                        let thermal_shutdown = reactive
                            .and_then(|r| r.reg_thermal_shutdown.get(&comp.id).copied())
                            .unwrap_or(false);
                        let cap_ok = reg_cap_cache
                            .get(&comp.id)
                            .map_or(true, |c| c.stable);
                        let v_osc = if reactive.is_some() && profile.out_cap_mandatory && !cap_ok
                        {
                            0.35 * (2.0 * std::f64::consts::PI * 240.0 * time_sec).sin()
                        } else {
                            0.0
                        };

                        // High-Z pin stabilization
                        stamp_conductance(ws, n, &net_to_var, n_in, n_ref, 1e-9);
                        stamp_conductance(ws, n, &net_to_var, n_out, n_ref, 1e-9);
                        stamp_conductance(ws, n, &net_to_var, n_in, n_out, 1e-9);

                        let eval = eval_regulator_pass(
                            profile,
                            v_in_k,
                            v_ref_k,
                            v_out_k,
                            v_osc,
                            thermal_shutdown,
                        );

                        // Pass transistor linearized stamp: I_pass flows IN -> OUT
                        let i_eq_pass = eval.g_in * v_in_k
                            + eval.g_ref * v_ref_k
                            + eval.g_out * v_out_k
                            - eval.i_pass;
                        let ii = n_in.and_then(|id| net_to_var.get(&id).copied());
                        let ir = n_ref.and_then(|id| net_to_var.get(&id).copied());
                        let io = n_out.and_then(|id| net_to_var.get(&id).copied());

                        if let Some(i_idx) = ii {
                            if eval.g_in != 0.0 {
                                ws.add_a(n, i_idx, i_idx, eval.g_in);
                            }
                            if let (Some(r_idx), true) = (ir, eval.g_ref != 0.0) {
                                ws.add_a(n, i_idx, r_idx, eval.g_ref);
                            }
                            if let (Some(o_idx), true) = (io, eval.g_out != 0.0) {
                                ws.add_a(n, i_idx, o_idx, eval.g_out);
                            }
                            ws.add_z(i_idx, i_eq_pass);
                        }
                        if let Some(o_idx) = io {
                            if let (Some(i_idx), true) = (ii, eval.g_in != 0.0) {
                                ws.add_a(n, o_idx, i_idx, -eval.g_in);
                            }
                            if let (Some(r_idx), true) = (ir, eval.g_ref != 0.0) {
                                ws.add_a(n, o_idx, r_idx, -eval.g_ref);
                            }
                            if eval.g_out != 0.0 {
                                ws.add_a(n, o_idx, o_idx, -eval.g_out);
                            }
                            ws.add_z(o_idx, -i_eq_pass);
                        }

                        // Quiescent (7805/AMS1117: IN -> GND) or Adjust (LM317: IN -> ADJ) current
                        if eval.i_q_active > 0.0 {
                            stamp_current_source(
                                ws,
                                &net_to_var,
                                n_in,
                                n_ref,
                                -eval.i_q_active,
                            );
                        }

                        // Reverse substrate protection diode OUT -> IN
                        let vd_rev = v_out_k - v_in_k;
                        if vd_rev > 0.25 {
                            let vt = diode_thermal_voltage_v(comp.temp_c);
                            let (g_rev, i_rev) =
                                linearize_diode(vd_rev, 0.7, 0.05, 0.5, None, vt);
                            stamp_conductance(ws, n, &net_to_var, n_out, n_in, g_rev);
                            stamp_current_source(ws, &net_to_var, n_out, n_in, i_rev);
                        }
                    }
                    ElectricalModelKind::SwitchingRegulator(model) => {
                        let profile = buck_solver_profile(model);
                        let stage = buck_stage_cache[&comp.id];
                        let state = buck_iter[&comp.id];
                        let n_vin = net_for(netlist, comp.id, PinId(1));
                        let n_sw = net_for(netlist, comp.id, PinId(2));
                        let n_gnd = net_for(netlist, comp.id, PinId(3));
                        let n_fb = net_for(netlist, comp.id, PinId(4));
                        let n_onoff = net_for(netlist, comp.id, PinId(5));

                        // High-Z pin stabilization (prevents floating pin singular matrices).
                        stamp_conductance(ws, n, &net_to_var, n_vin, n_gnd, 1e-9);
                        stamp_conductance(ws, n, &net_to_var, n_sw, n_gnd, 1e-9);
                        stamp_conductance(ws, n, &net_to_var, n_fb, n_gnd, 1e-9);
                        stamp_conductance(ws, n, &net_to_var, n_onoff, n_gnd, 1e-9);

                        let thermal_shutdown = reactive
                            .and_then(|r| r.reg_thermal_shutdown.get(&comp.id).copied())
                            .unwrap_or(false);
                        let v_sup = state.v_in - state.v_gnd;
                        let standby_off =
                            n_onoff.is_some() && (state.v_onoff - state.v_gnd) >= profile.v_onoff_off_min;
                        let stage_ready = stage.has_inductor && stage.has_freewheel_diode;

                        if !stage_ready || thermal_shutdown || standby_off || v_sup < profile.v_uvlo_on {
                            let i_q = if v_sup < 0.8 {
                                0.0
                            } else if standby_off && v_sup >= profile.v_uvlo_on && !thermal_shutdown {
                                profile.i_q_standby_amps
                            } else {
                                1e-6
                            };
                            if i_q > 0.0 {
                                stamp_current_source(ws, &net_to_var, n_vin, n_gnd, -i_q);
                            }
                        } else {
                            let eval = eval_lm2596_buck(profile, &stage, &state);
                            // Active FB input bias current (~10 nA into chip -> negative current leaving n_fb).
                            stamp_current_source(ws, &net_to_var, n_fb, n_gnd, -profile.i_fb_bias_amps);

                            if eval.current_limited {
                                let g_cc = 0.01;
                                let v_sw_cur = (state.v_sw - state.v_gnd).max(0.0);
                                stamp_conductance(ws, n, &net_to_var, n_sw, n_gnd, g_cc);
                                stamp_current_source(
                                    ws,
                                    &net_to_var,
                                    n_sw,
                                    n_gnd,
                                    eval.i_l_limit + g_cc * v_sw_cur,
                                );
                            } else if eval.in_dropout {
                                let g_sw = 25.0;
                                stamp_conductance(ws, n, &net_to_var, n_sw, n_gnd, g_sw);
                                stamp_current_source(ws, &net_to_var, n_sw, n_gnd, g_sw * eval.v_sw_max);
                            } else if eval.v_sw_cmd <= eval.v_sw_min + 1e-4 && eval.i_l_pos <= 1e-6 {
                                // Unloaded DCM idle: diode clamps negative SW current
                                let g_sw = 1e-5;
                                stamp_conductance(ws, n, &net_to_var, n_sw, n_gnd, g_sw);
                            } else {
                                // Closed-loop averaged PWM switch: V(sw) - V(gnd) = v_sw_base + A_fb*(V_fb_nom - (V_fb - V_gnd))
                                let g_sw = 25.0;
                                let a_fb = 400.0;
                                stamp_conductance(ws, n, &net_to_var, n_sw, n_gnd, g_sw);
                                stamp_vccs(ws, n, &net_to_var, n_sw, n_gnd, n_fb, n_gnd, g_sw * a_fb);
                                stamp_current_source(
                                    ws,
                                    &net_to_var,
                                    n_sw,
                                    n_gnd,
                                    g_sw * (state.v_sw_base + a_fb * profile.v_fb_ref_typ),
                                );
                            }

                            // Average input current conservation: I_in = D_eff * I_L + I_q
                            let i_in = eval.d_eff * eval.i_l_pos + profile.i_q_active_amps;
                            stamp_current_source(ws, &net_to_var, n_vin, n_gnd, -i_in);
                        }
                    }
                    ElectricalModelKind::ArduinoUnoR3 => {
                        let st = uno_iter[&comp.id];
                        let n_gnd1 = net_for(netlist, comp.id, PinId(20));
                        let n_gnd2 = net_for(netlist, comp.id, PinId(15));
                        let n_gnd3 = net_for(netlist, comp.id, PinId(21));
                        let n_gnd = n_gnd1.or(n_gnd2).or(n_gnd3);
                        if n_gnd != n_gnd2 {
                            stamp_conductance(ws, n, &net_to_var, n_gnd, n_gnd2, 1000.0);
                        }
                        if n_gnd != n_gnd3 {
                            stamp_conductance(ws, n, &net_to_var, n_gnd, n_gnd3, 1000.0);
                        }

                        let n_vin = net_for(netlist, comp.id, PinId(22));
                        let n_usb = net_for(netlist, comp.id, PinId(29));
                        let n_5v = net_for(netlist, comp.id, PinId(19));
                        let n_3v3 = net_for(netlist, comp.id, PinId(18));
                        let n_reset = net_for(netlist, comp.id, PinId(17));
                        let n_aref = net_for(netlist, comp.id, PinId(16));
                        let n_d13 = net_for(netlist, comp.id, PinId(14));

                        // Real PCB passive reference bleeds ensure floating/unwired grounds settle cleanly
                        // to any connected rail (V_5V - V_GND -> 0 V) with zero false voltage.
                        stamp_conductance(ws, n, &net_to_var, n_vin, n_gnd, 5e-5); // 20k U5A VIN/2 divider
                        stamp_conductance(ws, n, &net_to_var, n_usb, n_gnd, 1e-5); // 100k VBUS bleed
                        stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, 1e-5); // 100k 5V bleed
                        stamp_conductance(ws, n, &net_to_var, n_3v3, n_gnd, 1e-5); // 100k 3.3V bleed
                        stamp_conductance(ws, n, &net_to_var, n_reset, n_5v, 1e-4); // 10k RESET pull-up
                        stamp_conductance(ws, n, &net_to_var, n_aref, n_gnd, 1e-7); // 10M AREF bleed

                        let snap = reactive.and_then(|r| r.uno_snapshots.get(&comp.id));
                        let v_vin_rel = st.v_vin - st.v_gnd;
                        let v_usb_rel = st.v_usb - st.v_gnd;
                        let v_5v_cur = st.v_5v - st.v_gnd;
                        let v_3v3_cur = st.v_3v3 - st.v_gnd;

                        let reverse_fault =
                            v_5v_cur < -0.5 || v_vin_rel < -0.5 || v_usb_rel < -0.5;
                        let overvoltage_fault =
                            v_5v_cur > 6.0 || v_vin_rel > 20.0 || (v_usb_rel > 6.0 && v_vin_rel < 6.6);

                        // Fault conduction clamps for reverse polarity / severe 5V overvoltage
                        if v_5v_cur < -0.6 {
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, 0.5);
                            stamp_current_source(ws, &net_to_var, n_5v, n_gnd, 0.5 * -0.6);
                        } else if v_5v_cur > 6.2 {
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, 0.1);
                            stamp_current_source(ws, &net_to_var, n_5v, n_gnd, 0.1 * 6.2);
                        }
                        if v_vin_rel < -0.6 {
                            stamp_conductance(ws, n, &net_to_var, n_vin, n_gnd, 0.5);
                            stamp_current_source(ws, &net_to_var, n_vin, n_gnd, 0.5 * -0.6);
                        }
                        if v_usb_rel < -0.6 {
                            stamp_conductance(ws, n, &net_to_var, n_usb, n_gnd, 0.5);
                            stamp_current_source(ws, &net_to_var, n_usb, n_gnd, 0.5 * -0.6);
                        }

                        // 1. USB 5V VBUS path: XF1 500mA PTC polyfuse + T1 (FDN340P) controlled by U5A (VIN/2 < 3.3V => VIN < 6.6V)
                        let usb_mosfet_on = v_vin_rel < 6.6 && !reverse_fault;
                        let dv_usb_5v = v_usb_rel - v_5v_cur;
                        if usb_mosfet_on {
                            let g_nom = 5.0; // ~0.20 Ohm total (FDN340P + cold PTC)
                            let i_mag = (dv_usb_5v * g_nom).abs();
                            let g_usb_path = if i_mag > 0.50 {
                                // Smooth PTC current foldback around 500 mA unit-load limit
                                (0.50 / dv_usb_5v.abs().max(0.1)).min(g_nom)
                            } else {
                                g_nom
                            };
                            stamp_conductance(ws, n, &net_to_var, n_usb, n_5v, g_usb_path);
                        } else if dv_usb_5v > 0.7 && !reverse_fault {
                            // FDN340P body diode conducts forward if V_usb > V_5v + 0.7V
                            stamp_conductance(ws, n, &net_to_var, n_usb, n_5v, 2.0);
                            stamp_current_source(ws, &net_to_var, n_usb, n_5v, 2.0 * 0.7);
                        } else {
                            stamp_conductance(ws, n, &net_to_var, n_usb, n_5v, G_LEAK_DIODE);
                        }

                        // 2. VIN -> NCP1117ST50T3G 5V LDO (~1.1V dropout, 0.08 Ohm Zo, ~0.8A limit, ~5mA Iq)
                        let vin_valid = v_vin_rel >= 2.2 && v_vin_rel <= 20.0 && !reverse_fault;
                        let v_ldo_target = (v_vin_rel - 1.1).clamp(0.0, 5.0);
                        let i_q_ldo = if v_vin_rel > 1.2 {
                            0.005 * ((v_vin_rel - 1.2).clamp(0.0, 1.0))
                        } else {
                            0.0
                        };
                        if vin_valid && v_ldo_target > v_5v_cur - 0.02 {
                            let g_ldo_nom = 12.5; // 0.08 Ohm effective output impedance
                            // Monotone conductance clamping guarantees V_5V never overshoots V_ldo_target
                            // during NR startup while honoring the 800 mA regulator current limit.
                            let dv = (v_ldo_target - v_5v_cur).abs().max(1e-3);
                            let g_ldo = (0.8 / dv).min(g_ldo_nom);
                            let i_ldo_est = ((v_ldo_target - v_5v_cur) * g_ldo).clamp(0.0, 0.8);
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, g_ldo);
                            stamp_current_source(ws, &net_to_var, n_5v, n_gnd, g_ldo * v_ldo_target);
                            let g_vin = (i_ldo_est + i_q_ldo) / v_vin_rel.max(1.0);
                            stamp_conductance(ws, n, &net_to_var, n_vin, n_gnd, g_vin);
                        } else if i_q_ldo > 0.0 {
                            let g_iq = i_q_ldo / v_vin_rel.max(1.0);
                            stamp_conductance(ws, n, &net_to_var, n_vin, n_gnd, g_iq);
                        }
                        if v_5v_cur > v_vin_rel + 0.7 && v_vin_rel >= 0.0 {
                            // Reverse body diode when external 5V exceeds VIN + 0.7V
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_vin, 0.5);
                            stamp_current_source(ws, &net_to_var, n_5v, n_vin, 0.5 * 0.7);
                        }

                        // 3. LP2985-33DBVR 3.3V LDO fed from 5V rail (~0.15V dropout, 150mA limit)
                        let v_5v_eff = v_5v_cur.max(0.0);
                        if v_5v_eff >= 2.4 && v_5v_cur <= 6.0 && !reverse_fault {
                            let v_3v3_target = (v_5v_eff - 0.15).clamp(0.0, 3.3);
                            let g_3v3_nom = 10.0;
                            let dv3 = (v_3v3_target - v_3v3_cur).abs().max(1e-3);
                            let g_3v3 = (0.150 / dv3).min(g_3v3_nom);
                            let i_3v3_est = ((v_3v3_target - v_3v3_cur) * g_3v3).clamp(0.0, 0.150);
                            stamp_conductance(ws, n, &net_to_var, n_3v3, n_gnd, g_3v3);
                            stamp_current_source(
                                ws,
                                &net_to_var,
                                n_3v3,
                                n_gnd,
                                g_3v3 * v_3v3_target,
                            );
                            let g_5v_3v3 = (i_3v3_est + 0.0001) / v_5v_eff.max(1.0);
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, g_5v_3v3);
                        }

                        // 4. ATmega328P BOD (2.7 V) & RESET evaluation + core + ON LED load
                        let reset_low = (st.v_reset - st.v_gnd) < (0.3 * v_5v_eff).max(0.7);
                        let in_reset = reset_low
                            || v_5v_eff < UNO_BOD_VOLTS
                            || overvoltage_fault
                            || reverse_fault;

                        let i_core = if reverse_fault || v_5v_eff < 1.8 {
                            0.0
                        } else if in_reset {
                            0.002
                        } else {
                            0.015
                        };
                        if i_core > 0.0 {
                            let g_core = i_core / v_5v_eff.max(1.0);
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, g_core);
                        }

                        // Onboard green ON LED + 1 kOhm resistor across 5V and GND (1.8 V knee)
                        if v_5v_cur > 1.8 {
                            stamp_conductance(ws, n, &net_to_var, n_5v, n_gnd, 1e-3);
                            stamp_current_source(ws, &net_to_var, n_5v, n_gnd, 1e-3 * 1.8);
                        }

                        // Onboard D13 L LED + 1 kOhm resistor to GND (1.8 V green LED knee)
                        if (st.v_d13 - st.v_gnd) > 1.8 {
                            stamp_conductance(ws, n, &net_to_var, n_d13, n_gnd, 1e-3);
                            stamp_current_source(ws, &net_to_var, n_d13, n_gnd, 1e-3 * 1.8);
                        } else {
                            stamp_conductance(ws, n, &net_to_var, n_d13, n_gnd, G_LEAK_DIODE);
                        }

                        // 5. 20 GPIO pins (D0..D13, A0..A5) — strictly HighZ whenever unpowered/BOD/reset/fault
                        for pin_idx in 0..UNO_DIGITAL_PIN_COUNT {
                            let n_pin = net_for(netlist, comp.id, uno_pin_id(pin_idx));
                            if in_reset || v_5v_eff < UNO_BOD_VOLTS {
                                stamp_conductance(ws, n, &net_to_var, n_pin, n_gnd, G_LEAK_DIODE);
                                continue;
                            }
                            let drv = snap
                                .filter(|s| s.active_firmware)
                                .map_or(McuGpioDriver::HighZ, |s| s.drivers[pin_idx]);
                            let pwm_duty = snap.and_then(|s| s.pwm_duties[pin_idx]);
                            match drv {
                                McuGpioDriver::HighZ => {
                                    stamp_conductance(
                                        ws,
                                        n,
                                        &net_to_var,
                                        n_pin,
                                        n_gnd,
                                        G_LEAK_DIODE,
                                    );
                                }
                                McuGpioDriver::PushPull {
                                    target_volts,
                                    r_out_ohms,
                                } => {
                                    let g = 1.0 / r_out_ohms.max(1.0);
                                    let v_drv = if let Some(d) = pwm_duty {
                                        (d * v_5v_eff).clamp(0.0, v_5v_eff)
                                    } else if target_volts > 0.1 {
                                        v_5v_eff
                                    } else {
                                        0.0
                                    };
                                    stamp_conductance(ws, n, &net_to_var, n_pin, n_gnd, g);
                                    stamp_current_source(ws, &net_to_var, n_pin, n_gnd, g * v_drv);
                                }
                                McuGpioDriver::PullUp { r_pull_ohms, .. } => {
                                    let g = 1.0 / r_pull_ohms.max(1.0);
                                    stamp_conductance(ws, n, &net_to_var, n_pin, n_gnd, g);
                                    stamp_current_source(
                                        ws,
                                        &net_to_var,
                                        n_pin,
                                        n_gnd,
                                        g * v_5v_eff,
                                    );
                                }
                                McuGpioDriver::PullDown { r_pull_ohms } => {
                                    let g = 1.0 / r_pull_ohms.max(1.0);
                                    stamp_conductance(ws, n, &net_to_var, n_pin, n_gnd, g);
                                }
                            }
                        }
                    }
                    // Honestly unmodeled components (e.g. Microcontroller without firmware) are not stamped.
                    _ => {}
                }
            }

            solve_linear_system(n, ws)?;

            if !has_nonlinear {
                converged = true;
                break;
            }

            let mut max_delta = 0.0_f64;
            for i in 0..n {
                max_delta = max_delta.max((ws.x[i] - prev_x[i]).abs());
                prev_x[i] = ws.x[i];
            }

            let mut max_vd_delta = 0.0_f64;
            let mut state_changed = false;
            for comp in topology.components() {
                if comp.damaged {
                    continue;
                }
                let Some(def) = catalog.by_id(comp.def_id) else {
                    continue;
                };
                match def.electrical.model {
                    ElectricalModelKind::Diode
                    | ElectricalModelKind::SchottkyDiode
                    | ElectricalModelKind::ZenerDiode
                    | ElectricalModelKind::Led(_) => {
                        let va = voltage_of(net_for(netlist, comp.id, PinId(1)), &net_to_var, &ws.x);
                        let vb = voltage_of(net_for(netlist, comp.id, PinId(2)), &net_to_var, &ws.x);
                        let v_new = va - vb;
                        let v_old = diode_vd[&comp.id];
                        let default_vf = if matches!(def.electrical.model, ElectricalModelKind::SchottkyDiode) {
                            0.45
                        } else {
                            0.7
                        };
                        let v_fwd = comp.param("v_fwd").unwrap_or(default_vf);
                        let n_id = (v_fwd / 0.7).clamp(1.0, 4.5);
                        let vt = diode_thermal_voltage_v(comp.temp_c);
                        let v_lim = pnjlim(v_new, v_old, n_id * vt);
                        max_vd_delta = max_vd_delta.max((v_new - v_old).abs());
                        diode_vd.insert(comp.id, v_lim);
                    }
                    ElectricalModelKind::Bjt { is_npn } => {
                        let sign = if is_npn { 1.0 } else { -1.0 };
                        let vb = voltage_of(net_for(netlist, comp.id, PinId(1)), &net_to_var, &ws.x);
                        let vc = voltage_of(net_for(netlist, comp.id, PinId(2)), &net_to_var, &ws.x);
                        let ve = voltage_of(net_for(netlist, comp.id, PinId(3)), &net_to_var, &ws.x);

                        let vbe_new = sign * (vb - ve);
                        let vbc_new = sign * (vb - vc);
                        let vbe_old = bjt_vbe[&comp.id];
                        let vbc_old = bjt_vbc[&comp.id];
                        let vt = diode_thermal_voltage_v(comp.temp_c);

                        let vbe_lim = pnjlim(vbe_new, vbe_old, vt);
                        let vbc_lim = pnjlim(vbc_new, vbc_old, vt);
                        max_vd_delta = max_vd_delta
                            .max((vbe_new - vbe_old).abs())
                            .max((vbc_new - vbc_old).abs());
                        bjt_vbe.insert(comp.id, vbe_lim);
                        bjt_vbc.insert(comp.id, vbc_lim);
                    }
                    ElectricalModelKind::Mosfet { .. } => {
                        let vg = voltage_of(net_for(netlist, comp.id, PinId(1)), &net_to_var, &ws.x);
                        let vd = voltage_of(net_for(netlist, comp.id, PinId(2)), &net_to_var, &ws.x);
                        let vs = voltage_of(net_for(netlist, comp.id, PinId(3)), &net_to_var, &ws.x);
                        let vgs_new = vg - vs;
                        let vds_new = vd - vs;
                        let vgs_old = mos_vgs[&comp.id];
                        let vds_old = mos_vds[&comp.id];
                        let vgs_lim = vgs_old + (vgs_new - vgs_old).clamp(-1.5, 1.5);
                        let vds_lim = vds_old + (vds_new - vds_old).clamp(-2.5, 2.5);
                        max_vd_delta = max_vd_delta
                            .max((vgs_new - vgs_old).abs())
                            .max((vds_new - vds_old).abs());
                        mos_vgs.insert(comp.id, vgs_lim);
                        mos_vds.insert(comp.id, vds_lim);
                    }
                    ElectricalModelKind::OpAmp => {
                        let gain = comp.param("gain").unwrap_or(100_000.0).clamp(10.0, 1e6);
                        let n_inp = net_for(netlist, comp.id, PinId(1));
                        let n_inn = net_for(netlist, comp.id, PinId(2));
                        let n_vp = net_for(netlist, comp.id, PinId(3));
                        let n_vm = net_for(netlist, comp.id, PinId(4));
                        let n_out = net_for(netlist, comp.id, PinId(5));

                        let v_vp_s = voltage_of(n_vp, &net_to_var, &ws.x);
                        let v_vm_s = voltage_of(n_vm, &net_to_var, &ws.x);
                        let v_inp_s = voltage_of(n_inp, &net_to_var, &ws.x);
                        let v_inn_s = voltage_of(n_inn, &net_to_var, &ws.x);
                        let v_out_s = voltage_of(n_out, &net_to_var, &ws.x);

                        let old_v = active_prev_v[&comp.id];
                        max_vd_delta = max_vd_delta.max((v_out_s - old_v).abs());
                        active_prev_v.insert(comp.id, v_out_s);

                        let rails_now =
                            n_vp.is_some() && n_vm.is_some() && (v_vp_s - v_vm_s) >= 1.0;
                        let was_rails_ready =
                            opamp_rails_ready.get(&comp.id).copied().unwrap_or(false);
                        opamp_rails_ready.insert(comp.id, rails_now);

                        let cur_reg = opamp_region
                            .get(&comp.id)
                            .copied()
                            .unwrap_or(OpAmpRegion::Linear);
                        if !rails_now {
                            if was_rails_ready || cur_reg != OpAmpRegion::Linear {
                                opamp_region.insert(comp.id, OpAmpRegion::Linear);
                                state_changed = true;
                            }
                        } else if !was_rails_ready {
                            // Rails just came up on this iteration; solve Linear mode next pass.
                            opamp_region.insert(comp.id, OpAmpRegion::Linear);
                            state_changed = true;
                        } else {
                            let v_mid_s = 0.5 * (v_vp_s + v_vm_s);
                            let v_hi_s = v_vp_s - 0.05;
                            let v_lo_s = v_vm_s + 0.05;
                            let v_unc_s = v_mid_s + gain * (v_inp_s - v_inn_s);
                            let next_reg = match cur_reg {
                                OpAmpRegion::Linear => {
                                    if v_unc_s > v_hi_s + 1e-4 {
                                        OpAmpRegion::SatHigh
                                    } else if v_unc_s < v_lo_s - 1e-4 {
                                        OpAmpRegion::SatLow
                                    } else {
                                        OpAmpRegion::Linear
                                    }
                                }
                                OpAmpRegion::SatHigh => {
                                    if v_unc_s < v_hi_s - 0.05 {
                                        OpAmpRegion::Linear
                                    } else {
                                        OpAmpRegion::SatHigh
                                    }
                                }
                                OpAmpRegion::SatLow => {
                                    if v_unc_s > v_lo_s + 0.05 {
                                        OpAmpRegion::Linear
                                    } else {
                                        OpAmpRegion::SatLow
                                    }
                                }
                            };
                            if next_reg != cur_reg {
                                opamp_region.insert(comp.id, next_reg);
                                state_changed = true;
                            }
                        }
                    }
                    ElectricalModelKind::DigitalGate(_) | ElectricalModelKind::Timer555 => {
                        let out_pin = match def.electrical.model {
                            ElectricalModelKind::DigitalGate(GateKind::Not) => PinId(2),
                            ElectricalModelKind::Timer555 => PinId(3),
                            _ => PinId(3),
                        };
                        let v_out = voltage_of(net_for(netlist, comp.id, out_pin), &net_to_var, &ws.x);
                        let old = active_prev_v[&comp.id];
                        max_vd_delta = max_vd_delta.max((v_out - old).abs());
                        active_prev_v.insert(comp.id, v_out);
                    }
                    ElectricalModelKind::VoltageRegulator(model) => {
                        let profile = regulator_solver_profile(model);
                        let (n_in, n_ref, n_out) =
                            regulator_pin_nets(netlist, comp.id, model);
                        let vin_new = voltage_of(n_in, &net_to_var, &ws.x);
                        let vref_new = voltage_of(n_ref, &net_to_var, &ws.x);
                        let vout_new = voltage_of(n_out, &net_to_var, &ws.x);
                        let (vin_old, vref_old, vout_old) = reg_pin_v[&comp.id];

                        let d_vin = vin_new - vin_old;
                        let d_vref = vref_new - vref_old;
                        let d_vout = vout_new - vout_old;

                        let vin_lim = vin_old + d_vin.clamp(-25.0, 25.0);
                        let max_dv = d_vref.abs().max(d_vout.abs());
                        let mut alpha = if max_dv > 2.5 { 2.5 / max_dv } else { 1.0 };

                        // Kink-landing across regulation knee (v_out - v_ref ~ v_reg_nom - 3 mV)
                        let e_old = vout_old - (vref_old + profile.v_reg_nom);
                        let e_next = (vout_old + alpha * d_vout)
                            - (vref_old + alpha * d_vref + profile.v_reg_nom);
                        if (e_old < -0.008 && e_next > -0.001) || (e_old > 0.002 && e_next < -0.008)
                        {
                            let denom = d_vout - d_vref;
                            if denom.abs() > 1e-6 {
                                let a_reg = (-0.003 - e_old) / denom;
                                if a_reg > 0.0 && a_reg < alpha {
                                    alpha = a_reg.max(1e-7);
                                }
                            }
                        }

                        // Kink-landing across dropout boundary (v_out ~ v_in - v_dropout - 0.3 mV)
                        let d_old = vout_old - (vin_old - profile.v_dropout_typ);
                        let d_next =
                            (vout_old + alpha * d_vout) - (vin_lim - profile.v_dropout_typ);
                        if d_old < -0.0003 && d_next > -0.0002 {
                            let target_vout = vin_lim - profile.v_dropout_typ - 0.0003;
                            if d_vout.abs() > 1e-6 {
                                let a_do = (target_vout - vout_old) / d_vout;
                                if a_do > 0.0 && a_do < alpha {
                                    alpha = a_do.max(1e-7);
                                }
                            }
                        }

                        let vref_lim = vref_old + alpha * d_vref;
                        let vout_lim = vout_old + alpha * d_vout;
                        max_vd_delta = max_vd_delta
                            .max(d_vin.abs())
                            .max(d_vref.abs())
                            .max(d_vout.abs());
                        reg_pin_v.insert(comp.id, (vin_lim, vref_lim, vout_lim));
                    }
                    ElectricalModelKind::SwitchingRegulator(model) => {
                        let profile = buck_solver_profile(model);
                        let stage = buck_stage_cache[&comp.id];
                        let old = buck_iter[&comp.id];
                        let v_in_new = voltage_of(net_for(netlist, comp.id, PinId(1)), &net_to_var, &ws.x);
                        let v_sw_new = voltage_of(net_for(netlist, comp.id, PinId(2)), &net_to_var, &ws.x);
                        let v_gnd_new = voltage_of(net_for(netlist, comp.id, PinId(3)), &net_to_var, &ws.x);
                        let v_fb_new = voltage_of(net_for(netlist, comp.id, PinId(4)), &net_to_var, &ws.x);
                        let v_onoff_new = voltage_of(net_for(netlist, comp.id, PinId(5)), &net_to_var, &ws.x);
                        let v_out_new = voltage_of(stage.n_vout, &net_to_var, &ws.x);
                        let i_l_raw = stage
                            .ind_comp_id
                            .and_then(|iid| branch_lookup.get(&iid).copied())
                            .map_or(0.0, |b_idx| ws.x[b_idx] * stage.ind_sign_sw_to_out);

                        let d_il = i_l_raw - old.i_l;
                        let v_sw_rel = v_sw_new - v_gnd_new;
                        let v_sup = v_in_new - v_gnd_new;
                        let v_sat = profile.v_sat_knee_v + profile.r_sw_on_ohms * i_l_raw.max(0.0);
                        let v_d = stage.diode_vf + stage.diode_rs * i_l_raw.max(0.0);
                        let v_sw_max = profile.d_max * (v_sup - v_sat).max(0.1) - (1.0 - profile.d_max) * v_d;
                        let v_sw_min = -v_d;
                        let v_sw_base_new = v_sw_rel.clamp(v_sw_min, v_sw_max.max(v_sw_min));
                        let d_swb = v_sw_base_new - old.v_sw_base;
                        let d_fb = (v_fb_new - v_gnd_new) - (old.v_fb - old.v_gnd);

                        max_vd_delta = max_vd_delta
                            .max((v_in_new - old.v_in).abs())
                            .max((v_sw_new - old.v_sw).abs())
                            .max(d_il.abs())
                            .max(d_swb.abs())
                            .max(d_fb.abs());

                        buck_iter.insert(
                            comp.id,
                            BuckIterState {
                                v_in: old.v_in + 0.7 * (v_in_new - old.v_in),
                                v_sw: old.v_sw + 0.7 * (v_sw_new - old.v_sw),
                                v_gnd: old.v_gnd + 0.7 * (v_gnd_new - old.v_gnd),
                                v_fb: old.v_fb + 0.7 * (v_fb_new - old.v_fb),
                                v_onoff: old.v_onoff + 0.7 * (v_onoff_new - old.v_onoff),
                                v_out: old.v_out + 0.7 * (v_out_new - old.v_out),
                                i_l: old.i_l + 0.55 * d_il,
                                v_sw_base: old.v_sw_base + 0.55 * d_swb,
                            },
                        );
                    }
                    ElectricalModelKind::ArduinoUnoR3 => {
                        let old = uno_iter[&comp.id];
                        let n_gnd = net_for(netlist, comp.id, PinId(20))
                            .or_else(|| net_for(netlist, comp.id, PinId(15)))
                            .or_else(|| net_for(netlist, comp.id, PinId(21)));
                        let v_gnd_new = voltage_of(n_gnd, &net_to_var, &ws.x);
                        let v_vin_new =
                            voltage_of(net_for(netlist, comp.id, PinId(22)), &net_to_var, &ws.x);
                        let v_usb_new =
                            voltage_of(net_for(netlist, comp.id, PinId(29)), &net_to_var, &ws.x);
                        let v_5v_new =
                            voltage_of(net_for(netlist, comp.id, PinId(19)), &net_to_var, &ws.x);
                        let v_3v3_new =
                            voltage_of(net_for(netlist, comp.id, PinId(18)), &net_to_var, &ws.x);
                        let v_reset_new =
                            voltage_of(net_for(netlist, comp.id, PinId(17)), &net_to_var, &ws.x);
                        let v_d13_new =
                            voltage_of(net_for(netlist, comp.id, PinId(14)), &net_to_var, &ws.x);

                        max_vd_delta = max_vd_delta
                            .max((v_gnd_new - old.v_gnd).abs())
                            .max((v_vin_new - old.v_vin).abs())
                            .max((v_usb_new - old.v_usb).abs())
                            .max((v_5v_new - old.v_5v).abs())
                            .max((v_3v3_new - old.v_3v3).abs())
                            .max((v_reset_new - old.v_reset).abs())
                            .max((v_d13_new - old.v_d13).abs());

                        uno_iter.insert(
                            comp.id,
                            UnoIterState {
                                v_gnd: old.v_gnd + 0.75 * (v_gnd_new - old.v_gnd),
                                v_vin: old.v_vin + 0.75 * (v_vin_new - old.v_vin),
                                v_usb: old.v_usb + 0.75 * (v_usb_new - old.v_usb),
                                v_5v: old.v_5v + 0.75 * (v_5v_new - old.v_5v),
                                v_3v3: old.v_3v3 + 0.75 * (v_3v3_new - old.v_3v3),
                                v_reset: old.v_reset + 0.75 * (v_reset_new - old.v_reset),
                                v_d13: old.v_d13 + 0.75 * (v_d13_new - old.v_d13),
                            },
                        );
                    }
                    _ => {}
                }
            }

            if !state_changed && max_delta < 1e-6 && max_vd_delta < 1e-5 {
                converged = true;
                break;
            }
        }

        // Check if any CC-capable voltage source exceeded i_limit or recovered from CC.
        let mut cc_changed = false;
        for comp in topology.components() {
            if comp.damaged {
                continue;
            }
            let Some(def) = catalog.by_id(comp.def_id) else {
                continue;
            };
            let enabled = match def.electrical.model {
                ElectricalModelKind::DcVoltageSource => true,
                ElectricalModelKind::BenchPowerSupply => comp.param("enabled").unwrap_or(1.0) >= 0.5,
                _ => false,
            };
            if !enabled {
                continue;
            }
            let Some(&b_idx) = branch_lookup.get(&comp.id) else {
                continue;
            };
            let v_set = comp.param("voltage").unwrap_or(5.0);
            let i_lim = comp.param("i_limit").unwrap_or(1.0).max(1e-3);
            let i_deliv = -ws.x[b_idx];
            let was_cc = cc_limited.get(&comp.id).copied().unwrap_or(false);

            if !was_cc && i_deliv > i_lim + 1e-5 {
                cc_limited.insert(comp.id, true);
                cc_changed = true;
            } else if was_cc {
                let vp = voltage_of(net_for(netlist, comp.id, PinId(2)), &net_to_var, &ws.x);
                let vn = voltage_of(net_for(netlist, comp.id, PinId(1)), &net_to_var, &ws.x);
                if (vp - vn) > v_set + 1e-4 {
                    cc_limited.insert(comp.id, false);
                    cc_changed = true;
                }
            }
        }

        if !cc_changed {
            break;
        }
    }

    let mut node_voltages = HashMap::new();
    for &ref_nid in &ref_nets {
        node_voltages.insert(ref_nid, 0.0);
    }
    for (idx, &net_id) in non_ref_nets.iter().enumerate() {
        node_voltages.insert(net_id, ws.x[idx]);
    }

    let mut component_readings = HashMap::new();
    let mut timer555_next_q = HashMap::new();
    let mut uno_telemetry = HashMap::new();
    let mut total_power_watts = 0.0;

    for comp in topology.components() {
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        let v1 = net_for(netlist, comp.id, PinId(1))
            .and_then(|nid| node_voltages.get(&nid).copied())
            .unwrap_or(0.0);
        let v2 = net_for(netlist, comp.id, PinId(2))
            .and_then(|nid| node_voltages.get(&nid).copied())
            .unwrap_or(0.0);

        if comp.damaged {
            component_readings.insert(
                comp.id,
                ComponentDcReading {
                    voltage_drop: v1 - v2,
                    current_amps: 0.0,
                    power_watts: 0.0,
                    led_brightness: 0.0,
                    over_current_limit: true,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: false,
                    reg_status: None,
                },
            );
            continue;
        }

        let reading = match def.electrical.model {
            ElectricalModelKind::Resistor => {
                let tcr = def.datasheet.thermal.and_then(|th| th.tcr_ppm_per_c);
                let r_nom = comp.param("resistance").unwrap_or(1000.0).max(1e-6);
                let r = effective_resistance_at_temp(r_nom, comp.temp_c, tcr);
                let dv = v1 - v2;
                let i = dv / r;
                let p = dv * i;
                let p_max = comp.param("power_rating").unwrap_or(0.25);
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: p > p_max,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: false,
                    reg_status: None,
                }
            }
            ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => {
                let light = comp.param("illumination").unwrap_or(60.0).clamp(0.0, 100.0);
                let r = 250.0 + (1.0 - light / 100.0).powi(2) * 100_000.0;
                let dv = v1 - v2;
                let i = dv / r;
                let p = dv * i;
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: false,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Potentiometer => {
                let total = comp.param("resistance").unwrap_or(10_000.0).max(1e-3);
                let ratio = (comp.param("wiper").unwrap_or(50.0) / 100.0).clamp(0.001, 0.999);
                let vw = v2;
                let v3 = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let i1 = (v1 - vw) / (total * ratio).max(1e-4);
                let i2 = (vw - v3) / (total * (1.0 - ratio)).max(1e-4);
                let p = (v1 - vw) * i1 + (vw - v3) * i2;
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: v1 - v3,
                    current_amps: i1,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: false,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Switch { .. } => {
                let closed = comp.param("closed").unwrap_or(0.0) >= 0.5;
                let r = if closed {
                    comp.param("r_on").unwrap_or(0.01).max(1e-6)
                } else {
                    R_SWITCH_OPEN
                };
                let dv = v1 - v2;
                let i = dv / r;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i,
                    power_watts: dv * i,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: closed && i.abs() > 1e-5,
                    reg_status: None,
                }
            }
            ElectricalModelKind::SpdtSwitch => {
                let to_no = comp.param("position").unwrap_or(0.0) >= 0.5;
                let v3 = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let dv = if to_no { v1 - v3 } else { v1 - v2 };
                let i = dv / 0.01;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i,
                    power_watts: dv * i,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: i.abs() > 1e-5,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Voltmeter
            | ElectricalModelKind::Multimeter
            | ElectricalModelKind::OscilloscopeProbe => {
                let dv = v2 - v1;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: dv / R_VOLTMETER,
                    power_watts: 0.0,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: dv.abs() > 0.05,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Battery => {
                let b_idx = branch_lookup[&comp.id];
                let i_delivered = -ws.x[b_idx];
                let dv = v2 - v1;
                let i_limit = comp.param("i_limit").unwrap_or(0.5);
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i_delivered,
                    power_watts: dv * i_delivered,
                    led_brightness: 0.0,
                    over_current_limit: i_delivered.abs() > i_limit,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: i_delivered.abs() > 1e-5,
                    reg_status: None,
                }
            }
            ElectricalModelKind::DcVoltageSource => {
                let b_idx = branch_lookup[&comp.id];
                let i_delivered = -ws.x[b_idx];
                let dv = v2 - v1;
                let i_limit = comp.param("i_limit").unwrap_or(2.0);
                let limited = cc_limited.get(&comp.id).copied().unwrap_or(false);
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i_delivered,
                    power_watts: dv * i_delivered,
                    led_brightness: 0.0,
                    over_current_limit: limited || i_delivered.abs() > i_limit,
                    current_limited: limited,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: true,
                    reg_status: None,
                }
            }
            ElectricalModelKind::BenchPowerSupply => {
                let enabled = comp.param("enabled").unwrap_or(1.0) >= 0.5;
                if !enabled {
                    ComponentDcReading {
                        voltage_drop: 0.0,
                        current_amps: 0.0,
                        power_watts: 0.0,
                        led_brightness: 0.0,
                        over_current_limit: false,
                        current_limited: false,
                        motor_speed: 0.0,
                        motor_rpm: 0.0,
                        logic_high: false,
                        reg_status: None,
                    }
                } else {
                    let b_idx = branch_lookup[&comp.id];
                    let i_delivered = -ws.x[b_idx];
                    let dv = v2 - v1;
                    let i_limit = comp.param("i_limit").unwrap_or(1.0);
                    let limited = cc_limited.get(&comp.id).copied().unwrap_or(false);
                    ComponentDcReading {
                        voltage_drop: dv,
                        current_amps: i_delivered,
                        power_watts: dv * i_delivered,
                        led_brightness: 0.0,
                        over_current_limit: limited || i_delivered.abs() > i_limit + 1e-4,
                        current_limited: limited,
                        motor_speed: 0.0,
                        motor_rpm: 0.0,
                        logic_high: true,
                        reg_status: None,
                    }
                }
            }
            ElectricalModelKind::AcVoltageSource => {
                let b_idx = branch_lookup[&comp.id];
                let i_delivered = -ws.x[b_idx];
                let dv = v2 - v1;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i_delivered,
                    power_watts: dv * i_delivered,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: dv.abs() > 0.05,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Ammeter => {
                let b_idx = branch_lookup[&comp.id];
                let i_thru = -ws.x[b_idx];
                ComponentDcReading {
                    voltage_drop: v2 - v1,
                    current_amps: i_thru,
                    power_watts: (v2 - v1).abs() * i_thru.abs(),
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: i_thru.abs() > 1e-5,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Transformer => {
                let b_idx = branch_lookup[&comp.id];
                let i_sec = ws.x[b_idx];
                let v3 = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v4 = net_for(netlist, comp.id, PinId(4))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_sec = v3 - v4;
                ComponentDcReading {
                    voltage_drop: v_sec,
                    current_amps: i_sec,
                    power_watts: (v_sec * i_sec).abs(),
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: (v1 - v2).abs() > 0.2 || v_sec.abs() > 0.1,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Diode | ElectricalModelKind::SchottkyDiode => {
                let is_schottky = matches!(def.electrical.model, ElectricalModelKind::SchottkyDiode);
                let vd = v1 - v2;
                let v_fwd_nom = comp
                    .param("v_fwd")
                    .unwrap_or(if is_schottky { 0.45 } else { 0.7 })
                    .clamp(0.15, 2.5);
                let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                let v_fwd = effective_vf_at_temp(v_fwd_nom, comp.temp_c, vf_tc);
                let vt = diode_thermal_voltage_v(comp.temp_c);
                let r_s = comp
                    .param("r_series")
                    .unwrap_or(if is_schottky { 0.04 } else { 0.25 })
                    .max(0.005);
                let i_cal = if is_schottky { 1.0 } else { 0.01 };
                let i = eval_diode_current(vd, v_fwd, i_cal, r_s, None, vt);
                let p = (vd * i).max(0.0);
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: vd,
                    current_amps: i,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: if is_schottky {
                        i > 3.0 || vd < -40.0
                    } else {
                        i > 0.3 || vd < -75.0
                    },
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: i > 1e-4,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Led(_) => {
                let vd = v1 - v2;
                let v_fwd_nom = comp.param("v_fwd").unwrap_or(2.0).clamp(1.2, 5.0);
                let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                let v_fwd = effective_vf_at_temp(v_fwd_nom, comp.temp_c, vf_tc);
                let vt = diode_thermal_voltage_v(comp.temp_c);
                let i_nom = comp.param("i_nom").unwrap_or(0.02).clamp(0.001, 0.5);
                let i = eval_diode_current(vd, v_fwd, i_nom, 2.0, None, vt);
                let p = (vd * i).max(0.0);
                total_power_watts += p;
                let brightness = if i > 1e-4 {
                    (i / i_nom).clamp(0.05, 1.5) as f32
                } else {
                    0.0
                };
                ComponentDcReading {
                    voltage_drop: vd,
                    current_amps: i,
                    power_watts: p,
                    led_brightness: brightness,
                    over_current_limit: i > i_nom * 1.5 || vd < -5.0,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: brightness > 0.05,
                    reg_status: None,
                }
            }
            ElectricalModelKind::ZenerDiode => {
                let vd = v1 - v2;
                let v_z = comp.param("v_zener").unwrap_or(5.1).clamp(1.5, 100.0);
                let r_s = comp.param("r_series").unwrap_or(5.0).max(0.1);
                let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                let v_fwd = effective_vf_at_temp(0.7, comp.temp_c, vf_tc);
                let vt = diode_thermal_voltage_v(comp.temp_c);
                let i = eval_diode_current(vd, v_fwd, 0.01, r_s, Some(v_z), vt);
                let p = (vd * i).max(0.0);
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: vd,
                    current_amps: i,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: i.abs() > 1e-4,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Bjt { is_npn } => {
                let sign = if is_npn { 1.0 } else { -1.0 };
                let v3 = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let beta = comp.param("beta").unwrap_or(120.0).clamp(10.0, 800.0);
                let alpha_f = beta / (beta + 1.0);
                let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                let v_be_nom = effective_vf_at_temp(0.68, comp.temp_c, vf_tc);
                let vt = diode_thermal_voltage_v(comp.temp_c);
                let v_be = sign * (v1 - v3);
                let v_bc = sign * (v1 - v2);
                let i_f = eval_diode_current(v_be, v_be_nom, 1e-3, 2.0, None, vt);
                let i_r = eval_diode_current(v_bc, v_be_nom, 1e-3, 2.0, None, vt);
                let i_c = sign * (alpha_f * i_f - i_r);
                let v_ce = v2 - v3;
                let p = (v_ce * i_c).max(0.0);
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: v_ce,
                    current_amps: i_c,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: p > 0.625,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: i_c.abs() > 1e-4,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Mosfet { .. } => {
                let v3 = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_th = comp.param("v_th").unwrap_or(2.0).clamp(0.3, 12.0);
                let rds_on = comp.param("rds_on").unwrap_or(0.08).max(1e-3);
                let k_n = 1.0 / (rds_on * 3.0);
                let vgs = v1 - v3;
                let vds = v2 - v3;
                let i_ds = if vds < 0.0 {
                    let vt = diode_thermal_voltage_v(comp.temp_c);
                    -eval_diode_current(-vds, 0.7, 0.01, 0.5, None, vt)
                } else if vgs <= v_th {
                    1e-9 * vds
                } else {
                    let v_ov = vgs - v_th;
                    if vds < v_ov {
                        k_n * (v_ov * vds - 0.5 * vds * vds)
                    } else {
                        0.5 * k_n * v_ov * v_ov * (1.0 + 0.02 * vds)
                    }
                };
                let p = (vds * i_ds).max(0.0);
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: vds,
                    current_amps: i_ds,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: p > 2.0,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: vgs > v_th && i_ds.abs() > 1e-4,
                    reg_status: None,
                }
            }
            ElectricalModelKind::OpAmp => {
                let v3 = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v4 = net_for(netlist, comp.id, PinId(4))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_out = net_for(netlist, comp.id, PinId(5))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let powered = net_for(netlist, comp.id, PinId(3)).is_some()
                    && net_for(netlist, comp.id, PinId(4)).is_some()
                    && (v3 - v4) >= 1.0;
                ComponentDcReading {
                    voltage_drop: v_out,
                    current_amps: 0.0,
                    power_watts: 0.0,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: powered,
                    reg_status: None,
                }
            }
            ElectricalModelKind::DigitalGate(kind) => {
                let out_pin = match kind {
                    GateKind::Not => PinId(2),
                    _ => PinId(3),
                };
                let v_out = net_for(netlist, comp.id, out_pin)
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                ComponentDcReading {
                    voltage_drop: v_out,
                    current_amps: 0.0,
                    power_watts: 0.0,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: v_out >= 2.5,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Timer555 => {
                let v_gnd = v1;
                let v_trig = v2;
                let v_out = net_for(netlist, comp.id, PinId(3))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_rst = net_for(netlist, comp.id, PinId(4))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_ctrl = net_for(netlist, comp.id, PinId(5))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_thresh = net_for(netlist, comp.id, PinId(6))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_vcc = net_for(netlist, comp.id, PinId(8))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);

                let powered = (v_vcc - v_gnd) >= 2.7;
                let q_prev = reactive
                    .and_then(|r| r.timer555_q.get(&comp.id).copied())
                    .unwrap_or(false);
                let q_next = if powered {
                    eval_555_latch(q_prev, v_gnd, v_ctrl, v_trig, v_thresh, v_rst)
                } else {
                    false
                };
                timer555_next_q.insert(comp.id, q_next);
                ComponentDcReading {
                    voltage_drop: v_out - v_gnd,
                    current_amps: 0.0,
                    power_watts: 0.0,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: powered && q_next,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Capacitor { polarized } => {
                let dv = v1 - v2;
                let (i, r_esr_eff) = reactive
                    .and_then(|r| r.cap_stamps.get(&comp.id))
                    .map(|s| (s.g_eq * dv - s.i_eq, s.r_esr))
                    .unwrap_or((0.0, 0.0));
                let p_esr = i * i * r_esr_eff;
                total_power_watts += p_esr;
                let v_max = comp.param("v_rating").unwrap_or(25.0);
                let rev_warn = polarized && dv < -0.5;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i,
                    power_watts: p_esr,
                    led_brightness: 0.0,
                    over_current_limit: rev_warn || dv.abs() > v_max,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: false,
                    reg_status: None,
                }
            }
            ElectricalModelKind::Inductor => {
                let b_idx = branch_lookup[&comp.id];
                let i = ws.x[b_idx];
                let r_w = comp.param("r_winding").unwrap_or(0.5).max(1e-4);
                let p_wind = i * i * r_w;
                total_power_watts += p_wind;
                ComponentDcReading {
                    voltage_drop: v1 - v2,
                    current_amps: i,
                    power_watts: p_wind,
                    led_brightness: 0.0,
                    over_current_limit: false,
                    current_limited: false,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: false,
                    reg_status: None,
                }
            }
            ElectricalModelKind::DcMotor => {
                let b_idx = branch_lookup[&comp.id];
                let i = ws.x[b_idx];
                let dv = v1 - v2;
                let v_nom = comp.param("v_nominal").unwrap_or(6.0).max(0.5);
                let rpm_nom = comp.param("rpm_nominal").unwrap_or(6000.0).max(1.0);
                let speed = if i.abs() > 1e-3 && dv.abs() > 0.15 {
                    (dv / v_nom).clamp(-1.5, 1.5) as f32
                } else {
                    0.0
                };
                let motor_rpm = (speed as f64) * rpm_nom;
                let p = (dv * i).abs();
                total_power_watts += p;
                ComponentDcReading {
                    voltage_drop: dv,
                    current_amps: i,
                    power_watts: p,
                    led_brightness: 0.0,
                    over_current_limit: p > 12.0,
                    current_limited: false,
                    motor_speed: speed,
                    motor_rpm,
                    logic_high: speed.abs() > 0.05,
                    reg_status: None,
                }
            }
            ElectricalModelKind::VoltageRegulator(model) => {
                let profile = regulator_solver_profile(model);
                let (n_in, n_ref, n_out) = regulator_pin_nets(netlist, comp.id, model);
                let v_in = n_in
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_ref = n_ref
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_out = n_out
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let thermal_shutdown = reactive
                    .and_then(|r| r.reg_thermal_shutdown.get(&comp.id).copied())
                    .unwrap_or(false);
                let reg_ref = local_ref_net(netlist, n_out, n_ref).unwrap_or(NetId(0));
                let cap_eval = reg_cap_cache.get(&comp.id).copied().unwrap_or_else(|| {
                    evaluate_regulator_output_cap(
                        topology,
                        netlist,
                        catalog,
                        comp.id,
                        model,
                        profile,
                        reg_ref,
                    )
                });
                let v_osc = if reactive.is_some()
                    && profile.out_cap_mandatory
                    && !cap_eval.stable
                {
                    0.35 * (2.0 * std::f64::consts::PI * 240.0 * time_sec).sin()
                } else {
                    0.0
                };
                let eval =
                    eval_regulator_pass(profile, v_in, v_ref, v_out, v_osc, thermal_shutdown);
                let rev_current = if v_out - v_in > 0.25 {
                    let vt = diode_thermal_voltage_v(comp.temp_c);
                    eval_diode_current(v_out - v_in, 0.7, 0.05, 0.5, None, vt).max(0.0)
                } else {
                    0.0
                };
                let p_pass = if eval.i_pass > 0.0 && v_in > v_out {
                    (v_in - v_out) * eval.i_pass
                } else {
                    0.0
                };
                let p_bias = (v_in - v_ref).max(0.0) * eval.i_q_active.max(0.0);
                let p_rev = (v_out - v_in).max(0.0) * rev_current;
                let p_total = (p_pass + p_bias + p_rev).max(0.0);
                total_power_watts += p_total;

                let current_limited = matches!(eval.branch, RegPassBranch::CurrentLimit);
                let floating_unloaded = !thermal_shutdown
                    && !current_limited
                    && (matches!(eval.branch, RegPassBranch::MinLoadBias)
                        || (profile.i_load_min_amps > 0.0
                            && (v_in - v_ref) >= 0.8
                            && (v_out - v_ref) > profile.v_reg_nom + 0.05
                            && eval.i_pass <= profile.i_load_min_amps + 2e-4));
                let in_dropout = !thermal_shutdown
                    && !floating_unloaded
                    && (v_in - v_ref) >= 0.8
                    && (matches!(eval.branch, RegPassBranch::Dropout)
                        || (v_in - v_out) < profile.v_dropout_typ - 1e-3);
                let mode = if thermal_shutdown {
                    RegulatorMode::ThermalShutdown
                } else if v_out > v_in + 0.3 && rev_current > 1e-4 {
                    RegulatorMode::ReverseBias
                } else if (v_in - v_ref) < 0.8 {
                    RegulatorMode::UndervoltageOff
                } else if current_limited {
                    RegulatorMode::CurrentLimited
                } else if floating_unloaded {
                    RegulatorMode::FloatingUnloaded
                } else if in_dropout {
                    RegulatorMode::Dropout
                } else {
                    RegulatorMode::Regulating
                };

                let voltage_drop = if profile.is_adjustable {
                    v_in - v_out
                } else {
                    v_in - v_ref
                };

                ComponentDcReading {
                    voltage_drop,
                    current_amps: eval.i_pass,
                    power_watts: p_total,
                    led_brightness: 0.0,
                    over_current_limit: current_limited
                        || thermal_shutdown
                        || voltage_drop > profile.v_in_abs_max
                        || voltage_drop < -0.7,
                    current_limited,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: matches!(
                        mode,
                        RegulatorMode::Regulating | RegulatorMode::Dropout | RegulatorMode::FloatingUnloaded
                    ),
                    reg_status: Some(RegulatorTelemetry {
                        mode,
                        v_in,
                        v_out,
                        i_q_amps: eval.i_q_active,
                        out_cap_f: cap_eval.total_c_f,
                        out_cap_esr_ohms: cap_eval.eff_esr_ohms,
                        out_cap_stable: cap_eval.stable,
                        cap_issue: cap_eval.issue,
                        in_dropout,
                        current_limited,
                        thermal_shutdown,
                        is_switching: false,
                        duty_cycle: None,
                        f_sw_hz: None,
                        inductor_current_a: None,
                        ripple_i_pp_a: None,
                        ripple_v_pp_v: None,
                        efficiency: None,
                        is_dcm: false,
                        stage_note: None,
                    }),
                }
            }
            ElectricalModelKind::SwitchingRegulator(model) => {
                let profile = buck_solver_profile(model);
                let stage = buck_stage_cache
                    .get(&comp.id)
                    .copied()
                    .unwrap_or_else(|| analyze_buck_external_stage(topology, netlist, catalog, comp.id));
                let n_vin = net_for(netlist, comp.id, PinId(1));
                let n_sw = net_for(netlist, comp.id, PinId(2));
                let n_gnd = net_for(netlist, comp.id, PinId(3));
                let n_fb = net_for(netlist, comp.id, PinId(4));
                let n_onoff = net_for(netlist, comp.id, PinId(5));

                let v_in = n_vin.and_then(|nid| node_voltages.get(&nid).copied()).unwrap_or(0.0);
                let v_sw = n_sw.and_then(|nid| node_voltages.get(&nid).copied()).unwrap_or(0.0);
                let v_gnd = n_gnd.and_then(|nid| node_voltages.get(&nid).copied()).unwrap_or(0.0);
                let v_fb = n_fb.and_then(|nid| node_voltages.get(&nid).copied()).unwrap_or(0.0);
                let v_onoff = n_onoff.and_then(|nid| node_voltages.get(&nid).copied()).unwrap_or(0.0);
                let v_out = stage
                    .n_vout
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_sw);
                let i_l = stage
                    .ind_comp_id
                    .and_then(|iid| branch_lookup.get(&iid).copied())
                    .map_or(0.0, |b_idx| ws.x[b_idx] * stage.ind_sign_sw_to_out);

                let thermal_shutdown = reactive
                    .and_then(|r| r.reg_thermal_shutdown.get(&comp.id).copied())
                    .unwrap_or(false);
                let v_sup = v_in - v_gnd;
                let v_out_rel = v_out - v_gnd;
                let standby_off =
                    n_onoff.is_some() && (v_onoff - v_gnd) >= profile.v_onoff_off_min;
                let stage_ready = stage.has_inductor && stage.has_freewheel_diode;

                if !stage_ready || thermal_shutdown || standby_off || v_sup < profile.v_uvlo_on {
                    let i_q = if v_sup < 0.8 {
                        0.0
                    } else if standby_off && v_sup >= profile.v_uvlo_on && !thermal_shutdown {
                        profile.i_q_standby_amps
                    } else {
                        1e-6
                    };
                    let p_total = (v_sup.max(0.0) * i_q).max(0.0);
                    total_power_watts += p_total;
                    let mode = if !stage_ready {
                        RegulatorMode::MissingExternalStage
                    } else if thermal_shutdown {
                        RegulatorMode::ThermalShutdown
                    } else if standby_off {
                        RegulatorMode::StandbyOff
                    } else {
                        RegulatorMode::UndervoltageOff
                    };
                    let stage_issue = if !stage.has_inductor {
                        Some("Connect Inductor from Pin 2 OUT")
                    } else if !stage.has_freewheel_diode {
                        Some("Connect Diode GND -> Pin 2 OUT")
                    } else {
                        stage.cap_issue
                    };
                    ComponentDcReading {
                        voltage_drop: v_sup,
                        current_amps: i_l.max(0.0),
                        power_watts: p_total,
                        led_brightness: 0.0,
                        over_current_limit: thermal_shutdown || v_sup > profile.v_in_abs_max || v_sup < -0.7,
                        current_limited: false,
                        motor_speed: 0.0,
                        motor_rpm: 0.0,
                        logic_high: false,
                        reg_status: Some(RegulatorTelemetry {
                            mode,
                            v_in,
                            v_out,
                            i_q_amps: i_q,
                            out_cap_f: stage.out_cap_f,
                            out_cap_esr_ohms: stage.out_cap_esr_ohms,
                            out_cap_stable: stage.has_out_cap && stage_issue.is_none(),
                            cap_issue: stage_issue,
                            in_dropout: false,
                            current_limited: false,
                            thermal_shutdown,
                            is_switching: true,
                            duty_cycle: Some(0.0),
                            f_sw_hz: Some(0.0),
                            inductor_current_a: Some(i_l),
                            ripple_i_pp_a: Some(0.0),
                            ripple_v_pp_v: Some(0.0),
                            efficiency: Some(0.0),
                            is_dcm: false,
                            stage_note: Some("Averaged CCM/DCM + analytical ripple; not sub-us switching waveform"),
                        }),
                    }
                } else {
                    let cur_state = BuckIterState {
                        v_in,
                        v_sw,
                        v_gnd,
                        v_fb,
                        v_onoff,
                        v_out,
                        i_l,
                        v_sw_base: v_sw - v_gnd,
                    };
                    let eval = eval_lm2596_buck(profile, &stage, &cur_state);
                    let i_pos = i_l.max(0.0);
                    let v_sat = profile.v_sat_knee_v + profile.r_sw_on_ohms * i_pos;
                    let p_cond = eval.d_eff * v_sat * i_pos;
                    let p_sw =
                        0.5 * v_sup.max(0.0) * i_pos * eval.f_sw_hz * profile.t_switch_overlap_sec;
                    let p_q = v_sup.max(0.0) * profile.i_q_active_amps;
                    let p_ic = (p_cond + p_sw + p_q).max(0.0);
                    total_power_watts += p_ic;

                    let p_out = (v_out_rel.max(0.0) * i_pos).max(0.0);
                    let p_in = (v_sup.max(0.0) * (eval.d_eff * i_pos + profile.i_q_active_amps)).max(p_out + p_ic);
                    let eff = if p_in > 1e-6 {
                        (p_out / p_in).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let dv_pp = if stage.out_cap_f > 1e-12 {
                        let r_esr = stage.out_cap_esr_ohms.unwrap_or(0.0);
                        eval.delta_i_l * r_esr + eval.delta_i_l / (8.0 * eval.f_sw_hz * stage.out_cap_f)
                    } else {
                        0.0
                    };
                    let mode = if eval.current_limited {
                        RegulatorMode::CurrentLimited
                    } else if eval.in_dropout {
                        RegulatorMode::Dropout
                    } else {
                        RegulatorMode::Regulating
                    };
                    ComponentDcReading {
                        voltage_drop: v_sup,
                        current_amps: i_pos,
                        power_watts: p_ic,
                        led_brightness: 0.0,
                        over_current_limit: eval.current_limited
                            || i_pos > profile.i_out_cont_rated_amps
                            || v_sup > profile.v_in_abs_max
                            || v_sup < -0.7,
                        current_limited: eval.current_limited,
                        motor_speed: 0.0,
                        motor_rpm: 0.0,
                        logic_high: true,
                        reg_status: Some(RegulatorTelemetry {
                            mode,
                            v_in,
                            v_out,
                            i_q_amps: profile.i_q_active_amps,
                            out_cap_f: stage.out_cap_f,
                            out_cap_esr_ohms: stage.out_cap_esr_ohms,
                            out_cap_stable: stage.has_out_cap,
                            cap_issue: stage.cap_issue,
                            in_dropout: eval.in_dropout,
                            current_limited: eval.current_limited,
                            thermal_shutdown: false,
                            is_switching: true,
                            duty_cycle: Some(eval.d_actual),
                            f_sw_hz: Some(eval.f_sw_hz),
                            inductor_current_a: Some(i_pos),
                            ripple_i_pp_a: Some(eval.delta_i_l),
                            ripple_v_pp_v: Some(dv_pp),
                            efficiency: Some(eff),
                            is_dcm: eval.is_dcm,
                            stage_note: Some("Averaged CCM/DCM + analytical ripple; not sub-us switching waveform"),
                        }),
                    }
                }
            }
            ElectricalModelKind::ArduinoUnoR3 => {
                let n_gnd = net_for(netlist, comp.id, PinId(20))
                    .or_else(|| net_for(netlist, comp.id, PinId(15)))
                    .or_else(|| net_for(netlist, comp.id, PinId(21)));
                let v_gnd = n_gnd
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(0.0);
                let v_5v = net_for(netlist, comp.id, PinId(19))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_gnd);
                let v_3v3 = net_for(netlist, comp.id, PinId(18))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_gnd);
                let v_vin = net_for(netlist, comp.id, PinId(22))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_gnd);
                let v_usb = net_for(netlist, comp.id, PinId(29))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_gnd);
                let v_aref = net_for(netlist, comp.id, PinId(16))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_gnd);
                let v_reset = net_for(netlist, comp.id, PinId(17))
                    .and_then(|nid| node_voltages.get(&nid).copied())
                    .unwrap_or(v_gnd);

                let mut pin_voltages = [v_gnd; UNO_DIGITAL_PIN_COUNT];
                for (pin_idx, slot) in pin_voltages.iter_mut().enumerate() {
                    *slot = net_for(netlist, comp.id, uno_pin_id(pin_idx))
                        .and_then(|nid| node_voltages.get(&nid).copied())
                        .unwrap_or(v_gnd);
                }

                let v_5v_rel = v_5v - v_gnd;
                let v_5v_eff = v_5v_rel.max(0.0);
                let v_vin_rel = v_vin - v_gnd;
                let v_usb_rel = v_usb - v_gnd;
                let v_3v3_rel = (v_3v3 - v_gnd).max(0.0);

                let reverse_fault = v_5v_rel < -0.5 || v_vin_rel < -0.5 || v_usb_rel < -0.5;
                let overvoltage_fault =
                    v_5v_rel > 6.0 || v_vin_rel > 20.0 || (v_usb_rel > 6.0 && v_vin_rel < 6.6);
                let usb_mosfet_on = v_vin_rel < 6.6 && !reverse_fault;
                let dv_usb_5v = v_usb_rel - v_5v_rel;
                let i_usb_raw = if usb_mosfet_on {
                    dv_usb_5v * 5.0
                } else if dv_usb_5v > 0.7 && !reverse_fault {
                    (dv_usb_5v - 0.7) * 2.0
                } else {
                    0.0
                };
                let usb_polyfuse_tripped = usb_mosfet_on && i_usb_raw.abs() > 0.50;

                let power_source = if reverse_fault {
                    UnoPowerSource::FaultReversePolarity
                } else if overvoltage_fault {
                    UnoPowerSource::FaultOvervoltage
                } else if v_5v_eff >= UNO_BOD_VOLTS {
                    let v_ldo_target = (v_vin_rel - 1.1).clamp(0.0, 5.0);
                    if v_vin_rel >= 6.6
                        || (v_vin_rel >= 2.2
                            && v_ldo_target >= UNO_BOD_VOLTS - 0.1
                            && v_5v_eff <= v_ldo_target + 0.05)
                    {
                        UnoPowerSource::VinRegulator
                    } else if v_usb_rel >= UNO_BOD_VOLTS && i_usb_raw > 0.0005 {
                        UnoPowerSource::Usb5V
                    } else {
                        UnoPowerSource::External5V
                    }
                } else if v_5v_eff >= 0.4 || v_vin_rel >= 0.4 || v_usb_rel >= 0.4 {
                    UnoPowerSource::Brownout
                } else {
                    UnoPowerSource::Unpowered
                };

                let reset_low = (v_reset - v_gnd) < (0.3 * v_5v_eff).max(0.7);
                let snap = reactive.and_then(|r| r.uno_snapshots.get(&comp.id));
                let in_reset = v_5v_eff < UNO_BOD_VOLTS
                    || reset_low
                    || reverse_fault
                    || overvoltage_fault;
                let l_led_on =
                    !reverse_fault && !overvoltage_fault && v_5v_eff >= 1.8 && (pin_voltages[13] - v_gnd) >= 2.2;

                let mut total_pin_current = 0.0_f64;
                let mut any_pin_over_40ma = false;
                let mut p_gpio = 0.0_f64;
                if !in_reset && v_5v_eff >= UNO_BOD_VOLTS {
                    if let Some(s) = snap.filter(|s| s.active_firmware) {
                        for (pin_idx, &v_pin) in pin_voltages.iter().enumerate() {
                            let v_rel = v_pin - v_gnd;
                            match s.drivers[pin_idx] {
                                McuGpioDriver::PushPull {
                                    target_volts,
                                    r_out_ohms,
                                } => {
                                    let v_drv = if let Some(d) = s.pwm_duties[pin_idx] {
                                        (d * v_5v_eff).clamp(0.0, v_5v_eff)
                                    } else if target_volts > 0.1 {
                                        v_5v_eff
                                    } else {
                                        0.0
                                    };
                                    let i_pin = (v_drv - v_rel) / r_out_ohms.max(1.0);
                                    total_pin_current += i_pin.abs();
                                    if i_pin.abs() > 0.040 {
                                        any_pin_over_40ma = true;
                                    }
                                    p_gpio += i_pin * i_pin * r_out_ohms.max(1.0);
                                }
                                McuGpioDriver::PullUp { r_pull_ohms, .. } => {
                                    let i_pin = (v_5v_eff - v_rel) / r_pull_ohms.max(1.0);
                                    total_pin_current += i_pin.abs();
                                    p_gpio += i_pin * i_pin * r_pull_ohms.max(1.0);
                                }
                                McuGpioDriver::PullDown { r_pull_ohms } => {
                                    let i_pin = v_rel / r_pull_ohms.max(1.0);
                                    total_pin_current += i_pin.abs();
                                    p_gpio += i_pin * i_pin * r_pull_ohms.max(1.0);
                                }
                                McuGpioDriver::HighZ => {}
                            }
                        }
                    }
                }

                let i_core = if reverse_fault || v_5v_eff < 1.8 {
                    0.0
                } else if in_reset {
                    0.002
                } else {
                    0.015
                };
                let i_on_led = if v_5v_rel > 1.8 {
                    (v_5v_rel - 1.8) * 1e-3
                } else {
                    0.0
                };
                let i_3v3_load = if v_5v_eff >= 2.4 && v_5v_rel <= 6.0 && !reverse_fault {
                    let v_3v3_t = (v_5v_eff - 0.15).clamp(0.0, 3.3);
                    ((v_3v3_t - v_3v3_rel) * 10.0).clamp(0.0, 0.150) + 0.0001
                } else {
                    0.0
                };
                let i_ldo_pass = if v_vin_rel >= 2.2
                    && !reverse_fault
                    && matches!(power_source, UnoPowerSource::VinRegulator | UnoPowerSource::Brownout)
                {
                    let v_ldo_t = (v_vin_rel - 1.1).clamp(0.0, 5.0);
                    if v_ldo_t > v_5v_rel - 0.02 {
                        ((v_ldo_t - v_5v_rel) * 12.5).clamp(0.0, 0.8)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                let i_q_ldo = if v_vin_rel > 1.2 {
                    0.005 * ((v_vin_rel - 1.2).clamp(0.0, 1.0))
                } else {
                    0.0
                };

                let board_current_amps = i_core + i_on_led + i_3v3_load + total_pin_current + i_q_ldo;
                let p_core = v_5v_eff * i_core;
                let p_on_led = v_5v_eff * i_on_led;
                let p_3v3_ldo = (v_5v_eff - v_3v3_rel).max(0.0) * i_3v3_load;
                let p_ldo = (v_vin_rel - v_5v_eff).max(0.0) * (i_ldo_pass + i_q_ldo);
                let p_fault = if reverse_fault {
                    (v_5v_rel.min(0.0).abs() * 0.5)
                        .max(v_vin_rel.min(0.0).abs() * 0.5)
                        .max(v_usb_rel.min(0.0).abs() * 0.5)
                } else if v_5v_rel > 6.2 {
                    (v_5v_rel - 6.2) * 0.1 * v_5v_rel
                } else {
                    0.0
                };
                let p_total = (p_core + p_on_led + p_3v3_ldo + p_gpio + p_ldo + p_fault).max(0.0);
                total_power_watts += p_total;

                uno_telemetry.insert(
                    comp.id,
                    UnoSolveReadback {
                        v_gnd,
                        v_5v,
                        v_3v3,
                        v_vin,
                        v_usb,
                        v_aref,
                        v_reset,
                        in_reset,
                        power_source,
                        usb_polyfuse_tripped,
                        board_current_ma: board_current_amps * 1000.0,
                        l_led_on,
                        pin_voltages,
                    },
                );

                let over_limit = any_pin_over_40ma
                    || total_pin_current > 0.200
                    || usb_polyfuse_tripped
                    || overvoltage_fault
                    || reverse_fault;

                let voltage_drop = if reverse_fault {
                    v_5v_rel.min(v_vin_rel).min(v_usb_rel)
                } else if matches!(power_source, UnoPowerSource::VinRegulator) || v_vin_rel >= 6.6 {
                    v_vin_rel
                } else {
                    v_5v_eff
                };

                ComponentDcReading {
                    voltage_drop,
                    current_amps: board_current_amps,
                    power_watts: p_total,
                    led_brightness: if l_led_on { 1.0 } else { 0.0 },
                    over_current_limit: over_limit,
                    current_limited: usb_polyfuse_tripped,
                    motor_speed: 0.0,
                    motor_rpm: 0.0,
                    logic_high: l_led_on,
                    reg_status: None,
                }
            }
            _ => ComponentDcReading {
                voltage_drop: v1 - v2,
                current_amps: 0.0,
                power_watts: 0.0,
                led_brightness: 0.0,
                over_current_limit: false,
                current_limited: false,
                motor_speed: 0.0,
                motor_rpm: 0.0,
                logic_high: false,
                reg_status: None,
            },
        };
        component_readings.insert(comp.id, reading);
    }

    let multimeter_shunt_current = shunt_branch_idx.map(|idx| ws.x[idx]);

    Ok(DcSolution {
        node_voltages,
        component_readings,
        iterations,
        converged,
        unsupported_components,
        total_power_watts,
        multimeter_shunt_current,
        timer555_next_q,
        uno_telemetry,
    })
}

/// Computes true equivalent resistance between `net_a` and `net_b` using the MNA solver
/// with a 1.0 A test current injection and voltage sources zeroed (internal impedance only).
pub fn measure_equivalent_resistance(
    topology: &TopologyStore,
    netlist: &CompiledNetlist,
    catalog: &ComponentCatalog,
    ws: &mut SolverWorkspace,
    net_a: NetId,
    net_b: NetId,
    last_sol: Option<&DcSolution>,
) -> ResistanceMeasureResult {
    if net_a == net_b {
        return ResistanceMeasureResult::Ohms(0.0);
    }
    let probe_island = netlist.island_id_of(net_a);
    if probe_island.is_none() || probe_island != netlist.island_id_of(net_b) {
        return ResistanceMeasureResult::OpenCircuit;
    }
    if let Some(sol) = last_sol {
        let dv = (sol.net_voltage(net_a) - sol.net_voltage(net_b)).abs();
        if dv > 0.05 {
            return ResistanceMeasureResult::LiveVoltageDetected(dv);
        }
    }

    let mut excluded_refs: HashSet<NetId> = HashSet::new();
    excluded_refs.insert(net_b);
    for isl in &netlist.islands {
        if Some(isl.id) != probe_island {
            excluded_refs.insert(isl.reference_net);
        }
    }

    let mut net_to_var: HashMap<NetId, usize> = HashMap::new();
    let mut non_ref_nets: Vec<NetId> = Vec::new();
    for net in &netlist.nets {
        if !excluded_refs.contains(&net.id) {
            let idx = non_ref_nets.len();
            non_ref_nets.push(net.id);
            net_to_var.insert(net.id, idx);
        }
    }
    let Some(&var_a) = net_to_var.get(&net_a) else {
        return ResistanceMeasureResult::Invalid("Probe node missing");
    };
    let n = non_ref_nets.len();
    ws.prepare(n);

    for i in 0..n {
        ws.add_a(n, i, i, G_MIN_SHUNT);
    }

    for comp in topology.components() {
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        if comp.damaged {
            if def.footprint.pins.len() >= 2 {
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    G_LEAK_DIODE,
                );
            }
            continue;
        }
        match def.electrical.model {
            ElectricalModelKind::Resistor => {
                let tcr = def.datasheet.thermal.and_then(|th| th.tcr_ppm_per_c);
                let r_nom = comp.param("resistance").unwrap_or(1000.0).max(1e-6);
                let r = effective_resistance_at_temp(r_nom, comp.temp_c, tcr);
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r,
                );
            }
            ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => {
                let light = comp.param("illumination").unwrap_or(60.0).clamp(0.0, 100.0);
                let r = 250.0 + (1.0 - light / 100.0).powi(2) * 100_000.0;
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r,
                );
            }
            ElectricalModelKind::Potentiometer => {
                let total = comp.param("resistance").unwrap_or(10_000.0).max(1e-3);
                let ratio = (comp.param("wiper").unwrap_or(50.0) / 100.0).clamp(0.001, 0.999);
                let n1 = net_for(netlist, comp.id, PinId(1));
                let nw = net_for(netlist, comp.id, PinId(2));
                let n3 = net_for(netlist, comp.id, PinId(3));
                stamp_conductance(ws, n, &net_to_var, n1, nw, 1.0 / (total * ratio).max(1e-4));
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    nw,
                    n3,
                    1.0 / (total * (1.0 - ratio)).max(1e-4),
                );
            }
            ElectricalModelKind::Switch { .. } => {
                let closed = comp.param("closed").unwrap_or(0.0) >= 0.5;
                let r = if closed {
                    comp.param("r_on").unwrap_or(0.01).max(1e-6)
                } else {
                    R_SWITCH_OPEN
                };
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r,
                );
            }
            ElectricalModelKind::SpdtSwitch => {
                let to_no = comp.param("position").unwrap_or(0.0) >= 0.5;
                let (r_nc, r_no) = if to_no {
                    (R_SWITCH_OPEN, 0.01)
                } else {
                    (0.01, R_SWITCH_OPEN)
                };
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r_nc,
                );
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(3)),
                    1.0 / r_no,
                );
            }
            ElectricalModelKind::DipSwitch4 => {
                for (key, pa, pb) in [
                    ("sw1", PinId(1), PinId(5)),
                    ("sw2", PinId(2), PinId(6)),
                    ("sw3", PinId(3), PinId(7)),
                    ("sw4", PinId(4), PinId(8)),
                ] {
                    let r = if comp.param(key).unwrap_or(0.0) >= 0.5 {
                        0.01
                    } else {
                        R_SWITCH_OPEN
                    };
                    stamp_conductance(
                        ws,
                        n,
                        &net_to_var,
                        net_for(netlist, comp.id, pa),
                        net_for(netlist, comp.id, pb),
                        1.0 / r,
                    );
                }
            }
            ElectricalModelKind::Inductor => {
                let r = comp.param("r_winding").unwrap_or(0.5).max(1e-4);
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r,
                );
            }
            ElectricalModelKind::DcMotor => {
                let r = comp.param("r_armature").unwrap_or(3.5).max(0.05);
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r,
                );
            }
            ElectricalModelKind::Ammeter => {
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / R_AMMETER_SHUNT,
                );
            }
            ElectricalModelKind::Battery
            | ElectricalModelKind::DcVoltageSource
            | ElectricalModelKind::AcVoltageSource => {
                let r = comp.param("r_internal").unwrap_or(0.5).max(0.05);
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    1.0 / r,
                );
            }
            ElectricalModelKind::BenchPowerSupply => {
                if comp.param("enabled").unwrap_or(1.0) >= 0.5 {
                    let r = comp.param("r_internal").unwrap_or(0.05).max(0.05);
                    stamp_conductance(
                        ws,
                        n,
                        &net_to_var,
                        net_for(netlist, comp.id, PinId(1)),
                        net_for(netlist, comp.id, PinId(2)),
                        1.0 / r,
                    );
                }
            }
            ElectricalModelKind::Diode
            | ElectricalModelKind::SchottkyDiode
            | ElectricalModelKind::ZenerDiode
            | ElectricalModelKind::Led(_) => {
                stamp_conductance(
                    ws,
                    n,
                    &net_to_var,
                    net_for(netlist, comp.id, PinId(1)),
                    net_for(netlist, comp.id, PinId(2)),
                    G_LEAK_DIODE,
                );
            }
            ElectricalModelKind::VoltageRegulator(model) => {
                let (n_in, n_ref, n_out) = regulator_pin_nets(netlist, comp.id, model);
                stamp_conductance(ws, n, &net_to_var, n_in, n_ref, G_LEAK_DIODE);
                stamp_conductance(ws, n, &net_to_var, n_out, n_ref, G_LEAK_DIODE);
                stamp_conductance(ws, n, &net_to_var, n_in, n_out, G_LEAK_DIODE);
            }
            ElectricalModelKind::SwitchingRegulator(_) => {
                let n_vin = net_for(netlist, comp.id, PinId(1));
                let n_sw = net_for(netlist, comp.id, PinId(2));
                let n_gnd = net_for(netlist, comp.id, PinId(3));
                let n_fb = net_for(netlist, comp.id, PinId(4));
                let n_onoff = net_for(netlist, comp.id, PinId(5));
                stamp_conductance(ws, n, &net_to_var, n_vin, n_gnd, G_LEAK_DIODE);
                stamp_conductance(ws, n, &net_to_var, n_sw, n_gnd, G_LEAK_DIODE);
                stamp_conductance(ws, n, &net_to_var, n_fb, n_gnd, G_LEAK_DIODE);
                stamp_conductance(ws, n, &net_to_var, n_onoff, n_gnd, G_LEAK_DIODE);
            }
            ElectricalModelKind::ArduinoUnoR3 => {
                let n_gnd1 = net_for(netlist, comp.id, PinId(20));
                let n_gnd2 = net_for(netlist, comp.id, PinId(15));
                let n_gnd3 = net_for(netlist, comp.id, PinId(21));
                let n_gnd = n_gnd1.or(n_gnd2).or(n_gnd3);
                if n_gnd != n_gnd2 {
                    stamp_conductance(ws, n, &net_to_var, n_gnd, n_gnd2, 100.0);
                }
                if n_gnd != n_gnd3 {
                    stamp_conductance(ws, n, &net_to_var, n_gnd, n_gnd3, 100.0);
                }
                let n_5v = net_for(netlist, comp.id, PinId(19));
                let n_reset = net_for(netlist, comp.id, PinId(17));
                stamp_conductance(ws, n, &net_to_var, n_reset, n_5v, 1e-4);
                stamp_conductance(ws, n, &net_to_var, net_for(netlist, comp.id, PinId(14)), n_gnd, 1e-3);
                stamp_conductance(ws, n, &net_to_var, net_for(netlist, comp.id, PinId(22)), n_gnd, 5e-5);
                for pin in [PinId(16), PinId(18), PinId(19), PinId(29)] {
                    stamp_conductance(ws, n, &net_to_var, net_for(netlist, comp.id, pin), n_gnd, 1e-5);
                }
                for idx in 0..UNO_DIGITAL_PIN_COUNT {
                    stamp_conductance(
                        ws,
                        n,
                        &net_to_var,
                        net_for(netlist, comp.id, uno_pin_id(idx)),
                        n_gnd,
                        G_LEAK_DIODE,
                    );
                }
            }
            _ => {}
        }
    }

    // Inject 1.0 A test current into net_a (reference net_b = 0 V)
    ws.add_z(var_a, 1.0);
    if solve_linear_system(n, ws).is_err() {
        return ResistanceMeasureResult::Invalid("Solver failed");
    }
    let r_eq = ws.x[var_a];
    if !r_eq.is_finite() || r_eq > 5e7 {
        ResistanceMeasureResult::OpenCircuit
    } else {
        ResistanceMeasureResult::Ohms(r_eq.max(0.0))
    }
}

fn eval_gate_logic(kind: GateKind, a: bool, b: bool) -> bool {
    match kind {
        GateKind::Not => !a,
        GateKind::And => a && b,
        GateKind::Or => a || b,
        GateKind::Nand => !(a && b),
        GateKind::Nor => !(a || b),
        GateKind::Xor => a ^ b,
        GateKind::DFlipFlop => a,
    }
}

fn eval_555_latch(
    q_prev: bool,
    v_gnd: f64,
    v_ctrl: f64,
    v_trig: f64,
    v_thresh: f64,
    v_rst: f64,
) -> bool {
    if v_rst < v_gnd + 0.7 {
        return false;
    }
    let upper = v_ctrl;
    let lower = v_gnd + 0.5 * (v_ctrl - v_gnd);
    if v_trig < lower {
        true
    } else if v_thresh > upper {
        false
    } else {
        q_prev
    }
}

/// Returns true thermal heat dissipation P_diss in watts for each electrical component.
pub fn component_dissipated_power_watts(
    comp: &ComponentInstance,
    def: &ComponentDef,
    reading: &ComponentDcReading,
) -> f64 {
    if comp.damaged {
        return 0.0;
    }
    match def.electrical.model {
        ElectricalModelKind::DcMotor => {
            let r_arm = comp.param("r_armature").unwrap_or(3.5).max(0.05);
            (reading.current_amps * reading.current_amps * r_arm).max(0.0)
        }
        ElectricalModelKind::Battery => {
            let r_int = comp.param("r_internal").unwrap_or(1.5).max(0.0);
            (reading.current_amps * reading.current_amps * r_int).max(0.0)
        }
        ElectricalModelKind::DcVoltageSource
        | ElectricalModelKind::BenchPowerSupply
        | ElectricalModelKind::AcVoltageSource => {
            let r_int = comp.param("r_internal").unwrap_or(0.05).max(0.0);
            (reading.current_amps * reading.current_amps * r_int).max(0.0)
        }
        _ => reading.power_watts.max(0.0),
    }
}

fn diode_model_params(
    v_fwd_nom: f64,
    i_nom: f64,
    r_series: f64,
    v_thermal: f64,
) -> (f64, f64, f64) {
    let n_ideality = (v_fwd_nom / 0.7).clamp(1.0, 4.5);
    let nv_t = n_ideality * v_thermal.max(1e-4);
    let i_sat = i_nom / ((v_fwd_nom / nv_t).exp() - 1.0).max(1e-12);
    let g_max = 1.0 / r_series.max(0.01);
    let v_knee_nat = nv_t * (g_max * nv_t / i_sat.max(1e-30)).max(1.0).ln();
    let v_knee = v_knee_nat.clamp(v_fwd_nom + 2.0 * nv_t, v_fwd_nom + 0.5);
    (nv_t, i_sat, v_knee)
}

fn eval_diode_current(
    vd: f64,
    v_fwd_nom: f64,
    i_nom: f64,
    r_series: f64,
    v_zener: Option<f64>,
    v_thermal: f64,
) -> f64 {
    let (nv_t, i_sat, v_knee) = diode_model_params(v_fwd_nom, i_nom, r_series, v_thermal);

    let i_fwd = if vd <= v_knee {
        let e = (vd / nv_t).clamp(-45.0, 45.0).exp();
        i_sat * (e - 1.0)
    } else {
        let e_k = (v_knee / nv_t).clamp(-45.0, 45.0).exp();
        let i_base = i_sat * (e_k - 1.0);
        let g_knee = (i_sat / nv_t) * e_k;
        i_base + g_knee * (vd - v_knee)
    };

    let mut i_total = i_fwd + G_LEAK_DIODE * vd;

    if let Some(vz) = v_zener {
        if vd < -vz {
            let v_rev = -vd - vz;
            i_total -= v_rev / r_series;
        }
    }
    i_total
}

fn linearize_diode(
    vd: f64,
    v_fwd_nom: f64,
    i_nom: f64,
    r_series: f64,
    v_zener: Option<f64>,
    v_thermal: f64,
) -> (f64, f64) {
    let (nv_t, i_sat, v_knee) = diode_model_params(v_fwd_nom, i_nom, r_series, v_thermal);

    let (i_fwd, g_fwd) = if vd <= v_knee {
        let e = (vd / nv_t).clamp(-45.0, 45.0).exp();
        (i_sat * (e - 1.0), (i_sat / nv_t) * e)
    } else {
        let e_k = (v_knee / nv_t).clamp(-45.0, 45.0).exp();
        let i_base = i_sat * (e_k - 1.0);
        let g_knee = (i_sat / nv_t) * e_k;
        (i_base + g_knee * (vd - v_knee), g_knee)
    };

    let mut i_val = i_fwd + G_LEAK_DIODE * vd;
    let mut g_eq = g_fwd + G_LEAK_DIODE;
    if let Some(vz) = v_zener {
        if vd < -vz {
            let v_rev = -vd - vz;
            i_val -= v_rev / r_series;
            g_eq += 1.0 / r_series;
        }
    }

    g_eq = g_eq.max(G_LEAK_DIODE);
    let i_eq = g_eq * vd - i_val;
    (g_eq, i_eq)
}

fn pnjlim(v_new: f64, v_old: f64, v_te: f64) -> f64 {
    let v_crit = v_te * 10.0;
    if v_new > v_crit && (v_new - v_old).abs() > 2.0 * v_te {
        if v_old > 0.0 {
            let arg = 1.0 + (v_new - v_old) / v_te;
            if arg > 0.0 {
                v_old + v_te * arg.ln()
            } else {
                (0.5 * (v_old + v_new)).max(v_crit)
            }
        } else {
            v_te * (v_new / v_te).max(1.0).ln()
        }
    } else if v_old > v_crit && v_new < -0.5 {
        (v_old - 0.5).max(-0.5)
    } else if v_new < -100.0 && (v_new - v_old).abs() > 2.0 {
        v_old - 2.0
    } else {
        v_new
    }
}

fn net_for(netlist: &CompiledNetlist, comp: ComponentId, pin: PinId) -> Option<NetId> {
    netlist.net_of(TerminalRef::new(comp, pin))
}

fn local_ref_net(
    netlist: &CompiledNetlist,
    preferred: Option<NetId>,
    fallback: Option<NetId>,
) -> Option<NetId> {
    preferred
        .or(fallback)
        .and_then(|nid| netlist.reference_net_for(nid))
        .or(netlist.ground_net)
}

fn voltage_of(net: Option<NetId>, net_to_var: &HashMap<NetId, usize>, x: &[f64]) -> f64 {
    net.and_then(|id| net_to_var.get(&id).copied())
        .and_then(|idx| x.get(idx).copied())
        .unwrap_or(0.0)
}

fn stamp_conductance(
    ws: &mut SolverWorkspace,
    n: usize,
    net_to_var: &HashMap<NetId, usize>,
    net_a: Option<NetId>,
    net_b: Option<NetId>,
    g: f64,
) {
    let va = net_a.and_then(|id| net_to_var.get(&id).copied());
    let vb = net_b.and_then(|id| net_to_var.get(&id).copied());
    if let Some(ia) = va {
        ws.add_a(n, ia, ia, g);
    }
    if let Some(ib) = vb {
        ws.add_a(n, ib, ib, g);
    }
    if let (Some(ia), Some(ib)) = (va, vb) {
        ws.add_a(n, ia, ib, -g);
        ws.add_a(n, ib, ia, -g);
    }
}

/// Stamps VCCS `I = g_m * (V(ctrl_p) - V(ctrl_n))` flowing from `out_p` to `out_n`.
#[allow(clippy::too_many_arguments)]
fn stamp_vccs(
    ws: &mut SolverWorkspace,
    n: usize,
    net_to_var: &HashMap<NetId, usize>,
    out_p: Option<NetId>,
    out_n: Option<NetId>,
    ctrl_p: Option<NetId>,
    ctrl_n: Option<NetId>,
    g_m: f64,
) {
    let op = out_p.and_then(|id| net_to_var.get(&id).copied());
    let on = out_n.and_then(|id| net_to_var.get(&id).copied());
    let cp = ctrl_p.and_then(|id| net_to_var.get(&id).copied());
    let cn = ctrl_n.and_then(|id| net_to_var.get(&id).copied());
    if let Some(iop) = op {
        if let Some(icp) = cp {
            ws.add_a(n, iop, icp, g_m);
        }
        if let Some(icn) = cn {
            ws.add_a(n, iop, icn, -g_m);
        }
    }
    if let Some(ion) = on {
        if let Some(icp) = cp {
            ws.add_a(n, ion, icp, -g_m);
        }
        if let Some(icn) = cn {
            ws.add_a(n, ion, icn, g_m);
        }
    }
}

fn stamp_current_source(
    ws: &mut SolverWorkspace,
    net_to_var: &HashMap<NetId, usize>,
    net_a: Option<NetId>,
    net_b: Option<NetId>,
    i_eq: f64,
) {
    if let Some(ia) = net_a.and_then(|id| net_to_var.get(&id).copied()) {
        ws.add_z(ia, i_eq);
    }
    if let Some(ib) = net_b.and_then(|id| net_to_var.get(&id).copied()) {
        ws.add_z(ib, -i_eq);
    }
}

#[allow(clippy::too_many_arguments)]
fn stamp_voltage_branch(
    ws: &mut SolverWorkspace,
    n: usize,
    net_to_var: &HashMap<NetId, usize>,
    net_pos: Option<NetId>,
    net_neg: Option<NetId>,
    b_idx: usize,
    r_series: f64,
    v_oc: f64,
) {
    let vp = net_pos.and_then(|id| net_to_var.get(&id).copied());
    let vn = net_neg.and_then(|id| net_to_var.get(&id).copied());

    if let Some(ip) = vp {
        ws.add_a(n, ip, b_idx, 1.0);
        ws.add_a(n, b_idx, ip, 1.0);
    }
    if let Some(in_idx) = vn {
        ws.add_a(n, in_idx, b_idx, -1.0);
        ws.add_a(n, b_idx, in_idx, -1.0);
    }
    if r_series > 0.0 {
        ws.add_a(n, b_idx, b_idx, -r_series);
    }
    ws.add_z(b_idx, v_oc);
}

#[allow(clippy::too_many_arguments)]
fn stamp_current_limited_branch(
    ws: &mut SolverWorkspace,
    n: usize,
    net_to_var: &HashMap<NetId, usize>,
    net_pos: Option<NetId>,
    net_neg: Option<NetId>,
    b_idx: usize,
    i_limit: f64,
) {
    let vp = net_pos.and_then(|id| net_to_var.get(&id).copied());
    let vn = net_neg.and_then(|id| net_to_var.get(&id).copied());

    if let Some(ip) = vp {
        ws.add_a(n, ip, b_idx, 1.0);
    }
    if let Some(in_idx) = vn {
        ws.add_a(n, in_idx, b_idx, -1.0);
    }
    // Enforce -x[b_idx] = i_limit (delivered current clamped to i_limit)
    ws.add_a(n, b_idx, b_idx, -1.0);
    ws.add_z(b_idx, i_limit);
    // Tiny parallel conductance keeps output non-singular if disconnected mid-pass
    stamp_conductance(ws, n, net_to_var, net_pos, net_neg, 1e-9);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegPassBranch {
    Off,
    Regulating,
    Dropout,
    CurrentLimit,
    Cutoff,
    MinLoadBias,
}

#[derive(Debug, Clone, Copy)]
struct RegPassEval {
    i_pass: f64,
    g_in: f64,
    g_ref: f64,
    g_out: f64,
    i_q_active: f64,
    branch: RegPassBranch,
}

#[derive(Debug, Clone, Copy)]
struct RegulatorCapAnalysis {
    total_c_f: f64,
    eff_esr_ohms: Option<f64>,
    stable: bool,
    issue: Option<&'static str>,
}

fn regulator_pin_nets(
    netlist: &CompiledNetlist,
    comp_id: ComponentId,
    model: LinearRegulatorModel,
) -> (Option<NetId>, Option<NetId>, Option<NetId>) {
    match model {
        LinearRegulatorModel::Lm7805 => (
            net_for(netlist, comp_id, PinId(1)), // IN
            net_for(netlist, comp_id, PinId(2)), // GND (REF)
            net_for(netlist, comp_id, PinId(3)), // OUT
        ),
        LinearRegulatorModel::Lm317 | LinearRegulatorModel::Ams1117_3v3 => (
            net_for(netlist, comp_id, PinId(3)), // IN
            net_for(netlist, comp_id, PinId(1)), // ADJ / GND (REF)
            net_for(netlist, comp_id, PinId(2)), // OUT
        ),
    }
}

fn evaluate_regulator_output_cap(
    topology: &TopologyStore,
    netlist: &CompiledNetlist,
    catalog: &ComponentCatalog,
    reg_id: ComponentId,
    model: LinearRegulatorModel,
    profile: RegulatorSolverProfile,
    ground_net: NetId,
) -> RegulatorCapAnalysis {
    let (_n_in, n_ref, n_out) = regulator_pin_nets(netlist, reg_id, model);
    let Some(out_net) = n_out else {
        return RegulatorCapAnalysis {
            total_c_f: 0.0,
            eff_esr_ohms: None,
            stable: !profile.out_cap_mandatory,
            issue: if profile.out_cap_mandatory {
                Some("OUT pin unconnected")
            } else {
                None
            },
        };
    };
    let target_ref = if profile.is_adjustable {
        ground_net
    } else {
        n_ref.unwrap_or(ground_net)
    };

    const W_LOOP: f64 = 2.0 * std::f64::consts::PI * 50_000.0;
    let mut total_c = 0.0_f64;
    let mut y_re = 0.0_f64;
    let mut y_im = 0.0_f64;

    for cap in topology.components() {
        if cap.damaged {
            continue;
        }
        let Some(def) = catalog.by_id(cap.def_id) else {
            continue;
        };
        if !matches!(def.electrical.model, ElectricalModelKind::Capacitor { .. }) {
            continue;
        }
        let pa = net_for(netlist, cap.id, PinId(1));
        let pb = net_for(netlist, cap.id, PinId(2));
        let matches_rail = match (pa, pb) {
            (Some(a), Some(b)) => {
                (a == out_net && (b == target_ref || (profile.is_adjustable && Some(b) == n_ref)))
                    || (b == out_net
                        && (a == target_ref || (profile.is_adjustable && Some(a) == n_ref)))
            }
            _ => false,
        };
        if !matches_rail {
            continue;
        }
        let c_default = def
            .electrical
            .params
            .iter()
            .find(|p| p.key == "capacitance")
            .map_or(100e-6, |p| p.default_value);
        let esr_default = def
            .electrical
            .params
            .iter()
            .find(|p| p.key == "esr")
            .map_or(0.0, |p| p.default_value);
        let c_val = cap
            .param("capacitance")
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(c_default)
            .max(1e-12);
        let esr_nom = cap
            .param("esr")
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(esr_default)
            .max(0.0);
        let esr_eff = effective_capacitor_esr_at_temp(
            def.datasheet.identity.part_number,
            esr_nom,
            cap.temp_c,
        );

        total_c += c_val;
        let x_c = 1.0 / (W_LOOP * c_val);
        let denom = (esr_eff * esr_eff + x_c * x_c).max(1e-12);
        y_re += esr_eff / denom;
        y_im += x_c / denom;
    }

    if total_c <= 0.0 {
        return RegulatorCapAnalysis {
            total_c_f: 0.0,
            eff_esr_ohms: None,
            stable: !profile.out_cap_mandatory,
            issue: if profile.out_cap_mandatory {
                Some("Missing >=22uF Cout (ESR 0.1..22 Ohm)")
            } else {
                None
            },
        };
    }

    let y_mag2 = (y_re * y_re + y_im * y_im).max(1e-18);
    let eff_esr = y_re / y_mag2;

    if !profile.out_cap_mandatory {
        return RegulatorCapAnalysis {
            total_c_f: total_c,
            eff_esr_ohms: Some(eff_esr),
            stable: true,
            issue: None,
        };
    }

    if total_c + 1e-12 < profile.min_out_cap_f {
        return RegulatorCapAnalysis {
            total_c_f: total_c,
            eff_esr_ohms: Some(eff_esr),
            stable: false,
            issue: Some("Cout < 22uF minimum (LDO unstable)"),
        };
    }
    if eff_esr + 1e-6 < profile.min_out_cap_esr_ohms {
        return RegulatorCapAnalysis {
            total_c_f: total_c,
            eff_esr_ohms: Some(eff_esr),
            stable: false,
            issue: Some("Cout ESR < 0.10 Ohm (oscillation risk)"),
        };
    }
    if let Some(max_esr) = profile.max_out_cap_esr_ohms {
        if eff_esr > max_esr + 1e-6 {
            return RegulatorCapAnalysis {
                total_c_f: total_c,
                eff_esr_ohms: Some(eff_esr),
                stable: false,
                issue: Some("Cout ESR > 22 Ohm (oscillation risk)"),
            };
        }
    }

    RegulatorCapAnalysis {
        total_c_f: total_c,
        eff_esr_ohms: Some(eff_esr),
        stable: true,
        issue: None,
    }
}

fn eval_regulator_pass(
    profile: RegulatorSolverProfile,
    v_in: f64,
    v_ref: f64,
    v_out: f64,
    v_osc: f64,
    thermal_shutdown: bool,
) -> RegPassEval {
    let v_sup = v_in - v_ref;
    if thermal_shutdown || v_sup < 0.8 {
        return RegPassEval {
            i_pass: 0.0,
            g_in: 0.0,
            g_ref: 0.0,
            g_out: 0.0,
            i_q_active: if v_sup >= 0.8 { 50e-6 } else { 0.0 },
            branch: RegPassBranch::Off,
        };
    }

    let iq_ramp = ((v_sup - 0.8) / 1.0).clamp(0.0, 1.0);
    let i_q_active = profile.i_q_amps * iq_ramp;

    let v_line_ref = match profile.model {
        LinearRegulatorModel::Lm7805 => 10.0,
        LinearRegulatorModel::Lm317 => v_out + 5.0,
        LinearRegulatorModel::Ams1117_3v3 => 5.0,
    };
    let dv_line = (v_in - v_line_ref).clamp(-10.0, 30.0);
    let line_shift = (dv_line * profile.line_reg_v_per_v).clamp(-0.02, 0.02);
    let v_reg_eff = (profile.v_reg_nom + line_shift + v_osc).max(0.25);

    let dv_io = (v_in - v_out).max(0.0);
    let i_limit_eff = if dv_io <= profile.v_diff_soa_knee {
        profile.i_out_max_amps
    } else {
        let span = (profile.v_in_abs_max - profile.v_diff_soa_knee).max(1.0);
        let frac = ((dv_io - profile.v_diff_soa_knee) / span).clamp(0.0, 1.0);
        profile.i_out_max_amps - frac * (profile.i_out_max_amps - profile.i_out_soa_high_v_amps)
    };

    let g_out = 1.0 / profile.r_out_ohms.max(1e-4);
    let g_do = 1.0 / 0.15;
    let g_cc = 1e-3;

    let i_reg = g_out * (v_ref + v_reg_eff - v_out);
    let i_do = g_do * (v_in - profile.v_dropout_typ - v_out);
    let i_cc = i_limit_eff + g_cc * (v_ref + v_reg_eff - v_out);

    let i_bias_floor = if profile.i_load_min_amps > 0.0 {
        let bias_ramp = ((dv_io - 0.5) / 1.0).clamp(0.0, 1.0);
        profile.i_load_min_amps * bias_ramp
    } else {
        0.0
    };

    // Unilateral CV/CC output clamped below at i_bias_floor, capped by dropout saturation i_do.
    let (core_i, core_g_ref, core_g_out, core_branch) = if i_cc <= i_reg {
        if i_cc >= i_bias_floor {
            (i_cc, g_cc, -g_cc, RegPassBranch::CurrentLimit)
        } else {
            (
                i_bias_floor,
                0.0,
                0.0,
                if i_bias_floor > 0.0 {
                    RegPassBranch::MinLoadBias
                } else {
                    RegPassBranch::Cutoff
                },
            )
        }
    } else if i_reg >= i_bias_floor - 1e-8 {
        (i_reg.max(i_bias_floor), g_out, -g_out, RegPassBranch::Regulating)
    } else {
        (
            i_bias_floor,
            0.0,
            0.0,
            if i_bias_floor > 0.0 {
                RegPassBranch::MinLoadBias
            } else {
                RegPassBranch::Cutoff
            },
        )
    };

    if i_do < core_i {
        if i_do >= 0.0 {
            RegPassEval {
                i_pass: i_do,
                g_in: g_do,
                g_ref: 0.0,
                g_out: -g_do,
                i_q_active,
                branch: RegPassBranch::Dropout,
            }
        } else {
            RegPassEval {
                i_pass: 0.0,
                g_in: 0.0,
                g_ref: 0.0,
                g_out: 0.0,
                i_q_active,
                branch: RegPassBranch::Cutoff,
            }
        }
    } else {
        RegPassEval {
            i_pass: core_i,
            g_in: 0.0,
            g_ref: core_g_ref,
            g_out: core_g_out,
            i_q_active,
            branch: core_branch,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BuckIterState {
    v_in: f64,
    v_sw: f64,
    v_gnd: f64,
    v_fb: f64,
    v_onoff: f64,
    v_out: f64,
    i_l: f64,
    v_sw_base: f64,
}

#[derive(Debug, Clone, Copy)]
struct BuckExternalStage {
    has_inductor: bool,
    ind_comp_id: Option<ComponentId>,
    n_vout: Option<NetId>,
    ind_sign_sw_to_out: f64,
    inductance_h: f64,
    has_freewheel_diode: bool,
    diode_vf: f64,
    diode_rs: f64,
    out_cap_f: f64,
    out_cap_esr_ohms: Option<f64>,
    has_out_cap: bool,
    cap_issue: Option<&'static str>,
}

fn analyze_buck_external_stage(
    topology: &TopologyStore,
    netlist: &CompiledNetlist,
    catalog: &ComponentCatalog,
    reg_id: ComponentId,
) -> BuckExternalStage {
    let n_sw = net_for(netlist, reg_id, PinId(2));
    let n_gnd = net_for(netlist, reg_id, PinId(3));

    let mut ind_comp_id = None;
    let mut n_vout = None;
    let mut ind_sign_sw_to_out = 1.0;
    let mut inductance_h = 33e-6;

    if let Some(sw_net) = n_sw {
        for comp in topology.components() {
            if comp.damaged {
                continue;
            }
            let Some(def) = catalog.by_id(comp.def_id) else {
                continue;
            };
            if !matches!(def.electrical.model, ElectricalModelKind::Inductor) {
                continue;
            }
            let p1 = net_for(netlist, comp.id, PinId(1));
            let p2 = net_for(netlist, comp.id, PinId(2));
            if p1 == Some(sw_net) && p2.is_some() && p2 != Some(sw_net) {
                ind_comp_id = Some(comp.id);
                n_vout = p2;
                ind_sign_sw_to_out = 1.0;
                inductance_h = comp.param("inductance").unwrap_or(10e-3).max(1e-9);
                break;
            } else if p2 == Some(sw_net) && p1.is_some() && p1 != Some(sw_net) {
                ind_comp_id = Some(comp.id);
                n_vout = p1;
                ind_sign_sw_to_out = -1.0;
                inductance_h = comp.param("inductance").unwrap_or(10e-3).max(1e-9);
                break;
            }
        }
    }

    let mut has_freewheel_diode = false;
    let mut diode_vf = 0.45;
    let mut diode_rs = 0.04;
    if let (Some(sw_net), Some(gnd_net)) = (n_sw, n_gnd) {
        for comp in topology.components() {
            if comp.damaged {
                continue;
            }
            let Some(def) = catalog.by_id(comp.def_id) else {
                continue;
            };
            let is_schottky = matches!(def.electrical.model, ElectricalModelKind::SchottkyDiode);
            if !is_schottky && !matches!(def.electrical.model, ElectricalModelKind::Diode) {
                continue;
            }
            let p1 = net_for(netlist, comp.id, PinId(1)); // Anode
            let p2 = net_for(netlist, comp.id, PinId(2)); // Cathode
            if p1 == Some(gnd_net) && p2 == Some(sw_net) {
                has_freewheel_diode = true;
                let vf_nom = comp.param("v_fwd").unwrap_or(if is_schottky { 0.45 } else { 0.7 });
                let vf_tc = def.datasheet.thermal.and_then(|th| th.vf_tempco_v_per_c);
                diode_vf = effective_vf_at_temp(vf_nom, comp.temp_c, vf_tc);
                diode_rs = comp
                    .param("r_series")
                    .unwrap_or(if is_schottky { 0.04 } else { 0.25 })
                    .max(0.005);
                break;
            }
        }
    }

    // Analyze output capacitor bank across n_vout and n_gnd (or island ref).
    let target_ref = n_gnd.or_else(|| local_ref_net(netlist, n_vout, n_gnd));
    let mut total_c = 0.0_f64;
    let mut y_re = 0.0_f64;
    let mut y_im = 0.0_f64;
    let w_sw = 2.0 * std::f64::consts::PI * 150_000.0;

    if let (Some(out_net), Some(ref_net)) = (n_vout, target_ref) {
        for cap in topology.components() {
            if cap.damaged {
                continue;
            }
            let Some(def) = catalog.by_id(cap.def_id) else {
                continue;
            };
            if !matches!(def.electrical.model, ElectricalModelKind::Capacitor { .. }) {
                continue;
            }
            let pa = net_for(netlist, cap.id, PinId(1));
            let pb = net_for(netlist, cap.id, PinId(2));
            let ok = matches!((pa, pb), (Some(a), Some(b)) if (a == out_net && b == ref_net) || (b == out_net && a == ref_net));
            if !ok {
                continue;
            }
            let c_val = cap
                .param("capacitance")
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(100e-6)
                .max(1e-12);
            let esr_nom = cap
                .param("esr")
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.13)
                .max(0.0);
            let esr_eff = effective_capacitor_esr_at_temp(
                def.datasheet.identity.part_number,
                esr_nom,
                cap.temp_c,
            );
            total_c += c_val;
            let x_c = 1.0 / (w_sw * c_val);
            let denom = (esr_eff * esr_eff + x_c * x_c).max(1e-12);
            y_re += esr_eff / denom;
            y_im += x_c / denom;
        }
    }

    let eff_esr = if total_c > 0.0 {
        let y2 = (y_re * y_re + y_im * y_im).max(1e-18);
        Some(y_re / y2)
    } else {
        None
    };

    let cap_issue = if ind_comp_id.is_some() && total_c <= 0.0 {
        Some("Missing Cout on Vout (high ripple)")
    } else {
        None
    };

    BuckExternalStage {
        has_inductor: ind_comp_id.is_some(),
        ind_comp_id,
        n_vout,
        ind_sign_sw_to_out,
        inductance_h,
        has_freewheel_diode,
        diode_vf,
        diode_rs,
        out_cap_f: total_c,
        out_cap_esr_ohms: eff_esr,
        has_out_cap: total_c > 0.0,
        cap_issue,
    }
}

struct BuckEvalResult {
    f_sw_hz: f64,
    d_eff: f64,
    d_actual: f64,
    delta_i_l: f64,
    i_l_pos: f64,
    i_l_limit: f64,
    v_sw_min: f64,
    v_sw_max: f64,
    v_sw_cmd: f64,
    is_dcm: bool,
    in_dropout: bool,
    current_limited: bool,
}

fn eval_lm2596_buck(
    profile: BuckSolverProfile,
    stage: &BuckExternalStage,
    state: &BuckIterState,
) -> BuckEvalResult {
    let v_sup = (state.v_in - state.v_gnd).max(0.0);
    let v_fb_rel = state.v_fb - state.v_gnd;
    let v_out_rel = (state.v_out - state.v_gnd).max(0.0);
    let i_l_pos = state.i_l.max(0.0);

    let v_sat = profile.v_sat_knee_v + profile.r_sw_on_ohms * i_l_pos;
    let v_d = stage.diode_vf + stage.diode_rs * i_l_pos;
    let v_in_avail = (v_sup - v_sat).max(0.1);

    let f_sw_hz = if v_fb_rel < 0.45 {
        profile.f_sw_foldback_hz
    } else if v_fb_rel < 0.70 {
        let t = (v_fb_rel - 0.45) / 0.25;
        profile.f_sw_foldback_hz + t * (profile.f_sw_nom_hz - profile.f_sw_foldback_hz)
    } else {
        profile.f_sw_nom_hz
    };

    let d_est = ((v_out_rel + v_d) / (v_in_avail + v_d)).clamp(0.0, profile.d_max);
    let delta_i_l = ((v_out_rel + v_d) * (1.0 - d_est)) / (f_sw_hz * stage.inductance_h.max(1e-9));
    let i_l_limit = (profile.i_switch_peak_limit_amps - 0.5 * delta_i_l).clamp(0.5, profile.i_switch_peak_limit_amps);

    let v_sw_max = profile.d_max * v_in_avail - (1.0 - profile.d_max) * v_d;
    let v_sw_min = -v_d;
    let v_sw_cmd = state.v_sw_base + 400.0 * (profile.v_fb_ref_typ - v_fb_rel);

    let current_limited = state.i_l >= i_l_limit - 5e-3;
    let in_dropout = !current_limited && v_sw_cmd > v_sw_max - 1e-3;
    let v_sw_rel = (state.v_sw - state.v_gnd).clamp(v_sw_min, v_sw_max.max(v_sw_min));
    let d_eff = ((v_sw_rel + v_d) / (v_in_avail + v_d)).clamp(0.0, profile.d_max);

    let is_dcm = i_pos_is_dcm(i_l_pos, delta_i_l);
    let d_actual = if is_dcm && v_in_avail > v_out_rel + 0.05 {
        let num = 2.0 * stage.inductance_h * f_sw_hz * i_l_pos * (v_out_rel + v_d);
        let den = ((v_in_avail - v_out_rel) * (v_in_avail + v_d)).max(1e-3);
        (num / den).sqrt().clamp(0.0, d_eff)
    } else {
        d_eff
    };

    BuckEvalResult {
        f_sw_hz,
        d_eff,
        d_actual,
        delta_i_l,
        i_l_pos,
        i_l_limit,
        v_sw_min,
        v_sw_max: v_sw_max.max(v_sw_min),
        v_sw_cmd,
        is_dcm,
        in_dropout,
        current_limited,
    }
}

fn i_pos_is_dcm(i_l_pos: f64, delta_i_l: f64) -> bool {
    i_l_pos < 0.5 * delta_i_l
}



