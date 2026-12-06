// 1-D Live Atmospheric Column Renderer + Beer-Lambert Surface UV Detector
export function initLiveAtmosphere(wasmBindings, onStatus) {
  const $ = (id) => document.getElementById(id);

  const sim = new wasmBindings.WasmAtmosphereSim();
  let snap = sim.snapshot();
  let playing = false;
  let rafId = null;
  let lastFrameMs = 0;
  let selectedLayerIdx = 5; // 22 km ozone peak by default
  let animPhase = 0;

  const history = {
    days: [snap.sim_days],
    du: [snap.total_du],
    uvi: [snap.uv_index],
  };

  function pushHistory(s) {
    history.days.push(s.sim_days);
    history.du.push(s.total_du);
    history.uvi.push(s.uv_index);
    if (history.days.length > 320) {
      history.days.shift();
      history.du.shift();
      history.uvi.shift();
    }
  }

  function resetHistory(s) {
    history.days = [s.sim_days];
    history.du = [s.total_du];
    history.uvi = [s.uv_index];
  }

  function fmtConc(val) {
    if (!Number.isFinite(val) || val <= 0) return "0";
    return val.toExponential(2).replace("e+", "e");
  }

  function applySlidersToWasm() {
    const n = Number.parseFloat($("atm-slider-n").value) || 0;
    const cl = Number.parseFloat($("atm-slider-cl").value) || 0;
    const br = Number.parseFloat($("atm-slider-br").value) || 0;
    const sol = Number.parseFloat($("atm-slider-solar").value) || 1;
    sim.set_multipliers(n, cl, br, sol);
    snap = sim.snapshot();
    window.addEventListener("resize", () => {
    if (!$("panel-atmosphere").classList.contains("hidden")) renderAll();
  });
    renderAll();
  }

  function updateDetectorUI() {
    $("uv-day").textContent = `Day ${snap.sim_days.toFixed(1)}`;
    const deltaDu = snap.total_du - snap.baseline_du;
    const sign = deltaDu >= 0 ? "+" : "";
    $("uv-du").textContent = `${snap.total_du.toFixed(1)} DU (${sign}${deltaDu.toFixed(1)})`;
    $("uv-index").textContent = snap.uv_index.toFixed(2);
    $("uv-mw").textContent = `${snap.uvb_mw_m2.toFixed(1)} mW/m²`;
    $("uv-dna").textContent = `${snap.dna_damage_factor.toFixed(2)}x`;
    $("uv-uvc").textContent =
      snap.uvc_leak_pct < 0.0001
        ? "0.0000% (Blocked)"
        : `${snap.uvc_leak_pct.toExponential(2)}% LEAK`;

    const lamp = $("uv-hazard-lamp");
    lamp.textContent = snap.hazard_level;
    lamp.className = "uv-lamp mono-text";
    if (snap.hazard_level.includes("EXTREME")) lamp.classList.add("lamp-extreme");
    else if (snap.hazard_level.includes("HOLE")) lamp.classList.add("lamp-hole");
    else if (snap.hazard_level.includes("ELEVATED")) lamp.classList.add("lamp-elevated");
    else lamp.classList.add("lamp-normal");

    // Segmented analog UV bar (0 to 20 UVI scale)
    const pct = Math.max(0, Math.min(100, (snap.uv_index / 20.0) * 100));
    $("uv-meter-fill").style.width = `${pct.toFixed(1)}%`;

    // Selected layer telemetry + live slider concentration readouts
    const L = snap.layers[selectedLayerIdx] || snap.layers[5];
    if (L) {
      const altTag = `@${L.alt_km.toFixed(0)}km:`;
      $("atm-lbl-n").textContent = `N ${altTag}`;
      $("atm-lbl-cl").textContent = `Cl ${altTag}`;
      $("atm-lbl-br").textContent = `Br ${altTag}`;
      $("atm-lbl-solar").textContent = `UV ${altTag}`;

      $("atm-val-n").textContent = `${snap.n_mult.toFixed(1)}x | ${fmtConc(L.nox)} cm⁻³`;
      $("atm-val-cl").textContent = `${snap.cl_mult.toFixed(1)}x | ${fmtConc(L.clox)} cm⁻³`;
      $("atm-val-br").textContent = `${snap.br_mult.toFixed(1)}x | ${fmtConc(L.brox)} cm⁻³`;
      $("atm-val-solar").textContent = `${snap.solar_mult.toFixed(2)}x | J3 ${fmtConc(L.j3_eff)}/s`;

      const pctBase = L.o3_baseline > 0 ? ((L.o3 / L.o3_baseline) * 100).toFixed(1) : "100.0";
      $("atm-layer-info").textContent =
        `Layer ${L.alt_km.toFixed(0)} km | T=${L.temp_k.toFixed(1)} K | ` +
        `[O3]=${L.o3.toExponential(2)} (${pctBase}% of base) | ` +
        `[O]=${L.o.toExponential(2)} | Dominant: ${L.dominant} ` +
        `(NOx ${(L.loss_share_nox * 100).toFixed(0)}%, ClOx ${(L.loss_share_clox * 100).toFixed(0)}%, BrOx ${(L.loss_share_brox * 100).toFixed(0)}%)`;
    }
  }

  function drawAtmosphereCanvas() {
    const canvas = $("atm-canvas");
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(320, Math.floor(rect.width));
    const h = Math.max(260, Math.floor(rect.height));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext("2d");
    const padL = 54;
    const padR = 16;
    const padT = 22;
    const padB = 34; // Ground + surface UV sensor zone
    const plotW = w - padL - padR;
    const plotH = h - padT - padB;
    const layers = snap.layers;
    const nLayers = layers.length;
    const slabH = plotH / nLayers;

    ctx.fillStyle = "#060B1E";
    ctx.fillRect(0, 0, w, h);

    // 1. Draw each atmospheric slab shaded by altitude + real simulated [O3] density
    const maxO3Ref = 5.5e12;
    for (let i = 0; i < nLayers; i++) {
      const L = layers[i];
      const yTop = padT + (nLayers - 1 - i) * slabH;

      // Sky background gradient by altitude (deep space navy -> lower sky blue)
      const altFrac = i / (nLayers - 1);
      const rBg = Math.round(14 + (1 - altFrac) * 44);
      const gBg = Math.round(24 + (1 - altFrac) * 76);
      const bBg = Math.round(52 + (1 - altFrac) * 105);
      ctx.fillStyle = `rgb(${rBg},${gBg},${bBg})`;
      ctx.fillRect(padL, yTop, plotW, slabH + 0.5);

      // Ozone layer band intensity proportional to real simulated [O3]
      const o3Alpha = Math.min(0.78, (L.o3 / maxO3Ref) * 0.78);
      if (o3Alpha > 0.01) {
        ctx.fillStyle = `rgba(72, 200, 235, ${o3Alpha.toFixed(3)})`;
        ctx.fillRect(padL, yTop, plotW, slabH + 0.5);
      }

      // Highlight clicked altitude layer
      if (i === selectedLayerIdx) {
        ctx.strokeStyle = "#FFFF00";
        ctx.lineWidth = 1.5;
        ctx.strokeRect(padL + 1, yTop + 1, plotW - 2, slabH - 2);
      }

      // Deterministic species visual dots scaled to real layer concentration (NOx blue, ClOx green, BrOx red)
      const drawSpeciesDots = (conc, refMax, color, seedOffset) => {
        const count = Math.min(26, Math.round((conc / refMax) * 14));
        ctx.fillStyle = color;
        for (let k = 0; k < count; k++) {
          const u = ((k * 0.381966 + i * 0.173 + seedOffset + animPhase * (0.04 + (k % 3) * 0.02)) % 1 + 1) % 1;
          const v = ((k * 0.618033 + i * 0.291) % 1);
          const px = padL + 6 + u * (plotW - 12);
          const py = yTop + 3 + v * Math.max(2, slabH - 6);
          ctx.fillRect(px, py, 3, 3);
        }
      };
      if (i >= 3) {
        drawSpeciesDots(L.nox, 1.5e10, "#6699FF", 0.11);
        drawSpeciesDots(L.clox, 1.2e9, "#00EE44", 0.43);
        drawSpeciesDots(L.brox, 8.0e7, "#FF3333", 0.77);
      }

      // Left altitude axis tick labels (every 2nd layer)
      if (i % 2 === 0 || i === nLayers - 1) {
        ctx.fillStyle = "#D0D0D0";
        ctx.font = "10px 'Courier New', monospace";
        ctx.textAlign = "right";
        ctx.fillText("[O3](z) [Yel] vs 300 DU [Dash] | Dots: NOx(B) ClOx(G) BrOx(R)", padL, 14);
      }
    }

    // 2. Incoming UV-B rays from space penetrating according to real Beer-Lambert transmittance
    const uvTransmit = Math.min(1.0, snap.uv_index / UVI_MAX_VISUAL);
    const numRays = 7;
    for (let rIdx = 0; rIdx < numRays; rIdx++) {
      const rx = padL + ((rIdx + 0.5) / numRays) * plotW;
      // Upper unattenuated UV ray down into stratosphere
      ctx.strokeStyle = "rgba(255, 220, 80, 0.55)";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(rx, padT);
      const peakY = padT + (nLayers - 1 - 5) * slabH + slabH * 0.5;
      ctx.lineTo(rx, peakY);
      ctx.stroke();

      // Transmitted dangerous UV-B reaching surface detector
      const groundAlpha = Math.max(0.12, Math.min(0.95, uvTransmit));
      ctx.strokeStyle =
        snap.uv_index >= 10
          ? `rgba(255, 60, 60, ${groundAlpha.toFixed(2)})`
          : `rgba(255, 190, 40, ${groundAlpha.toFixed(2)})`;
      ctx.lineWidth = 1 + uvTransmit * 2.2;
      ctx.beginPath();
      ctx.moveTo(rx, peakY);
      ctx.lineTo(rx, padT + plotH);
      ctx.stroke();

      // Moving photon pulse along ray
      const pulseFrac = ((animPhase * 0.55 + rIdx * 0.17) % 1 + 1) % 1;
      const py = padT + pulseFrac * plotH;
      ctx.fillStyle = py > peakY && snap.uv_index >= 10 ? "#FF4444" : "#FFFF88";
      ctx.fillRect(rx - 1.5, py - 2, 3, 5);
    }

    // 3. Overlay Vertical Ozone Profile Curves: Dashed Baseline vs. Solid Live [O3](z)
    const xForO3 = (val) => padL + Math.min(0.96, val / maxO3Ref) * plotW;
    ctx.setLineDash([4, 3]);
    ctx.strokeStyle = "#FFFFFF";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let i = 0; i < nLayers; i++) {
      const x = xForO3(layers[i].o3_baseline);
      const y = padT + (nLayers - 1 - i + 0.5) * slabH;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.strokeStyle = "#FFFF00";
    ctx.lineWidth = 2.2;
    ctx.beginPath();
    for (let i = 0; i < nLayers; i++) {
      const x = xForO3(layers[i].o3);
      const y = padT + (nLayers - 1 - i + 0.5) * slabH;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();

    // 4. Tropopause divider line (12 km)
    const tropY = padT + (nLayers - 3) * slabH;
    ctx.strokeStyle = "rgba(255,255,255,0.45)";
    ctx.setLineDash([2, 3]);
    ctx.beginPath();
    ctx.moveTo(padL, tropY);
    ctx.lineTo(padL + plotW, tropY);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillStyle = "#E0E0E0";
    ctx.font = "10px 'Courier New', monospace";
    ctx.textAlign = "right";
    ctx.fillText("Tropopause (12 km)", padL + plotW - 4, tropY - 3);

    // 5. Surface Ground Strip + UV Detector Sensor Box
    const groundY = padT + plotH;
    ctx.fillStyle = "#3B4A2E";
    ctx.fillRect(padL, groundY, plotW, padB);
    ctx.strokeStyle = "#FFFFFF";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(padL, groundY);
    ctx.lineTo(padL + plotW, groundY);
    ctx.stroke();

    // Surface UV Sensor Dome
    const detX = padL + plotW * 0.5 - 78;
    ctx.fillStyle = "#C0C0C0";
    ctx.fillRect(detX, groundY + 6, 156, 22);
    ctx.strokeStyle = "#000000";
    ctx.strokeRect(detX, groundY + 6, 156, 22);
    ctx.fillStyle =
      snap.uv_index >= 14 ? "#CC0000" : snap.uv_index >= 10 ? "#DD5500" : "#008000";
    ctx.fillRect(detX + 5, groundY + 11, 10, 12);
    ctx.fillStyle = "#000000";
    ctx.font = "bold 10px 'Courier New', monospace";
    ctx.textAlign = "left";
    ctx.fillText(`SURFACE UV: ${snap.uv_index.toFixed(1)} UVI`, detX + 20, groundY + 20);

    // Header legend
    ctx.fillStyle = "#FFFFFF";
    ctx.font = "10px 'Courier New', monospace";
    ctx.textAlign = "left";
    ctx.fillText("LIVE [O3](z) [Yellow] vs 300 DU Base [Dashed] | Dots: NOx(B) ClOx(G) BrOx(R)", padL, 14);
  }

  const UVI_MAX_VISUAL = 18.0;

  function drawStripChart() {
    const canvas = $("uv-strip-canvas");
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(180, Math.floor(rect.width));
    const h = Math.max(60, Math.floor(rect.height));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#FFFFFF";
    ctx.fillRect(0, 0, w, h);

    const padL = 34;
    const padR = 30;
    const padT = 16;
    const padB = 18;
    const pw = w - padL - padR;
    const ph = h - padT - padB;

    ctx.strokeStyle = "#CCCCCC";
    ctx.lineWidth = 1;
    for (let g = 0; g <= 4; g++) {
      const gy = padT + (g / 4) * ph;
      ctx.beginPath();
      ctx.moveTo(padL, gy);
      ctx.lineTo(padL + pw, gy);
      ctx.stroke();
    }
    ctx.strokeStyle = "#000000";
    ctx.strokeRect(padL, padT, pw, ph);

    // 220 DU Ozone Hole reference line (on 0-450 DU scale)
    const yHole = padT + (1 - 220 / 450) * ph;
    ctx.strokeStyle = "#CC0000";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(padL, yHole);
    ctx.lineTo(padL + pw, yHole);
    ctx.stroke();
    ctx.setLineDash([]);

    const n = history.days.length;
    if (n >= 2) {
      // Ozone Column (DU) in Navy (left axis 0-450 DU)
      ctx.strokeStyle = "#000080";
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      for (let i = 0; i < n; i++) {
        const x = padL + (i / (n - 1)) * pw;
        const y = padT + (1 - Math.min(450, history.du[i]) / 450) * ph;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();

      // Surface UV Index in Red (right axis 0-22 UVI)
      ctx.strokeStyle = "#CC0000";
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      for (let i = 0; i < n; i++) {
        const x = padL + (i / (n - 1)) * pw;
        const y = padT + (1 - Math.min(22, history.uvi[i]) / 22) * ph;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    ctx.font = "9px 'Courier New', monospace";
    ctx.fillStyle = "#000080";
    ctx.textAlign = "left";
    ctx.fillText("DU (0-450)", padL, 11);
    ctx.fillStyle = "#CC0000";
    ctx.textAlign = "right";
    ctx.fillText("UVI (0-22)", padL + pw, 11);

    ctx.fillStyle = "#000000";
    ctx.textAlign = "right";
    ctx.fillText("450", padL - 3, padT + 6);
    ctx.fillText("220", padL - 3, yHole + 3);
    ctx.fillText("0", padL - 3, padT + ph);
    ctx.textAlign = "left";
    ctx.fillText("22", padL + pw + 3, padT + 6);
    ctx.fillText("0", padL + pw + 3, padT + ph);
    ctx.textAlign = "center";
    ctx.fillText(`History (${history.days[0].toFixed(0)}-${history.days[n - 1].toFixed(0)} d)`, padL + pw / 2, h - 4);
  }

  function renderAll() {
    updateDetectorUI();
    drawAtmosphereCanvas();
    drawStripChart();
  }

  function tick(nowMs) {
    if (!playing) return;
    const elapsedSec = lastFrameMs > 0 ? Math.min(0.1, (nowMs - lastFrameMs) / 1000) : 0.016;
    lastFrameMs = nowMs;
    animPhase += elapsedSec * 1.4;

    const speedDaysPerSec = Number.parseFloat($("atm-speed").value) || 2.0;
    const stepDays = Math.max(0.02, speedDaysPerSec * elapsedSec);

    const t0 = performance.now();
    snap = sim.step_days(stepDays);
    const ms = (performance.now() - t0).toFixed(2);
    pushHistory(snap);
    renderAll();

    if (onStatus) {
      onStatus(
        `Live 14-Layer Atmosphere — Day ${snap.sim_days.toFixed(1)} | ${snap.total_du.toFixed(1)} DU | Surface UVI ${snap.uv_index.toFixed(2)} (${ms} ms/frame)`,
        `UV-B: ${snap.uvb_mw_m2.toFixed(1)} mW/m²`
      );
    }
    rafId = window.requestAnimationFrame(tick);
  }

  function togglePlay(forceState) {
    const next = typeof forceState === "boolean" ? forceState : !playing;
    if (next === playing) return;
    playing = next;
    $("atm-btn-play").textContent = playing ? "Pause" : "Play Live";
    if (playing) {
      lastFrameMs = performance.now();
      rafId = window.requestAnimationFrame(tick);
    } else if (rafId !== null) {
      window.cancelAnimationFrame(rafId);
      rafId = null;
    }
  }

  // Bind controls
  $("atm-btn-play").addEventListener("click", () => togglePlay());
  $("atm-btn-step").addEventListener("click", () => {
    togglePlay(false);
    animPhase += 0.25;
    snap = sim.step_days(1.0);
    pushHistory(snap);
    renderAll();
  });
  $("atm-btn-reset").addEventListener("click", () => {
    togglePlay(false);
    snap = sim.reset();
    resetHistory(snap);
    renderAll();
  });

  for (const id of ["atm-slider-n", "atm-slider-cl", "atm-slider-br", "atm-slider-solar"]) {
    $(id).addEventListener("input", applySlidersToWasm);
  }

  $("atm-preset-1950").addEventListener("click", () => setScenario(1.0, 1.0, 1.0, 1.0));
  $("atm-preset-chapman").addEventListener("click", () => setScenario(0.0, 0.0, 0.0, 1.0));
  $("atm-preset-cfc").addEventListener("click", () => setScenario(1.2, 10.0, 4.0, 1.0));
  $("atm-preset-halon").addEventListener("click", () => setScenario(1.5, 14.0, 18.0, 1.0));

  $("atm-canvas").addEventListener("click", (e) => {
    const canvas = $("atm-canvas");
    const rect = canvas.getBoundingClientRect();
    const y = e.clientY - rect.top;
    const padT = 22;
    const padB = 34;
    const plotH = rect.height - padT - padB;
    if (y >= padT && y <= padT + plotH) {
      const fracFromTop = (y - padT) / plotH;
      const idx = Math.max(0, Math.min(snap.layers.length - 1, Math.floor((1 - fracFromTop) * snap.layers.length)));
      selectedLayerIdx = idx;
      renderAll();
    }
  });

  renderAll();

  return {
    onTabVisible: () => {
      renderAll();
    },
    onTabHidden: () => {
      togglePlay(false);
    },
    getCsv: () => {
      const lines = ["alt_km,temp_k,O3_molec_cm3,O3_baseline,O_molec_cm3,NOx,ClOx,BrOx,J3_eff,phi_chapman,phi_nox,phi_clox,phi_brox"];
      for (const L of snap.layers) {
        lines.push(
          `${L.alt_km},${L.temp_k},${L.o3},${L.o3_baseline},${L.o},${L.nox},${L.clox},${L.brox},${L.j3_eff},` +
          `${L.loss_share_chapman},${L.loss_share_nox},${L.loss_share_clox},${L.loss_share_brox}`
        );
      }
      return lines.join("\n") + "\n";
    },
  };
}