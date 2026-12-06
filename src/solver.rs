use serde::{Deserialize, Serialize};

use crate::kinetics::{
    jacobian, normalize_branching_yields, o2_net_produced, ox_destruction_rates, rhs,
    BranchingYields, RateConstants, SimParams, State, IDX_BR, IDX_BRO, IDX_CL, IDX_CLO, IDX_NO,
    IDX_NO2, NUM_SPECIES,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SolverConfig {
    pub rtol: f64,
    pub atol: f64,
    pub max_steps: usize,
    pub max_output_points: usize,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            rtol: 1e-7,
            atol: 1e-6,
            max_steps: 50_000,
            max_output_points: 400,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trajectory {
    pub times: Vec<f64>,
    pub states: Vec<State>,
    pub o2_net: Vec<f64>,
    pub yields_instant: Vec<BranchingYields>,
    pub yields_cumulative: BranchingYields,
    pub steps_taken: usize,
    pub steps_rejected: usize,
    pub max_catalyst_rel_err: f64,
}

/// Partial-pivoting LU factorization for the 8x8 implicit Rosenbrock system.
struct Lu8 {
    lu: [[f64; NUM_SPECIES]; NUM_SPECIES],
    piv: [usize; NUM_SPECIES],
}

impl Lu8 {
    fn factorize(mut a: [[f64; NUM_SPECIES]; NUM_SPECIES]) -> Result<Self, String> {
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
                return Err("Singular or non-finite linear system in Rosenbrock23.".to_string());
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
        Ok(Self { lu: a, piv })
    }

    fn solve(&self, b: &State) -> State {
        let mut x = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            x[i] = b[self.piv[i]];
        }
        for i in 1..NUM_SPECIES {
            let mut sum = x[i];
            for j in 0..i {
                sum -= self.lu[i][j] * x[j];
            }
            x[i] = sum;
        }
        for i in (0..NUM_SPECIES).rev() {
            let mut sum = x[i];
            for j in (i + 1)..NUM_SPECIES {
                sum -= self.lu[i][j] * x[j];
            }
            x[i] = sum / self.lu[i][i];
        }
        x
    }
}

/// Clamps tiny negative numerical noise while preserving exact catalyst pair mass [X] + [XO].
fn clamp_noise_conserving_mass(y: &mut State, noise_floor: f64) {
    let pairs = [(IDX_NO, IDX_NO2), (IDX_CL, IDX_CLO), (IDX_BR, IDX_BRO)];
    for (a, b) in pairs {
        if y[a] < 0.0 && y[a] >= -noise_floor {
            let neg = y[a];
            y[a] = 0.0;
            y[b] = (y[b] + neg).max(0.0);
        }
        if y[b] < 0.0 && y[b] >= -noise_floor {
            let neg = y[b];
            y[b] = 0.0;
            y[a] = (y[a] + neg).max(0.0);
        }
    }
    for val in y.iter_mut() {
        if *val < 0.0 && *val >= -noise_floor {
            *val = 0.0;
        }
    }
}

fn max_catalyst_error(y0: &State, y: &State) -> f64 {
    let pairs = [(IDX_NO, IDX_NO2), (IDX_CL, IDX_CLO), (IDX_BR, IDX_BRO)];
    let mut max_err = 0.0_f64;
    for (a, b) in pairs {
        let init = y0[a] + y0[b];
        if init > 0.0 {
            let cur = y[a] + y[b];
            let rel = (cur - init).abs() / init;
            if rel > max_err {
                max_err = rel;
            }
        }
    }
    max_err
}

fn select_initial_step(y0: &State, rates: &RateConstants, cfg: &SolverConfig, t_end: f64) -> f64 {
    let f0 = rhs(y0, rates);
    let mut max_inv_tau = 0.0_f64;
    for i in 0..NUM_SPECIES {
        let scale = cfg.atol.max(y0[i].abs());
        let inv_tau = f0[i].abs() / scale;
        if inv_tau.is_finite() && inv_tau > max_inv_tau {
            max_inv_tau = inv_tau;
        }
    }
    let h_est = if max_inv_tau > 0.0 {
        0.01 / max_inv_tau
    } else {
        t_end * 1e-4
    };
    h_est.clamp(1e-9_f64.min(t_end * 1e-6), t_end * 1e-2)
}

fn downsample_indices(total: usize, max_points: usize) -> Vec<usize> {
    if total <= max_points || max_points < 4 {
        return (0..total).collect();
    }
    // Preserve early induction steps plus evenly spaced coverage to t_end.
    let head_keep = (max_points / 5).min(total / 3).max(2);
    let mut indices = Vec::with_capacity(max_points);
    for i in 0..head_keep {
        indices.push(i);
    }
    let tail_slots = max_points - head_keep;
    let start = head_keep;
    let span = total - 1 - start;
    for k in 0..tail_slots {
        let idx = if tail_slots <= 1 {
            total - 1
        } else {
            start + (k * span) / (tail_slots - 1)
        };
        if indices.last().copied() != Some(idx) {
            indices.push(idx);
        }
    }
    if indices.last().copied() != Some(total - 1) {
        indices.push(total - 1);
    }
    indices
}

/// Integrates the stiff 8-species ozone ODE system using L-stable adaptive Rosenbrock23 (ode23s).
pub fn solve_ode(params: &SimParams, cfg: &SolverConfig) -> Result<Trajectory, String> {
    let rates = params.active_rates()?;
    if !cfg.rtol.is_finite() || cfg.rtol <= 0.0 || !cfg.atol.is_finite() || cfg.atol <= 0.0 {
        return Err("Solver tolerances rtol and atol must be finite and positive.".to_string());
    }
    if cfg.max_steps == 0 {
        return Err("Solver max_steps must be greater than zero.".to_string());
    }

    // L-stable Shampine-Reichelt Rosenbrock23 constants.
    let d = 1.0 / (2.0 + 2.0_f64.sqrt());
    let e32 = 6.0 + 2.0_f64.sqrt();
    let h_min = (params.t_end * 1e-13).max(1e-15);
    let noise_floor = cfg.atol.max(1e-30);

    let y0 = params.y0;
    let mut y = y0;
    let mut t = 0.0;
    let mut h = select_initial_step(&y0, &rates, cfg, params.t_end);

    let mut all_t = Vec::with_capacity(256);
    let mut all_y = Vec::with_capacity(256);
    all_t.push(t);
    all_y.push(y);

    let mut prev_ox = ox_destruction_rates(&y, &rates);
    let mut cum_ox = [0.0_f64; 4];
    let mut max_cat_err = 0.0_f64;
    let mut steps_taken = 0usize;
    let mut steps_rejected = 0usize;
    let mut prev_rejected = false;

    while t < params.t_end && (params.t_end - t) > 1e-12 * params.t_end.max(1.0) {
        if steps_taken + steps_rejected >= cfg.max_steps {
            return Err(format!(
                "Stiff solver exceeded max_steps ({}) at t = {:.4e} s.",
                cfg.max_steps, t
            ));
        }
        if t + h > params.t_end {
            h = params.t_end - t;
        }

        let f0 = rhs(&y, &rates);
        let jac = jacobian(&y, &rates);

        let mut w = [[0.0; NUM_SPECIES]; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            for j in 0..NUM_SPECIES {
                w[i][j] = (if i == j { 1.0 } else { 0.0 }) - h * d * jac[i][j];
            }
        }

        let lu = match Lu8::factorize(w) {
            Ok(lu) => lu,
            Err(_) => {
                steps_rejected += 1;
                prev_rejected = true;
                h *= 0.5;
                if h < h_min {
                    return Err("Step size underflow due to singular Jacobian.".to_string());
                }
                continue;
            }
        };

        let k1 = lu.solve(&f0);
        let mut y_mid = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            y_mid[i] = y[i] + 0.5 * h * k1[i];
        }
        let f1 = rhs(&y_mid, &rates);

        let mut rhs2 = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            rhs2[i] = f1[i] - k1[i];
        }
        let dk2 = lu.solve(&rhs2);

        let mut k2 = [0.0; NUM_SPECIES];
        let mut y_next = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            k2[i] = k1[i] + dk2[i];
            y_next[i] = y[i] + h * k2[i];
        }

        let f2 = rhs(&y_next, &rates);
        let mut rhs3 = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            rhs3[i] = f2[i] - e32 * (k2[i] - f1[i]) - 2.0 * (k1[i] - f0[i]);
        }
        let k3 = lu.solve(&rhs3);

        let mut err_sq_sum = 0.0;
        let mut bad_state = false;
        for i in 0..NUM_SPECIES {
            let err_i = (h / 6.0) * (k1[i] - 2.0 * k2[i] + k3[i]);
            if !y_next[i].is_finite() || !err_i.is_finite() || y_next[i] < -noise_floor {
                bad_state = true;
                break;
            }
            let scale = cfg.atol + cfg.rtol * y[i].abs().max(y_next[i].abs());
            let ratio = err_i / scale;
            err_sq_sum += ratio * ratio;
        }

        if bad_state {
            steps_rejected += 1;
            prev_rejected = true;
            h *= 0.25;
            if h < h_min {
                return Err("Step size underflow preserving non-negative concentrations.".to_string());
            }
            continue;
        }

        let err_norm = (err_sq_sum / (NUM_SPECIES as f64)).sqrt();
        if err_norm <= 1.0 {
            clamp_noise_conserving_mass(&mut y_next, noise_floor);
            let dt = h;
            t += dt;
            y = y_next;
            steps_taken += 1;

            let cur_ox = ox_destruction_rates(&y, &rates);
            for k in 0..4 {
                cum_ox[k] += 0.5 * (prev_ox[k] + cur_ox[k]) * dt;
            }
            prev_ox = cur_ox;

            let cat_err = max_catalyst_error(&y0, &y);
            if cat_err > max_cat_err {
                max_cat_err = cat_err;
            }

            all_t.push(t);
            all_y.push(y);

            let raw_fac = if err_norm > 1e-16 {
                0.9 * err_norm.powf(-1.0 / 3.0)
            } else {
                5.0
            };
            let max_grow = if prev_rejected { 1.0 } else { 5.0 };
            h *= raw_fac.clamp(0.2, max_grow);
            prev_rejected = false;
        } else {
            steps_rejected += 1;
            prev_rejected = true;
            let shrink = (0.9 * err_norm.powf(-1.0 / 3.0)).clamp(0.1, 0.5);
            h *= shrink;
            if h < h_min {
                return Err("Step size underflow meeting solver accuracy tolerance.".to_string());
            }
        }
    }

    let keep = downsample_indices(all_t.len(), cfg.max_output_points);
    let mut times = Vec::with_capacity(keep.len());
    let mut states = Vec::with_capacity(keep.len());
    let mut o2_net = Vec::with_capacity(keep.len());
    let mut yields_instant = Vec::with_capacity(keep.len());

    for idx in keep {
        let st = all_y[idx];
        times.push(all_t[idx]);
        states.push(st);
        o2_net.push(o2_net_produced(&y0, &st));
        yields_instant.push(normalize_branching_yields(ox_destruction_rates(&st, &rates)));
    }

    Ok(Trajectory {
        times,
        states,
        o2_net,
        yields_instant,
        yields_cumulative: normalize_branching_yields(cum_ox),
        steps_taken,
        steps_rejected,
        max_catalyst_rel_err: max_cat_err,
    })
}

/// Linearly interpolates the half-life t_1/2 where conc(t) reaches 0.5 * conc[0].
pub fn estimate_half_life(times: &[f64], conc: &[f64]) -> Option<f64> {
    if times.len() != conc.len() || conc.len() < 2 || conc[0] <= 0.0 {
        return None;
    }
    let target = 0.5 * conc[0];
    for i in 1..conc.len() {
        if conc[i] <= target {
            let c0 = conc[i - 1];
            let c1 = conc[i];
            if (c0 - c1).abs() <= 1e-30 {
                return Some(times[i]);
            }
            let frac = (c0 - target) / (c0 - c1);
            return Some(times[i - 1] + frac * (times[i] - times[i - 1]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinetics::{
        oxygen_atoms_in_state, ssa_xo_concentration, CatalystFamily, PresetId, ReactorMode,
        IDX_O3,
    };

    #[test]
    fn test_lu8_partial_pivoting() {
        let mut a = [[0.0; NUM_SPECIES]; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            let row = (i + 3) % NUM_SPECIES;
            a[row][i] = (i as f64) + 2.0;
            a[row][(i + 1) % NUM_SPECIES] = -0.5;
        }
        let x_true: State = [1.0, -2.0, 3.5, 0.25, -4.0, 2.0, 1.5, -0.75];
        let mut b = [0.0; NUM_SPECIES];
        for i in 0..NUM_SPECIES {
            for j in 0..NUM_SPECIES {
                b[i] += a[i][j] * x_true[j];
            }
        }
        let lu = match Lu8::factorize(a) {
            Ok(v) => v,
            Err(e) => panic!("LU factorization failed: {e}"),
        };
        let x_sol = lu.solve(&b);
        for i in 0..NUM_SPECIES {
            assert!((x_sol[i] - x_true[i]).abs() < 1e-13);
        }
    }

    #[test]
    fn test_strict_catalyst_and_oxygen_conservation_closed_batch() {
        let params = SimParams::preset(PresetId::EqualCatalystBenchmark);
        let cfg = SolverConfig::default();
        let traj = match solve_ode(&params, &cfg) {
            Ok(t) => t,
            Err(e) => panic!("solve_ode failed: {e}"),
        };
        assert!(traj.max_catalyst_rel_err < 1e-9);

        let o_atoms_0 = oxygen_atoms_in_state(&params.y0);
        for (st, &o2_prod) in traj.states.iter().zip(traj.o2_net.iter()) {
            let o_atoms_now = oxygen_atoms_in_state(st) + 2.0 * o2_prod;
            let rel_o = (o_atoms_now - o_atoms_0).abs() / o_atoms_0;
            assert!(rel_o < 1e-12, "Oxygen conservation error: {rel_o:.3e}");
            assert!(st[IDX_O3] <= params.y0[IDX_O3] + 1e-6);
        }

        let phi_sum = traj.yields_cumulative.phi_chapman
            + traj.yields_cumulative.phi_nox
            + traj.yields_cumulative.phi_clox
            + traj.yields_cumulative.phi_brox;
        assert!((phi_sum - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_stiff_photolytic_stratosphere_presets_conserve_catalysts() {
        let cfg = SolverConfig::default();
        for preset in [
            PresetId::LowerStratosphere20km,
            PresetId::MidStratosphere30km,
            PresetId::UpperStratosphere40km,
        ] {
            let params = SimParams::preset(preset);
            let traj = match solve_ode(&params, &cfg) {
                Ok(t) => t,
                Err(e) => panic!("Preset {preset:?} failed: {e}"),
            };
            assert!(traj.max_catalyst_rel_err < 1e-9);
            assert!(traj.steps_taken > 10);
            for st in &traj.states {
                for &v in st {
                    assert!(v >= 0.0 && v.is_finite());
                }
            }
        }
    }

    #[test]
    fn test_exact_ode_converges_to_analytical_ssa() {
        // Trace catalysts with large [O3] and [O] keep bulk species quasi-constant.
        let params = SimParams {
            mode: ReactorMode::ClosedBatch,
            temperature_k: 240.0,
            y0: [1.0e12, 1.0e12, 1.0e7, 0.0, 1.0e7, 0.0, 1.0e7, 0.0],
            m_conc: 0.0,
            o2_conc: 0.0,
            j3: 0.0,
            flags: crate::kinetics::CatalystFlags::default(),
            t_end: 5.0,
        };
        let rates = match params.active_rates() {
            Ok(r) => r,
            Err(e) => panic!("active_rates failed: {e}"),
        };
        let traj = match solve_ode(&params, &SolverConfig::default()) {
            Ok(t) => t,
            Err(e) => panic!("solve_ode failed: {e}"),
        };
        let final_state = match traj.states.last() {
            Some(s) => s,
            None => panic!("Empty trajectory"),
        };

        for (fam, xo_idx) in [
            (CatalystFamily::NOx, IDX_NO2),
            (CatalystFamily::ClOx, IDX_CLO),
            (CatalystFamily::BrOx, IDX_BRO),
        ] {
            let xo_ss = ssa_xo_concentration(fam, final_state, &rates);
            let xo_exact = final_state[xo_idx];
            let rel_err = (xo_exact - xo_ss).abs() / xo_ss;
            assert!(
                rel_err < 1e-3,
                "SSA convergence failed for {fam:?}: exact={xo_exact:.6e}, ss={xo_ss:.6e}, rel={rel_err:.3e}"
            );
        }
    }
}