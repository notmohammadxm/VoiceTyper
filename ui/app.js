const { listen } = window.__TAURI__.event;
const { invoke } = window.__TAURI__.core;

const island = document.getElementById("island");
const glow = document.getElementById("glow");
const bars = Array.from(document.querySelectorAll("#bars i"));
const recTime = document.getElementById("rec-time");
const errMsg = document.getElementById("err-msg");
const errView = document.getElementById("err-view");

let recStart = 0;
let timerId = null;
let hideId = null;

function setView(name) {
  document.querySelectorAll(".view").forEach(v => {
    v.classList.toggle("on", v.dataset.view === name);
  });
}

function showState(state, msg, theme) {
  clearTimeout(hideId);
  clearInterval(timerId);
  document.body.className = theme ? "theme-" + theme : "";

  if (state === "hidden") {
    island.classList.remove("show");
    glow.classList.remove("on", "err");
    setTimeout(() => invoke("hide_pill_window"), 240);
    return;
  }

  island.className = "show " + state;
  glow.className = state === "error" ? "on err" : "on";
  setView(state);

  if (state === "recording") {
    recStart = performance.now();
    recTime.textContent = "0.0s";
    timerId = setInterval(() => {
      recTime.textContent = ((performance.now() - recStart) / 1000).toFixed(1) + "s";
    }, 100);
  } else if (state === "error") {
    errMsg.textContent = msg || "Error";
    hideId = setTimeout(() => showState("hidden"), 3200);
  }
}

errView.addEventListener("click", () => invoke("retry_last"));

listen("pill-state", (e) => {
  const { state, msg, theme } = e.payload;
  showState(state, msg, theme);
});

listen("audio-level", (e) => {
  const lvl = Math.max(0.1, e.payload || 0);
  const t = performance.now() * 0.012;
  bars.forEach((b, i) => {
    const wave = 0.4 + 0.6 * Math.abs(Math.sin(t + i * 0.9));
    b.style.height = Math.round(4 + 16 * lvl * wave) + "px";
  });
});
