use std::collections::{HashMap, VecDeque};

use crate::core::catalog::ComponentCatalog;
use crate::core::datasheet::{
    buck_solver_profile, effective_capacitor_esr_at_temp, regulator_solver_profile,
    step_lumped_thermal_c,
};
use crate::core::electrical::{
    component_ratings, compute_component_stress_thermal, effective_thermal_ratings,
    ElectricalModelKind,
};
use crate::core::netlist::{CompiledNetlist, NetId};
use crate::core::topology::{ComponentId, TopologyStore};
use crate::sim::avr::{UnoPowerSource, UnoR3Runtime};
use crate::sim::dc::{
    component_dissipated_power_watts, solve_mna_nonlinear, DcSolution, ReactiveHistory,
    TransientCapStamp, TransientIndStamp,
};
use crate::sim::linear::SimError;
use crate::sim::probes::OscilloscopeBuffer;
use crate::sim::workspace::SolverWorkspace;

#[derive(Debug, Default)]
pub struct TransientEngine {
    pub time_sec: f64,
    pub cap_prev_v: HashMap<ComponentId, f64>,
    pub ind_prev_i: HashMap<ComponentId, f64>,
    pub timer555_q: HashMap<ComponentId, bool>,
    pub motor_bemf: HashMap<ComponentId, f64>,
    pub reg_thermal_shutdown: HashMap<ComponentId, bool>,
    pub uno_runtimes: HashMap<ComponentId, UnoR3Runtime>,
    pub dmm_ac_samples: VecDeque<(f64, f64)>,
    pub scope: OscilloscopeBuffer,
    pub last_solution: Option<DcSolution>,
}

impl TransientEngine {
    pub fn new() -> Self {
        Self {
            time_sec: 0.0,
            cap_prev_v: HashMap::new(),
            ind_prev_i: HashMap::new(),
            timer555_q: HashMap::new(),
            motor_bemf: HashMap::new(),
            reg_thermal_shutdown: HashMap::new(),
            uno_runtimes: HashMap::new(),
            dmm_ac_samples: VecDeque::with_capacity(256),
            scope: OscilloscopeBuffer::default(),
            last_solution: None,
        }
    }

    pub fn clear_all_mcus(&mut self) {
        self.uno_runtimes.clear();
    }

    pub fn reset(&mut self) {
        self.time_sec = 0.0;
        self.cap_prev_v.clear();
        self.ind_prev_i.clear();
        self.timer555_q.clear();
        self.motor_bemf.clear();
        self.reg_thermal_shutdown.clear();
        for rt in self.uno_runtimes.values_mut() {
            rt.cpu.reset();
            rt.serial_console.clear();
            rt.in_hardware_reset = true;
            rt.vcc_volts = 0.0;
            rt.v_3v3_volts = 0.0;
            rt.v_in_volts = 0.0;
            rt.v_usb_volts = 0.0;
            rt.power_source = UnoPowerSource::Unpowered;
            rt.usb_polyfuse_tripped = false;
            rt.board_current_ma = 0.0;
            rt.l_led_on = false;
            rt.total_pin_current_ma = 0.0;
        }
        self.dmm_ac_samples.clear();
        self.scope.clear();
        self.last_solution = None;
    }

    pub fn clear_dmm_ac_samples(&mut self) {
        self.dmm_ac_samples.clear();
    }

    pub fn push_dmm_ac_sample(&mut self, t_sec: f64, v_inst: f64) {
        while self.dmm_ac_samples.len() >= 180 {
            self.dmm_ac_samples.pop_front();
        }
        self.dmm_ac_samples.push_back((t_sec, v_inst));
    }

    /// True-RMS value across the buffered multimeter voltage samples.
    pub fn dmm_ac_rms(&self) -> Option<f64> {
        if self.dmm_ac_samples.is_empty() {
            return None;
        }
        let sum_sq: f64 = self.dmm_ac_samples.iter().map(|(_, v)| v * v).sum();
        Some((sum_sq / self.dmm_ac_samples.len() as f64).sqrt())
    }

    pub fn step(
        &mut self,
        dt_sec: f64,
        topology: &TopologyStore,
        netlist: &CompiledNetlist,
        catalog: &ComponentCatalog,
        ws: &mut SolverWorkspace,
        watched_component: Option<ComponentId>,
    ) -> Result<&DcSolution, SimError> {
        self.step_with_shunt(
            dt_sec,
            topology,
            netlist,
            catalog,
            ws,
            watched_component,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step_with_shunt(
        &mut self,
        dt_sec: f64,
        topology: &TopologyStore,
        netlist: &CompiledNetlist,
        catalog: &ComponentCatalog,
        ws: &mut SolverWorkspace,
        watched_component: Option<ComponentId>,
        multimeter_shunt: Option<(NetId, NetId)>,
    ) -> Result<&DcSolution, SimError> {
        let dt = dt_sec.max(1e-7);
        let next_time = self.time_sec + dt;

        let mut history = ReactiveHistory {
            time_sec: next_time,
            cap_stamps: HashMap::new(),
            ind_stamps: HashMap::new(),
            timer555_q: self.timer555_q.clone(),
            motor_bemf: self.motor_bemf.clone(),
            reg_thermal_shutdown: HashMap::new(),
            uno_snapshots: HashMap::new(),
            multimeter_shunt,
        };

        // Prune removed or non-Uno runtime entries
        self.uno_runtimes.retain(|cid, _| {
            topology
                .component(*cid)
                .is_some_and(|c| c.def_id == "arduino_uno_r3")
        });

        for comp in topology.components() {
            if comp.damaged {
                self.reg_thermal_shutdown.remove(&comp.id);
                continue;
            }
            let Some(def) = catalog.by_id(comp.def_id) else {
                continue;
            };
            match def.electrical.model {
                ElectricalModelKind::Capacitor { .. } => {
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
                    let c = comp
                        .param("capacitance")
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .unwrap_or(c_default)
                        .max(1e-12);
                    let r_esr_nom = comp
                        .param("esr")
                        .filter(|v| v.is_finite() && *v >= 0.0)
                        .unwrap_or(esr_default)
                        .max(0.0);
                    let r_esr = effective_capacitor_esr_at_temp(
                        def.datasheet.identity.part_number,
                        r_esr_nom,
                        comp.temp_c,
                    );
                    let v_c_prev = self.cap_prev_v.get(&comp.id).copied().unwrap_or(0.0);
                    // Backward Euler Norton companion for series R_esr + ideal C:
                    //   i_C[n] = (C / dt) * (v_C[n] - v_C[n-1])
                    //   v_AB[n] = v_C[n] + i_C[n] * R_esr
                    // => i_C[n] = G_eq * v_AB[n] - I_eq, G_eq = C / (dt + R_esr * C), I_eq = G_eq * v_C[n-1]
                    let g_eq = c / (dt + r_esr * c);
                    let i_eq = g_eq * v_c_prev;
                    history.cap_stamps.insert(
                        comp.id,
                        TransientCapStamp {
                            g_eq,
                            i_eq,
                            r_esr,
                            c_farads: c,
                            dt_sec: dt,
                            v_c_prev,
                        },
                    );
                }
                ElectricalModelKind::Inductor => {
                    let l = comp.param("inductance").unwrap_or(10e-3).max(1e-9);
                    let r_w = comp.param("r_winding").unwrap_or(0.5).max(1e-4);
                    let l_dt = l / dt;
                    let i_prev = self.ind_prev_i.get(&comp.id).copied().unwrap_or(0.0);
                    history.ind_stamps.insert(
                        comp.id,
                        TransientIndStamp {
                            r_eq: l_dt + r_w,
                            v_hist: -l_dt * i_prev,
                        },
                    );
                }
                ElectricalModelKind::VoltageRegulator(model) => {
                    let profile = regulator_solver_profile(model);
                    let was_tsd = self
                        .reg_thermal_shutdown
                        .get(&comp.id)
                        .copied()
                        .unwrap_or(false);
                    let next_tsd = if comp.temp_c >= profile.t_shutdown_trip_c {
                        true
                    } else if comp.temp_c <= profile.t_shutdown_recover_c {
                        false
                    } else {
                        was_tsd
                    };
                    self.reg_thermal_shutdown.insert(comp.id, next_tsd);
                    history.reg_thermal_shutdown.insert(comp.id, next_tsd);
                }
                ElectricalModelKind::SwitchingRegulator(model) => {
                    let profile = buck_solver_profile(model);
                    let was_tsd = self
                        .reg_thermal_shutdown
                        .get(&comp.id)
                        .copied()
                        .unwrap_or(false);
                    let next_tsd = if comp.temp_c >= profile.t_shutdown_trip_c {
                        true
                    } else if comp.temp_c <= profile.t_shutdown_recover_c {
                        false
                    } else {
                        was_tsd
                    };
                    self.reg_thermal_shutdown.insert(comp.id, next_tsd);
                    history.reg_thermal_shutdown.insert(comp.id, next_tsd);
                }
                _ => {}
            }
        }

        // If we have not solved any electrical state yet and the circuit contains an Arduino Uno R3,
        // perform a zero-cycle High-Z operating-point pre-solve first so firmware sees the TRUE
        // electrical power rails (USB 5V / External 5V / VIN / GND) instead of assuming 5V.
        let has_uno = topology
            .components()
            .iter()
            .any(|c| !c.damaged && c.def_id == "arduino_uno_r3");
        let bootstrap_sol = if has_uno && self.last_solution.is_none() {
            for comp in topology.components() {
                if !comp.damaged && comp.def_id == "arduino_uno_r3" {
                    let rt = self.uno_runtimes.entry(comp.id).or_insert_with(|| {
                        let mut new_rt = UnoR3Runtime::with_default_blink();
                        if let Some(prog) = topology.mcu_program(comp.id) {
                            if !prog.sketch_source.is_empty() {
                                new_rt.sketch_source = prog.sketch_source.clone();
                            }
                            if let Some(ex) = &prog.example_id {
                                if let Some(found) = crate::sim::avr::examples::ARDUINO_EXAMPLES
                                    .iter()
                                    .find(|e| e.id == ex.as_str())
                                {
                                    new_rt.selected_example_id = found.id;
                                }
                            }
                            if !prog.firmware_hex.is_empty() {
                                let _ = new_rt.load_hex_str(&prog.firmware_hex, "saved-project");
                            }
                        }
                        new_rt
                    });
                    history.uno_snapshots.insert(comp.id, rt.electrical_snapshot());
                }
            }
            Some(solve_mna_nonlinear(
                topology,
                netlist,
                catalog,
                ws,
                Some(&history),
            )?)
        } else {
            None
        };

        let ref_sol = self.last_solution.as_ref().or(bootstrap_sol.as_ref());
        for comp in topology.components() {
            if comp.damaged || comp.def_id != "arduino_uno_r3" {
                continue;
            }
            let rt = self.uno_runtimes.entry(comp.id).or_insert_with(|| {
                let mut new_rt = UnoR3Runtime::with_default_blink();
                if let Some(prog) = topology.mcu_program(comp.id) {
                    if !prog.sketch_source.is_empty() {
                        new_rt.sketch_source = prog.sketch_source.clone();
                    }
                    if let Some(ex) = &prog.example_id {
                        if let Some(found) = crate::sim::avr::examples::ARDUINO_EXAMPLES
                            .iter()
                            .find(|e| e.id == ex.as_str())
                        {
                            new_rt.selected_example_id = found.id;
                        }
                    }
                    if !prog.firmware_hex.is_empty() {
                        let _ = new_rt.load_hex_str(&prog.firmware_hex, "saved-project");
                    }
                }
                new_rt
            });

            let prev_uno = ref_sol.and_then(|s| s.uno_telemetry.get(&comp.id));
            let vcc_prev = prev_uno.map_or(0.0, |u| (u.v_5v - u.v_gnd).max(0.0));
            let reset_prev = prev_uno.map_or(true, |u| u.in_reset);
            let src_prev = prev_uno.map_or(UnoPowerSource::Unpowered, |u| u.power_source);

            if dt_sec > 0.0 {
                rt.step_firmware(dt_sec, vcc_prev, reset_prev, src_prev);
            }
            history.uno_snapshots.insert(comp.id, rt.electrical_snapshot());
        }

        let sol = solve_mna_nonlinear(topology, netlist, catalog, ws, Some(&history))?;
        self.time_sec = next_time;
        self.timer555_q = sol.timer555_next_q.clone();

        // Update reactive history and oscilloscope probe sample.
        let mut scope_voltage: Option<f64> = None;
        for comp in topology.components() {
            if comp.damaged {
                self.cap_prev_v.remove(&comp.id);
                self.ind_prev_i.remove(&comp.id);
                self.motor_bemf.remove(&comp.id);
                continue;
            }
            let Some(def) = catalog.by_id(comp.def_id) else {
                continue;
            };
            if let Some(reading) = sol.component_readings.get(&comp.id) {
                match def.electrical.model {
                    ElectricalModelKind::Capacitor { .. } => {
                        let v_c_next = if let Some(stamp) = history.cap_stamps.get(&comp.id) {
                            if stamp.r_esr <= 0.0 {
                                reading.voltage_drop
                            } else if stamp.r_esr * stamp.c_farads > stamp.dt_sec {
                                stamp.v_c_prev + reading.current_amps * (stamp.dt_sec / stamp.c_farads)
                            } else {
                                reading.voltage_drop - reading.current_amps * stamp.r_esr
                            }
                        } else {
                            reading.voltage_drop
                        };
                        self.cap_prev_v.insert(comp.id, v_c_next);
                    }
                    ElectricalModelKind::Inductor => {
                        self.ind_prev_i.insert(comp.id, reading.current_amps);
                    }
                    ElectricalModelKind::DcMotor => {
                        // First-order mechanical rotor inertia updates back-EMF smoothly.
                        let r_arm = comp.param("r_armature").unwrap_or(3.5).max(0.05);
                        let target_bemf = (reading.voltage_drop - reading.current_amps * r_arm * 0.25)
                            .clamp(-24.0, 24.0)
                            * 0.55;
                        let prev_bemf = self.motor_bemf.get(&comp.id).copied().unwrap_or(0.0);
                        let alpha = (dt / 0.08).clamp(0.02, 0.35);
                        let next_bemf = prev_bemf + alpha * (target_bemf - prev_bemf);
                        self.motor_bemf.insert(comp.id, next_bemf);
                    }
                    ElectricalModelKind::OscilloscopeProbe => {
                        if scope_voltage.is_none() {
                            scope_voltage = Some(reading.voltage_drop);
                        }
                    }
                    ElectricalModelKind::ArduinoUnoR3 => {
                        if let (Some(rt), Some(u)) = (
                            self.uno_runtimes.get_mut(&comp.id),
                            sol.uno_telemetry.get(&comp.id),
                        ) {
                            rt.record_electrical_feedback(
                                u.v_gnd,
                                u.v_5v,
                                u.v_3v3,
                                u.v_vin,
                                u.v_usb,
                                u.v_aref,
                                u.in_reset,
                                u.power_source,
                                u.usb_polyfuse_tripped,
                                u.board_current_ma,
                                &u.pin_voltages,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }

        if scope_voltage.is_none() {
            if let Some(cid) = watched_component {
                if let Some(reading) = sol.component_readings.get(&cid) {
                    scope_voltage = Some(reading.voltage_drop);
                }
            } else if let Some((_nid, &v)) = sol
                .node_voltages
                .iter()
                .find(|(nid, _)| !netlist.is_reference_net(**nid))
            {
                scope_voltage = Some(v);
            }
        }

        if let Some(v) = scope_voltage {
            self.scope.push(self.time_sec, v);
        }

        self.last_solution = Some(sol);
        Ok(self.last_solution.as_ref().expect("just assigned"))
    }

    /// Executes one electrical transient step followed by a coupled thermal + damage step over `thermal_dt_sec`.
    #[allow(clippy::too_many_arguments)]
    pub fn step_with_thermal(
        &mut self,
        elec_dt_sec: f64,
        thermal_dt_sec: f64,
        topology: &mut TopologyStore,
        netlist: &CompiledNetlist,
        catalog: &ComponentCatalog,
        ws: &mut SolverWorkspace,
        watched_component: Option<ComponentId>,
    ) -> Result<Vec<(ComponentId, String)>, SimError> {
        let sol = self
            .step(
                elec_dt_sec,
                topology,
                netlist,
                catalog,
                ws,
                watched_component,
            )?
            .clone();
        let failed = advance_component_damage(topology, &sol, catalog, thermal_dt_sec);
        if !failed.is_empty() {
            let _ = self.step(
                0.0,
                topology,
                netlist,
                catalog,
                ws,
                watched_component,
            );
        }
        Ok(failed)
    }
}

pub fn advance_component_damage(
    topology: &mut TopologyStore,
    sol: &DcSolution,
    catalog: &ComponentCatalog,
    dt_sec: f64,
) -> Vec<(ComponentId, String)> {
    let dt = dt_sec.clamp(0.0, 600.0);
    if dt <= 0.0 {
        return Vec::new();
    }
    let ambient = topology.ambient_temp_c();
    let mut newly_failed = Vec::new();
    let mut damaged_any_new = false;

    for idx in 0..topology.components().len() {
        let (id, def_id, designator, prev_damage, prev_damaged, prev_temp, params_copy, p_diss) = {
            let c = &topology.components()[idx];
            let Some(def) = catalog.by_id(c.def_id) else {
                continue;
            };
            if c.damaged {
                let eff_thermal = def.datasheet.thermal.as_ref().map(|th| {
                    effective_thermal_ratings(
                        def.electrical.model,
                        &c.params,
                        def.electrical.max_power_watts,
                        th,
                    )
                });
                let cooled_temp = eff_thermal
                    .as_ref()
                    .and_then(|th| step_lumped_thermal_c(c.temp_c, ambient, 0.0, dt, th))
                    .unwrap_or(ambient);
                if let Some(cm) = topology.component_mut(c.id) {
                    cm.temp_c = cooled_temp;
                }
                continue;
            }
            let Some(reading) = sol.component_readings.get(&c.id) else {
                continue;
            };
            let p_diss = component_dissipated_power_watts(c, def, reading);
            (
                c.id,
                c.def_id,
                c.designator.clone(),
                c.damage,
                c.damaged,
                c.temp_c,
                c.params.clone(),
                p_diss,
            )
        };
        let Some(def) = catalog.by_id(def_id) else {
            continue;
        };
        let Some(reading) = sol.component_readings.get(&id) else {
            continue;
        };

        let eff_thermal = def.datasheet.thermal.as_ref().map(|th| {
            effective_thermal_ratings(
                def.electrical.model,
                &params_copy,
                def.electrical.max_power_watts,
                th,
            )
        });
        let next_temp = eff_thermal
            .as_ref()
            .and_then(|th| step_lumped_thermal_c(prev_temp, ambient, p_diss, dt, th))
            .unwrap_or(ambient);

        let stress_opt = compute_component_stress_thermal(
            def.electrical.model,
            &params_copy,
            def.electrical.max_power_watts,
            reading.voltage_drop,
            reading.current_amps,
            reading.power_watts,
            prev_damage,
            prev_damaged,
            next_temp,
            ambient,
            eff_thermal.as_ref(),
        );

        let (next_damage, next_damaged) = if let Some(stress) = stress_opt {
            let ratings = component_ratings(
                def.electrical.model,
                &params_copy,
                def.electrical.max_power_watts,
            );
            let hard_overvoltage = ratings
                .and_then(|r| r.max_voltage)
                .is_some_and(|v_max| match def.electrical.model {
                    ElectricalModelKind::Diode
                    | ElectricalModelKind::SchottkyDiode
                    | ElectricalModelKind::Led(_) => reading.voltage_drop < -v_max,
                    ElectricalModelKind::ZenerDiode => false,
                    _ => reading.voltage_drop.abs() > v_max,
                });
            let hard_electrical_fault = stress.reverse_polarity || hard_overvoltage;

            let tj_max_opt = eff_thermal.as_ref().and_then(|th| th.t_junction_max_c);
            let has_thermal_mass = eff_thermal
                .as_ref()
                .and_then(|th| th.thermal_time_constant_sec())
                .is_some()
                && tj_max_opt.is_some();

            let next_dmg = if hard_electrical_fault {
                let excess = (stress.utilization - 1.0).clamp(0.25, 10.0);
                (prev_damage + excess * dt * 0.5).min(1.0)
            } else if matches!(
                def.electrical.model,
                ElectricalModelKind::VoltageRegulator(_)
                    | ElectricalModelKind::SwitchingRegulator(_)
            ) {
                // Regulators enter recoverable thermal shutdown at T >= 150 C instead of permanent burnout;
                // only hard electrical faults (Vin > Abs Max or reverse bias) permanently damage the IC.
                (prev_damage - dt * 0.04).max(0.0)
            } else if let (true, Some(tj_max)) = (has_thermal_mass, tj_max_opt) {
                if next_temp >= tj_max {
                    let thermal_rate = ((next_temp - tj_max) / 20.0 + 0.6).clamp(0.6, 8.0);
                    (prev_damage + thermal_rate * dt).min(1.0)
                } else if stress.utilization <= 1.0 {
                    (prev_damage - dt * 0.04).max(0.0)
                } else {
                    // Brief electrical surge below junction thermal limit does not yet fail.
                    prev_damage
                }
            } else if stress.utilization > 1.0 {
                let excess = (stress.utilization - 1.0).clamp(0.25, 10.0);
                (prev_damage + excess * dt * 0.5).min(1.0)
            } else {
                (prev_damage - dt * 0.04).max(0.0)
            };
            (next_dmg, next_dmg >= 1.0)
        } else {
            (prev_damage, prev_damaged)
        };

        if let Some(c) = topology.component_mut(id) {
            c.temp_c = next_temp;
            c.damage = next_damage;
            if next_damaged {
                c.damaged = true;
                damaged_any_new = true;
                newly_failed.push((id, designator));
            }
        }
    }

    if damaged_any_new {
        topology.bump_version();
    }
    newly_failed
}

