use serde::{Deserialize, Serialize};

use crate::kinetics::{
    arrhenius_k, jacobian, k_recombination_eff, normalize_branching_yields, ox_destruction_rates,
    rhs, RateConstants, State, IDX_BR, IDX_BRO, IDX_CL, IDX_CLO, IDX_NO, IDX_NO2, IDX_O, IDX_O3,
    JPL_BROX_1, JPL_BROX_2, JPL_CHAPMAN, JPL_CLOX_1, JPL_CLOX_2, JPL_NOX_1, JPL_NOX_2, NUM_SPECIES,
};

pub const NUM_LAYERS: usize = 14;
const STRAT_START_LAYER: usize = 3; // 14 km and above
const DZ_CM: f64 = 4.0e5; // 4 km slab thickness
const DZ_M: f64 = 4000.0;
const DU_FACTOR: f64 = 2.686_7e16; // 1 Dobson Unit = 2.6867e16 molecules cm^-2
const SIGMA_ERY_UVB: f64 = 1.85e-19; // Effective erythemal UV-B O3 cross-section (cm^2)
const SIGMA_UVC_254: f64 = 1.10e-17; // UV-C (254 nm) Hartley band O3 cross-section (cm^2)
const SIGMA_J3_SHIELD: f64 = 2.0e-19;
const SIGMA_J2_SHIELD: f64 = 1.5e-19;
const UVI_ZERO_OZONE: f64 = 31.0; // Clear-sky noon mid-latitude UVI at 0 DU
const K_ZZ_M2_S: f64 = 2.5; // Stratospheric vertical eddy diffusivity (m^2 s^-1)

struct LayerSpec {
    alt_km: f64,
    temp_k: f64,
    m_conc: f64,
    o3_base: f64,
    j3_base: f64,
    nox_base: f64,
    clox_base: f64,
    brox_base: f64,
}

// 14-layer US Standard Atmosphere (0-56 km); baseline column integrates to ~300.1 DU.
const LAYER_SPECS: [LayerSpec; NUM_LAYERS] = [
    LayerSpec { alt_km: 2.0,  temp_k: 275.0, m_conc: 2.09e19, o3_base: 6.0e11, j3_base: 0.0,    nox_base: 0.0,    clox_base: 0.0,    brox_base: 0.0 },
    LayerSpec { alt_km: 6.0,  temp_k: 249.0, m_conc: 1.37e19, o3_base: 5.0e11, j3_base: 0.0,    nox_base: 0.0,    clox_base: 0.0,    brox_base: 0.0 },
    LayerSpec { alt_km: 10.0, temp_k: 223.0, m_conc: 8.60e18, o3_base: 7.0e11, j3_base: 0.0,    nox_base: 0.0,    clox_base: 0.0,    brox_base: 0.0 },
    LayerSpec { alt_km: 14.0, temp_k: 216.7, m_conc: 4.70e18, o3_base: 1.6e12, j3_base: 2.5e-4, nox_base: 6.0e8,  clox_base: 4.0e7,  brox_base: 1.2e7 },
    LayerSpec { alt_km: 18.0, temp_k: 216.7, m_conc: 2.50e18, o3_base: 3.2e12, j3_base: 3.5e-4, nox_base: 1.2e9,  clox_base: 8.0e7,  brox_base: 1.5e7 },
    LayerSpec { alt_km: 22.0, temp_k: 218.6, m_conc: 1.33e18, o3_base: 4.6e12, j3_base: 4.5e-4, nox_base: 2.0e9,  clox_base: 1.3e8,  brox_base: 1.4e7 },
    LayerSpec { alt_km: 26.0, temp_k: 222.5, m_conc: 7.10e17, o3_base: 4.1e12, j3_base: 6.0e-4, nox_base: 3.0e9,  clox_base: 2.0e8,  brox_base: 1.1e7 },
    LayerSpec { alt_km: 30.0, temp_k: 226.5, m_conc: 3.80e17, o3_base: 2.8e12, j3_base: 8.0e-4, nox_base: 3.5e9,  clox_base: 2.5e8,  brox_base: 8.0e6 },
    LayerSpec { alt_km: 34.0, temp_k: 233.7, m_conc: 2.05e17, o3_base: 1.3e12, j3_base: 1.4e-3, nox_base: 2.4e9,  clox_base: 2.4e8,  brox_base: 5.0e6 },
    LayerSpec { alt_km: 38.0, temp_k: 244.8, m_conc: 1.12e17, o3_base: 5.0e11, j3_base: 2.3e-3, nox_base: 1.4e9,  clox_base: 2.1e8,  brox_base: 2.6e6 },
    LayerSpec { alt_km: 42.0, temp_k: 256.0, m_conc: 6.20e16, o3_base: 1.8e11, j3_base: 3.6e-3, nox_base: 7.5e8,  clox_base: 1.6e8,  brox_base: 1.3e6 },
    LayerSpec { alt_km: 46.0, temp_k: 267.0, m_conc: 3.50e16, o3_base: 5.5e10, j3_base: 5.2e-3, nox_base: 3.5e8,  clox_base: 1.0e8,  brox_base: 6.0e5 },
    LayerSpec { alt_km: 50.0, temp_k: 270.6, m_conc: 2.10e16, o3_base: 1.5e10, j3_base: 7.0e-3, nox_base: 1.6e8,  clox_base: 5.5e7,  brox_base: 2.5e5 },
    LayerSpec { alt_km: 54.0, temp_k: 262.0, m_conc: 1.25e16, o3_base: 4.0e9,  j3_base: 8.5e-3, nox_base: 7.0e7,  clox_base: 2.5e7,  brox_base: 1.0e5 },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerSnapshot {
    pub alt_km: f64,
    pub temp_k: f64,
    pub o3: f64,
    pub o3_baseline: f64,
    pub o: f64,
    pub nox: f64,
    pub clox: f64,
    pub brox: f64,
    pub j3_eff: f64,
    pub loss_share_chapman: f64,
    pub loss_share_nox: f64,
    pub loss_share_clox: f64,
    pub loss_share_brox: f64,
    pub dominant: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtmosphereSnapshot {
    pub sim_days: f64,
    pub total_du: f64,
    pub baseline_du: f64,
    pub uv_index: f64,
    pub uvb_mw_m2: f64,
    pub dna_damage_factor: f64,
    pub uvc_leak_pct: f64,
    pub hazard_level: String,
    pub n_mult: f64,
    pub cl_mult: f64,
    pub br_mult: f64,
    pub solar_mult: f64,
    pub layers: Vec<LayerSnapshot>,
}

#[derive(Debug, Clone)]
pub struct AtmosphereSim {
    sim_days: f64,
    n_mult: f64,
    cl_mult: f64,
    br_mult: f64,
    solar_mult: f64,
    baseline_du: f64,
    baseline_uvi: f64,
    overhead_base: [f64; NUM_LAYERS],
    prod_base: [f64; NUM_LAYERS],
    states: [State; NUM_LAYERS],
}

fn layer_rates(spec: &LayerSpec, j3_eff: f64) -> RateConstants {
    let t = spec.temp_k;
    let o2 = 0.21 * spec.m_conc;
    RateConstants {
        k_chapman: arrhenius_k(JPL_CHAPMAN.0, JPL_CHAPMAN.1, t),
        k_nox_1: arrhenius_k(JPL_NOX_1.0, JPL_NOX_1.1, t),
        k_nox_2: arrhenius_k(JPL_NOX_2.0, JPL_NOX_2.1, t),
        k_clox_1: arrhenius_k(JPL_CLOX_1.0, JPL_CLOX_1.1, t),
        k_clox_2: arrhenius_k(JPL_CLOX_2.0, JPL_CLOX_2.1, t),
        k_brox_1: arrhenius_k(JPL_BROX_1.0, JPL_BROX_1.1, t),
        k_brox_2: arrhenius_k(JPL_BROX_2.0, JPL_BROX_2.1, t),
        j3: j3_eff,
        k_rec_eff: k_recombination_eff(t, o2, spec.m_conc),
    }
}

fn partition_pair(total: f64, k1: f64, k2: f64, o3: f64, o: f64) -> (f64, f64) {
    let r1 = k1 * o3;
    let r2 = k2 * o;
    let denom = r1 + r2;
    if denom > 0.0 {
        let xo = total * (r1 / denom);
        (total - xo, xo)
    } else {
        (total, 0.0)
    }
}

fn rescale_pair(y: &mut State, idx_x: usize, idx_xo: usize, new_total: f64) {
    let cur = y[idx_x] + y[idx_xo];
    if new_total <= 0.0 {
        y[idx_x] = 0.0;
        y[idx_xo] = 0.0;
    } else if cur > 1e-30 {
        let ratio = new_total / cur;
        y[idx_x] *= ratio;
        y[idx_xo] *= ratio;
    } else {
        y[idx_x] = new_total;
        y[idx_xo] = 0.0;
    }
}

fn solve_lu8(mut a: [[f64; NUM_SPECIES]; NUM_SPECIES], b: &State) -> Result<State, String> {
    let mut piv = [0, 1, 2, 3, 4, 5, 6, 7];
    for k in 0..NUM_SPECIES {
        let mut max_row = k;
        let mut max_val = a[k][k].abs();
        for row in (k + 1)..NUM_SPECIES {
            let v = a[row][k].abs();
            if v > max_val {
                max_val = v;
                max_row = row;
            }
        }
        if !max_val.is_finite() || max_val < 1e-300 {
            return Err("Singular 8x8 linear system in atmospheric layer step.".to_string());
        }
        if max_row != k {
            a.swap(k, max_row);
            piv.swap(k, max_row);
        }
        let pivot = a[k][k];
        for i in (k + 1)..NUM_SPECIES {
            let factor = a[i][k] / pivot;
            a[i][k] = factor;
            for j in (k + 1)..NUM_SPECIES {
                a[i][j] -= factor * a[k][j];
            }
        }
    }
    let mut x = [0.0; NUM_SPECIES];
    for i in 0..NUM_SPECIES {
        x[i] = b[piv[i]];
    }
    for i in 1..NUM_SPECIES {
        let mut sum = x[i];
        for j in 0..i {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum;
    }
    for i in (0..NUM_SPECIES).rev() {
        let mut sum = x[i];
        for j in (i + 1)..NUM_SPECIES {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    Ok(x)
}

fn rhs_with_source(y: &State, r: &RateConstants, o_prod_rate: f64) -> State {
    let mut f = rhs(y, r);
    // O2 + hv -> 2 O continuously creates odd oxygen in sunlit stratospheric layers.
    f[IDX_O] += o_prod_rate;
    f
}

fn clamp_layer_state(y: &mut State, cat_totals: [f64; 3]) {
    if y[IDX_O3] < 0.0 {
        y[IDX_O3] = 0.0;
    }
    if y[IDX_O] < 0.0 {
        y[IDX_O] = 0.0;
    }
    let pairs = [
        (IDX_NO, IDX_NO2, cat_totals[0]),
        (IDX_CL, IDX_CLO, cat_totals[1]),
        (IDX_BR, IDX_BRO, cat_totals[2]),
    ];
    for (a, b, tot) in pairs {
        if tot <= 0.0 {
            y[a] = 0.0;
            y[b] = 0.0;
            continue;
        }
        let va = y[a].max(0.0);
        let vb = y[b].max(0.0);
        let sum = va + vb;
        if sum > 0.0 {
            let scale = tot / sum;
            y[a] = va * scale;
            y[b] = vb * scale;
        } else {
            y[a] = tot;
            y[b] = 0.0;
        }
    }
}

/// Integrates one atmospheric layer over dt_s using adaptive L-stable Rosenbrock23.
fn integrate_layer_rosenbrock23(
    y_init: &State,
    r: &RateConstants,
    o_prod_rate: f64,
    dt_s: f64,
) -> Result<State, String> {
    if dt_s <= 0.0 {
        return Ok(*y_init);
    }
    let d = 1.0 / (2.0 + 2.0_f64.sqrt());
    let e32 = 6.0 + 2.0_f64.sqrt();
    let rtol = 1e-4;
    let atol = 1e-2;
    let cat_totals = [
        y_init[IDX_NO] + y_init[IDX_NO2],
        y_init[IDX_CL] + y_init[IDX_CLO],
        y_init[IDX_BR] + y_init[IDX_BRO],
    ];

    let mut y = *y_init;
    let mut t = 0.0;
    let mut h = (dt_s * 1e-3).clamp(1e-3, 120.0);
    let h_min = 1e-9;
    let max_steps = 800usize;
    let mut steps = 0usize;

    while t < dt_s && (dt_s - t) > 1e-9 * dt_s.max(1.0) {
        if steps >= max_steps {
            break;
        }
        if t + h > dt_s {
            h = dt_s - t;
        }

        let f0 = rhs_with_source(&y, r, o_prod_rate);
        let jac = jacobian(&y, r);
        let mut w = [[0.0; NUM_SPECIES]; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            for j in 0..NUM_SPECIES {
                w[i][j] = (if i == j { 1.0 } else { 0.0 }) - h * d * jac[i][j];
            }
        }

        let k1 = match solve_lu8(w, &f0) {
            Ok(v) => v,
            Err(_) => {
                h *= 0.25;
                if h < h_min {
                    return Err("Layer step underflow (singular Jacobian).".to_string());
                }
                steps += 1;
                continue;
            }
        };

        let mut y_mid = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            y_mid[i] = (y[i] + 0.5 * h * k1[i]).max(0.0);
        }
        let f1 = rhs_with_source(&y_mid, r, o_prod_rate);

        let mut rhs2 = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            rhs2[i] = f1[i] - k1[i];
        }
        let dk2 = match solve_lu8(w, &rhs2) {
            Ok(v) => v,
            Err(_) => {
                h *= 0.25;
                steps += 1;
                continue;
            }
        };

        let mut k2 = [0.0; NUM_SPECIES];
        let mut y_next = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            k2[i] = k1[i] + dk2[i];
            y_next[i] = y[i] + h * k2[i];
        }
        let mut y_next_eval = y_next;
        for v in y_next_eval.iter_mut() {
            if *v < 0.0 {
                *v = 0.0;
            }
        }
        let f2 = rhs_with_source(&y_next_eval, r, o_prod_rate);

        let mut rhs3 = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            rhs3[i] = f2[i] - e32 * (k2[i] - f1[i]) - 2.0 * (k1[i] - f0[i]);
        }
        let k3 = match solve_lu8(w, &rhs3) {
            Ok(v) => v,
            Err(_) => {
                h *= 0.25;
                steps += 1;
                continue;
            }
        };

        let mut err_sq = 0.0;
        let mut bad = false;
        for i in 0..NUM_SPECIES {
            let err_i = (h / 6.0) * (k1[i] - 2.0 * k2[i] + k3[i]);
            if !y_next[i].is_finite() || !err_i.is_finite() {
                bad = true;
                break;
            }
            if y_next[i] < -1e-2 * y[i].abs().max(1.0) {
                bad = true;
                break;
            }
            let scale = atol + rtol * y[i].abs().max(y_next[i].abs());
            let ratio = err_i / scale;
            err_sq += ratio * ratio;
        }

        if bad {
            h *= 0.25;
            if h < h_min {
                return Err("Layer step underflow preserving positive concentrations.".to_string());
            }
            steps += 1;
            continue;
        }

        let err_norm = (err_sq / (NUM_SPECIES as f64)).sqrt();
        if err_norm <= 1.0 {
            clamp_layer_state(&mut y_next, cat_totals);
            t += h;
            y = y_next;
            let fac = if err_norm > 1e-16 {
                (0.9 * err_norm.powf(-1.0 / 3.0)).clamp(0.25, 5.0)
            } else {
                5.0
            };
            h *= fac;
        } else {
            h *= (0.9 * err_norm.powf(-1.0 / 3.0)).clamp(0.1, 0.5);
            if h < h_min {
                return Err("Layer step underflow meeting tolerance.".to_string());
            }
        }
        steps += 1;
    }

    Ok(y)
}

impl Default for AtmosphereSim {
    fn default() -> Self {
        Self::new()
    }
}

impl AtmosphereSim {
    pub fn new() -> Self {
        let mut states = [[0.0; NUM_SPECIES]; NUM_LAYERS];
        let mut prod_base = [0.0; NUM_LAYERS];

        for (i, spec) in LAYER_SPECS.iter().enumerate() {
            if i < STRAT_START_LAYER {
                states[i][IDX_O3] = spec.o3_base;
                continue;
            }
            let r = layer_rates(spec, spec.j3_base);
            let o_eq = if r.k_rec_eff > 0.0 {
                (r.j3 * spec.o3_base) / r.k_rec_eff
            } else {
                0.0
            };
            let (no, no2) = partition_pair(spec.nox_base, r.k_nox_1, r.k_nox_2, spec.o3_base, o_eq);
            let (cl, clo) = partition_pair(spec.clox_base, r.k_clox_1, r.k_clox_2, spec.o3_base, o_eq);
            let (br, bro) = partition_pair(spec.brox_base, r.k_brox_1, r.k_brox_2, spec.o3_base, o_eq);
            states[i] = [spec.o3_base, o_eq, no, no2, cl, clo, br, bro];

            // Calibrate natural O2 + hv -> 2 O production to match natural 1950 odd-oxygen sink.
            let ox_loss = ox_destruction_rates(&states[i], &r);
            prod_base[i] = ox_loss[0] + ox_loss[1] + ox_loss[2] + ox_loss[3];
        }

        let overhead_base = Self::compute_overhead_columns(&states);
        let baseline_col = Self::total_o3_column(&states);
        let baseline_du = baseline_col / DU_FACTOR;
        let baseline_uvi = UVI_ZERO_OZONE * (-SIGMA_ERY_UVB * baseline_col).exp();

        Self {
            sim_days: 0.0,
            n_mult: 1.0,
            cl_mult: 1.0,
            br_mult: 1.0,
            solar_mult: 1.0,
            baseline_du,
            baseline_uvi,
            overhead_base,
            prod_base,
            states,
        }
    }

    fn total_o3_column(states: &[State; NUM_LAYERS]) -> f64 {
        states.iter().map(|s| s[IDX_O3] * DZ_CM).sum()
    }

    fn compute_overhead_columns(states: &[State; NUM_LAYERS]) -> [f64; NUM_LAYERS] {
        let mut overhead = [0.0; NUM_LAYERS];
        let mut above = 0.0;
        for i in (0..NUM_LAYERS).rev() {
            let slab = states[i][IDX_O3] * DZ_CM;
            overhead[i] = above + 0.5 * slab;
            above += slab;
        }
        overhead
    }

    pub fn set_multipliers(
        &mut self,
        n_mult: f64,
        cl_mult: f64,
        br_mult: f64,
        solar_mult: f64,
    ) -> Result<(), String> {
        for (name, v) in [
            ("NOx multiplier", n_mult),
            ("ClOx multiplier", cl_mult),
            ("BrOx multiplier", br_mult),
            ("Solar UV multiplier", solar_mult),
        ] {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("{name} must be finite and non-negative."));
            }
        }
        self.n_mult = n_mult.min(50.0);
        self.cl_mult = cl_mult.min(50.0);
        self.br_mult = br_mult.min(50.0);
        self.solar_mult = solar_mult.clamp(0.1, 3.0);

        for (i, spec) in LAYER_SPECS.iter().enumerate() {
            if i < STRAT_START_LAYER {
                continue;
            }
            rescale_pair(&mut self.states[i], IDX_NO, IDX_NO2, spec.nox_base * self.n_mult);
            rescale_pair(&mut self.states[i], IDX_CL, IDX_CLO, spec.clox_base * self.cl_mult);
            rescale_pair(&mut self.states[i], IDX_BR, IDX_BRO, spec.brox_base * self.br_mult);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let (n, cl, br, sol) = (self.n_mult, self.cl_mult, self.br_mult, self.solar_mult);
        *self = Self::new();
        let _ = self.set_multipliers(n, cl, br, sol);
    }

    /// Advances the entire 14-layer atmosphere forward by `days` simulated days.
    pub fn step_days(&mut self, days: f64) -> Result<AtmosphereSnapshot, String> {
        if !days.is_finite() || days <= 0.0 {
            return Err("Time step in days must be finite and positive.".to_string());
        }
        // Sub-step into <= 0.5-day slices so UV self-shielding and eddy mixing stay tightly coupled.
        let n_sub = (days / 0.5).ceil().max(1.0) as usize;
        let sub_days = days / (n_sub as f64);
        let dt_s = sub_days * 86_400.0;

        for _ in 0..n_sub {
            let overhead = Self::compute_overhead_columns(&self.states);

            // 1. Stiff chemical kinetics + Beer-Lambert UV self-shielding in each stratospheric layer.
            for (i, spec) in LAYER_SPECS.iter().enumerate() {
                if i < STRAT_START_LAYER {
                    // Tropospheric O3 relaxes gently toward surface/troposphere background.
                    let relax = (dt_s / (30.0 * 86_400.0)).min(0.2);
                    self.states[i][IDX_O3] += relax * (spec.o3_base - self.states[i][IDX_O3]);
                    continue;
                }
                let delta_n = overhead[i] - self.overhead_base[i];
                let j3_eff = self.solar_mult
                    * spec.j3_base
                    * (-SIGMA_J3_SHIELD * delta_n).exp().clamp(0.25, 4.0);
                let prod_eff = self.solar_mult
                    * self.prod_base[i]
                    * (-SIGMA_J2_SHIELD * delta_n).exp().clamp(0.25, 4.0);

                let rates = layer_rates(spec, j3_eff);
                self.states[i] = integrate_layer_rosenbrock23(&self.states[i], &rates, prod_eff, dt_s)?;
            }

            // 2. Conservative 1-D vertical eddy mixing (K_zz) of O3 across adjacent layers.
            let alpha = (K_ZZ_M2_S * dt_s / (DZ_M * DZ_M)).min(0.15);
            let mut o3_new = [0.0; NUM_LAYERS];
            for i in 0..NUM_LAYERS {
                let c = self.states[i][IDX_O3];
                let up = if i + 1 < NUM_LAYERS {
                    self.states[i + 1][IDX_O3]
                } else {
                    c
                };
                let dn = if i > 0 {
                    self.states[i - 1][IDX_O3]
                } else {
                    c
                };
                o3_new[i] = (c + alpha * (up - 2.0 * c + dn)).max(0.0);
            }
            for i in 0..NUM_LAYERS {
                self.states[i][IDX_O3] = o3_new[i];
            }

            self.sim_days += sub_days;
        }

        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> AtmosphereSnapshot {
        let overhead = Self::compute_overhead_columns(&self.states);
        let total_col = Self::total_o3_column(&self.states);
        let total_du = total_col / DU_FACTOR;

        let tau_ery = SIGMA_ERY_UVB * total_col;
        let uv_index = UVI_ZERO_OZONE * self.solar_mult * (-tau_ery).exp();
        let uvb_mw_m2 = uv_index * 25.0; // WHO standard: 1 UVI = 25 mW/m^2 erythemal irradiance
        let dna_damage_factor = if self.baseline_uvi > 1e-12 {
            uv_index / self.baseline_uvi
        } else {
            1.0
        };
        let uvc_leak_pct = 100.0 * (-SIGMA_UVC_254 * total_col).exp();

        let hazard_level = if total_du < 150.0 || uv_index >= 14.0 {
            "EXTREME UV HAZARD"
        } else if total_du < 220.0 || uv_index >= 10.0 {
            "OZONE HOLE (<220 DU)"
        } else if total_du < 265.0 || uv_index >= 8.0 {
            "ELEVATED UV"
        } else {
            "NORMAL"
        }
        .to_string();

        let mut layers = Vec::with_capacity(NUM_LAYERS);
        for (i, spec) in LAYER_SPECS.iter().enumerate() {
            let st = &self.states[i];
            let delta_n = overhead[i] - self.overhead_base[i];
            let j3_eff = if i < STRAT_START_LAYER {
                0.0
            } else {
                self.solar_mult * spec.j3_base * (-SIGMA_J3_SHIELD * delta_n).exp().clamp(0.25, 4.0)
            };
            let rates = layer_rates(spec, j3_eff);
            let yields = if i < STRAT_START_LAYER {
                normalize_branching_yields([0.0; 4])
            } else {
                normalize_branching_yields(ox_destruction_rates(st, &rates))
            };
            let dominant = if i < STRAT_START_LAYER {
                "Troposphere".to_string()
            } else {
                let pairs = [
                    ("Chapman", yields.phi_chapman),
                    ("NOx", yields.phi_nox),
                    ("ClOx", yields.phi_clox),
                    ("BrOx", yields.phi_brox),
                ];
                let mut best = ("Chapman", -1.0_f64);
                for p in pairs {
                    if p.1 > best.1 {
                        best = p;
                    }
                }
                best.0.to_string()
            };

            layers.push(LayerSnapshot {
                alt_km: spec.alt_km,
                temp_k: spec.temp_k,
                o3: st[IDX_O3],
                o3_baseline: spec.o3_base,
                o: st[IDX_O],
                nox: st[IDX_NO] + st[IDX_NO2],
                clox: st[IDX_CL] + st[IDX_CLO],
                brox: st[IDX_BR] + st[IDX_BRO],
                j3_eff,
                loss_share_chapman: yields.phi_chapman,
                loss_share_nox: yields.phi_nox,
                loss_share_clox: yields.phi_clox,
                loss_share_brox: yields.phi_brox,
                dominant,
            });
        }

        AtmosphereSnapshot {
            sim_days: self.sim_days,
            total_du,
            baseline_du: self.baseline_du,
            uv_index,
            uvb_mw_m2,
            dna_damage_factor,
            uvc_leak_pct,
            hazard_level,
            n_mult: self.n_mult,
            cl_mult: self.cl_mult,
            br_mult: self.br_mult,
            solar_mult: self.solar_mult,
            layers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_atmosphere_baseline_holds_near_300_du() {
        let mut sim = AtmosphereSim::new();
        let snap0 = sim.snapshot();
        assert!((snap0.total_du - 300.0).abs() < 2.0);
        let snap10 = match sim.step_days(10.0) {
            Ok(s) => s,
            Err(e) => panic!("step_days failed: {e}"),
        };
        assert!((snap10.total_du - snap0.total_du).abs() < 10.0);
        assert!(snap10.uv_index > 5.0 && snap10.uv_index < 9.0);
    }

    #[test]
    fn test_halogen_spike_depletes_ozone_and_raises_surface_uv_then_recovers() {
        let mut sim = AtmosphereSim::new();
        let base = sim.snapshot();

        if let Err(e) = sim.set_multipliers(1.0, 12.0, 10.0, 1.0) {
            panic!("set_multipliers failed: {e}");
        }
        let depleted = match sim.step_days(25.0) {
            Ok(s) => s,
            Err(e) => panic!("depletion step failed: {e}"),
        };
        assert!(depleted.total_du < base.total_du - 35.0);
        assert!(depleted.uv_index > base.uv_index + 1.5);
        assert!(depleted.dna_damage_factor > 1.25);

        // Montreal Protocol recovery: return halogens to 1x baseline.
        if let Err(e) = sim.set_multipliers(1.0, 1.0, 1.0, 1.0) {
            panic!("recovery set_multipliers failed: {e}");
        }
        let recovered = match sim.step_days(25.0) {
            Ok(s) => s,
            Err(e) => panic!("recovery step failed: {e}"),
        };
        assert!(recovered.total_du > depleted.total_du + 10.0);
        assert!(recovered.uv_index < depleted.uv_index);
    }
}