use crate::core::electrical::{
    ElectricalModelKind, LinearRegulatorModel, StressMetric, SwitchingRegulatorModel,
};

pub const DEFAULT_AMBIENT_TEMP_C: f64 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelFidelity {
    /// Behavior and primary ratings are grounded in specific published component datasheet limits.
    DatasheetBacked,
    /// Captures dominant circuit physics via simplified piecewise, lumped, or empirical curves.
    BehavioralApproximation,
    /// Idealized nodal constraint, passive interconnect, or zero-loading instrument abstraction.
    Ideal,
    /// Visual footprint and pinout only; no electrical stamps or firmware runtime implemented.
    PreviewOnly,
}

impl ModelFidelity {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DatasheetBacked => "Datasheet-Backed Model",
            Self::BehavioralApproximation => "Behavioral Approximation",
            Self::Ideal => "Idealized Abstraction",
            Self::PreviewOnly => "Preview Only (No Electrical Model)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::DatasheetBacked => "Datasheet",
            Self::BehavioralApproximation => "Behavioral",
            Self::Ideal => "Ideal",
            Self::PreviewOnly => "Preview Only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentIdentity {
    pub manufacturer: &'static str,
    pub part_number: &'static str,
    pub datasheet_ref: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToleranceSpec {
    pub param_key: &'static str,
    pub label: &'static str,
    pub plus_pct: f64,
    pub minus_pct: f64,
    pub note: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThermalProvenance {
    /// Thermal resistance, temperature limits, and time constant/capacitance are published by manufacturer datasheet.
    DatasheetSpecified,
    /// Primary limits and R_theta_JA come from datasheet; package C_th is derived from published package thermal time constant.
    DatasheetPlusDerivedTau,
    /// Thermal network parameters (R_theta_JA and/or C_th) are estimated from package geometry for an unspecified part.
    GenericEstimated,
}

impl ThermalProvenance {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DatasheetSpecified => "Datasheet Specified",
            Self::DatasheetPlusDerivedTau => "Datasheet Limits + Geometry-Derived C_th",
            Self::GenericEstimated => "Estimated Generic Package Model",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermalRatings {
    pub t_ambient_min_c: f64,
    pub t_ambient_max_c: f64,
    pub t_junction_max_c: Option<f64>,
    pub r_theta_ja_c_per_w: Option<f64>,
    pub c_th_j_per_c: Option<f64>,
    pub t_derate_start_c: f64,
    pub tcr_ppm_per_c: Option<f64>,
    pub vf_tempco_v_per_c: Option<f64>,
    pub provenance: ThermalProvenance,
}

impl ThermalRatings {
    /// Documented lumped thermal time constant tau_th = R_theta_JA * C_th in seconds.
    pub fn thermal_time_constant_sec(&self) -> Option<f64> {
        let r = self.r_theta_ja_c_per_w.filter(|v| v.is_finite() && *v > 0.0)?;
        let c = self.c_th_j_per_c.filter(|v| v.is_finite() && *v > 0.0)?;
        Some(r * c)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectricalEnvelope {
    pub v_op_min: Option<f64>,
    pub v_op_max: Option<f64>,
    pub v_abs_max: Option<f64>,
    pub i_cont_max: Option<f64>,
    pub p_max_watts: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DatasheetSpec {
    pub identity: ComponentIdentity,
    pub fidelity: ModelFidelity,
    pub envelope: ElectricalEnvelope,
    pub tolerances: &'static [ToleranceSpec],
    pub thermal: Option<ThermalRatings>,
    pub assumptions: &'static [&'static str],
    pub limitations: &'static [&'static str],
    pub failure_modes: &'static [&'static str],
}

/// Estimates steady-state junction/body temperature rise using T_j = T_amb + |P| * R_theta_ja.
pub fn estimate_junction_temp_c(
    t_ambient_c: f64,
    power_watts: f64,
    thermal: &ThermalRatings,
) -> Option<f64> {
    if !t_ambient_c.is_finite() || !power_watts.is_finite() {
        return None;
    }
    let r_ja = thermal.r_theta_ja_c_per_w?;
    if !r_ja.is_finite() || r_ja <= 0.0 {
        return None;
    }
    Some(t_ambient_c + power_watts.abs() * r_ja)
}

/// Advances the single-node lumped thermal RC ODE over `dt_sec`:
///   `C_th * dT/dt = P - (T - T_ambient) / R_th`
/// using the exact Zero-Order-Hold analytical solution over `[t, t + dt_sec]`,
/// ensuring unconditional numerical stability for any timestep while accurately
/// modeling both heating and cooling toward `t_ambient_c`.
pub fn step_lumped_thermal_c(
    t_current_c: f64,
    t_ambient_c: f64,
    p_dissipated_watts: f64,
    dt_sec: f64,
    thermal: &ThermalRatings,
) -> Option<f64> {
    if !t_current_c.is_finite()
        || !t_ambient_c.is_finite()
        || !p_dissipated_watts.is_finite()
        || !dt_sec.is_finite()
        || dt_sec < 0.0
    {
        return None;
    }
    let r_th = thermal
        .r_theta_ja_c_per_w
        .filter(|r| r.is_finite() && *r > 0.0)?;
    let c_th = thermal
        .c_th_j_per_c
        .filter(|c| c.is_finite() && *c > 0.0)?;
    if dt_sec == 0.0 {
        return Some(t_current_c);
    }
    let p_diss = p_dissipated_watts.max(0.0);
    let t_steady = t_ambient_c + p_diss * r_th;
    let tau = (r_th * c_th).max(1e-6);
    let decay = (-dt_sec / tau).exp();
    Some(t_steady + (t_current_c - t_steady) * decay)
}

/// Computes linear resistor resistance at `temp_c` relative to 25 C reference using TCR (ppm/C).
pub fn effective_resistance_at_temp(
    r_nom_25c: f64,
    temp_c: f64,
    tcr_ppm_per_c: Option<f64>,
) -> f64 {
    let base = r_nom_25c.max(1e-6);
    match tcr_ppm_per_c {
        Some(tcr) if tcr.is_finite() && temp_c.is_finite() => {
            let factor = (1.0 + tcr * 1e-6 * (temp_c - DEFAULT_AMBIENT_TEMP_C)).clamp(0.25, 4.0);
            (base * factor).max(1e-6)
        }
        _ => base,
    }
}

/// Computes PN-junction nominal forward voltage drop at `temp_c` relative to 25 C reference.
pub fn effective_vf_at_temp(
    vf_nom_25c: f64,
    temp_c: f64,
    vf_tempco_v_per_c: Option<f64>,
) -> f64 {
    let base = vf_nom_25c.max(0.1);
    match vf_tempco_v_per_c {
        Some(coeff) if coeff.is_finite() && temp_c.is_finite() => {
            (base + coeff * (temp_c - DEFAULT_AMBIENT_TEMP_C)).max(0.15)
        }
        _ => base,
    }
}

/// Computes capacitor ESR at `temp_c` where datasheet-verified temperature behavior exists.
/// Specifically, Panasonic EEU-FR1E101 specifies Z_max = 0.13 Ohm @ +20C and 0.43 Ohm @ -10C (3.31x),
/// modeled below +20C with the exact Arrhenius fit through those two datasheet points; above +20C
/// returns the nominal configured ESR without inventing unverified high-temperature extrapolation.
pub fn effective_capacitor_esr_at_temp(
    part_number: &str,
    r_esr_nom: f64,
    temp_c: f64,
) -> f64 {
    let base = r_esr_nom.max(0.0);
    if base <= 0.0 || !temp_c.is_finite() {
        return base;
    }
    if part_number.eq_ignore_ascii_case("EEU-FR1E101") && temp_c < 20.0 {
        // Alpha calibrated directly to Panasonic FR datasheet: 0.43 / 0.13 over 30 C span (20C -> -10C)
        let alpha = (0.43_f64 / 0.13_f64).ln() / 30.0;
        let t_clamped = temp_c.clamp(-55.0, 20.0);
        let scale = (alpha * (20.0 - t_clamped)).exp();
        base * scale
    } else {
        base
    }
}

/// Computes linear ambient thermal power derating per component datasheet curves.
/// Above `t_derate_start_c`, allowable power falls linearly to 0 W at `t_max`.
pub fn derated_max_power_watts(
    nominal_max_p: f64,
    t_ambient_c: f64,
    thermal: &ThermalRatings,
) -> f64 {
    if !nominal_max_p.is_finite() || nominal_max_p <= 0.0 || !t_ambient_c.is_finite() {
        return 0.0;
    }
    if t_ambient_c <= thermal.t_derate_start_c {
        return nominal_max_p;
    }
    let t_max = thermal
        .t_junction_max_c
        .unwrap_or(thermal.t_ambient_max_c);
    if t_ambient_c >= t_max || t_max <= thermal.t_derate_start_c {
        return 0.0;
    }
    let span = t_max - thermal.t_derate_start_c;
    let remaining = (t_max - t_ambient_c) / span;
    (nominal_max_p * remaining).clamp(0.0, nominal_max_p)
}

/// Computes real-world (min, max) parameter bounds given a nominal value and asymmetric tolerance.
pub fn tolerance_bounds(nominal: f64, tol: &ToleranceSpec) -> (f64, f64) {
    let min_v = nominal * (1.0 - tol.minus_pct / 100.0);
    let max_v = nominal * (1.0 + tol.plus_pct / 100.0);
    (min_v.min(max_v), min_v.max(max_v))
}

/// Thermal voltage V_T = k * T / q used in Shockley PN junction equations (~25.69 mV at 25 C).
pub fn diode_thermal_voltage_v(temp_c: f64) -> f64 {
    const K_BOLTZMANN: f64 = 1.380_649e-23;
    const Q_ELECTRON: f64 = 1.602_176_634e-19;
    let t_kelvin = (temp_c + 273.15).max(1.0);
    (K_BOLTZMANN * t_kelvin) / Q_ELECTRON
}

// ---------------------------------------------------------------------------
// Phase 5: Future Component Compatibility Contracts (Not Wired into Catalog Yet)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoltageRegulatorKind {
    LinearFixed,
    LinearAdjustable,
    LowDropout,
    SwitchingBuck,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegulatorCharSpec {
    pub part_number: &'static str,
    pub manufacturer: &'static str,
    pub datasheet_ref: &'static str,
    pub kind: VoltageRegulatorKind,
    pub v_out_nominal: Option<f64>,
    pub v_ref: f64,
    pub v_dropout_typ: f64,
    pub v_in_min: f64,
    pub v_in_max: f64,
    pub i_q_amps: f64,
    pub i_out_max_amps: f64,
    pub switching_freq_hz: Option<f64>,
    pub switching_efficiency: Option<f64>,
    pub min_out_cap_f: f64,
    pub max_out_cap_esr_ohms: Option<f64>,
    pub thermal: ThermalRatings,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegulatorOperatingPoint {
    pub target_v_out: f64,
    pub actual_v_out: f64,
    pub in_dropout: bool,
    pub current_limited: bool,
    pub overvoltage_input: bool,
    pub power_dissipated_watts: f64,
    pub estimated_tj_c: Option<f64>,
    pub thermal_shutdown: bool,
}

/// Computes idealized steady-state operating point for future regulator solver integration.
pub fn evaluate_regulator_dc(
    spec: &RegulatorCharSpec,
    v_in: f64,
    r1_top_ohms: f64,
    r2_bot_ohms: f64,
    i_load_amps: f64,
    t_ambient_c: f64,
) -> RegulatorOperatingPoint {
    let target_v_out = match spec.kind {
        VoltageRegulatorKind::LinearAdjustable => {
            if r1_top_ohms > 0.0 && r2_bot_ohms >= 0.0 {
                // Standard LM317 equation: V_out = V_ref * (1 + R2 / R1) + I_adj * R2
                spec.v_ref * (1.0 + r2_bot_ohms / r1_top_ohms) + spec.i_q_amps * r2_bot_ohms
            } else {
                spec.v_ref
            }
        }
        _ => spec.v_out_nominal.unwrap_or(spec.v_ref),
    };

    let overvoltage_input = v_in > spec.v_in_max;
    let i_req = i_load_amps.max(0.0);
    let current_limited = i_req > spec.i_out_max_amps;
    let i_out = i_req.min(spec.i_out_max_amps);

    let required_v_in = (target_v_out + spec.v_dropout_typ).max(spec.v_in_min);
    let in_dropout = v_in < required_v_in;
    let v_out_unclamped = if v_in <= 0.0 {
        0.0
    } else if in_dropout {
        (v_in - spec.v_dropout_typ).max(0.0).min(target_v_out)
    } else {
        target_v_out
    };

    let power_dissipated_watts = match spec.kind {
        VoltageRegulatorKind::SwitchingBuck => {
            let eff = spec.switching_efficiency.unwrap_or(0.8).clamp(0.1, 0.99);
            let p_out = v_out_unclamped * i_out;
            let p_loss = p_out * ((1.0 / eff) - 1.0) + v_in.max(0.0) * spec.i_q_amps;
            p_loss.max(0.0)
        }
        _ => ((v_in - v_out_unclamped).max(0.0) * i_out) + (v_in.max(0.0) * spec.i_q_amps),
    };

    let estimated_tj_c = estimate_junction_temp_c(t_ambient_c, power_dissipated_watts, &spec.thermal);
    let thermal_shutdown = estimated_tj_c
        .zip(spec.thermal.t_junction_max_c)
        .is_some_and(|(tj, tj_max)| tj >= tj_max);

    let actual_v_out = if thermal_shutdown { 0.0 } else { v_out_unclamped };

    RegulatorOperatingPoint {
        target_v_out,
        actual_v_out,
        in_dropout,
        current_limited,
        overvoltage_input,
        power_dissipated_watts,
        estimated_tj_c,
        thermal_shutdown,
    }
}

pub static REF_REGULATORS: &[RegulatorCharSpec] = &[
    RegulatorCharSpec {
        part_number: "LM7805CT",
        manufacturer: "Texas Instruments",
        datasheet_ref: "TI LM340 / LM7805CT Series Datasheet (SNOSBT0)",
        kind: VoltageRegulatorKind::LinearFixed,
        v_out_nominal: Some(5.0),
        v_ref: 5.0,
        v_dropout_typ: 2.0,
        v_in_min: 7.0,
        v_in_max: 35.0,
        i_q_amps: 0.005,
        i_out_max_amps: 1.5,
        switching_freq_hz: None,
        switching_efficiency: None,
        min_out_cap_f: 0.1e-6,
        max_out_cap_esr_ohms: None,
        thermal: ThermalRatings {
            t_ambient_min_c: 0.0,
            t_ambient_max_c: 125.0,
            t_junction_max_c: Some(150.0),
            r_theta_ja_c_per_w: Some(23.9),
            c_th_j_per_c: Some(1.20), // TO-220 package-derived tau ~ 28.7 s
            t_derate_start_c: 25.0,
            tcr_ppm_per_c: None,
            vf_tempco_v_per_c: None,
            provenance: ThermalProvenance::DatasheetPlusDerivedTau,
        },
    },
    RegulatorCharSpec {
        part_number: "LM317T",
        manufacturer: "Texas Instruments",
        datasheet_ref: "TI LM317 3-Terminal Adjustable Regulator Datasheet (SLVS044)",
        kind: VoltageRegulatorKind::LinearAdjustable,
        v_out_nominal: None,
        v_ref: 1.25,
        v_dropout_typ: 2.0,
        v_in_min: 4.2,
        v_in_max: 40.0,
        i_q_amps: 50e-6,
        i_out_max_amps: 1.5,
        switching_freq_hz: None,
        switching_efficiency: None,
        min_out_cap_f: 1.0e-6,
        max_out_cap_esr_ohms: None,
        thermal: ThermalRatings {
            t_ambient_min_c: 0.0,
            t_ambient_max_c: 125.0,
            t_junction_max_c: Some(125.0),
            r_theta_ja_c_per_w: Some(23.5),
            c_th_j_per_c: Some(1.20), // TO-220 package-derived tau ~ 28.2 s
            t_derate_start_c: 25.0,
            tcr_ppm_per_c: None,
            vf_tempco_v_per_c: None,
            provenance: ThermalProvenance::DatasheetPlusDerivedTau,
        },
    },
    RegulatorCharSpec {
        part_number: "AMS1117-3.3",
        manufacturer: "Advanced Monolithic Systems",
        datasheet_ref: "AMS1117 1A Low Dropout Regulator Datasheet",
        kind: VoltageRegulatorKind::LowDropout,
        v_out_nominal: Some(3.3),
        v_ref: 1.25,
        v_dropout_typ: 1.15,
        v_in_min: 4.75,
        v_in_max: 15.0,
        i_q_amps: 0.005,
        i_out_max_amps: 1.0,
        switching_freq_hz: None,
        switching_efficiency: None,
        min_out_cap_f: 22.0e-6,
        max_out_cap_esr_ohms: Some(22.0),
        thermal: ThermalRatings {
            t_ambient_min_c: -40.0,
            t_ambient_max_c: 125.0,
            t_junction_max_c: Some(125.0),
            r_theta_ja_c_per_w: Some(90.0),
            c_th_j_per_c: Some(0.28), // SOT-223 package-derived tau ~ 25.2 s
            t_derate_start_c: 25.0,
            tcr_ppm_per_c: None,
            vf_tempco_v_per_c: None,
            provenance: ThermalProvenance::DatasheetPlusDerivedTau,
        },
    },
    RegulatorCharSpec {
        part_number: "LM2596S-5.0",
        manufacturer: "Texas Instruments",
        datasheet_ref: "TI LM2596 SIMPLE SWITCHER 150kHz 3A Buck Datasheet",
        kind: VoltageRegulatorKind::SwitchingBuck,
        v_out_nominal: Some(5.0),
        v_ref: 1.23,
        v_dropout_typ: 1.5,
        v_in_min: 7.0,
        v_in_max: 40.0,
        i_q_amps: 0.005,
        i_out_max_amps: 3.0,
        switching_freq_hz: Some(150_000.0),
        switching_efficiency: Some(0.80),
        min_out_cap_f: 220.0e-6,
        max_out_cap_esr_ohms: Some(0.25),
        thermal: ThermalRatings {
            t_ambient_min_c: -40.0,
            t_ambient_max_c: 125.0,
            t_junction_max_c: Some(150.0),
            r_theta_ja_c_per_w: Some(50.0),
            c_th_j_per_c: None,
            t_derate_start_c: 25.0,
            tcr_ppm_per_c: None,
            vf_tempco_v_per_c: None,
            provenance: ThermalProvenance::DatasheetSpecified,
        },
    },
    RegulatorCharSpec {
        part_number: "LM2596T-ADJ",
        manufacturer: "Texas Instruments",
        datasheet_ref: "TI LM2596 SIMPLE SWITCHER 150kHz 3-A Step-Down Voltage Regulator (SNVS124)",
        kind: VoltageRegulatorKind::SwitchingBuck,
        v_out_nominal: None,
        v_ref: 1.230,
        v_dropout_typ: 1.16,
        v_in_min: 4.5,
        v_in_max: 40.0,
        i_q_amps: 0.005,
        i_out_max_amps: 3.0,
        switching_freq_hz: Some(150_000.0),
        switching_efficiency: Some(0.80),
        min_out_cap_f: 220.0e-6,
        max_out_cap_esr_ohms: Some(0.25),
        thermal: ThermalRatings {
            t_ambient_min_c: -40.0,
            t_ambient_max_c: 125.0,
            t_junction_max_c: Some(150.0),
            r_theta_ja_c_per_w: Some(50.0),
            c_th_j_per_c: Some(1.40), // TO-220-5 package-derived tau ~ 70 s
            t_derate_start_c: 25.0,
            tcr_ppm_per_c: None,
            vf_tempco_v_per_c: None,
            provenance: ThermalProvenance::DatasheetPlusDerivedTau,
        },
    },
];

/// Solver-facing datasheet parameters for simulated linear voltage regulators.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegulatorSolverProfile {
    pub model: LinearRegulatorModel,
    pub manufacturer: &'static str,
    pub part_number: &'static str,
    pub is_adjustable: bool,
    pub v_reg_nom: f64,
    pub v_dropout_typ: f64,
    pub v_in_op_min: f64,
    pub v_in_op_max: f64,
    pub v_in_abs_max: f64,
    pub r_out_ohms: f64,
    pub line_reg_v_per_v: f64,
    pub i_q_amps: f64,
    pub i_out_max_amps: f64,
    pub v_diff_soa_knee: f64,
    pub i_out_soa_high_v_amps: f64,
    pub i_load_min_amps: f64,
    pub t_op_junction_max_c: f64,
    pub t_shutdown_trip_c: f64,
    pub t_shutdown_recover_c: f64,
    pub min_out_cap_f: f64,
    pub out_cap_mandatory: bool,
    pub min_out_cap_esr_ohms: f64,
    pub max_out_cap_esr_ohms: Option<f64>,
}

pub const fn regulator_solver_profile(model: LinearRegulatorModel) -> RegulatorSolverProfile {
    match model {
        LinearRegulatorModel::Lm7805 => RegulatorSolverProfile {
            model,
            manufacturer: "Texas Instruments",
            part_number: "LM7805CT",
            is_adjustable: false,
            v_reg_nom: 5.0,
            v_dropout_typ: 2.0,
            v_in_op_min: 7.0,
            v_in_op_max: 25.0,
            v_in_abs_max: 35.0,
            r_out_ohms: 0.015,
            line_reg_v_per_v: 0.0002,
            i_q_amps: 0.005,
            i_out_max_amps: 1.5,
            v_diff_soa_knee: 15.0,
            i_out_soa_high_v_amps: 0.80,
            i_load_min_amps: 0.0,
            t_op_junction_max_c: 125.0,
            t_shutdown_trip_c: 150.0,
            t_shutdown_recover_c: 135.0,
            min_out_cap_f: 0.1e-6,
            out_cap_mandatory: false,
            min_out_cap_esr_ohms: 0.0,
            max_out_cap_esr_ohms: None,
        },
        LinearRegulatorModel::Lm317 => RegulatorSolverProfile {
            model,
            manufacturer: "Texas Instruments",
            part_number: "LM317T",
            is_adjustable: true,
            v_reg_nom: 1.25,
            v_dropout_typ: 2.0,
            v_in_op_min: 3.0, // minimum differential Vin - Vout
            v_in_op_max: 35.0,
            v_in_abs_max: 40.0,
            r_out_ohms: 0.010,
            line_reg_v_per_v: 0.00015,
            i_q_amps: 50e-6, // I_ADJ exiting Pin 1 (ADJ)
            i_out_max_amps: 1.5,
            v_diff_soa_knee: 15.0,
            i_out_soa_high_v_amps: 0.40,
            i_load_min_amps: 0.0035,
            t_op_junction_max_c: 125.0,
            t_shutdown_trip_c: 150.0,
            t_shutdown_recover_c: 135.0,
            min_out_cap_f: 1.0e-6,
            out_cap_mandatory: false,
            min_out_cap_esr_ohms: 0.0,
            max_out_cap_esr_ohms: None,
        },
        LinearRegulatorModel::Ams1117_3v3 => RegulatorSolverProfile {
            model,
            manufacturer: "Advanced Monolithic Systems",
            part_number: "AMS1117-3.3",
            is_adjustable: false,
            v_reg_nom: 3.30,
            v_dropout_typ: 1.15,
            v_in_op_min: 4.75,
            v_in_op_max: 12.0,
            v_in_abs_max: 15.0,
            r_out_ohms: 0.005,
            line_reg_v_per_v: 0.00015,
            i_q_amps: 0.005,
            i_out_max_amps: 1.0,
            v_diff_soa_knee: 8.0,
            i_out_soa_high_v_amps: 0.65,
            i_load_min_amps: 0.0,
            t_op_junction_max_c: 125.0,
            t_shutdown_trip_c: 150.0,
            t_shutdown_recover_c: 135.0,
            min_out_cap_f: 22.0e-6,
            out_cap_mandatory: true,
            min_out_cap_esr_ohms: 0.10,
            max_out_cap_esr_ohms: Some(22.0),
        },
    }
}

/// Solver-facing datasheet parameters for simulated switching buck regulators (TI SNVS124).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuckSolverProfile {
    pub model: SwitchingRegulatorModel,
    pub manufacturer: &'static str,
    pub part_number: &'static str,
    pub datasheet_ref: &'static str,
    pub v_fb_ref_typ: f64,
    pub v_fb_ref_min: f64,
    pub v_fb_ref_max: f64,
    pub i_fb_bias_amps: f64,
    pub v_in_op_min: f64,
    pub v_in_op_max: f64,
    pub v_in_abs_max: f64,
    pub v_uvlo_on: f64,
    pub v_out_min: f64,
    pub v_out_max: f64,
    pub f_sw_nom_hz: f64,
    pub f_sw_foldback_hz: f64,
    pub v_sat_knee_v: f64,
    pub r_sw_on_ohms: f64,
    pub t_switch_overlap_sec: f64,
    pub i_switch_peak_limit_amps: f64,
    pub i_out_cont_rated_amps: f64,
    pub d_max: f64,
    pub i_q_active_amps: f64,
    pub i_q_standby_amps: f64,
    pub v_onoff_on_max: f64,
    pub v_onoff_off_min: f64,
    pub t_op_junction_max_c: f64,
    pub t_shutdown_trip_c: f64,
    pub t_shutdown_recover_c: f64,
}

pub const fn buck_solver_profile(model: SwitchingRegulatorModel) -> BuckSolverProfile {
    match model {
        SwitchingRegulatorModel::Lm2596Adj => BuckSolverProfile {
            model,
            manufacturer: "Texas Instruments",
            part_number: "LM2596T-ADJ",
            datasheet_ref: "TI SNVS124 LM2596 SIMPLE SWITCHER 150kHz 3-A Step-Down Regulator",
            v_fb_ref_typ: 1.230,
            v_fb_ref_min: 1.193,
            v_fb_ref_max: 1.267,
            i_fb_bias_amps: 10e-9, // 10 nA typ (50 nA max)
            v_in_op_min: 4.5,
            v_in_op_max: 40.0,
            v_in_abs_max: 45.0,
            v_uvlo_on: 3.5,
            v_out_min: 1.23,
            v_out_max: 37.0,
            f_sw_nom_hz: 150_000.0,
            f_sw_foldback_hz: 45_000.0,
            // V_SAT(3 A) = 0.56 + 0.20 * 3.0 = 1.16 V typ (1.5 V max per TI SNVS124)
            v_sat_knee_v: 0.56,
            r_sw_on_ohms: 0.20,
            t_switch_overlap_sec: 60e-9,
            i_switch_peak_limit_amps: 4.5, // 3.5 A min .. 6.9 A max
            i_out_cont_rated_amps: 3.0,
            d_max: 0.98,
            i_q_active_amps: 0.005, // 5 mA typ operating I_Q
            i_q_standby_amps: 80e-6, // 80 uA typ OFF standby
            v_onoff_on_max: 1.3,
            v_onoff_off_min: 2.0,
            t_op_junction_max_c: 125.0,
            t_shutdown_trip_c: 150.0,
            t_shutdown_recover_c: 135.0,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum McuFamily {
    ArduinoUnoR3,
    ArduinoNano,
    ArduinoMega2560,
    Esp32DevKit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuPinCaps {
    pub digital_io: bool,
    pub pwm: bool,
    pub adc: bool,
    pub uart: bool,
    pub i2c: bool,
    pub spi: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct McuHardwareProfile {
    pub family: McuFamily,
    pub board_name: &'static str,
    pub silicon_part: &'static str,
    pub datasheet_ref: &'static str,
    pub v_logic_volts: f64,
    pub five_volt_tolerant_gpio: bool,
    pub v_in_recommended_min: f64,
    pub v_in_recommended_max: f64,
    pub v_in_abs_max: f64,
    pub gpio_recommended_ma: f64,
    pub gpio_abs_max_ma: f64,
    pub clock_hz: u32,
    pub flash_bytes: u32,
    pub sram_bytes: u32,
    pub digital_pin_count: u16,
    pub pwm_channel_count: u16,
    pub adc_channel_count: u16,
    pub adc_resolution_bits: u8,
    pub uart_count: u8,
}

pub static REF_MCUS: &[McuHardwareProfile] = &[
    McuHardwareProfile {
        family: McuFamily::ArduinoUnoR3,
        board_name: "Arduino Uno R3",
        silicon_part: "ATmega328P",
        datasheet_ref: "Microchip ATmega328P Datasheet / Arduino Uno R3 Spec",
        v_logic_volts: 5.0,
        five_volt_tolerant_gpio: true,
        v_in_recommended_min: 7.0,
        v_in_recommended_max: 12.0,
        v_in_abs_max: 20.0,
        gpio_recommended_ma: 20.0,
        gpio_abs_max_ma: 40.0,
        clock_hz: 16_000_000,
        flash_bytes: 32 * 1024,
        sram_bytes: 2 * 1024,
        digital_pin_count: 14,
        pwm_channel_count: 6,
        adc_channel_count: 6,
        adc_resolution_bits: 10,
        uart_count: 1,
    },
    McuHardwareProfile {
        family: McuFamily::ArduinoNano,
        board_name: "Arduino Nano",
        silicon_part: "ATmega328P",
        datasheet_ref: "Microchip ATmega328P Datasheet / Arduino Nano Spec",
        v_logic_volts: 5.0,
        five_volt_tolerant_gpio: true,
        v_in_recommended_min: 7.0,
        v_in_recommended_max: 12.0,
        v_in_abs_max: 20.0,
        gpio_recommended_ma: 20.0,
        gpio_abs_max_ma: 40.0,
        clock_hz: 16_000_000,
        flash_bytes: 32 * 1024,
        sram_bytes: 2 * 1024,
        digital_pin_count: 22,
        pwm_channel_count: 6,
        adc_channel_count: 8,
        adc_resolution_bits: 10,
        uart_count: 1,
    },
    McuHardwareProfile {
        family: McuFamily::ArduinoMega2560,
        board_name: "Arduino Mega 2560",
        silicon_part: "ATmega2560",
        datasheet_ref: "Microchip ATmega2560 Datasheet / Arduino Mega 2560 Spec",
        v_logic_volts: 5.0,
        five_volt_tolerant_gpio: true,
        v_in_recommended_min: 7.0,
        v_in_recommended_max: 12.0,
        v_in_abs_max: 20.0,
        gpio_recommended_ma: 20.0,
        gpio_abs_max_ma: 40.0,
        clock_hz: 16_000_000,
        flash_bytes: 256 * 1024,
        sram_bytes: 8 * 1024,
        digital_pin_count: 54,
        pwm_channel_count: 15,
        adc_channel_count: 16,
        adc_resolution_bits: 10,
        uart_count: 4,
    },
    McuHardwareProfile {
        family: McuFamily::Esp32DevKit,
        board_name: "ESP32 DevKit",
        silicon_part: "ESP32-WROOM-32 (Xtensa LX6)",
        datasheet_ref: "Espressif ESP32 Series Datasheet",
        v_logic_volts: 3.3,
        five_volt_tolerant_gpio: false,
        v_in_recommended_min: 4.75,
        v_in_recommended_max: 5.25,
        v_in_abs_max: 12.0,
        gpio_recommended_ma: 12.0,
        gpio_abs_max_ma: 40.0,
        clock_hz: 240_000_000,
        flash_bytes: 4 * 1024 * 1024,
        sram_bytes: 520 * 1024,
        digital_pin_count: 34,
        pwm_channel_count: 16,
        adc_channel_count: 18,
        adc_resolution_bits: 12,
        uart_count: 3,
    },
];

/// Output driver impedance + open-circuit voltage presented by a simulated GPIO pin to the MNA solver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum McuGpioDriver {
    HighZ,
    PushPull { target_volts: f64, r_out_ohms: f64 },
    PullUp { target_volts: f64, r_pull_ohms: f64 },
    PullDown { r_pull_ohms: f64 },
}

/// Co-simulation boundary contract for future programmable microcontrollers.
/// Concrete firmware executors (e.g., AVR interpreter, ESP32 behavioral runtime, user script engine)
/// implement this trait to interact with the circuit solver via Thevenin GPIO drivers and sampled voltages.
pub trait McuFirmwareRuntime {
    fn hardware_profile(&self) -> &'static McuHardwareProfile;
    fn reset(&mut self);
    fn step_time(&mut self, dt_sec: f64, vcc_volts: f64);
    fn sample_pin_voltage(&mut self, pin_index: u16, volts: f64);
    fn pin_driver(&self, pin_index: u16) -> McuGpioDriver;
    fn pwm_duty(&self, pin_index: u16) -> Option<f64>;
    fn drain_serial_tx(&mut self) -> String;
    fn push_serial_rx(&mut self, bytes: &[u8]);
}

/// Maps any existing catalog electrical model to its underlying physical rating basis.
pub const fn rating_focus_summary(model: ElectricalModelKind) -> Option<StressMetric> {
    match model {
        ElectricalModelKind::BreadboardPlaceholder
        | ElectricalModelKind::GroundRef
        | ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe
        | ElectricalModelKind::Microcontroller => None,
        ElectricalModelKind::Capacitor { .. }
        | ElectricalModelKind::OpAmp
        | ElectricalModelKind::Timer555
        | ElectricalModelKind::DigitalGate(_) => Some(StressMetric::Voltage),
        ElectricalModelKind::Inductor
        | ElectricalModelKind::Led(_)
        | ElectricalModelKind::Diode
        | ElectricalModelKind::SchottkyDiode
        | ElectricalModelKind::Battery
        | ElectricalModelKind::DcVoltageSource
        | ElectricalModelKind::BenchPowerSupply
        | ElectricalModelKind::AcVoltageSource
        | ElectricalModelKind::Switch { .. }
        | ElectricalModelKind::SpdtSwitch
        | ElectricalModelKind::DipSwitch4
        | ElectricalModelKind::ArduinoUnoR3 => Some(StressMetric::Current),
        ElectricalModelKind::VoltageRegulator(_)
        | ElectricalModelKind::SwitchingRegulator(_) => Some(StressMetric::Power),
        _ => Some(StressMetric::Power),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapacitorDielectric {
    CeramicX7R,
    AluminumElectrolytic,
    LowEsrElectrolytic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EsrProvenance {
    /// Exact maximum/typical ESR or high-frequency impedance from published manufacturer datasheet.
    DatasheetSpecified,
    /// Calculated from manufacturer datasheet dissipation factor (tan delta = 2 * pi * f * C * ESR).
    DatasheetDerived120Hz,
    /// Base datasheet provides frequency/bias curves rather than a single static constant ESR.
    FrequencyDependentCurve,
    /// Generic component with an estimated typical ESR default (user-configurable).
    GenericEstimated,
}

impl EsrProvenance {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DatasheetSpecified => "Datasheet Specified",
            Self::DatasheetDerived120Hz => "Datasheet Derived (tan delta @ 120 Hz)",
            Self::FrequencyDependentCurve => "Frequency-Dependent (Curve Only in Datasheet)",
            Self::GenericEstimated => "Generic Estimated (Unspecified Part)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapacitorCharSpec {
    pub part_number: &'static str,
    pub manufacturer: &'static str,
    pub datasheet_ref: &'static str,
    pub dielectric: CapacitorDielectric,
    pub polarized: bool,
    pub capacitance_f: f64,
    pub v_rating: f64,
    pub esr_ohms: f64,
    pub esr_test_freq_hz: f64,
    pub rated_ripple_amps: Option<f64>,
    pub esr_provenance: EsrProvenance,
}

pub static REF_CAPACITORS: &[CapacitorCharSpec] = &[
    CapacitorCharSpec {
        part_number: "EEU-FR1E101",
        manufacturer: "Panasonic",
        datasheet_ref: "Panasonic FR Series Datasheet (100uF 25V, 6.3x11.2mm): Z_max=0.13 Ohm @ 100kHz, 20C",
        dielectric: CapacitorDielectric::LowEsrElectrolytic,
        polarized: true,
        capacitance_f: 100e-6,
        v_rating: 25.0,
        esr_ohms: 0.13,
        esr_test_freq_hz: 100_000.0,
        rated_ripple_amps: Some(0.455),
        esr_provenance: EsrProvenance::DatasheetSpecified,
    },
    CapacitorCharSpec {
        part_number: "UPW1E101MED",
        manufacturer: "Nichicon",
        datasheet_ref: "Nichicon UPW Series Datasheet (100uF 25V, 6.3x11mm): Z_max=0.25 Ohm @ 100kHz, 20C",
        dielectric: CapacitorDielectric::LowEsrElectrolytic,
        polarized: true,
        capacitance_f: 100e-6,
        v_rating: 25.0,
        esr_ohms: 0.25,
        esr_test_freq_hz: 100_000.0,
        rated_ripple_amps: Some(0.290),
        esr_provenance: EsrProvenance::DatasheetSpecified,
    },
    CapacitorCharSpec {
        part_number: "UVR1E101MDD",
        manufacturer: "Nichicon",
        datasheet_ref: "Nichicon UVR Series Datasheet (100uF 25V): tan_delta <= 0.16 @ 120Hz (~2.12 Ohm max @ 120Hz); 100kHz Z unspecified",
        dielectric: CapacitorDielectric::AluminumElectrolytic,
        polarized: true,
        capacitance_f: 100e-6,
        v_rating: 25.0,
        // ESR_max(120Hz) = tan_delta / (2 * pi * 120 * 100e-6) = 0.16 / (2*pi*0.012) ~= 2.122 Ohm
        esr_ohms: 0.16 / (2.0 * std::f64::consts::PI * 120.0 * 100e-6),
        esr_test_freq_hz: 120.0,
        rated_ripple_amps: None,
        esr_provenance: EsrProvenance::DatasheetDerived120Hz,
    },
    CapacitorCharSpec {
        part_number: "GRM188R71H104KA93D",
        manufacturer: "Murata",
        datasheet_ref: "Murata GRM188R71H104KA93 Datasheet (100nF 50V X7R 0603): static ESR unspecified; ~0.03 Ohm typ near SRF via SimSurfing",
        dielectric: CapacitorDielectric::CeramicX7R,
        polarized: false,
        capacitance_f: 100e-9,
        v_rating: 50.0,
        esr_ohms: 0.03,
        esr_test_freq_hz: 10_000_000.0,
        rated_ripple_amps: None,
        esr_provenance: EsrProvenance::FrequencyDependentCurve,
    },
];

pub fn datasheet_capacitor_by_part(part_number: &str) -> Option<&'static CapacitorCharSpec> {
    REF_CAPACITORS
        .iter()
        .find(|spec| spec.part_number.eq_ignore_ascii_case(part_number.trim()))
}

pub fn capacitor_esr_provenance(part_number: &str) -> EsrProvenance {
    match datasheet_capacitor_by_part(part_number) {
        Some(spec) => spec.esr_provenance,
        None => EsrProvenance::GenericEstimated,
    }
}

/// Helper constructor keeping catalog `ComponentDef` definitions concise and readable.
#[allow(clippy::too_many_arguments)]
pub const fn make_datasheet(
    manufacturer: &'static str,
    part_number: &'static str,
    datasheet_ref: &'static str,
    fidelity: ModelFidelity,
    envelope: ElectricalEnvelope,
    tolerances: &'static [ToleranceSpec],
    thermal: Option<ThermalRatings>,
    assumptions: &'static [&'static str],
    limitations: &'static [&'static str],
    failure_modes: &'static [&'static str],
) -> DatasheetSpec {
    DatasheetSpec {
        identity: ComponentIdentity {
            manufacturer,
            part_number,
            datasheet_ref,
        },
        fidelity,
        envelope,
        tolerances,
        thermal,
        assumptions,
        limitations,
        failure_modes,
    }
}
