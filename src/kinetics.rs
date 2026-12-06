use serde::{Deserialize, Serialize};

/// Avogadro's constant (molecules mol^-1).
pub const N_A: f64 = 6.022_140_76e23;
/// Universal gas constant (J mol^-1 K^-1).
pub const R_GAS: f64 = 8.314_462_618;

pub const NUM_SPECIES: usize = 8;
pub const IDX_O3: usize = 0;
pub const IDX_O: usize = 1;
pub const IDX_NO: usize = 2;
pub const IDX_NO2: usize = 3;
pub const IDX_CL: usize = 4;
pub const IDX_CLO: usize = 5;
pub const IDX_BR: usize = 6;
pub const IDX_BRO: usize = 7;

pub type State = [f64; NUM_SPECIES];
pub type Jacobian = [[f64; NUM_SPECIES]; NUM_SPECIES];

/// Elementary NASA JPL Arrhenius parameters: A (cm^3 molecule^-1 s^-1), E/R (K).
pub const JPL_CHAPMAN: (f64, f64) = (8.0e-12, 2060.0);
pub const JPL_NOX_1: (f64, f64) = (3.0e-12, 1500.0);
pub const JPL_NOX_2: (f64, f64) = (5.1e-12, -210.0);
pub const JPL_CLOX_1: (f64, f64) = (2.3e-11, 200.0);
pub const JPL_CLOX_2: (f64, f64) = (2.8e-11, -85.0);
pub const JPL_BROX_1: (f64, f64) = (1.6e-11, 780.0);
pub const JPL_BROX_2: (f64, f64) = (1.9e-11, -230.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactorMode {
    ClosedBatch,
    DaytimePhotolytic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresetId {
    EqualCatalystBenchmark,
    LowerStratosphere20km,
    MidStratosphere30km,
    UpperStratosphere40km,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalystFamily {
    NOx,
    ClOx,
    BrOx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RdsStep {
    Step1Ozone,
    Step2AtomicO,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CatalystFlags {
    pub chapman: bool,
    pub nox: bool,
    pub clox: bool,
    pub brox: bool,
}

impl Default for CatalystFlags {
    fn default() -> Self {
        Self {
            chapman: true,
            nox: true,
            clox: true,
            brox: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimParams {
    pub mode: ReactorMode,
    pub temperature_k: f64,
    pub y0: State,
    pub m_conc: f64,
    pub o2_conc: f64,
    pub j3: f64,
    pub flags: CatalystFlags,
    pub t_end: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RateConstants {
    pub k_chapman: f64,
    pub k_nox_1: f64,
    pub k_nox_2: f64,
    pub k_clox_1: f64,
    pub k_clox_2: f64,
    pub k_brox_1: f64,
    pub k_brox_2: f64,
    pub j3: f64,
    pub k_rec_eff: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReactionRow {
    pub id: u8,
    pub family: String,
    pub equation: String,
    pub a_factor: f64,
    pub e_over_r: f64,
    pub ea_kj_mol: f64,
    pub k_molec: f64,
    pub k_molar: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BranchingYields {
    pub phi_chapman: f64,
    pub phi_nox: f64,
    pub phi_clox: f64,
    pub phi_brox: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrheniusPoint {
    pub temp_k: f64,
    pub inv_temp: f64,
    pub ln_k_chapman: f64,
    pub ln_k_nox_obs: f64,
    pub ln_k_clox_obs: f64,
    pub ln_k_brox_obs: f64,
    pub rds_nox: RdsStep,
    pub rds_clox: RdsStep,
    pub rds_brox: RdsStep,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrheniusCycleFit {
    pub family: String,
    pub ea_apparent_kj_mol: f64,
    pub r_squared: f64,
    pub rds_at_200k: RdsStep,
    pub rds_at_270k: RdsStep,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrheniusSweepResult {
    pub points: Vec<ArrheniusPoint>,
    pub fits: Vec<ArrheniusCycleFit>,
}

/// Computes bimolecular Arrhenius rate constant k(T) = A * exp(-(E/R) / T).
pub fn arrhenius_k(a: f64, e_over_r: f64, t_k: f64) -> f64 {
    a * (-e_over_r / t_k).exp()
}

/// Converts a second-order rate constant from cm^3 molecule^-1 s^-1 to M^-1 s^-1.
pub fn k_molec_to_molar(k_molec: f64) -> f64 {
    k_molec * N_A / 1000.0
}

/// Converts E/R (K) to activation energy E_a (kJ mol^-1).
pub fn ea_kj_mol(e_over_r: f64) -> f64 {
    e_over_r * R_GAS / 1000.0
}

/// Effective first-order O + O2 + M -> O3 + M recombination sink on [O] (s^-1).
pub fn k_recombination_eff(t_k: f64, o2_conc: f64, m_conc: f64) -> f64 {
    6.0e-34 * (t_k / 300.0).powf(-2.4) * o2_conc * m_conc
}

impl SimParams {
    pub fn preset(id: PresetId) -> Self {
        match id {
            PresetId::EqualCatalystBenchmark => Self {
                mode: ReactorMode::ClosedBatch,
                temperature_k: 240.0,
                y0: [1.0e12, 1.0e12, 1.0e9, 0.0, 1.0e9, 0.0, 1.0e9, 0.0],
                m_conc: 0.0,
                o2_conc: 0.0,
                j3: 0.0,
                flags: CatalystFlags::default(),
                t_end: 500.0,
            },
            PresetId::LowerStratosphere20km => {
                let m = 1.8e18;
                Self {
                    mode: ReactorMode::DaytimePhotolytic,
                    temperature_k: 217.0,
                    y0: [3.0e12, 1.0e6, 1.5e9, 0.0, 1.0e8, 0.0, 1.5e7, 0.0],
                    m_conc: m,
                    o2_conc: 0.21 * m,
                    j3: 4.0e-4,
                    flags: CatalystFlags::default(),
                    t_end: 86_400.0,
                }
            }
            PresetId::MidStratosphere30km => {
                let m = 3.8e17;
                Self {
                    mode: ReactorMode::DaytimePhotolytic,
                    temperature_k: 227.0,
                    y0: [3.0e12, 8.0e7, 3.5e9, 0.0, 2.5e8, 0.0, 8.0e6, 0.0],
                    m_conc: m,
                    o2_conc: 0.21 * m,
                    j3: 8.0e-4,
                    flags: CatalystFlags::default(),
                    t_end: 43_200.0,
                }
            }
            PresetId::UpperStratosphere40km => {
                let m = 8.3e16;
                Self {
                    mode: ReactorMode::DaytimePhotolytic,
                    temperature_k: 250.0,
                    y0: [5.0e11, 1.5e9, 1.0e9, 0.0, 2.0e8, 0.0, 1.8e6, 0.0],
                    m_conc: m,
                    o2_conc: 0.21 * m,
                    j3: 3.0e-3,
                    flags: CatalystFlags::default(),
                    t_end: 14_400.0,
                }
            }
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.temperature_k.is_finite() || self.temperature_k <= 0.0 {
            return Err("Temperature must be finite and strictly positive (K).".to_string());
        }
        if !self.t_end.is_finite() || self.t_end <= 0.0 {
            return Err("Simulation duration t_end must be finite and positive.".to_string());
        }
        if !self.m_conc.is_finite() || self.m_conc < 0.0 {
            return Err("[M] concentration must be finite and non-negative.".to_string());
        }
        if !self.o2_conc.is_finite() || self.o2_conc < 0.0 {
            return Err("[O2] concentration must be finite and non-negative.".to_string());
        }
        if !self.j3.is_finite() || self.j3 < 0.0 {
            return Err("Photolysis rate J3 must be finite and non-negative.".to_string());
        }
        for (idx, &val) in self.y0.iter().enumerate() {
            if !val.is_finite() || val < 0.0 {
                return Err(format!(
                    "Initial concentration at index {idx} must be finite and non-negative."
                ));
            }
        }
        Ok(())
    }

    pub fn active_rates(&self) -> Result<RateConstants, String> {
        self.validate()?;
        let t = self.temperature_k;
        let (j3, k_rec_eff) = match self.mode {
            ReactorMode::ClosedBatch => (0.0, 0.0),
            ReactorMode::DaytimePhotolytic => {
                (self.j3, k_recombination_eff(t, self.o2_conc, self.m_conc))
            }
        };
        Ok(RateConstants {
            k_chapman: if self.flags.chapman {
                arrhenius_k(JPL_CHAPMAN.0, JPL_CHAPMAN.1, t)
            } else {
                0.0
            },
            k_nox_1: if self.flags.nox {
                arrhenius_k(JPL_NOX_1.0, JPL_NOX_1.1, t)
            } else {
                0.0
            },
            k_nox_2: if self.flags.nox {
                arrhenius_k(JPL_NOX_2.0, JPL_NOX_2.1, t)
            } else {
                0.0
            },
            k_clox_1: if self.flags.clox {
                arrhenius_k(JPL_CLOX_1.0, JPL_CLOX_1.1, t)
            } else {
                0.0
            },
            k_clox_2: if self.flags.clox {
                arrhenius_k(JPL_CLOX_2.0, JPL_CLOX_2.1, t)
            } else {
                0.0
            },
            k_brox_1: if self.flags.brox {
                arrhenius_k(JPL_BROX_1.0, JPL_BROX_1.1, t)
            } else {
                0.0
            },
            k_brox_2: if self.flags.brox {
                arrhenius_k(JPL_BROX_2.0, JPL_BROX_2.1, t)
            } else {
                0.0
            },
            j3,
            k_rec_eff,
        })
    }
}

/// Evaluates the 7-reaction NASA JPL table at temperature T (K).
pub fn jpl_rate_table(t_k: f64) -> Result<Vec<ReactionRow>, String> {
    if !t_k.is_finite() || t_k <= 0.0 {
        return Err("Temperature must be finite and strictly positive (K).".to_string());
    }
    let defs: [(u8, &str, &str, (f64, f64)); 7] = [
        (1, "Chapman", "O + O3 -> 2 O2", JPL_CHAPMAN),
        (2, "NOx Step 1", "NO + O3 -> NO2 + O2", JPL_NOX_1),
        (3, "NOx Step 2", "NO2 + O -> NO + O2", JPL_NOX_2),
        (4, "ClOx Step 1", "Cl + O3 -> ClO + O2", JPL_CLOX_1),
        (5, "ClOx Step 2", "ClO + O -> Cl + O2", JPL_CLOX_2),
        (6, "BrOx Step 1", "Br + O3 -> BrO + O2", JPL_BROX_1),
        (7, "BrOx Step 2", "BrO + O -> Br + O2", JPL_BROX_2),
    ];
    Ok(defs
        .into_iter()
        .map(|(id, family, eq, (a, er))| {
            let k_molec = arrhenius_k(a, er, t_k);
            ReactionRow {
                id,
                family: family.to_string(),
                equation: eq.to_string(),
                a_factor: a,
                e_over_r: er,
                ea_kj_mol: ea_kj_mol(er),
                k_molec,
                k_molar: k_molec_to_molar(k_molec),
            }
        })
        .collect())
}

/// Computes dy/dt for the 8-species stratospheric ozone system.
pub fn rhs(y: &State, r: &RateConstants) -> State {
    let o3 = y[IDX_O3];
    let o = y[IDX_O];
    let no = y[IDX_NO];
    let no2 = y[IDX_NO2];
    let cl = y[IDX_CL];
    let clo = y[IDX_CLO];
    let br = y[IDX_BR];
    let bro = y[IDX_BRO];

    let rc = r.k_chapman * o * o3;
    let rn1 = r.k_nox_1 * no * o3;
    let rn2 = r.k_nox_2 * no2 * o;
    let rl1 = r.k_clox_1 * cl * o3;
    let rl2 = r.k_clox_2 * clo * o;
    let rb1 = r.k_brox_1 * br * o3;
    let rb2 = r.k_brox_2 * bro * o;
    let rj3 = r.j3 * o3;
    let rkr = r.k_rec_eff * o;

    [
        -rc - rn1 - rl1 - rb1 - rj3 + rkr,
        -rc - rn2 - rl2 - rb2 + rj3 - rkr,
        -rn1 + rn2,
        rn1 - rn2,
        -rl1 + rl2,
        rl1 - rl2,
        -rb1 + rb2,
        rb1 - rb2,
    ]
}

/// Computes the exact analytical 8x8 Jacobian J[i][j] = d(f_i)/d(y_j).
pub fn jacobian(y: &State, r: &RateConstants) -> Jacobian {
    let o3 = y[IDX_O3];
    let o = y[IDX_O];
    let no = y[IDX_NO];
    let no2 = y[IDX_NO2];
    let cl = y[IDX_CL];
    let clo = y[IDX_CLO];
    let br = y[IDX_BR];
    let bro = y[IDX_BRO];

    let mut j = [[0.0; NUM_SPECIES]; NUM_SPECIES];

    // Row 0: d[O3]/dt
    j[IDX_O3][IDX_O3] = -(r.k_chapman * o
        + r.k_nox_1 * no
        + r.k_clox_1 * cl
        + r.k_brox_1 * br
        + r.j3);
    j[IDX_O3][IDX_O] = -r.k_chapman * o3 + r.k_rec_eff;
    j[IDX_O3][IDX_NO] = -r.k_nox_1 * o3;
    j[IDX_O3][IDX_CL] = -r.k_clox_1 * o3;
    j[IDX_O3][IDX_BR] = -r.k_brox_1 * o3;

    // Row 1: d[O]/dt
    j[IDX_O][IDX_O3] = -r.k_chapman * o + r.j3;
    j[IDX_O][IDX_O] = -(r.k_chapman * o3
        + r.k_nox_2 * no2
        + r.k_clox_2 * clo
        + r.k_brox_2 * bro
        + r.k_rec_eff);
    j[IDX_O][IDX_NO2] = -r.k_nox_2 * o;
    j[IDX_O][IDX_CLO] = -r.k_clox_2 * o;
    j[IDX_O][IDX_BRO] = -r.k_brox_2 * o;

    // Rows 2 & 3: d[NO]/dt, d[NO2]/dt
    j[IDX_NO][IDX_O3] = -r.k_nox_1 * no;
    j[IDX_NO][IDX_O] = r.k_nox_2 * no2;
    j[IDX_NO][IDX_NO] = -r.k_nox_1 * o3;
    j[IDX_NO][IDX_NO2] = r.k_nox_2 * o;
    j[IDX_NO2][IDX_O3] = r.k_nox_1 * no;
    j[IDX_NO2][IDX_O] = -r.k_nox_2 * no2;
    j[IDX_NO2][IDX_NO] = r.k_nox_1 * o3;
    j[IDX_NO2][IDX_NO2] = -r.k_nox_2 * o;

    // Rows 4 & 5: d[Cl]/dt, d[ClO]/dt
    j[IDX_CL][IDX_O3] = -r.k_clox_1 * cl;
    j[IDX_CL][IDX_O] = r.k_clox_2 * clo;
    j[IDX_CL][IDX_CL] = -r.k_clox_1 * o3;
    j[IDX_CL][IDX_CLO] = r.k_clox_2 * o;
    j[IDX_CLO][IDX_O3] = r.k_clox_1 * cl;
    j[IDX_CLO][IDX_O] = -r.k_clox_2 * clo;
    j[IDX_CLO][IDX_CL] = r.k_clox_1 * o3;
    j[IDX_CLO][IDX_CLO] = -r.k_clox_2 * o;

    // Rows 6 & 7: d[Br]/dt, d[BrO]/dt
    j[IDX_BR][IDX_O3] = -r.k_brox_1 * br;
    j[IDX_BR][IDX_O] = r.k_brox_2 * bro;
    j[IDX_BR][IDX_BR] = -r.k_brox_1 * o3;
    j[IDX_BR][IDX_BRO] = r.k_brox_2 * o;
    j[IDX_BRO][IDX_O3] = r.k_brox_1 * br;
    j[IDX_BRO][IDX_O] = -r.k_brox_2 * bro;
    j[IDX_BRO][IDX_BR] = r.k_brox_1 * o3;
    j[IDX_BRO][IDX_BRO] = -r.k_brox_2 * o;

    j
}

/// Total oxygen atoms bound inside the 8-species state vector.
pub fn oxygen_atoms_in_state(y: &State) -> f64 {
    3.0 * y[IDX_O3] + y[IDX_O] + y[IDX_NO] + 2.0 * y[IDX_NO2] + y[IDX_CLO] + y[IDX_BRO]
}

/// Derived net O2 produced (molecules cm^-3) from initial state y0.
pub fn o2_net_produced(y0: &State, y: &State) -> f64 {
    0.5 * (oxygen_atoms_in_state(y0) - oxygen_atoms_in_state(y))
}

/// Instantaneous odd-oxygen (Ox = O + O3) destruction rates for [Chapman, NOx, ClOx, BrOx].
pub fn ox_destruction_rates(y: &State, r: &RateConstants) -> [f64; 4] {
    let chap = 2.0 * r.k_chapman * y[IDX_O] * y[IDX_O3];
    let nox = r.k_nox_1 * y[IDX_NO] * y[IDX_O3] + r.k_nox_2 * y[IDX_NO2] * y[IDX_O];
    let clox = r.k_clox_1 * y[IDX_CL] * y[IDX_O3] + r.k_clox_2 * y[IDX_CLO] * y[IDX_O];
    let brox = r.k_brox_1 * y[IDX_BR] * y[IDX_O3] + r.k_brox_2 * y[IDX_BRO] * y[IDX_O];
    [chap, nox, clox, brox]
}

/// Converts raw pathway rates into normalized Parallel Branching Yields (sum = 1.0).
pub fn normalize_branching_yields(rates: [f64; 4]) -> BranchingYields {
    let total = rates[0] + rates[1] + rates[2] + rates[3];
    if total > 0.0 && total.is_finite() {
        BranchingYields {
            phi_chapman: rates[0] / total,
            phi_nox: rates[1] / total,
            phi_clox: rates[2] / total,
            phi_brox: rates[3] / total,
        }
    } else {
        BranchingYields {
            phi_chapman: 0.0,
            phi_nox: 0.0,
            phi_clox: 0.0,
            phi_brox: 0.0,
        }
    }
}

/// Analytical Steady-State Approximation [XO]_ss = [X]_0 * (k1*[O3]) / (k1*[O3] + k2*[O]).
pub fn ssa_xo_concentration(family: CatalystFamily, y: &State, r: &RateConstants) -> f64 {
    let (x_tot, k1, k2) = match family {
        CatalystFamily::NOx => (y[IDX_NO] + y[IDX_NO2], r.k_nox_1, r.k_nox_2),
        CatalystFamily::ClOx => (y[IDX_CL] + y[IDX_CLO], r.k_clox_1, r.k_clox_2),
        CatalystFamily::BrOx => (y[IDX_BR] + y[IDX_BRO], r.k_brox_1, r.k_brox_2),
    };
    let num = k1 * y[IDX_O3];
    let den = num + k2 * y[IDX_O];
    if den > 0.0 {
        x_tot * (num / den)
    } else {
        0.0
    }
}

/// Percent relative error between exact [XO](t) and analytical [XO]_ss(t) (scaled to [XO]_ss).
pub fn ssa_percent_error(xo_exact: f64, xo_ss: f64) -> f64 {
    if xo_ss > 1e-300 {
        ((xo_exact - xo_ss).abs() / xo_ss) * 100.0
    } else if xo_exact > 1e-300 {
        100.0
    } else {
        0.0
    }
}

fn cycle_k_obs_and_rds(k1: f64, k2: f64, o3_ref: f64, o_ref: f64) -> (f64, RdsStep) {
    let r1 = k1 * o3_ref;
    let r2 = k2 * o_ref;
    // Effective bimolecular rate constant per [O] and [X]_0: R_cat / ([O][X]_0).
    let k_eff = (k1 * k2 * o3_ref) / (r1 + r2);
    let rds = if r1 < r2 {
        RdsStep::Step1Ozone
    } else {
        RdsStep::Step2AtomicO
    };
    (k_eff, rds)
}

fn ols_apparent_ea(inv_t: &[f64], ln_k: &[f64]) -> (f64, f64) {
    let n = inv_t.len() as f64;
    if n < 2.0 {
        return (0.0, 1.0);
    }
    let mx = inv_t.iter().sum::<f64>() / n;
    let my = ln_k.iter().sum::<f64>() / n;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let mut syy = 0.0;
    for (&x, &y) in inv_t.iter().zip(ln_k.iter()) {
        let dx = x - mx;
        let dy = y - my;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    if sxx <= 1e-30 {
        return (0.0, 1.0);
    }
    let slope = sxy / sxx;
    let ea_kj = -slope * R_GAS / 1000.0;
    let r2 = if syy > 1e-30 {
        ((sxy * sxy) / (sxx * syy)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    (ea_kj, r2)
}

/// Sweeps T = 200..=270 K in 2 K increments, extracting apparent E_a and RDS per cycle.
pub fn run_arrhenius_sweep(o3_ref: f64, o_ref: f64) -> Result<ArrheniusSweepResult, String> {
    if !o3_ref.is_finite() || o3_ref <= 0.0 || !o_ref.is_finite() || o_ref <= 0.0 {
        return Err("Reference [O3] and [O] must be finite and strictly positive.".to_string());
    }
    let mut points = Vec::with_capacity(36);
    let mut inv_t_vec = Vec::with_capacity(36);
    let mut ln_chap = Vec::with_capacity(36);
    let mut ln_nox = Vec::with_capacity(36);
    let mut ln_clox = Vec::with_capacity(36);
    let mut ln_brox = Vec::with_capacity(36);

    for t_int in (200..=270).step_by(2) {
        let t = f64::from(t_int);
        let inv_t = 1.0 / t;
        let kc = arrhenius_k(JPL_CHAPMAN.0, JPL_CHAPMAN.1, t);
        let (kn_obs, rds_n) = cycle_k_obs_and_rds(
            arrhenius_k(JPL_NOX_1.0, JPL_NOX_1.1, t),
            arrhenius_k(JPL_NOX_2.0, JPL_NOX_2.1, t),
            o3_ref,
            o_ref,
        );
        let (kl_obs, rds_l) = cycle_k_obs_and_rds(
            arrhenius_k(JPL_CLOX_1.0, JPL_CLOX_1.1, t),
            arrhenius_k(JPL_CLOX_2.0, JPL_CLOX_2.1, t),
            o3_ref,
            o_ref,
        );
        let (kb_obs, rds_b) = cycle_k_obs_and_rds(
            arrhenius_k(JPL_BROX_1.0, JPL_BROX_1.1, t),
            arrhenius_k(JPL_BROX_2.0, JPL_BROX_2.1, t),
            o3_ref,
            o_ref,
        );

        inv_t_vec.push(inv_t);
        ln_chap.push(kc.ln());
        ln_nox.push(kn_obs.ln());
        ln_clox.push(kl_obs.ln());
        ln_brox.push(kb_obs.ln());

        points.push(ArrheniusPoint {
            temp_k: t,
            inv_temp: inv_t,
            ln_k_chapman: kc.ln(),
            ln_k_nox_obs: kn_obs.ln(),
            ln_k_clox_obs: kl_obs.ln(),
            ln_k_brox_obs: kb_obs.ln(),
            rds_nox: rds_n,
            rds_clox: rds_l,
            rds_brox: rds_b,
        });
    }

    let (first, last) = match (points.first(), points.last()) {
        (Some(f), Some(l)) => (f, l),
        _ => return Err("Arrhenius sweep produced no temperature points.".to_string()),
    };

    let (ea_c, r2_c) = ols_apparent_ea(&inv_t_vec, &ln_chap);
    let (ea_n, r2_n) = ols_apparent_ea(&inv_t_vec, &ln_nox);
    let (ea_l, r2_l) = ols_apparent_ea(&inv_t_vec, &ln_clox);
    let (ea_b, r2_b) = ols_apparent_ea(&inv_t_vec, &ln_brox);

    let fits = vec![
        ArrheniusCycleFit {
            family: "Chapman (O + O3)".to_string(),
            ea_apparent_kj_mol: ea_c,
            r_squared: r2_c,
            rds_at_200k: RdsStep::Step1Ozone,
            rds_at_270k: RdsStep::Step1Ozone,
        },
        ArrheniusCycleFit {
            family: "NOx Cycle".to_string(),
            ea_apparent_kj_mol: ea_n,
            r_squared: r2_n,
            rds_at_200k: first.rds_nox,
            rds_at_270k: last.rds_nox,
        },
        ArrheniusCycleFit {
            family: "ClOx Cycle".to_string(),
            ea_apparent_kj_mol: ea_l,
            r_squared: r2_l,
            rds_at_200k: first.rds_clox,
            rds_at_270k: last.rds_clox,
        },
        ArrheniusCycleFit {
            family: "BrOx Cycle".to_string(),
            ea_apparent_kj_mol: ea_b,
            r_squared: r2_b,
            rds_at_200k: first.rds_brox,
            rds_at_270k: last.rds_brox,
        },
    ];

    Ok(ArrheniusSweepResult { points, fits })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_rel_close(actual: f64, expected: f64, tol: f64, label: &str) {
        let rel = (actual - expected).abs() / expected.abs();
        assert!(
            rel < tol,
            "{label}: actual={actual:.6e}, expected={expected:.6e}, rel_err={rel:.3e}"
        );
    }

    #[test]
    fn test_jpl_arrhenius_rates_at_298k() {
        let table = match jpl_rate_table(298.0) {
            Ok(t) => t,
            Err(e) => panic!("jpl_rate_table failed: {e}"),
        };
        assert_eq!(table.len(), 7);
        assert_rel_close(table[0].k_molec, 7.960_14e-15, 1e-4, "Chapman 298K");
        assert_rel_close(table[1].k_molec, 1.954_68e-14, 1e-4, "NOx step1 298K");
        assert_rel_close(table[2].k_molec, 1.031_85e-11, 1e-4, "NOx step2 298K");
        assert_rel_close(table[3].k_molec, 1.175_58e-11, 1e-4, "ClOx step1 298K");
        assert_rel_close(table[4].k_molec, 3.724_24e-11, 1e-4, "ClOx step2 298K");
        assert_rel_close(table[5].k_molec, 1.167_89e-12, 1e-4, "BrOx step1 298K");
        assert_rel_close(table[6].k_molec, 4.111_00e-11, 1e-4, "BrOx step2 298K");
        // Verify M^-1 s^-1 unit conversion
        assert_rel_close(
            table[0].k_molar,
            table[0].k_molec * N_A / 1000.0,
            1e-12,
            "Molar conversion",
        );
    }

    #[test]
    fn test_analytical_jacobian_matches_finite_difference() {
        let params = SimParams::preset(PresetId::MidStratosphere30km);
        let rates = match params.active_rates() {
            Ok(r) => r,
            Err(e) => panic!("active_rates failed: {e}"),
        };
        let y: State = [2.5e12, 6.0e7, 2.0e9, 1.5e9, 1.2e8, 1.3e8, 3.0e6, 5.0e6];
        let j_ana = jacobian(&y, &rates);
        for col in 0..NUM_SPECIES {
            let eps = y[col] * 1e-6;
            let mut yp = y;
            let mut ym = y;
            yp[col] += eps;
            ym[col] -= eps;
            let fp = rhs(&yp, &rates);
            let fm = rhs(&ym, &rates);
            for row in 0..NUM_SPECIES {
                let fd = (fp[row] - fm[row]) / (2.0 * eps);
                let scale = j_ana[row][col].abs().max(fd.abs()).max(1e-20);
                let err = (j_ana[row][col] - fd).abs() / scale;
                assert!(
                    err < 1e-6,
                    "Jacobian mismatch at [{row}][{col}]: ana={}, fd={}",
                    j_ana[row][col],
                    fd
                );
            }
        }
    }

    #[test]
    fn test_arrhenius_sweep_exact_chapman_ea_and_negative_step2_rds() {
        // Lower-stratosphere [O3] >> [O] forces Step 2 (negative E_a) to be RDS for ClOx/BrOx.
        let res = match run_arrhenius_sweep(3.0e12, 1.0e6) {
            Ok(r) => r,
            Err(e) => panic!("arrhenius sweep failed: {e}"),
        };
        assert_eq!(res.points.len(), 36);
        assert_rel_close(
            res.fits[0].ea_apparent_kj_mol,
            ea_kj_mol(JPL_CHAPMAN.1),
            1e-9,
            "Chapman Ea",
        );
        assert!((res.fits[0].r_squared - 1.0).abs() < 1e-12);
        assert_eq!(res.fits[2].rds_at_200k, RdsStep::Step2AtomicO);
        assert!(res.fits[2].ea_apparent_kj_mol < 0.0);
        // Verify bimolecular per-[O] ordering: BrOx > ClOx > NOx >> Chapman at all T.
        for p in &res.points {
            assert!(p.ln_k_brox_obs > p.ln_k_clox_obs);
            assert!(p.ln_k_clox_obs > p.ln_k_nox_obs);
            assert!(p.ln_k_nox_obs > p.ln_k_chapman);
        }
    }
}