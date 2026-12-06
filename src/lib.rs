pub mod atmosphere;
pub mod kinetics;
pub mod solver;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::kinetics::{
    jpl_rate_table, run_arrhenius_sweep, ssa_percent_error, ssa_xo_concentration, CatalystFamily,
    CatalystFlags, PresetId, SimParams, IDX_BR, IDX_BRO, IDX_CL, IDX_CLO, IDX_NO, IDX_NO2, IDX_O,
    IDX_O3,
};
use crate::solver::{estimate_half_life, solve_ode, SolverConfig, Trajectory};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkCurve {
    pub family: String,
    pub times: Vec<f64>,
    pub o3: Vec<f64>,
    pub o: Vec<f64>,
    pub half_life_s: Option<f64>,
    pub depletion_pct: f64,
    pub speedup_vs_chapman: Option<f64>,
    pub depletion_ratio_vs_chapman: Option<f64>,
    pub steps_taken: usize,
    pub max_catalyst_rel_err: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub equal_catalyst_conc: f64,
    pub curves: Vec<BenchmarkCurve>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsaAuditResult {
    pub family: CatalystFamily,
    pub times: Vec<f64>,
    pub x_exact: Vec<f64>,
    pub xo_exact: Vec<f64>,
    pub xo_ss: Vec<f64>,
    pub percent_error: Vec<f64>,
    pub max_percent_error: f64,
    pub final_percent_error: f64,
    pub induction_time_5pct_s: Option<f64>,
    pub steps_taken: usize,
    pub max_catalyst_rel_err: f64,
}

/// Module 1: Runs 4 isolated simulations (Chapman, NOx, ClOx, BrOx) at identical [O3]0, [O]0, T, and equal [X]0.
pub fn run_isolated_benchmark(
    base_params: &SimParams,
    cfg: &SolverConfig,
    equal_catalyst_conc: f64,
) -> Result<BenchmarkResult, String> {
    base_params.validate()?;
    if !equal_catalyst_conc.is_finite() || equal_catalyst_conc < 0.0 {
        return Err("Equal catalyst concentration must be finite and non-negative.".to_string());
    }

    let cases: [(&str, CatalystFlags, Option<usize>); 4] = [
        (
            "Chapman",
            CatalystFlags {
                chapman: true,
                nox: false,
                clox: false,
                brox: false,
            },
            None,
        ),
        (
            "NOx",
            CatalystFlags {
                chapman: false,
                nox: true,
                clox: false,
                brox: false,
            },
            Some(IDX_NO),
        ),
        (
            "ClOx",
            CatalystFlags {
                chapman: false,
                nox: false,
                clox: true,
                brox: false,
            },
            Some(IDX_CL),
        ),
        (
            "BrOx",
            CatalystFlags {
                chapman: false,
                nox: false,
                clox: false,
                brox: true,
            },
            Some(IDX_BR),
        ),
    ];

    let mut curves = Vec::with_capacity(4);
    for (label, flags, cat_idx) in cases {
        let mut p = base_params.clone();
        p.flags = flags;
        p.y0[IDX_NO] = 0.0;
        p.y0[IDX_NO2] = 0.0;
        p.y0[IDX_CL] = 0.0;
        p.y0[IDX_CLO] = 0.0;
        p.y0[IDX_BR] = 0.0;
        p.y0[IDX_BRO] = 0.0;
        if let Some(idx) = cat_idx {
            p.y0[idx] = equal_catalyst_conc;
        }

        let traj = solve_ode(&p, cfg)?;
        let o3: Vec<f64> = traj.states.iter().map(|s| s[IDX_O3]).collect();
        let o: Vec<f64> = traj.states.iter().map(|s| s[IDX_O]).collect();
        let half_life_s = estimate_half_life(&traj.times, &o3);
        let o3_0 = o3.first().copied().unwrap_or(0.0);
        let o3_end = o3.last().copied().unwrap_or(0.0);
        let depletion_pct = if o3_0 > 0.0 {
            (((o3_0 - o3_end) / o3_0) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        curves.push(BenchmarkCurve {
            family: label.to_string(),
            times: traj.times,
            o3,
            o,
            half_life_s,
            depletion_pct,
            speedup_vs_chapman: None,
            depletion_ratio_vs_chapman: None,
            steps_taken: traj.steps_taken,
            max_catalyst_rel_err: traj.max_catalyst_rel_err,
        });
    }

    let chap_t_half = curves.first().and_then(|c| c.half_life_s);
    let chap_depl = curves.first().map(|c| c.depletion_pct).unwrap_or(0.0);

    for (idx, curve) in curves.iter_mut().enumerate() {
        if idx == 0 {
            curve.speedup_vs_chapman = Some(1.0);
            curve.depletion_ratio_vs_chapman = Some(1.0);
        } else {
            curve.speedup_vs_chapman = match (chap_t_half, curve.half_life_s) {
                (Some(tc), Some(tx)) if tx > 0.0 => Some(tc / tx),
                _ => None,
            };
            curve.depletion_ratio_vs_chapman = if chap_depl > 1e-12 {
                Some(curve.depletion_pct / chap_depl)
            } else {
                None
            };
        }
    }

    Ok(BenchmarkResult {
        equal_catalyst_conc,
        curves,
    })
}

/// Module 2: Runs coupled multi-catalyst competition returning all 8 species and branching yields.
pub fn run_coupled_competition(
    params: &SimParams,
    cfg: &SolverConfig,
) -> Result<Trajectory, String> {
    solve_ode(params, cfg)
}

/// Module 3: Compares exact ODE [XO](t) against analytical Steady-State Approximation [XO]_ss(t).
pub fn run_ssa_audit(
    params: &SimParams,
    cfg: &SolverConfig,
    family: CatalystFamily,
) -> Result<SsaAuditResult, String> {
    let rates = params.active_rates()?;
    let traj = solve_ode(params, cfg)?;
    let (x_idx, xo_idx) = match family {
        CatalystFamily::NOx => (IDX_NO, IDX_NO2),
        CatalystFamily::ClOx => (IDX_CL, IDX_CLO),
        CatalystFamily::BrOx => (IDX_BR, IDX_BRO),
    };

    let n = traj.times.len();
    let mut x_exact = Vec::with_capacity(n);
    let mut xo_exact = Vec::with_capacity(n);
    let mut xo_ss = Vec::with_capacity(n);
    let mut percent_error = Vec::with_capacity(n);
    let mut max_percent_error = 0.0_f64;
    let mut induction_time_5pct_s = None;

    for (&t, st) in traj.times.iter().zip(traj.states.iter()) {
        let xe = st[x_idx];
        let xoe = st[xo_idx];
        let xos = ssa_xo_concentration(family, st, &rates);
        let err = ssa_percent_error(xoe, xos);

        if err > max_percent_error {
            max_percent_error = err;
        }
        if induction_time_5pct_s.is_none() && t > 0.0 && err <= 5.0 {
            induction_time_5pct_s = Some(t);
        }

        x_exact.push(xe);
        xo_exact.push(xoe);
        xo_ss.push(xos);
        percent_error.push(err);
    }

    let final_percent_error = percent_error.last().copied().unwrap_or(0.0);

    Ok(SsaAuditResult {
        family,
        times: traj.times,
        x_exact,
        xo_exact,
        xo_ss,
        percent_error,
        max_percent_error,
        final_percent_error,
        induction_time_5pct_s,
        steps_taken: traj.steps_taken,
        max_catalyst_rel_err: traj.max_catalyst_rel_err,
    })
}

fn to_js_err(err: String) -> JsValue {
    JsValue::from_str(&err)
}

fn serialize_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(value).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn deserialize_js<T: for<'de> Deserialize<'de>>(value: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(value).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn wasm_get_preset(preset_id: JsValue) -> Result<JsValue, JsValue> {
    let id: PresetId = deserialize_js(preset_id)?;
    serialize_js(&SimParams::preset(id))
}

#[wasm_bindgen]
pub fn wasm_default_solver_config() -> Result<JsValue, JsValue> {
    serialize_js(&SolverConfig::default())
}

#[wasm_bindgen]
pub fn wasm_jpl_rate_table(temp_k: f64) -> Result<JsValue, JsValue> {
    let rows = jpl_rate_table(temp_k).map_err(to_js_err)?;
    serialize_js(&rows)
}

#[wasm_bindgen]
pub fn wasm_run_benchmark(
    params_js: JsValue,
    cfg_js: JsValue,
    equal_catalyst_conc: f64,
) -> Result<JsValue, JsValue> {
    let params: SimParams = deserialize_js(params_js)?;
    let cfg: SolverConfig = deserialize_js(cfg_js)?;
    let result = run_isolated_benchmark(&params, &cfg, equal_catalyst_conc).map_err(to_js_err)?;
    serialize_js(&result)
}

#[wasm_bindgen]
pub fn wasm_run_competition(params_js: JsValue, cfg_js: JsValue) -> Result<JsValue, JsValue> {
    let params: SimParams = deserialize_js(params_js)?;
    let cfg: SolverConfig = deserialize_js(cfg_js)?;
    let traj = run_coupled_competition(&params, &cfg).map_err(to_js_err)?;
    serialize_js(&traj)
}

#[wasm_bindgen]
pub fn wasm_run_ssa_audit(
    params_js: JsValue,
    cfg_js: JsValue,
    family_js: JsValue,
) -> Result<JsValue, JsValue> {
    let params: SimParams = deserialize_js(params_js)?;
    let cfg: SolverConfig = deserialize_js(cfg_js)?;
    let family: CatalystFamily = deserialize_js(family_js)?;
    let result = run_ssa_audit(&params, &cfg, family).map_err(to_js_err)?;
    serialize_js(&result)
}

#[wasm_bindgen]
pub fn wasm_run_arrhenius_sweep(o3_ref: f64, o_ref: f64) -> Result<JsValue, JsValue> {
    let sweep = run_arrhenius_sweep(o3_ref, o_ref).map_err(to_js_err)?;
    serialize_js(&sweep)
}
use crate::atmosphere::AtmosphereSim;

#[wasm_bindgen]
pub struct WasmAtmosphereSim {
    inner: AtmosphereSim,
}

#[wasm_bindgen]
impl WasmAtmosphereSim {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: AtmosphereSim::new(),
        }
    }

    pub fn set_multipliers(
        &mut self,
        n_mult: f64,
        cl_mult: f64,
        br_mult: f64,
        solar_mult: f64,
    ) -> Result<(), JsValue> {
        self.inner
            .set_multipliers(n_mult, cl_mult, br_mult, solar_mult)
            .map_err(to_js_err)
    }

    pub fn step_days(&mut self, days: f64) -> Result<JsValue, JsValue> {
        let snap = self.inner.step_days(days).map_err(to_js_err)?;
        serialize_js(&snap)
    }

    pub fn reset(&mut self) -> Result<JsValue, JsValue> {
        self.inner.reset();
        serialize_js(&self.inner.snapshot())
    }

    pub fn snapshot(&self) -> Result<JsValue, JsValue> {
        serialize_js(&self.inner.snapshot())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module1_isolated_benchmark_ordering() {
        // 1. Closed-box equal-molar ([O3]0 = [O]0 = 1e12, [X]0 = 1e9): Step 1 (X + O3) is RDS,
        // so catalytic efficiency orders strictly as ClOx > BrOx > NOx.
        let mut closed = SimParams::preset(PresetId::EqualCatalystBenchmark);
        closed.t_end = 1_500.0;
        let res_closed = match run_isolated_benchmark(&closed, &SolverConfig::default(), 1.0e9) {
            Ok(r) => r,
            Err(e) => panic!("Closed-box benchmark failed: {e}"),
        };
        assert_eq!(res_closed.curves.len(), 4);
        let chap_c = res_closed.curves[0].depletion_pct;
        let nox_c = res_closed.curves[1].depletion_pct;
        let clox_c = res_closed.curves[2].depletion_pct;
        let brox_c = res_closed.curves[3].depletion_pct;
        assert!(clox_c > chap_c);
        assert!(clox_c > brox_c && brox_c > nox_c && nox_c > 0.0);
        for c in &res_closed.curves {
            assert!(c.max_catalyst_rel_err < 1e-9);
        }

        // 2. Mid-Stratosphere (30 km, [O] << [O3], equal [X]0 = 1e9): Step 2 (XO + O) is RDS,
        // where BrO + O overtakes ClO + O: BrOx > ClOx > NOx > Chapman.
        let mut strat = SimParams::preset(PresetId::MidStratosphere30km);
        strat.t_end = 10_000.0;
        let res_strat = match run_isolated_benchmark(&strat, &SolverConfig::default(), 1.0e9) {
            Ok(r) => r,
            Err(e) => panic!("Stratospheric benchmark failed: {e}"),
        };
        let chap_s = res_strat.curves[0].depletion_pct;
        let nox_s = res_strat.curves[1].depletion_pct;
        let clox_s = res_strat.curves[2].depletion_pct;
        let brox_s = res_strat.curves[3].depletion_pct;
        assert!(brox_s > clox_s && clox_s > nox_s && nox_s > chap_s && chap_s > 0.0);
        for c in &res_strat.curves {
            assert!(c.max_catalyst_rel_err < 1e-9);
        }
    }

    #[test]
    fn test_module3_ssa_audit_captures_induction_and_convergence() {
        let mut params = SimParams::preset(PresetId::EqualCatalystBenchmark);
        params.y0[IDX_CL] = 1.0e7;
        params.t_end = 5.0;
        let audit = match run_ssa_audit(&params, &SolverConfig::default(), CatalystFamily::ClOx) {
            Ok(a) => a,
            Err(e) => panic!("SSA audit failed: {e}"),
        };
        assert!(audit.max_percent_error > 90.0);
        assert!(audit.final_percent_error < 1.0);
        assert!(audit.induction_time_5pct_s.is_some());
    }
}

    #[test]
    fn test_module3_ssa_audit_captures_induction_and_convergence() {
        let mut params = SimParams::preset(PresetId::EqualCatalystBenchmark);
        params.y0[IDX_CL] = 1.0e7;
        params.t_end = 5.0;
        let audit = match run_ssa_audit(&params, &SolverConfig::default(), CatalystFamily::ClOx) {
            Ok(a) => a,
            Err(e) => panic!("SSA audit failed: {e}"),
        };
        assert!(audit.max_percent_error > 90.0);
        assert!(audit.final_percent_error < 1.0);
        assert!(audit.induction_time_5pct_s.is_some());
    }
}