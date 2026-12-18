/* Small browser/desktop bridge for Prayer Times 2.0.0.
   The application logic and UI are Rust (WebAssembly); this file only touches
   browser APIs that Rust cannot call directly: Web Audio, Blob downloads,
   fullscreen, and the optional Tauri shell. */
(function () {
  const bridge = {};
  bridge.isTauri = function () {
    return !!(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);
  };
  bridge.invoke = async function (cmd, args) {
    try {
      if (!bridge.isTauri()) return null;
      return await window.__TAURI__.core.invoke(cmd, args || {});
    } catch (error) {
      console.warn("native invoke failed", cmd, error);
      return null;
    }
  };
  bridge.download = function (filename, text) {
    try {
      const blob = new Blob([text], { type: "application/json;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename;
      document.body.appendChild(a);
      a.click();
      setTimeout(function () { URL.revokeObjectURL(url); a.remove(); }, 300);
    } catch (error) { console.warn(error); }
  };
  bridge.fullscreen = function () {
    try {
      if (document.fullscreenElement) document.exitFullscreen();
      else document.documentElement.requestFullscreen();
    } catch (error) {}
  };
  bridge.notify = async function (title, body, desktop) {
    if (desktop) {
      const result = await bridge.invoke("notify_native", { title: title, body: body });
      if (result) return String(result);
    }
    try {
      if ("Notification" in window) {
        let permission = Notification.permission;
        if (permission === "default") permission = await Notification.requestPermission();
        if (permission === "granted") {
          new Notification(title, { body: body });
          return "Notification shown";
        }
        return "Notification permission was not granted";
      }
    } catch (error) { return String(error); }
    return "Notifications are unavailable in this browser";
  };
  bridge.copy = async function (text) {
    try { await navigator.clipboard.writeText(text); return true; } catch (error) { return false; }
  };
  bridge.readTextFile = function (input) {
    return new Promise(function (resolve) {
      const file = input && input.files && input.files[0];
      if (!file) { resolve(""); return; }
      const reader = new FileReader();
      reader.onload = function () { resolve(String(reader.result || "")); };
      reader.onerror = function () { resolve(""); };
      reader.readAsText(file);
    });
  };

  // ---- Synthesised tick sounds (Web Audio, under 120 ms) -------------------
  let audio = null;
  function context() {
    if (!audio) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return null;
      audio = new Ctx();
    }
    if (audio.state === "suspended") audio.resume().catch(function () {});
    return audio;
  }
  const STYLES = {
    wooden: { wave: "triangle", gain: 0.16, fade: 0.075 },
    soft:   { wave: "sine",     gain: 0.12, fade: 0.11 },
    crystal:{ wave: "sine",     gain: 0.09, fade: 0.14 }
  };
  const LAYERS = {
    fard:      { note: 196.00, ratio: 1.0 },
    sunnah:    { note: 293.66, ratio: 1.122 },
    nafl:      { note: 392.00, ratio: 1.189 },
    voluntary: { note: 440.00, ratio: 1.26 },
    seasonal:  { note: 523.25, ratio: 1.335 },
    fajr:      { note: 196.00, ratio: 1.0 }
  };
  function tone(freq, style, at, delay, gainScale) {
    const ctx = context();
    if (!ctx) return;
    const s = STYLES[style] || STYLES.wooden;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = s.wave;
    osc.frequency.setValueAtTime(freq * (style === "crystal" ? 2 : 1), at + delay);
    const g = s.gain * (gainScale || 1);
    gain.gain.setValueAtTime(0.0001, at + delay);
    gain.gain.exponentialRampToValueAtTime(g, at + delay + 0.006);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + delay + s.fade);
    osc.connect(gain); gain.connect(ctx.destination);
    osc.start(at + delay); osc.stop(at + delay + s.fade + 0.02);
  }
  bridge.tick = function (layer, style) {
    const ctx = context(); if (!ctx) return;
    const now = ctx.currentTime;
    if (layer === "flourish") {
      tone(392.00, style, now, 0, 0.9);
      tone(523.25, style, now, 0.075, 0.8);
      return;
    }
    if (layer === "chime") {
      tone(392.00, style, now, 0, 0.75);
      tone(493.88, style, now, 0.08, 0.7);
      tone(587.33, style, now, 0.16, 0.65);
      return;
    }
    const info = LAYERS[layer] || LAYERS.fard;
    tone(info.note * info.ratio, style, now, 0, 1);
  };
  window.ptBridge = bridge;
})();
