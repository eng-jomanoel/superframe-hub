// SuperFrame Hub — Frontend IPC & Unified Dashboard State

const MOUSE_ACTIONS = [
  { code: 0x81, label: "Left Click" },
  { code: 0x82, label: "Right Click" },
  { code: 0x83, label: "Middle Click" },
  { code: 0x84, label: "Mouse Back" },
  { code: 0x85, label: "Mouse Forward" },
  { code: 0x88, label: "DPI Cycle" },
  { code: 0x89, label: "DPI +" },
  { code: 0x8a, label: "DPI -" },
  { code: 0x8b, label: "Scroll Up" },
  { code: 0x8c, label: "Scroll Down" },
  { code: 0x8d, label: "Sniper Mode" },
  { code: 0x94, label: "Profile +" },
  { code: 0x95, label: "Profile -" },
  { code: 0x97, label: "Profile Switch" },
  { code: 0x98, label: "Polling Switch" },
];

const MEDIA_ACTIONS = [
  { lo: 0xcd, hi: 0x00, label: "Play / Pause" },
  { lo: 0xb7, hi: 0x00, label: "Stop" },
  { lo: 0xb6, hi: 0x00, label: "Previous Track" },
  { lo: 0xb5, hi: 0x00, label: "Next Track" },
  { lo: 0xe9, hi: 0x00, label: "Volume +" },
  { lo: 0xea, hi: 0x00, label: "Volume -" },
  { lo: 0xe2, hi: 0x00, label: "Mute" },
  { lo: 0x23, hi: 0x02, label: "Browser Home" },
  { lo: 0x24, hi: 0x02, label: "Browser Back" },
  { lo: 0x25, hi: 0x02, label: "Browser Forward" },
  { lo: 0x27, hi: 0x02, label: "Browser Refresh" },
  { lo: 0x8a, hi: 0x01, label: "Email" },
  { lo: 0x83, hi: 0x01, label: "Media Player" },
];

// DOM KeyboardEvent.code -> USB HID Usage ID (Page 0x07)
const HID_KEY_MAP = {
  KeyA: 0x04, KeyB: 0x05, KeyC: 0x06, KeyD: 0x07, KeyE: 0x08, KeyF: 0x09,
  KeyG: 0x0a, KeyH: 0x0b, KeyI: 0x0c, KeyJ: 0x0d, KeyK: 0x0e, KeyL: 0x0f,
  KeyM: 0x10, KeyN: 0x11, KeyO: 0x12, KeyP: 0x13, KeyQ: 0x14, KeyR: 0x15,
  KeyS: 0x16, KeyT: 0x17, KeyU: 0x18, KeyV: 0x19, KeyW: 0x1a, KeyX: 0x1b,
  KeyY: 0x1c, KeyZ: 0x1d,
  Digit1: 0x1e, Digit2: 0x1f, Digit3: 0x20, Digit4: 0x21, Digit5: 0x22,
  Digit6: 0x23, Digit7: 0x24, Digit8: 0x25, Digit9: 0x26, Digit0: 0x27,
  Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c,
  Minus: 0x2d, Equal: 0x2e, BracketLeft: 0x2f, BracketRight: 0x30,
  Backslash: 0x31, Semicolon: 0x33, Quote: 0x34, Backquote: 0x35,
  Comma: 0x36, Period: 0x37, Slash: 0x38, CapsLock: 0x39,
  F1: 0x3a, F2: 0x3b, F3: 0x3c, F4: 0x3d, F5: 0x3e, F6: 0x3f,
  F7: 0x40, F8: 0x41, F9: 0x42, F10: 0x43, F11: 0x44, F12: 0x45,
  PrintScreen: 0x46, ScrollLock: 0x47, Pause: 0x48, Insert: 0x49,
  Home: 0x4a, PageUp: 0x4b, Delete: 0x4c, End: 0x4d, PageDown: 0x4e,
  ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52,
};

const TAB_META = {
  overview: ["Overview", "SuperFrame Hub — Flick Pro mouse & Ribbon RGB keyboard"],
  dpi: ["DPI & Polling", "Flick Pro · Configure PAW3395 sensitivity stages & USB report rate"],
  buttons: ["Buttons", "Flick Pro · Remap clicks, side buttons, DPI switch & scroll wheel"],
  performance: ["Performance", "Flick Pro · Fine-tune debounce, lift-off distance & power mode"],
  keyboard: ["Lighting & Wheel", "Ribbon RGB · Effects, side LED strip, volume wheel & boot restore"],
  settings: ["Settings & Logs", "Appearance, mouse profiles, tray preferences & HID diagnostics"],
};

const KB_MODES = [
  [3, "Static"], [4, "Breathe"], [1, "Spectrum"], [2, "Gradient"], [6, "Wave"],
  [7, "Wave Up"], [8, "Vortex"], [9, "Tide"], [10, "Glisten"], [11, "Ripple"],
  [12, "Ripple On"], [13, "Single"], [14, "Cell"], [15, "Knock"], [16, "Across"],
  [17, "Rain"], [18, "Star"], [19, "Firework"], [20, "Wave Bar"], [5, "Flower"],
];

const KB_SWATCHES = [
  "#00FF00", "#FF0000", "#0000FF", "#FFFF00", "#00FFFF",
  "#FF00FF", "#FF5500", "#8000FF", "#38E3ED", "#FFFFFF",
];

const KB_SIDE_MODES = [
  [0, "Rainbow", "conic-gradient(#ef4444,#f59e0b,#22c55e,#06b6d4,#8b5cf6,#ef4444)"],
  [1, "Color Cycle", "linear-gradient(135deg,#22d3ee,#a855f7,#ec4899)"],
  [2, "Breathing", "linear-gradient(135deg,#0f172a,#38bdf8,#818cf8)"],
  [3, "Static", "#22D3EE"],
];

const KB_SIDE_COLORS = [
  [0, "Red / Salmon", "#F87171"],
  [1, "Orange", "#FB923C"],
  [2, "Yellow", "#FACC15"],
  [3, "Green", "#00FF00"],
  [4, "Cyan", "#06B6D4"],
  [5, "Blue", "#3B82F6"],
  [6, "Purple", "#A855F7"],
  [7, "White", "#FFFFFF"],
];

const KB_SPEED_LABELS = ["Slowest", "Slow", "Medium", "Fast", "Fastest"];

const systemLightQuery = window.matchMedia("(prefers-color-scheme: light)");

let state = {
  config: null,
  savedJson: "",
  savedActiveProfile: 0,
  theme: "dark",
  currentTab: "overview",
  telemetry: {
    mode: "disconnected",
    product: "SuperFrame Flick Pro",
    battery: null,
    active_dpi_index: 0,
    poll_rate_hz: 1000,
  },
  kbStatus: {
    connected: false,
    product: "SuperFrame Ribbon RGB",
    lighting: null,
  },
  selectedSlot: 0,
  capturingKey: false,
  logs: [],
};

const $ = (id) => document.getElementById(id);

function sendIpc(cmd, payload = {}) {
  window.ipc.postMessage(JSON.stringify({ cmd, ...payload }));
}

function normalizeTheme(theme) {
  return theme === "light" || theme === "system" ? theme : "dark";
}

function resolveTheme(theme) {
  const norm = normalizeTheme(theme);
  if (norm === "system") {
    return systemLightQuery.matches ? "light" : "dark";
  }
  return norm;
}

function applyTheme(theme, persist = false) {
  const norm = normalizeTheme(theme);
  state.theme = norm;
  if (state.config) {
    state.config.theme = norm;
  }
  const resolved = resolveTheme(norm);
  document.documentElement.dataset.theme = resolved;

  const toggleBtn = $("btnThemeToggle");
  if (toggleBtn) {
    toggleBtn.title = resolved === "dark" ? "Switch to Light mode" : "Switch to Dark mode";
    toggleBtn.setAttribute("aria-label", toggleBtn.title);
  }

  document.querySelectorAll("#ovThemeSeg button, #settingsThemeSeg button").forEach((b) => {
    b.classList.toggle("active", b.dataset.theme === norm);
  });

  if (persist) {
    sendIpc("set_theme", { theme: norm });
  }
}

function safeHexColor(val, fallback = "#22D3EE") {
  return /^#[0-9a-fA-F]{6}$/.test(String(val ?? "")) ? String(val) : fallback;
}

function activeProfile() {
  return state.config.profiles[state.config.active_profile];
}

function markDirtyCheck() {
  if (!state.config) return;
  const dirty = JSON.stringify(state.config.profiles) !== state.savedJson
    || state.config.active_profile !== state.savedActiveProfile;
  $("applyBar").classList.toggle("visible", dirty);
}

function toast(msg, kind = "ok") {
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = msg;
  $("toastWrap").appendChild(el);
  setTimeout(() => el.remove(), 3400);
}

function appendLog(line) {
  const ts = new Date().toLocaleTimeString();
  state.logs.push(`[${ts}] ${line}`);
  if (state.logs.length > 150) state.logs.shift();
  const box = $("logBox");
  box.textContent = state.logs.join("\n");
  box.scrollTop = box.scrollHeight;
}

function actionSummary(action) {
  if (!action) return "None";
  switch (action.kind) {
    case "mouse": return action.label || `0x${action.code.toString(16)}`;
    case "key": return action.label || `Key 0x${action.hid_usage.toString(16)}`;
    case "media": return action.label || "Media";
    case "fire_key": return `Fire ×${action.repeat}`;
    case "disabled": return "Disabled";
    default: return "Custom";
  }
}

function sensorModeName(m) {
  return ["Eco", "Standard", "Competitive"][m] || "Standard";
}

function kbModeLabel(modeId) {
  const entry = KB_MODES.find((m) => m[0] === modeId);
  return entry ? entry[1] : `Mode #${modeId}`;
}

function applyOrbStyle(orb, lighting, hex) {
  if (!orb) return;
  if (lighting.brightness === 0) {
    orb.style.background = "var(--orb-off-bg)";
    orb.style.boxShadow = "none";
  } else if (lighting.colorful) {
    orb.style.background = "conic-gradient(#ef4444, #f59e0b, #10b981, #22d3ee, #8b5cf6, #ec4899, #ef4444)";
    orb.style.boxShadow = "0 0 18px var(--cyan-glow)";
  } else {
    orb.style.background = hex;
    orb.style.boxShadow = `0 0 18px ${hex}88`;
  }
}

function renderTelemetry() {
  const t = state.telemetry;
  const bat = t.battery;
  const dot = $("connDot");
  const ovDot = $("ovMouseDot");
  dot.className = "dot";
  ovDot.className = "dot";

  let connText = "Disconnected";
  if (t.mode === "wireless24g") connText = "Wireless 2.4G";
  if (t.mode === "wired_usb") connText = "Wired USB";

  $("metaConn").textContent = connText;

  const arc = $("batteryArc");
  const circumference = 2 * Math.PI * 68;
  const useSmooth = state.config?.tray?.show_smooth_percent;
  const threshold = state.config?.tray?.low_battery_threshold ?? 20;

  const tbPill = $("tbMousePill");
  const tbDot = $("tbMouseDot");
  const tbPct = $("tbMousePct");

  if (t.mode === "disconnected" || !bat) {
    if (tbPill) tbPill.hidden = true;
    $("connLabel").textContent = `Mouse: ${connText}`;
    $("batteryPct").textContent = "--%";
    $("batteryState").textContent = t.mode === "disconnected" ? "Receiver not found" : "Reading...";
    $("batteryState").style.color = "var(--muted)";
    $("batteryVolt").textContent = "-- V";
    $("metaRev").textContent = "--";
    $("metaCompare").textContent = "-- / --";
    $("metaAdc").textContent = "--";
    arc.style.strokeDashoffset = circumference;
    arc.style.stroke = "var(--dot-offline)";
    return;
  }

  if (bat.sleeping) {
    if (tbPill) {
      tbPill.hidden = false;
      tbDot.className = "dot sleeping";
      tbPct.textContent = "zZ";
    }
    dot.classList.add("sleeping");
    ovDot.classList.add("sleeping");
    $("connLabel").textContent = "Mouse: Sleeping";
    $("metaConn").textContent = "Sleeping";
    $("batteryPct").textContent = "zZ";
    $("batteryState").textContent = "Move to wake";
    $("batteryState").style.color = "var(--indigo-text)";
    $("batteryVolt").textContent = "Standby";
    arc.style.strokeDashoffset = circumference;
    arc.style.stroke = "var(--indigo)";
    return;
  }

  const pct = useSmooth ? bat.smooth_percent : bat.stepped_percent;
  let color = "var(--emerald)";
  let stateText = "Discharging";
  if (bat.charging) {
    color = "var(--cyan)";
    stateText = "Charging";
    dot.classList.add("charging");
    ovDot.classList.add("charging");
  } else if (pct <= threshold) {
    color = "var(--red)";
    stateText = "Low battery";
    dot.classList.add("online");
    ovDot.classList.add("online");
  } else if (pct <= 40) {
    color = "var(--amber)";
    dot.classList.add("online");
    ovDot.classList.add("online");
  } else {
    dot.classList.add("online");
    ovDot.classList.add("online");
  }

  $("connLabel").textContent = `Mouse · ${pct}%`;
  if (tbPill) {
    tbPill.hidden = false;
    tbDot.className = "dot " + (bat.charging ? "charging" : "online");
    tbPct.textContent = `${pct}%${bat.charging ? " ⚡" : ""}`;
  }
  $("batteryPct").textContent = `${pct}%`;
  $("batteryState").textContent = stateText;
  $("batteryState").style.color = color;
  $("batteryVolt").textContent = `${(bat.millivolts / 1000).toFixed(3)} V`;
  $("metaRev").textContent = `0x${bat.sensor_rev.toString(16).padStart(2, "0")}` + (bat.sensor_rev === 8 ? " (20K cap)" : " (PAW3395)");
  $("metaCompare").textContent = `${bat.stepped_percent}% / ${bat.smooth_percent}%`;
  $("metaAdc").textContent = `${bat.raw_adc} (0x${bat.raw_adc.toString(16).toUpperCase()})`;
  $("previewNumber").textContent = `${pct}`;

  arc.style.stroke = color;
  arc.style.strokeDashoffset = circumference * (1 - Math.max(0, Math.min(100, pct)) / 100);
}

function rgbToHex(r, g, b) {
  return `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`.toUpperCase();
}

function hexToRgb(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
}

function renderKeyboard() {
  if (!state.config?.keyboard) return;
  const kb = state.config.keyboard;
  const l = kb.lighting;
  const hex = rgbToHex(l.r, l.g, l.b);
  const modeName = kbModeLabel(l.mode);
  const sideB = l.side_brightness ?? 100;
  const sideM = l.side_mode ?? 0;
  const sideC = l.side_color ?? 0;
  const sideEntry = KB_SIDE_MODES.find((m) => m[0] === sideM);
  const sideColorEntry = KB_SIDE_COLORS.find((c) => c[0] === sideC);
  const sideColorLabel = sideColorEntry ? sideColorEntry[1] : `Color #${sideC}`;
  const sideLabel = sideM === 3
    ? `Static (${sideColorLabel})`
    : (sideEntry ? sideEntry[1] : `Mode #${sideM}`);
  const knobVol = l.knob_volume_mode ?? true;
  const dirLabel = l.direction === 1 ? "Reverse" : "Forward";
  const speedLabel = KB_SPEED_LABELS[l.speed] || `Speed ${l.speed}`;
  const colorDesc = l.brightness === 0
    ? "Lights Off"
    : `${l.colorful ? "Rainbow" : hex} · ${l.brightness}%`;

  // Sidebar status
  const dot = $("kbConnDot");
  dot.className = "dot" + (state.kbStatus.connected ? " online" : "");
  $("kbConnLabel").textContent = state.kbStatus.connected
    ? `Keyboard · ${l.brightness}%`
    : "Keyboard: Offline";

  // Overview Ribbon RGB summary card
  const ovDot = $("ovKbConnDot");
  ovDot.className = "dot" + (state.kbStatus.connected ? " online" : "");
  $("ovKbConnText").textContent = state.kbStatus.connected ? "Connected" : "Offline";
  applyOrbStyle($("ovKbOrb"), l, hex);
  $("ovKbMode").textContent = l.brightness === 0 ? "Lights Off" : modeName;
  $("ovKbColor").textContent = colorDesc;
  $("ovKbSpeed").textContent = `Speed ${l.speed} / 4 (${speedLabel}) · ${dirLabel}`;
  $("ovKbKeyMeta").textContent = `${modeName} · ${l.brightness}%`;
  $("ovKbSideMeta").textContent = `${sideLabel} · ${sideB}%`;
  $("ovKbWheelMeta").textContent = knobVol ? "Volume Control" : "Side RGB Brightness";
  $("ovKbRestoreMeta").textContent = kb.auto_restore ? "On (Boot & Wake)" : "Manual Only";

  // Keyboard tab header & orb
  $("kbStatusText").textContent = state.kbStatus.connected
    ? `Connected (${state.kbStatus.product}) · ${colorDesc} · Wheel: ${knobVol ? "Volume" : "Side RGB"} · Side: ${sideLabel} (${sideB}%)`
    : "Keyboard not detected (5566:0008 MI_02)";
  applyOrbStyle($("kbColorOrb"), l, hex);

  // Keyboard tab inputs (NEVER appends/duplicates DOM nodes)
  $("chkKbAutoRestore").checked = !!kb.auto_restore;
  $("kbColorPicker").value = hex.toLowerCase();
  $("kbHexInput").value = hex;
  $("kbRgbReadout").textContent = `R ${l.r} · G ${l.g} · B ${l.b}`;
  $("chkKbColorful").checked = !!l.colorful;
  $("kbBrightSlider").value = l.brightness;
  $("kbBrightBadge").textContent = `${l.brightness}%`;
  $("kbSpeedSlider").value = l.speed;
  $("kbSpeedBadge").textContent = `${l.speed} / 4`;
  $("kbSideBrightSlider").value = sideB;
  $("kbSideBrightBadge").textContent = `${sideB}%`;
  $("chkKbDisWin").checked = !!l.disable_win;
  $("chkKbDisAltTab").checked = !!l.disable_alttab;
  $("chkKbDisAltF4").checked = !!l.disable_altf4;

  document.querySelectorAll("#kbModeGrid .mode-btn").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.mode) === l.mode);
  });
  document.querySelectorAll("#kbSwatches .swatch").forEach((b) => {
    b.classList.toggle("active", b.dataset.hex === hex && !l.colorful);
  });
  document.querySelectorAll("#kbDirSeg button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.dir) === l.direction);
  });
  document.querySelectorAll("#kbBrightChips button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.b) === l.brightness);
  });
  document.querySelectorAll("#kbSpeedChips button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.s) === l.speed);
  });
  document.querySelectorAll("#kbSideModeGrid .mode-btn").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.sm) === sideM);
  });
  document.querySelectorAll("#kbSideColorGrid .mode-btn").forEach((b) => {
    b.classList.toggle("active", sideM === 3 && Number(b.dataset.sc) === sideC);
  });
  document.querySelectorAll("#kbSideBrightChips button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.sb) === sideB);
  });
  document.querySelectorAll("#kbKnobSeg button").forEach((b) => {
    b.classList.toggle("active", (b.dataset.vol === "1") === !!knobVol);
  });
}

function renderAll() {
  if (!state.config) return;
  const p = activeProfile();

  // Top profile selector & sidebar
  const topSel = $("topProfileSelect");
  topSel.innerHTML = "";
  state.config.profiles.forEach((pr, idx) => {
    const opt = document.createElement("option");
    opt.value = idx;
    opt.textContent = pr.name;
    if (idx === state.config.active_profile) opt.selected = true;
    topSel.appendChild(opt);
  });
  $("sidebarProfile").textContent = `Mouse Profile: ${p.name}`;

  // Overview stats
  const activeStage = p.dpi_stages[p.active_dpi_index] || p.dpi_stages[0];
  const enabledCount = p.dpi_stages.filter((s) => s.enabled).length;
  $("statDpi").textContent = activeStage.x.toLocaleString();
  $("statDpiStage").textContent = `Stage ${p.active_dpi_index + 1} · ${enabledCount} enabled`;
  $("statPoll").textContent = `${p.poll_rate_hz} Hz`;
  $("statLatency").textContent = `${(1000 / p.poll_rate_hz).toFixed(1)} ms interval`;
  $("statSensor").textContent = sensorModeName(p.sensor.sensor_mode);
  $("statLod").textContent = `LOD ${p.sensor.lod_mm} mm`;
  $("statDebounce").textContent = `${p.sensor.debounce_ms} ms`;
  $("statWake").textContent = p.sensor.motion_wake ? "Motion Wake On" : "Motion Wake Off";

  // Tray quick controls
  $("btnTrayNumber").classList.toggle("active", state.config.tray.icon_style === "number_badge");
  $("btnTrayBar").classList.toggle("active", state.config.tray.icon_style === "battery_bar");
  $("chkAutostart").checked = !!state.config.tray.autostart;
  $("chkSmoothPct").checked = !!state.config.tray.show_smooth_percent;
  $("numLowThreshold").value = state.config.tray.low_battery_threshold;

  // Poll rate segmented (official firmware omits Profile 2's per-profile slot)
  const isProfile2 = state.config.active_profile === 1;
  document.querySelectorAll("#pollSegmented button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.hz) === p.poll_rate_hz);
    b.disabled = isProfile2;
  });
  const pollNote = $("pollProfile2Note");
  if (pollNote) pollNote.hidden = !isProfile2;

  // DPI list
  renderDpiList(p);

  // Buttons
  renderButtonMap(p);
  renderButtonEditor(p);

  // Performance
  $("debounceSlider").value = p.sensor.debounce_ms;
  $("debounceBadge").textContent = `${p.sensor.debounce_ms} ms`;
  document.querySelectorAll("#debounceChips button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.ms) === p.sensor.debounce_ms);
  });
  document.querySelectorAll("#lodChoices button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.lod) === p.sensor.lod_mm);
  });
  document.querySelectorAll("#sensorChoices button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.mode) === p.sensor.sensor_mode);
  });
  $("chkMotionWake").checked = p.sensor.motion_wake;
  $("chkAngleSnap").checked = p.sensor.angle_snapping;
  $("chkExtSync").checked = p.sensor.extended_sync_flags;
  $("chkMotionSync").checked = p.sensor.motion_sync;
  $("chkRipple").checked = p.sensor.ripple_control;

  // Profiles grid
  const pg = $("profileGrid");
  pg.innerHTML = "";
  state.config.profiles.forEach((pr, idx) => {
    const btn = document.createElement("button");
    btn.className = `profile-slot ${idx === state.config.active_profile ? "active" : ""}`;
    const st = pr.dpi_stages[pr.active_dpi_index] || pr.dpi_stages[0];
    const nameEl = document.createElement("div");
    nameEl.className = "p-name";
    nameEl.textContent = pr.name;
    const metaEl = document.createElement("div");
    metaEl.className = "p-meta";
    metaEl.textContent = `${st.x} DPI · ${pr.poll_rate_hz} Hz`;
    btn.appendChild(nameEl);
    btn.appendChild(metaEl);
    btn.onclick = () => {
      state.config.active_profile = idx;
      renderAll();
      markDirtyCheck();
    };
    pg.appendChild(btn);
  });

  renderTelemetry();
  renderKeyboard();
  markDirtyCheck();
}

function renderDpiList(p) {
  const maxDpi = state.telemetry.battery?.sensor_rev === 8 ? 20000 : 26000;
  const list = $("dpiList");
  list.innerHTML = "";

  p.dpi_stages.forEach((stage, i) => {
    const card = document.createElement("div");
    card.className = `dpi-card ${stage.enabled ? "" : "disabled"} ${p.active_dpi_index === i ? "active-stage" : ""}`;

    card.innerHTML = `
      <div class="dpi-top">
        <div class="dpi-title">
          <input type="color" class="color-dot" value="${safeHexColor(stage.color)}" data-i="${i}" />
          <span>Stage ${i + 1}</span>
        </div>
        <div class="dpi-actions">
          <button class="pill-btn ${stage.linked ? "active" : ""}" data-act="link" data-i="${i}" title="Link X/Y axes">${stage.linked ? "Linked" : "X / Y"}</button>
          <button class="pill-btn ${p.active_dpi_index === i ? "active" : ""}" data-act="active" data-i="${i}">${p.active_dpi_index === i ? "Active" : "Set"}</button>
          <input type="checkbox" class="switch" style="transform:scale(0.82)" ${stage.enabled ? "checked" : ""} data-act="toggle" data-i="${i}" />
        </div>
      </div>
      <div class="dpi-row">
        <span class="axis">${stage.linked ? "" : "X"}</span>
        <input type="range" class="slider" min="50" max="${maxDpi}" step="50" value="${Math.min(stage.x, maxDpi)}" data-axis="x" data-i="${i}" />
        <input type="number" class="input-num" min="50" max="${maxDpi}" step="50" value="${stage.x}" data-axis="x" data-i="${i}" />
      </div>
      ${stage.linked ? "" : `
      <div class="dpi-row">
        <span class="axis">Y</span>
        <input type="range" class="slider" min="50" max="${maxDpi}" step="50" value="${Math.min(stage.y, maxDpi)}" data-axis="y" data-i="${i}" />
        <input type="number" class="input-num" min="50" max="${maxDpi}" step="50" value="${stage.y}" data-axis="y" data-i="${i}" />
      </div>`}
    `;

    list.appendChild(card);
  });

  list.querySelectorAll(".color-dot").forEach((el) => {
    el.oninput = () => {
      p.dpi_stages[Number(el.dataset.i)].color = el.value;
      markDirtyCheck();
    };
  });

  list.querySelectorAll("[data-act='toggle']").forEach((el) => {
    el.onchange = () => {
      const idx = Number(el.dataset.i);
      const enabledCount = p.dpi_stages.filter((s) => s.enabled).length;
      if (!el.checked && enabledCount <= 1) {
        el.checked = true;
        toast("At least one DPI stage must stay enabled.", "err");
        return;
      }
      p.dpi_stages[idx].enabled = el.checked;
      renderAll();
    };
  });

  list.querySelectorAll("[data-act='active']").forEach((el) => {
    el.onclick = () => {
      const idx = Number(el.dataset.i);
      p.dpi_stages[idx].enabled = true;
      p.active_dpi_index = idx;
      renderAll();
    };
  });

  list.querySelectorAll("[data-act='link']").forEach((el) => {
    el.onclick = () => {
      const st = p.dpi_stages[Number(el.dataset.i)];
      st.linked = !st.linked;
      if (st.linked) st.y = st.x;
      renderAll();
    };
  });

  list.querySelectorAll(".dpi-row input").forEach((el) => {
    const sync = () => {
      const idx = Number(el.dataset.i);
      const axis = el.dataset.axis;
      let val = Math.round(Number(el.value) / 50) * 50;
      val = Math.max(50, Math.min(maxDpi, val || 800));
      const st = p.dpi_stages[idx];
      if (axis === "x") {
        st.x = val;
        if (st.linked) st.y = val;
      } else {
        st.y = val;
      }
      const row = el.closest(".dpi-row");
      row.querySelectorAll("input").forEach((inp) => {
        if (inp !== el) inp.value = val;
      });
      if (idx === p.active_dpi_index && axis === "x") {
        $("statDpi").textContent = val.toLocaleString();
      }
      markDirtyCheck();
    };
    el.oninput = sync;
  });
}

function renderButtonMap(p) {
  document.querySelectorAll(".btn-node").forEach((n) => {
    n.classList.toggle("selected", Number(n.dataset.slot) === state.selectedSlot);
  });

  const legend = $("btnLegendList");
  legend.innerHTML = "";
  p.buttons.forEach((b) => {
    const item = document.createElement("div");
    item.className = `legend-item ${b.slot === state.selectedSlot ? "selected" : ""}`;
    const nameEl = document.createElement("span");
    nameEl.className = "l-name";
    nameEl.textContent = b.name;
    const valEl = document.createElement("span");
    valEl.className = "l-val";
    valEl.textContent = actionSummary(b.action);
    item.appendChild(nameEl);
    item.appendChild(valEl);
    item.onclick = () => {
      state.selectedSlot = b.slot;
      renderButtonMap(p);
      renderButtonEditor(p);
    };
    legend.appendChild(item);
  });
}

function renderButtonEditor(p) {
  const binding = p.buttons.find((b) => b.slot === state.selectedSlot) || p.buttons[0];
  if (!binding) return;

  $("editorTitle").textContent = binding.name;
  $("editorSlotInfo").textContent = `Hardware matrix slot ${binding.slot}`;
  $("actionKind").value = binding.action.kind;

  document.querySelectorAll(".action-pane").forEach((pane) => pane.classList.add("hidden"));
  const activePane = $(`pane-${binding.action.kind}`);
  if (activePane) activePane.classList.remove("hidden");

  if (binding.action.kind === "mouse") {
    $("mouseActionSelect").value = String(binding.action.code);
  } else if (binding.action.kind === "media") {
    $("mediaActionSelect").value = `${binding.action.usage_lo},${binding.action.usage_hi}`;
  } else if (binding.action.kind === "key") {
    $("keyCaptureBtn").textContent = binding.action.label || "Click here and press any key...";
  } else if (binding.action.kind === "fire_key") {
    $("fireBtnSelect").value = String(binding.action.mouse_code);
    $("fireRepeat").value = binding.action.repeat;
    $("fireDelay").value = binding.action.delay_units;
  }

  const hasLeft = p.buttons.some((b) => b.action.kind === "mouse" && b.action.code === 0x81);
  $("leftClickWarn").hidden = hasLeft;
}

function initStaticControls() {
  // Populate Mouse & Media selects
  const ms = $("mouseActionSelect");
  MOUSE_ACTIONS.forEach((a) => {
    const opt = document.createElement("option");
    opt.value = String(a.code);
    opt.textContent = a.label;
    ms.appendChild(opt);
  });

  const md = $("mediaActionSelect");
  MEDIA_ACTIONS.forEach((a) => {
    const opt = document.createElement("option");
    opt.value = `${a.lo},${a.hi}`;
    opt.textContent = a.label;
    md.appendChild(opt);
  });

  // Tab navigation
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.onclick = () => switchTab(btn.dataset.tab);
  });
  document.querySelectorAll("[data-goto]").forEach((card) => {
    card.onclick = () => switchTab(card.dataset.goto);
  });

  // Overview Keyboard quick actions
  $("btnOvKbRestore").onclick = () => {
    if (!state.config?.keyboard?.lighting) return;
    $("btnOvKbRestore").disabled = true;
    sendIpc("kb_apply", { lighting: state.config.keyboard.lighting });
  };
  $("btnOvKbConfig").onclick = () => switchTab("keyboard");

  // Theme controls (Top bar quick toggle + Overview & Settings segmented controls)
  $("btnThemeToggle").onclick = () => {
    const next = resolveTheme(state.theme) === "dark" ? "light" : "dark";
    applyTheme(next, true);
  };
  document.querySelectorAll("#ovThemeSeg button, #settingsThemeSeg button").forEach((btn) => {
    btn.onclick = () => applyTheme(btn.dataset.theme, true);
  });
  systemLightQuery.addEventListener("change", () => {
    if (state.theme === "system") {
      applyTheme("system", false);
    }
  });

  // Top bar
  $("btnRefresh").onclick = () => sendIpc("refresh");
  $("btnSyncNow").onclick = () => {
    const syncBtn = $("btnSyncNow");
    syncBtn.disabled = true;
    sendIpc("apply_config", { config: state.config });
  };
  $("topProfileSelect").onchange = (e) => {
    state.config.active_profile = Number(e.target.value);
    renderAll();
  };

  // Tray quick controls
  $("btnTrayNumber").onclick = () => {
    state.config.tray.icon_style = "number_badge";
    sendIpc("set_tray_prefs", { tray: state.config.tray });
    renderAll();
  };
  $("btnTrayBar").onclick = () => {
    state.config.tray.icon_style = "battery_bar";
    sendIpc("set_tray_prefs", { tray: state.config.tray });
    renderAll();
  };
  $("chkAutostart").onchange = (e) => {
    state.config.tray.autostart = e.target.checked;
    sendIpc("set_autostart", { enable: e.target.checked });
  };
  $("chkSmoothPct").onchange = (e) => {
    state.config.tray.show_smooth_percent = e.target.checked;
    sendIpc("set_tray_prefs", { tray: state.config.tray });
    renderTelemetry();
  };
  $("numLowThreshold").onchange = (e) => {
    state.config.tray.low_battery_threshold = Math.max(5, Math.min(50, Number(e.target.value) || 20));
    sendIpc("set_tray_prefs", { tray: state.config.tray });
    renderTelemetry();
  };

  // Poll rate segmented
  document.querySelectorAll("#pollSegmented button").forEach((btn) => {
    btn.onclick = () => {
      activeProfile().poll_rate_hz = Number(btn.dataset.hz);
      renderAll();
    };
  });

  // Mouse diagram nodes
  document.querySelectorAll(".btn-node").forEach((node) => {
    node.onclick = () => {
      state.selectedSlot = Number(node.dataset.slot);
      renderButtonMap(activeProfile());
      renderButtonEditor(activeProfile());
    };
  });

  // Button editor handlers
  $("actionKind").onchange = (e) => {
    const p = activeProfile();
    const b = p.buttons.find((x) => x.slot === state.selectedSlot);
    if (!b) return;
    const k = e.target.value;
    if (k === "mouse") b.action = { kind: "mouse", code: 0x81, label: "Left Click" };
    else if (k === "key") b.action = { kind: "key", modifiers: 0, hid_usage: 0x04, label: "A" };
    else if (k === "media") b.action = { kind: "media", usage_lo: 0xcd, usage_hi: 0x00, label: "Play / Pause" };
    else if (k === "fire_key") b.action = { kind: "fire_key", mouse_code: 0x81, repeat: 3, delay_units: 2 };
    else b.action = { kind: "disabled" };
    renderButtonMap(p);
    renderButtonEditor(p);
    markDirtyCheck();
  };

  $("mouseActionSelect").onchange = (e) => {
    const p = activeProfile();
    const b = p.buttons.find((x) => x.slot === state.selectedSlot);
    const found = MOUSE_ACTIONS.find((a) => String(a.code) === e.target.value);
    if (b && found) {
      b.action = { kind: "mouse", code: found.code, label: found.label };
      renderButtonMap(p);
      renderButtonEditor(p);
      markDirtyCheck();
    }
  };

  $("mediaActionSelect").onchange = (e) => {
    const p = activeProfile();
    const b = p.buttons.find((x) => x.slot === state.selectedSlot);
    const [lo, hi] = e.target.value.split(",").map(Number);
    const found = MEDIA_ACTIONS.find((a) => a.lo === lo && a.hi === hi);
    if (b && found) {
      b.action = { kind: "media", usage_lo: lo, usage_hi: hi, label: found.label };
      renderButtonMap(p);
      markDirtyCheck();
    }
  };

  const updateFire = () => {
    const p = activeProfile();
    const b = p.buttons.find((x) => x.slot === state.selectedSlot);
    if (!b) return;
    b.action = {
      kind: "fire_key",
      mouse_code: Number($("fireBtnSelect").value),
      repeat: Math.max(1, Math.min(255, Number($("fireRepeat").value) || 3)),
      delay_units: Math.max(1, Math.min(255, Number($("fireDelay").value) || 2)),
    };
    renderButtonMap(p);
    markDirtyCheck();
  };
  $("fireBtnSelect").onchange = updateFire;
  $("fireRepeat").oninput = updateFire;
  $("fireDelay").oninput = updateFire;

  // Live Keyboard Capture
  const capBtn = $("keyCaptureBtn");
  capBtn.onclick = () => {
    state.capturingKey = true;
    capBtn.classList.add("capturing");
    capBtn.textContent = "Press any key combination now...";
  };
  window.addEventListener("keydown", (e) => {
    if (!state.capturingKey) return;
    e.preventDefault();
    e.stopPropagation();
    if (["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight"].includes(e.code)) {
      return;
    }
    const usage = HID_KEY_MAP[e.code];
    if (!usage) {
      toast(`Unsupported key: ${e.code}`, "err");
      return;
    }
    let mods = 0;
    const parts = [];
    if (e.ctrlKey) { mods |= 0x01; parts.push("Ctrl"); }
    if (e.shiftKey) { mods |= 0x02; parts.push("Shift"); }
    if (e.altKey) { mods |= 0x04; parts.push("Alt"); }
    if (e.metaKey) { mods |= 0x08; parts.push("Win"); }
    const keyName = e.key.length === 1 ? e.key.toUpperCase() : e.code.replace(/^Key/, "");
    parts.push(keyName);
    const label = parts.join(" + ");

    const p = activeProfile();
    const b = p.buttons.find((x) => x.slot === state.selectedSlot);
    if (b) {
      b.action = { kind: "key", modifiers: mods, hid_usage: usage, label };
    }
    state.capturingKey = false;
    capBtn.classList.remove("capturing");
    capBtn.textContent = label;
    $("keyCaptureMeta").textContent = `HID Mod 0x${mods.toString(16).padStart(2, "0")} · Usage 0x${usage.toString(16).padStart(2, "0")}`;
    renderButtonMap(p);
    markDirtyCheck();
  }, true);

  // Performance controls
  $("debounceSlider").oninput = (e) => {
    const val = Number(e.target.value);
    activeProfile().sensor.debounce_ms = val;
    $("debounceBadge").textContent = `${val} ms`;
    $("statDebounce").textContent = `${val} ms`;
    document.querySelectorAll("#debounceChips button").forEach((b) => b.classList.toggle("active", Number(b.dataset.ms) === val));
    markDirtyCheck();
  };
  document.querySelectorAll("#debounceChips button").forEach((btn) => {
    btn.onclick = () => {
      activeProfile().sensor.debounce_ms = Number(btn.dataset.ms);
      renderAll();
    };
  });
  document.querySelectorAll("#lodChoices button").forEach((btn) => {
    btn.onclick = () => {
      activeProfile().sensor.lod_mm = Number(btn.dataset.lod);
      renderAll();
    };
  });
  document.querySelectorAll("#sensorChoices button").forEach((btn) => {
    btn.onclick = () => {
      activeProfile().sensor.sensor_mode = Number(btn.dataset.mode);
      renderAll();
    };
  });
  $("chkMotionWake").onchange = (e) => { activeProfile().sensor.motion_wake = e.target.checked; markDirtyCheck(); renderAll(); };
  $("chkAngleSnap").onchange = (e) => { activeProfile().sensor.angle_snapping = e.target.checked; markDirtyCheck(); };
  $("chkExtSync").onchange = (e) => { activeProfile().sensor.extended_sync_flags = e.target.checked; markDirtyCheck(); };
  $("chkMotionSync").onchange = (e) => { activeProfile().sensor.motion_sync = e.target.checked; markDirtyCheck(); };
  $("chkRipple").onchange = (e) => { activeProfile().sensor.ripple_control = e.target.checked; markDirtyCheck(); };

  // Profiles & Settings actions
  $("btnImportOfficial").onclick = () => sendIpc("import_official");
  $("btnResetProfile").onclick = () => sendIpc("reset_profile", { index: state.config.active_profile });
  $("btnClearLog").onclick = () => { state.logs = []; $("logBox").textContent = "Ready."; };

  // Keyboard RGB grids (populated ONLY here — renderKeyboard never appends DOM nodes)
  const modeGrid = $("kbModeGrid");
  modeGrid.innerHTML = "";
  KB_MODES.forEach(([id, label]) => {
    const b = document.createElement("button");
    b.className = "mode-btn";
    b.dataset.mode = String(id);
    b.textContent = label;
    b.title = `Mode #${id} — ${label}`;
    b.onclick = () => {
      state.config.keyboard.lighting.mode = id;
      if (state.config.keyboard.lighting.brightness === 0) {
        state.config.keyboard.lighting.brightness = 100;
      }
      renderKeyboard();
    };
    modeGrid.appendChild(b);
  });

  const swRow = $("kbSwatches");
  swRow.innerHTML = "";
  KB_SWATCHES.forEach((hex) => {
    const b = document.createElement("button");
    b.className = "swatch";
    b.dataset.hex = hex;
    b.style.background = hex;
    b.title = hex;
    b.onclick = () => {
      const rgb = hexToRgb(hex);
      if (!rgb) return;
      Object.assign(state.config.keyboard.lighting, rgb, { colorful: false });
      renderKeyboard();
    };
    swRow.appendChild(b);
  });

  $("kbColorPicker").oninput = (e) => {
    const rgb = hexToRgb(e.target.value);
    if (!rgb) return;
    Object.assign(state.config.keyboard.lighting, rgb, { colorful: false });
    renderKeyboard();
  };
  $("kbHexInput").onchange = (e) => {
    const rgb = hexToRgb(e.target.value);
    if (!rgb) {
      toast("Invalid hex color (use #RRGGBB).", "err");
      renderKeyboard();
      return;
    }
    Object.assign(state.config.keyboard.lighting, rgb, { colorful: false });
    renderKeyboard();
  };
  $("chkKbColorful").onchange = (e) => {
    state.config.keyboard.lighting.colorful = e.target.checked;
    renderKeyboard();
  };
  document.querySelectorAll("#kbDirSeg button").forEach((b) => {
    b.onclick = () => {
      state.config.keyboard.lighting.direction = Number(b.dataset.dir);
      renderKeyboard();
    };
  });
  $("kbBrightSlider").oninput = (e) => {
    state.config.keyboard.lighting.brightness = Number(e.target.value);
    renderKeyboard();
  };
  document.querySelectorAll("#kbBrightChips button").forEach((b) => {
    b.onclick = () => {
      state.config.keyboard.lighting.brightness = Number(b.dataset.b);
      renderKeyboard();
    };
  });
  $("kbSpeedSlider").oninput = (e) => {
    state.config.keyboard.lighting.speed = Number(e.target.value);
    renderKeyboard();
  };
  document.querySelectorAll("#kbSpeedChips button").forEach((b) => {
    b.onclick = () => {
      state.config.keyboard.lighting.speed = Number(b.dataset.s);
      renderKeyboard();
    };
  });

  const sideModeGrid = $("kbSideModeGrid");
  sideModeGrid.innerHTML = "";
  KB_SIDE_MODES.forEach(([id, label, swatch]) => {
    const b = document.createElement("button");
    b.className = "mode-btn";
    b.dataset.sm = String(id);
    b.title = `Side Mode #${id} — ${label}`;
    b.innerHTML = `<span style="display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:6px;vertical-align:middle;background:${swatch}"></span>${label}`;
    b.onclick = () => {
      state.config.keyboard.lighting.side_mode = id;
      if ((state.config.keyboard.lighting.side_brightness ?? 100) === 0) {
        state.config.keyboard.lighting.side_brightness = 100;
      }
      renderKeyboard();
    };
    sideModeGrid.appendChild(b);
  });

  const sideColorGrid = $("kbSideColorGrid");
  sideColorGrid.innerHTML = "";
  KB_SIDE_COLORS.forEach(([id, label, swatch]) => {
    const b = document.createElement("button");
    b.className = "mode-btn";
    b.dataset.sc = String(id);
    b.title = `Side Color #${id} — ${label}`;
    b.innerHTML = `<span style="display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:6px;vertical-align:middle;background:${swatch}"></span>${label}`;
    b.onclick = () => {
      state.config.keyboard.lighting.side_mode = 3;
      state.config.keyboard.lighting.side_color = id;
      if ((state.config.keyboard.lighting.side_brightness ?? 100) === 0) {
        state.config.keyboard.lighting.side_brightness = 100;
      }
      renderKeyboard();
    };
    sideColorGrid.appendChild(b);
  });

  document.querySelectorAll("#kbKnobSeg button").forEach((b) => {
    b.onclick = () => {
      state.config.keyboard.lighting.knob_volume_mode = b.dataset.vol === "1";
      renderKeyboard();
    };
  });
  $("kbSideBrightSlider").oninput = (e) => {
    state.config.keyboard.lighting.side_brightness = Number(e.target.value);
    renderKeyboard();
  };
  document.querySelectorAll("#kbSideBrightChips button").forEach((b) => {
    b.onclick = () => {
      state.config.keyboard.lighting.side_brightness = Number(b.dataset.sb);
      renderKeyboard();
    };
  });
  $("btnKbOff").onclick = () => {
    state.config.keyboard.lighting.brightness = 0;
    renderKeyboard();
    sendIpc("kb_apply", { lighting: state.config.keyboard.lighting });
  };
  $("chkKbDisWin").onchange = (e) => { state.config.keyboard.lighting.disable_win = e.target.checked; };
  $("chkKbDisAltTab").onchange = (e) => { state.config.keyboard.lighting.disable_alttab = e.target.checked; };
  $("chkKbDisAltF4").onchange = (e) => { state.config.keyboard.lighting.disable_altf4 = e.target.checked; };
  $("chkKbAutoRestore").onchange = (e) => {
    state.config.keyboard.auto_restore = e.target.checked;
    sendIpc("kb_set_autorestore", { enable: e.target.checked });
    renderKeyboard();
  };
  $("btnKbRead").onclick = () => sendIpc("kb_read");
  $("btnKbApply").onclick = () => {
    $("btnKbApply").disabled = true;
    $("btnKbApply").textContent = "Applying...";
    sendIpc("kb_apply", { lighting: state.config.keyboard.lighting });
  };

  $("btnExportJson").onclick = () => {
    const blob = new Blob([JSON.stringify(state.config, null, 2)], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "superframe-hub-config.json";
    a.click();
    URL.revokeObjectURL(a.href);
  };
  $("btnImportJson").onclick = () => $("importFileInput").click();
  $("importFileInput").onchange = (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    file.text().then((txt) => {
      try {
        const parsed = JSON.parse(txt);
        state.config = parsed;
        if (parsed.theme) applyTheme(parsed.theme, true);
        renderAll();
        toast("Config loaded — click Apply to write to mouse.");
      } catch {
        toast("Invalid JSON config file.", "err");
      }
    });
  };

  // Apply / Discard bar
  $("btnDiscard").onclick = () => {
    state.config.profiles = JSON.parse(state.savedJson);
    state.config.active_profile = state.savedActiveProfile;
    renderAll();
    toast("Changes discarded.");
  };
  $("btnApply").onclick = () => {
    $("btnApply").disabled = true;
    $("btnApply").textContent = "Applying...";
    sendIpc("apply_config", { config: state.config });
  };

  // Custom frameless titlebar & edge resizing
  const titlebar = $("titlebar");
  if (titlebar) {
    titlebar.addEventListener("mousedown", (e) => {
      if (e.button === 0 && !e.target.closest("button, select, input, a")) {
        sendIpc("win_drag");
      }
    });
    titlebar.addEventListener("dblclick", (e) => {
      if (!e.target.closest("button, select, input, a")) {
        sendIpc("win_maximize");
      }
    });
  }
  const btnMin = $("btnWinMin");
  if (btnMin) btnMin.onclick = () => sendIpc("win_minimize");
  const btnMax = $("btnWinMax");
  if (btnMax) btnMax.onclick = () => sendIpc("win_maximize");
  const btnClose = $("btnWinClose");
  if (btnClose) btnClose.onclick = () => sendIpc("win_close");
  const tbMousePillEl = $("tbMousePill");
  if (tbMousePillEl) tbMousePillEl.onclick = () => switchTab("overview");
  document.querySelectorAll(".resize-edge").forEach((edge) => {
    edge.addEventListener("mousedown", (e) => {
      if (e.button === 0 && edge.dataset.resize) {
        e.preventDefault();
        sendIpc("win_resize", { dir: edge.dataset.resize });
      }
    });
  });

  // Initialize default theme state before host init arrives
  applyTheme("dark", false);
}

function switchTab(tab) {
  state.currentTab = tab;
  document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
  document.querySelectorAll(".tab-panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${tab}`));
  const [title, sub] = TAB_META[tab] || ["Overview", ""];
  $("pageTitle").textContent = title;
  $("pageSub").textContent = sub;
  const mouseControls = $("mouseTopControls");
  if (mouseControls) {
    mouseControls.classList.toggle("is-secondary", tab === "keyboard" || tab === "settings");
  }
}

// Host -> WebView callback
window.__FPC_RECEIVE__ = (msg) => {
  if (!msg || !msg.type) return;
  switch (msg.type) {
    case "init":
      state.config = msg.config;
      if (msg.version && $("titlebarVer")) {
        $("titlebarVer").textContent = `v${msg.version}`;
        $("titlebarVer").hidden = false;
      }
      state.savedJson = JSON.stringify(msg.config.profiles);
      state.savedActiveProfile = msg.config.active_profile;
      state.telemetry = msg.telemetry;
      if (msg.kb_status) state.kbStatus = msg.kb_status;
      if (Array.isArray(msg.logs)) {
        state.logs = msg.logs;
        $("logBox").textContent = state.logs.join("\n") || "Ready.";
      }
      applyTheme(msg.config.theme || "dark", false);
      renderAll();
      break;
    case "kb_status":
      state.kbStatus = msg.kb_status;
      if (msg.keyboard && state.config) {
        state.config.keyboard = msg.keyboard;
      }
      renderKeyboard();
      break;
    case "kb_result":
      $("btnKbApply").disabled = false;
      $("btnKbApply").textContent = "Apply to Keyboard";
      $("btnOvKbRestore").disabled = false;
      if (msg.keyboard && state.config) {
        state.config.keyboard = msg.keyboard;
      }
      renderKeyboard();
      toast(msg.message || (msg.ok ? "Keyboard RGB updated." : "Keyboard error."), msg.ok ? "ok" : "err");
      if (msg.log) appendLog(msg.log);
      break;
    case "telemetry":
      state.telemetry = msg.telemetry;
      renderTelemetry();
      break;
    case "live_event":
      if (state.config && state.config.profiles[msg.event.profile]) {
        state.config.active_profile = msg.event.profile;
        state.config.profiles[msg.event.profile].active_dpi_index = msg.event.dpi_index;
        state.config.profiles[msg.event.profile].poll_rate_hz = msg.event.poll_rate_hz;
        state.savedJson = JSON.stringify(state.config.profiles);
        state.savedActiveProfile = state.config.active_profile;
        renderAll();
      }
      appendLog(`Live button event: Profile ${msg.event.profile + 1}, DPI stage ${msg.event.dpi_index + 1}, ${msg.event.poll_rate_hz} Hz`);
      break;
    case "apply_result":
      $("btnApply").disabled = false;
      $("btnApply").textContent = "Apply to Mouse";
      $("btnSyncNow").disabled = false;
      if (msg.ok) {
        state.savedJson = JSON.stringify(state.config.profiles);
        state.savedActiveProfile = state.config.active_profile;
        markDirtyCheck();
        toast(msg.message || "Applied to mouse!", "ok");
      } else {
        toast(msg.message || "Failed to apply settings.", "err");
      }
      if (msg.log) appendLog(msg.log);
      break;
    case "toast":
      toast(msg.message, msg.kind || "ok");
      if (msg.log) appendLog(msg.log);
      break;
    case "win_state": {
      const frame = $("windowFrame");
      if (frame) frame.classList.toggle("maximized", !!msg.maximized);
      const maxBtn = $("btnWinMax");
      if (maxBtn) {
        const lbl = msg.maximized ? "Restore" : "Maximize";
        maxBtn.title = lbl;
        maxBtn.setAttribute("aria-label", lbl);
      }
      break;
    }
    case "log":
      appendLog(msg.line);
      break;
  }
};

initStaticControls();
sendIpc("ready");
