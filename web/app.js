import { mountIcons } from "./icons.js";
import { initLiveAtmosphere } from "./live_atmosphere.js";

const COLORS = {
  chapman: "#000000",
  nox: "#0000AA",
  clox: "#008000",
  brox: "#CC0000",
  o3: "#000000",
  o: "#800080",
  ssaRef: "#555555",
};

const state = {
  wasm: null,
  activeTab: "competition",
  activePreset: "MidStratosphere30km",
  unitMode: "molec",
  cache: {
    benchmark: null,
    competition: null,
    ssa: null,
    arrhenius: null,
    jpl: null,
  },
};

const $ = (id) => document.getElementById(id);

function setProgress(step, total, label, detail) {
  if (window.__ozoneBoot && window.__ozoneBoot.setProgress) {
    window.__ozoneBoot.setProgress(step, total, label, detail);
    return;
  }
  const pct = Math.max(0, Math.min(100, Math.round((step / Math.max(1, total)) * 100)));
  const lbl = $("progress-label");
  const fill = $("progress-bar-fill");
  if (lbl) lbl.textContent = `${label} (${step}/${total})`;
  if (fill) fill.style.width = `${pct}%`;
  if (detail) $("status-solver").textContent = detail;
}

function fmtSci(v, digits = 3) {
  if (v == null || !Number.isFinite(v)) return "--";
  if (v === 0) return "0.00e+0";
  return v.toExponential(digits);
}

function fmtNum(v, digits = 2) {
  if (v == null || !Number.isFinite(v)) return "--";
  return v.toFixed(digits);
}

function rdsLabel(rds) {
  return rds === "Step1Ozone" ? "Step 1 (X + O3)" : "Step 2 (XO + O)";
}

function showError(msg) {
  $("error-text").textContent = String(msg);
  $("error-banner").classList.remove("hidden");
}

function clearError() {
  $("error-banner").classList.add("hidden");
  $("error-text").textContent = "";
}

function setStatus(solverMsg, massMsg, engineMsg) {
  if (solverMsg !== undefined) $("status-solver").textContent = solverMsg;
  if (massMsg !== undefined) $("status-mass").textContent = massMsg;
  if (engineMsg !== undefined) $("status-engine").textContent = engineMsg;
}

function waitForWasmBindings(timeoutMs = 15000) {
  if (window.wasmBindings) return Promise.resolve(window.wasmBindings);
  const startMs = performance.now();

  return new Promise((resolve, reject) => {
    let settled = false;

    const cleanup = () => {
      window.clearInterval(poll);
      window.clearTimeout(timer);
      window.removeEventListener("TrunkApplicationStarted", onStarted);
    };

    const finish = (bindings) => {
      if (settled) return;
      settled = true;
      cleanup();
      resolve(bindings);
    };

    const onStarted = () => {
      if (window.wasmBindings) finish(window.wasmBindings);
    };

    const poll = window.setInterval(() => {
      if (window.wasmBindings) {
        finish(window.wasmBindings);
        return;
      }
      const sec = ((performance.now() - startMs) / 1000).toFixed(1);
      setProgress(4, 6, "WASM", `Init (4/6): Waiting for Rust/WASM module (${sec}s)...`);
    }, 100);

    const timer = window.setTimeout(() => {
      if (settled) return;
      settled = true;
      cleanup();
      reject(
        new Error(
          "Timed out waiting for Rust/WASM (window.wasmBindings). Press F12 -> Console to check if the .wasm build failed."
        )
      );
    }, timeoutMs);

    window.addEventListener("TrunkApplicationStarted", onStarted);
  });
}

function parseFinite(id, label) {
  const val = Number.parseFloat($(id).value.trim());
  if (!Number.isFinite(val)) {
    throw new Error(`Invalid numeric value for ${label}.`);
  }
  return val;
}

function readParamsFromUI() {
  const o3 = parseFinite("input-o3", "[O3]0");
  const o = parseFinite("input-o", "[O]0");
  const no = parseFinite("input-no", "[NOx]0");
  const cl = parseFinite("input-cl", "[ClOx]0");
  const br = parseFinite("input-br", "[BrOx]0");
  return {
    mode: $("input-mode").value,
    temperature_k: parseFinite("input-temp", "Temperature"),
    y0: [o3, o, no, 0.0, cl, 0.0, br, 0.0],
    m_conc: parseFinite("input-m", "[M]"),
    o2_conc: parseFinite("input-o2", "[O2]"),
    j3: parseFinite("input-j3", "J3"),
    flags: {
      chapman: $("flag-chapman").checked,
      nox: $("flag-nox").checked,
      clox: $("flag-clox").checked,
      brox: $("flag-brox").checked,
    },
    t_end: parseFinite("input-t-end", "Duration t"),
  };
}

function readSolverConfigFromUI() {
  return {
    rtol: parseFinite("input-rtol", "rtol"),
    atol: parseFinite("input-atol", "atol"),
    max_steps: Math.max(100, Math.floor(parseFinite("input-max-steps", "Max Steps"))),
    max_output_points: 400,
  };
}

function applyParamsToUI(params) {
  $("input-mode").value = params.mode;
  $("input-temp").value = String(params.temperature_k);
  const clampedT = Math.min(270, Math.max(200, Math.round(params.temperature_k)));
  $("input-temp-slider").value = String(clampedT);
  $("input-t-end").value = String(params.t_end);
  $("input-j3").value = params.j3 === 0 ? "0" : params.j3.toExponential(2);
  $("input-m").value = params.m_conc === 0 ? "0" : params.m_conc.toExponential(2);
  $("input-o2").value = params.o2_conc === 0 ? "0" : params.o2_conc.toExponential(2);
  $("input-o3").value = params.y0[0].toExponential(2);
  $("input-o").value = params.y0[1].toExponential(2);
  $("input-no").value = (params.y0[2] + params.y0[3]).toExponential(2);
  $("input-cl").value = (params.y0[4] + params.y0[5]).toExponential(2);
  $("input-br").value = (params.y0[6] + params.y0[7]).toExponential(2);
  $("flag-chapman").checked = Boolean(params.flags.chapman);
  $("flag-nox").checked = Boolean(params.flags.nox);
  $("flag-clox").checked = Boolean(params.flags.clox);
  $("flag-brox").checked = Boolean(params.flags.brox);
  syncPhotolyticFieldState();
}

function syncPhotolyticFieldState() {
  const isClosed = $("input-mode").value === "ClosedBatch";
  $("input-j3").disabled = isClosed;
  $("input-m").disabled = isClosed;
  $("input-o2").disabled = isClosed;
}

function baseLayout(title, xTitle, yTitle, extra = {}) {
  return {
    title: {
      text: title,
      font: { family: "'Times New Roman', Georgia, serif", size: 13, color: "#000000" },
      x: 0.03,
      xanchor: "left",
    },
    paper_bgcolor: "#FFFFFF",
    plot_bgcolor: "#FFFFFF",
    margin: { l: 64, r: 20, t: 36, b: 46 },
    font: { family: "'Courier New', monospace", size: 10, color: "#000000" },
    xaxis: {
      title: { text: xTitle, font: { family: "'Times New Roman', Georgia, serif", size: 12 } },
      showline: true,
      mirror: true,
      linecolor: "#000000",
      linewidth: 1,
      ticks: "inside",
      tickcolor: "#000000",
      gridcolor: "#CCCCCC",
      griddash: "dot",
      zeroline: false,
      ...(extra.xaxis || {}),
    },
    yaxis: {
      title: { text: yTitle, font: { family: "'Times New Roman', Georgia, serif", size: 12 } },
      showline: true,
      mirror: true,
      linecolor: "#000000",
      linewidth: 1,
      ticks: "inside",
      tickcolor: "#000000",
      gridcolor: "#CCCCCC",
      griddash: "dot",
      zeroline: false,
      ...(extra.yaxis || {}),
    },
    legend: {
      bgcolor: "rgba(255,255,255,0.9)",
      bordercolor: "#000000",
      borderwidth: 1,
      font: { family: "'Courier New', monospace", size: 10 },
      ...(extra.legend || {}),
    },
    ...(extra.root || {}),
  };
}

const PLOT_CONFIG = {
  responsive: true,
  displaylogo: false,
  modeBarButtonsToRemove: ["lasso2d", "select2d", "autoScale2d"],
};

function renderTableRows(tableId, rows) {
  const tbody = document.querySelector(`#${tableId} tbody`);
  tbody.innerHTML = "";
  for (const cells of rows) {
    const tr = document.createElement("tr");
    for (const text of cells) {
      const td = document.createElement("td");
      td.textContent = text;
      tr.appendChild(td);
    }
    tbody.appendChild(tr);
  }
}

function renderBenchmark(res) {
  const colorMap = {
    Chapman: COLORS.chapman,
    NOx: COLORS.nox,
    ClOx: COLORS.clox,
    BrOx: COLORS.brox,
  };
  const dashMap = { Chapman: "solid", NOx: "dash", ClOx: "solid", BrOx: "dot" };
  const traces = res.curves.map((c) => ({
    x: c.times,
    y: c.o3,
    mode: "lines",
    name: c.family,
    line: { color: colorMap[c.family] || "#000000", width: 2, dash: dashMap[c.family] || "solid" },
  }));
  const layout = baseLayout(
    `Isolated Catalyst Benchmark ([X]0 = ${fmtSci(res.equal_catalyst_conc, 2)} molec/cm³)`,
    "Time (s)",
    "[O3] (molecules cm⁻³)",
    { yaxis: { exponentformat: "e" } }
  );
  Plotly.newPlot("plot-benchmark", traces, layout, PLOT_CONFIG);

  const rows = res.curves.map((c) => [
    c.family,
    c.half_life_s != null ? fmtSci(c.half_life_s, 3) : "> t_end",
    fmtNum(c.depletion_pct, 3),
    c.speedup_vs_chapman != null ? `${fmtNum(c.speedup_vs_chapman, 2)}x` : "--",
    c.depletion_ratio_vs_chapman != null ? `${fmtNum(c.depletion_ratio_vs_chapman, 2)}x` : "--",
    String(c.steps_taken),
  ]);
  renderTableRows("table-benchmark", rows);
}

function renderCompetition(traj) {
  const t = traj.times;
  const yieldTraces = [
    {
      x: t,
      y: traj.yields_instant.map((y) => y.phi_chapman * 100),
      name: "Chapman",
      stackgroup: "phi",
      line: { color: COLORS.chapman, width: 1.5 },
      fillcolor: "rgba(0,0,0,0.22)",
    },
    {
      x: t,
      y: traj.yields_instant.map((y) => y.phi_nox * 100),
      name: "NOx",
      stackgroup: "phi",
      line: { color: COLORS.nox, width: 1.5 },
      fillcolor: "rgba(0,0,170,0.25)",
    },
    {
      x: t,
      y: traj.yields_instant.map((y) => y.phi_clox * 100),
      name: "ClOx",
      stackgroup: "phi",
      line: { color: COLORS.clox, width: 1.5 },
      fillcolor: "rgba(0,128,0,0.25)",
    },
    {
      x: t,
      y: traj.yields_instant.map((y) => y.phi_brox * 100),
      name: "BrOx",
      stackgroup: "phi",
      line: { color: COLORS.brox, width: 1.5 },
      fillcolor: "rgba(204,0,0,0.25)",
    },
  ];
  Plotly.newPlot(
    "plot-comp-yields",
    yieldTraces,
    baseLayout("Parallel Branching Yields (Φᵢ)", "Time (s)", "Ox Loss Share (%)", {
      yaxis: { range: [0, 100] },
    }),
    PLOT_CONFIG
  );

  const speciesTraces = [
    { x: t, y: traj.states.map((s) => s[0]), name: "[O3]", line: { color: COLORS.o3, width: 2 } },
    { x: t, y: traj.states.map((s) => s[1]), name: "[O]", line: { color: COLORS.o, width: 1.5, dash: "dot" } },
    { x: t, y: traj.states.map((s) => s[3]), name: "[NO2]", line: { color: COLORS.nox, width: 1.6 } },
    { x: t, y: traj.states.map((s) => s[5]), name: "[ClO]", line: { color: COLORS.clox, width: 1.6 } },
    { x: t, y: traj.states.map((s) => s[7]), name: "[BrO]", line: { color: COLORS.brox, width: 1.6 } },
  ];
  Plotly.newPlot(
    "plot-comp-species",
    speciesTraces,
    baseLayout("Coupled Species Concentrations", "Time (s)", "Concentration (molec cm⁻³)", {
      yaxis: { type: "log", exponentformat: "e" },
    }),
    PLOT_CONFIG
  );

  const last = traj.states[traj.states.length - 1] || [0, 0, 0, 0, 0, 0, 0, 0];
  const o2End = traj.o2_net[traj.o2_net.length - 1] || 0;
  const yc = traj.yields_cumulative;
  renderTableRows("table-competition", [
    [
      "Chapman (O + O3)",
      fmtNum(yc.phi_chapman, 5),
      `${fmtNum(yc.phi_chapman * 100, 2)}%`,
      `[O3]=${fmtSci(last[0], 2)}, [O]=${fmtSci(last[1], 2)}, ΔO2=${fmtSci(o2End, 2)}`,
    ],
    [
      "NOx Cycle",
      fmtNum(yc.phi_nox, 5),
      `${fmtNum(yc.phi_nox * 100, 2)}%`,
      `[NO]=${fmtSci(last[2], 2)}, [NO2]=${fmtSci(last[3], 2)}`,
    ],
    [
      "ClOx Cycle",
      fmtNum(yc.phi_clox, 5),
      `${fmtNum(yc.phi_clox * 100, 2)}%`,
      `[Cl]=${fmtSci(last[4], 2)}, [ClO]=${fmtSci(last[5], 2)}`,
    ],
    [
      "BrOx Cycle",
      fmtNum(yc.phi_brox, 5),
      `${fmtNum(yc.phi_brox * 100, 2)}%`,
      `[Br]=${fmtSci(last[6], 2)}, [BrO]=${fmtSci(last[7], 2)}`,
    ],
  ]);
}

function renderSsaAudit(res) {
  const scaleType = $("input-ssa-scale").value;
  const famColor =
    res.family === "NOx" ? COLORS.nox : res.family === "ClOx" ? COLORS.clox : COLORS.brox;
  const xoLabel = res.family === "NOx" ? "[NO2]" : res.family === "ClOx" ? "[ClO]" : "[BrO]";

  const filterLog = scaleType === "log";
  const times = [];
  const exact = [];
  const ss = [];
  const err = [];
  for (let i = 0; i < res.times.length; i++) {
    if (filterLog && res.times[i] <= 0) continue;
    times.push(res.times[i]);
    exact.push(res.xo_exact[i]);
    ss.push(res.xo_ss[i]);
    err.push(res.percent_error[i]);
  }

  const xAxisCfg = filterLog ? { type: "log", exponentformat: "e" } : {};
  Plotly.newPlot(
    "plot-ssa-conc",
    [
      { x: times, y: exact, name: `${xoLabel} Exact ODE`, line: { color: famColor, width: 2 } },
      { x: times, y: ss, name: `${xoLabel} Analytical SSA`, line: { color: COLORS.ssaRef, width: 2, dash: "dash" } },
    ],
    baseLayout(`${res.family} Intermediate: Exact ODE vs. SSA`, "Time (s)", `${xoLabel} (molec cm⁻³)`, {
      xaxis: xAxisCfg,
      yaxis: { exponentformat: "e" },
    }),
    PLOT_CONFIG
  );

  Plotly.newPlot(
    "plot-ssa-err",
    [
      { x: times, y: err, name: "% Relative Error", line: { color: COLORS.brox, width: 2 } },
      {
        x: [times[0] || 0, times[times.length - 1] || 1],
        y: [5, 5],
        name: "5% Threshold",
        line: { color: "#000000", width: 1, dash: "dot" },
      },
    ],
    baseLayout("SSA Pre-Steady-State Relative Error", "Time (s)", "Relative Error (%)", {
      xaxis: xAxisCfg,
    }),
    PLOT_CONFIG
  );

  const t5 = res.induction_time_5pct_s != null ? `${fmtSci(res.induction_time_5pct_s, 3)} s` : "Not reached";
  $("ssa-metrics").textContent =
    `Family: ${res.family} | Max SSA Error: ${fmtNum(res.max_percent_error, 2)}% | ` +
    `Final Error: ${fmtNum(res.final_percent_error, 4)}% | Induction Window (<5%): ${t5}`;
}

function renderArrhenius(res) {
  const x = res.points.map((p) => p.inv_temp * 1000.0);
  const traces = [
    { x, y: res.points.map((p) => p.ln_k_chapman), name: "Chapman ln(k0)", line: { color: COLORS.chapman, width: 2 } },
    { x, y: res.points.map((p) => p.ln_k_nox_obs), name: "NOx ln(k_eff)", line: { color: COLORS.nox, width: 2 } },
    { x, y: res.points.map((p) => p.ln_k_clox_obs), name: "ClOx ln(k_eff)", line: { color: COLORS.clox, width: 2 } },
    { x, y: res.points.map((p) => p.ln_k_brox_obs), name: "BrOx ln(k_eff)", line: { color: COLORS.brox, width: 2 } },
  ];
  Plotly.newPlot(
    "plot-arrhenius",
    traces,
    baseLayout(
      "Arrhenius Plot (200–270 K): Bimolecular k_eff per [O] vs. Chapman k0",
      "1000 / T (K⁻¹)",
      "ln(k_eff / cm³ molec⁻¹ s⁻¹)"
    ),
    PLOT_CONFIG
  );

  const rows = res.fits.map((f) => [
    f.family,
    fmtNum(f.ea_apparent_kj_mol, 3),
    fmtNum(f.r_squared, 6),
    rdsLabel(f.rds_at_200k),
    rdsLabel(f.rds_at_270k),
  ]);
  renderTableRows("table-arrhenius", rows);
}

function renderJplTable(rows, tempK) {
  $("jpl-temp-label").textContent = fmtNum(tempK, 1);
  const data = rows.map((r) => [
    String(r.id),
    r.family,
    r.equation,
    fmtSci(r.a_factor, 2),
    fmtNum(r.e_over_r, 1),
    fmtNum(r.ea_kj_mol, 3),
    fmtSci(r.k_molec, 3),
    fmtSci(r.k_molar, 3),
  ]);
  renderTableRows("table-jpl", data);

  const ths = document.querySelectorAll("#table-jpl thead th");
  if (ths.length >= 8) {
    ths[6].style.textDecoration = state.unitMode === "molec" ? "underline" : "none";
    ths[7].style.textDecoration = state.unitMode === "molar" ? "underline" : "none";
  }
}

function runActiveSimulation() {
  if (!state.wasm) return;
  clearError();

  try {
    const params = readParamsFromUI();
    const cfg = readSolverConfigFromUI();
    const t0 = performance.now();

    setProgress(1, 3, "Solve", "Evaluating NASA JPL rates...");
    const jplRows = state.wasm.wasm_jpl_rate_table(params.temperature_k);
    state.cache.jpl = { tempK: params.temperature_k, rows: jplRows };
    renderJplTable(jplRows, params.temperature_k);

    setProgress(2, 3, "Solve", `Integrating ${state.activeTab} ODEs in Rust/WASM...`);

    if (state.activeTab === "benchmark") {
      const benchX0 = parseFinite("input-bench-x0", "Bench [X]0");
      const res = state.wasm.wasm_run_benchmark(params, cfg, benchX0);
      state.cache.benchmark = res;
      renderBenchmark(res);
      const totalSteps = res.curves.reduce((acc, c) => acc + c.steps_taken, 0);
      const maxErr = Math.max(...res.curves.map((c) => c.max_catalyst_rel_err));
      const dt = (performance.now() - t0).toFixed(2);
      setProgress(4, 4, "Ready", `Done — ${totalSteps} steps (4/4 runs) in ${dt} ms`);
      setStatus(undefined, `Max Δ[X]/X0: ${fmtSci(maxErr, 2)}`, `JPL Eval. 19/20 | WASM Ready`);
    } else if (state.activeTab === "competition") {
      const traj = state.wasm.wasm_run_competition(params, cfg);
      state.cache.competition = traj;
      renderCompetition(traj);
      const dt = (performance.now() - t0).toFixed(2);
      setProgress(traj.steps_taken, traj.steps_taken, "Steps", `Done — ${traj.steps_taken}/${cfg.max_steps} steps (${traj.steps_rejected} rej) in ${dt} ms`);
      setStatus(undefined, `Max Δ[X]/X0: ${fmtSci(traj.max_catalyst_rel_err, 2)}`, `JPL Eval. 19/20 | WASM Ready`);
    } else if (state.activeTab === "ssa") {
      const fam = $("input-ssa-family").value;
      const audit = state.wasm.wasm_run_ssa_audit(params, cfg, fam);
      state.cache.ssa = audit;
      renderSsaAudit(audit);
      const dt = (performance.now() - t0).toFixed(2);
      setProgress(audit.steps_taken, audit.steps_taken, "Steps", `Done — ${audit.steps_taken}/${cfg.max_steps} steps (${fam} SSA) in ${dt} ms`);
      setStatus(undefined, `Max Δ[X]/X0: ${fmtSci(audit.max_catalyst_rel_err, 2)}`, `JPL Eval. 19/20 | WASM Ready`);
    } else if (state.activeTab === "arrhenius") {
      const sweep = state.wasm.wasm_run_arrhenius_sweep(params.y0[0], params.y0[1]);
      state.cache.arrhenius = sweep;
      renderArrhenius(sweep);
      const dt = (performance.now() - t0).toFixed(2);
      setProgress(sweep.points.length, sweep.points.length, "Sweep", `Done — ${sweep.points.length}/36 temp points (200–270 K) in ${dt} ms`);
      setStatus(undefined, "Max Δ[X]/X0: N/A (Analytical)", `JPL Eval. 19/20 | WASM Ready`);
    } else if (state.activeTab === "jpl") {
      const dt = (performance.now() - t0).toFixed(2);
      setProgress(7, 7, "Rates", `Evaluated 7/7 NASA JPL reactions at ${fmtNum(params.temperature_k, 1)} K in ${dt} ms`);
      setStatus(undefined, "Max Δ[X]/X0: --", `JPL Eval. 19/20 | WASM Ready`);
    }
  } catch (err) {
    showError(err instanceof Error ? err.message : String(err));
    setStatus("Solver halted with error.", undefined, "JPL Eval. 19/20 | Error");
  }
}

function switchTab(tabName) {
  state.activeTab = tabName;
  document.querySelectorAll(".tab-btn").forEach((btn) => {
    const active = btn.dataset.tab === tabName;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
  document.querySelectorAll(".tab-panel").forEach((panel) => {
    panel.classList.toggle("hidden", panel.id !== `panel-${tabName}`);
  });
  if (state.liveAtm) {
    if (tabName === "atmosphere") {
      state.liveAtm.onTabVisible();
      return;
    }
    state.liveAtm.onTabHidden();
  }
  runActiveSimulation();
  resizeVisiblePlots();
}

function resizeVisiblePlots() {
  const map = {
    benchmark: ["plot-benchmark"],
    competition: ["plot-comp-yields", "plot-comp-species"],
    ssa: ["plot-ssa-conc", "plot-ssa-err"],
    arrhenius: ["plot-arrhenius"],
    jpl: [],
  };
  for (const id of map[state.activeTab] || []) {
    const el = $(id);
    if (el && el.data) Plotly.Plots.resize(el);
  }
}

function loadPreset(presetId) {
  if (!state.wasm) return;
  state.activePreset = presetId;
  $("input-preset").value = presetId;
  const params = state.wasm.wasm_get_preset(presetId);
  applyParamsToUI(params);
  runActiveSimulation();
}

function downloadFile(filename, content, mimeType) {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

function exportActiveCsv() {
  const tab = state.activeTab;
  const lines = [];
  if (tab === "benchmark" && state.cache.benchmark) {
    lines.push("pathway,time_s,O3_molec_cm3,O_molec_cm3");
    for (const c of state.cache.benchmark.curves) {
      for (let i = 0; i < c.times.length; i++) {
        lines.push(`${c.family},${c.times[i]},${c.o3[i]},${c.o[i]}`);
      }
    }
  } else if (tab === "competition" && state.cache.competition) {
    const tr = state.cache.competition;
    lines.push("time_s,O3,O,NO,NO2,Cl,ClO,Br,BrO,O2_net,phi_chapman,phi_nox,phi_clox,phi_brox");
    for (let i = 0; i < tr.times.length; i++) {
      const s = tr.states[i];
      const y = tr.yields_instant[i];
      lines.push(
        `${tr.times[i]},${s.join(",")},${tr.o2_net[i]},${y.phi_chapman},${y.phi_nox},${y.phi_clox},${y.phi_brox}`
      );
    }
  } else if (tab === "ssa" && state.cache.ssa) {
    const s = state.cache.ssa;
    lines.push("time_s,X_exact,XO_exact,XO_ss,percent_error");
    for (let i = 0; i < s.times.length; i++) {
      lines.push(`${s.times[i]},${s.x_exact[i]},${s.xo_exact[i]},${s.xo_ss[i]},${s.percent_error[i]}`);
    }
  } else if (tab === "arrhenius" && state.cache.arrhenius) {
    lines.push("T_K,inv_T,ln_k_chapman,ln_k_nox_obs,ln_k_clox_obs,ln_k_brox_obs,rds_nox,rds_clox,rds_brox");
    for (const p of state.cache.arrhenius.points) {
      lines.push(
        `${p.temp_k},${p.inv_temp},${p.ln_k_chapman},${p.ln_k_nox_obs},${p.ln_k_clox_obs},${p.ln_k_brox_obs},${p.rds_nox},${p.rds_clox},${p.rds_brox}`
      );
    }
  } else if (state.cache.jpl) {
    lines.push("id,family,equation,A_cm3_molec_s,E_over_R_K,Ea_kJ_mol,k_cm3_molec_s,k_M_s");
    for (const r of state.cache.jpl.rows) {
      lines.push(`${r.id},"${r.family}","${r.equation}",${r.a_factor},${r.e_over_r},${r.ea_kj_mol},${r.k_molec},${r.k_molar}`);
    }
  } else {
    showError("Run a simulation before exporting CSV data.");
    return;
  }
  downloadFile(`ozone_${tab}.csv`, `${lines.join("\n")}\n`, "text/csv;charset=utf-8");
  setStatus(`Exported ozone_${tab}.csv`, undefined);
}

function exportActivePlot(format) {
  const plotMap = {
    benchmark: "plot-benchmark",
    competition: "plot-comp-yields",
    ssa: "plot-ssa-conc",
    arrhenius: "plot-arrhenius",
  };
  const plotId = plotMap[state.activeTab];
  if (!plotId) {
    showError("Switch to a plotted tab (Benchmark, Competition, SSA, or Arrhenius) to export an image.");
    return;
  }
  Plotly.downloadImage(plotId, {
    format,
    filename: `ozone_${state.activeTab}`,
    width: 1000,
    height: 620,
    scale: format === "png" ? 3 : 1,
  });
  setStatus(`Saved ozone_${state.activeTab}.${format}`, undefined);
}

function exportActiveLatex() {
  let tex = "";
  if (state.activeTab === "benchmark" && state.cache.benchmark) {
    const body = state.cache.benchmark.curves
      .map(
        (c) =>
          `${c.family} & ${c.half_life_s != null ? fmtSci(c.half_life_s, 3) : "$>t_{\\mathrm{end}}$"} & ` +
          `${fmtNum(c.depletion_pct, 3)} & ${c.speedup_vs_chapman != null ? fmtNum(c.speedup_vs_chapman, 2) : "--"} \\\\`
      )
      .join("\n");
    tex =
      `\\begin{table}[ht]\n\\centering\n\\caption{Isolated Catalyst Benchmark ($[X]_0 = ${fmtSci(state.cache.benchmark.equal_catalyst_conc, 2)}\\,\\mathrm{cm^{-3}}$)}\n` +
      `\\begin{tabular}{lccc}\n\\toprule\nPathway & $t_{1/2}$ (s) & $O_3$ Depleted (\\%) & Speedup vs. Chapman \\\\\n\\midrule\n${body}\n\\bottomrule\n\\end{tabular}\n\\end{table}\n`;
  } else if (state.activeTab === "arrhenius" && state.cache.arrhenius) {
    const body = state.cache.arrhenius.fits
      .map(
        (f) =>
          `${f.family} & ${fmtNum(f.ea_apparent_kj_mol, 2)} & ${fmtNum(f.r_squared, 5)} & ${rdsLabel(f.rds_at_200k)} & ${rdsLabel(f.rds_at_270k)} \\\\`
      )
      .join("\n");
    tex =
      `\\begin{table}[ht]\n\\centering\n\\caption{Apparent Activation Energies and RDS Assignment (200--270 K)}\n` +
      `\\begin{tabular}{lcccc}\n\\toprule\nCycle & $E_{a,\\mathrm{app}}$ (kJ/mol) & $R^2$ & RDS (200 K) & RDS (270 K) \\\\\n\\midrule\n${body}\n\\bottomrule\n\\end{tabular}\n\\end{table}\n`;
  } else if (state.cache.jpl) {
    const body = state.cache.jpl.rows
      .map(
        (r) =>
          `${r.id} & ${r.equation.replace("->", "$\\rightarrow$")} & ${fmtSci(r.a_factor, 2)} & ${fmtNum(r.e_over_r, 1)} & ${fmtNum(r.ea_kj_mol, 2)} & ${fmtSci(r.k_molec, 3)} \\\\`
      )
      .join("\n");
    tex =
      `\\begin{table}[ht]\n\\centering\n\\caption{NASA JPL Bimolecular Rate Constants at $T = ${fmtNum(state.cache.jpl.tempK, 1)}\\,\\mathrm{K}$}\n` +
      `\\begin{tabular}{clcccc}\n\\toprule\n\\# & Reaction & $A$ ($\\mathrm{cm^3\\,molec^{-1}\\,s^{-1}}$) & $E/R$ (K) & $E_a$ (kJ/mol) & $k(T)$ \\\\\n\\midrule\n${body}\n\\bottomrule\n\\end{tabular}\n\\end{table}\n`;
  } else {
    showError("No table data available to export.");
    return;
  }

  downloadFile(`ozone_${state.activeTab}_table.tex`, tex, "application/x-tex;charset=utf-8");
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(tex).catch(() => {});
  }
  setStatus(`Exported & copied LaTeX table (ozone_${state.activeTab}_table.tex)`, undefined);
}

function handleAction(action) {
  if (!action) return;
  if (action === "run") return runActiveSimulation();
  if (action === "reset") return loadPreset(state.activePreset);
  if (action === "export:csv") return exportActiveCsv();
  if (action === "export:png") return exportActivePlot("png");
  if (action === "export:svg") return exportActivePlot("svg");
  if (action === "export:latex") return exportActiveLatex();
}

function bindEvents() {
  document.querySelectorAll("[data-action]").forEach((el) => {
    el.addEventListener("click", () => handleAction(el.dataset.action));
  });

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  $("btn-error-dismiss").addEventListener("click", clearError);
  $("input-preset").addEventListener("change", (e) => loadPreset(e.target.value));
  $("input-mode").addEventListener("change", () => {
    syncPhotolyticFieldState();
    runActiveSimulation();
  });

  $("input-temp-slider").addEventListener("input", (e) => {
    $("input-temp").value = e.target.value;
    runActiveSimulation();
  });
  $("input-temp").addEventListener("change", (e) => {
    const v = Math.min(270, Math.max(200, Math.round(Number(e.target.value) || 227)));
    $("input-temp-slider").value = String(v);
    runActiveSimulation();
  });

  $("input-ssa-family").addEventListener("change", () => {
    if (state.activeTab === "ssa") runActiveSimulation();
  });
  $("input-ssa-scale").addEventListener("change", () => {
    if (state.activeTab === "ssa" && state.cache.ssa) renderSsaAudit(state.cache.ssa);
  });
  $("input-units").addEventListener("change", (e) => {
    state.unitMode = e.target.value;
    if (state.cache.jpl) renderJplTable(state.cache.jpl.rows, state.cache.jpl.tempK);
  });

  window.addEventListener("resize", resizeVisiblePlots);
}

async function bootstrap() {
  if (window.__ozoneBoot) window.__ozoneBoot.appStarted = true;
  setProgress(2, 6, "Init", "Init (2/6): Mounting toolbar icons and UI bindings...");
  mountIcons(document);
  bindEvents();

  setProgress(3, 6, "Init", "Init (3/6): Verifying Plotly.js charting library...");
  if (typeof window.Plotly === "undefined") {
    showError("Plotly.js failed to load from CDN. Check internet connection and reload.");
    setStatus("Blocked at Init (3/6): Plotly.js unavailable.", undefined, "Plot Library Missing");
    return;
  }

  try {
    setProgress(4, 6, "WASM", "Init (4/6): Waiting for Rust/WASM stiff ODE module...");
    state.wasm = await waitForWasmBindings();
    state.liveAtm = initLiveAtmosphere(state.wasm, (sMsg, mMsg) => setStatus(sMsg, mMsg));

    setProgress(5, 6, "Init", "Init (5/6): Reading default solver config and 30 km preset...");
    const defaultCfg = state.wasm.wasm_default_solver_config();
    $("input-rtol").value = defaultCfg.rtol.toExponential(0);
    $("input-atol").value = defaultCfg.atol.toExponential(0);
    $("input-max-steps").value = String(defaultCfg.max_steps);

    setProgress(6, 6, "Init", "Init (6/6): Running initial stratospheric ODE simulation...");
    loadPreset(state.activePreset);
  } catch (err) {
    showError(err instanceof Error ? err.message : String(err));
    setStatus("WASM failed to initialize.", "Max Δ[X]/X0: --", "WASM Error");
  }
}

bootstrap();