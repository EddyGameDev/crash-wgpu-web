import init, * as core from './pkg/crash_wasm.js';

const canvas = document.getElementById('screen');
const statusEl = document.getElementById('status');
const discInput = document.getElementById('disc');
const aspectEl = document.getElementById('aspect');
const integerEl = document.getElementById('integer');
const soundEl = document.getElementById('sound');
const onscreenEl = document.getElementById('onscreen');
const startBtn = document.getElementById('start');
const fullscreenBtn = document.getElementById('fullscreen');
const shaEl = document.getElementById('sha');
const touchRoot = document.getElementById('touch-controls');

let discLoaded = false;
let lastFrameTime = 0;
const FRAME_MS = 1000 / 30;

function status(message) { statusEl.textContent = message; }

function resizeCanvas() {
  const rect = canvas.getBoundingClientRect();
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.max(1, Math.round(rect.width * dpr));
  canvas.height = Math.max(1, Math.round(rect.height * dpr));
}

async function main() {
  await init();
  window.__crash = core;
  shaEl.textContent = core.required_sha256();
  status('WebAssembly ready. Choose your Crash Bandicoot (USA) disc image.');
}
main().catch((e) => status('Failed to load: ' + e));

discInput.addEventListener('change', async () => {
  const file = discInput.files[0];
  if (!file) return;
  status('Hashing disc image (this can take a moment)…');
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    const info = core.load_disc(bytes);
    discLoaded = true;
    startBtn.disabled = false;
    status('Disc accepted — ' + info);
  } catch (e) {
    discLoaded = false;
    startBtn.disabled = true;
    status('Disc rejected: ' + e);
  }
});

aspectEl.addEventListener('change', () => {
  try { core.set_aspect(aspectEl.value); } catch (e) { status(e); }
});
integerEl.addEventListener('change', () => core.set_integer_scale(integerEl.checked));

startBtn.addEventListener('click', () => {
  if (!discLoaded) return;
  resizeCanvas();
  try { core.start(canvas, aspectEl.value, integerEl.checked); }
  catch (e) { status('Could not start: ' + e); return; }
  startBtn.disabled = true;
  discInput.disabled = true;
  lastFrameTime = 0;
  requestAnimationFrame(loop);
  initAudio().catch((e) => status('Audio unavailable: ' + e));
});

// Present at 30 fps; each tick runs two emulator frames so the game itself
// still advances at full speed.
function loop(now) {
  requestAnimationFrame(loop);
  if (now - lastFrameTime < FRAME_MS) return;
  lastFrameTime = now;
  core.step_frame();
  const s = core.status();
  if (s) status(s);
}

let audioCtx = null;
let audioScratch = null;
async function initAudio() {
  if (audioCtx) { await audioCtx.resume(); return; }
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx) { status('Web Audio unavailable.'); return; }
  audioCtx = new Ctx();
  await audioCtx.resume();
  const node = audioCtx.createScriptProcessor(4096, 2, 2);
  audioScratch = new Float32Array(4096 * 2);
  node.onaudioprocess = (event) => {
    const left = event.outputBuffer.getChannelData(0);
    const right = event.outputBuffer.getChannelData(1);
    core.audio_samples(audioScratch, audioCtx.sampleRate);
    const mute = !soundEl.checked;
    for (let i = 0; i < left.length; i++) {
      left[i] = mute ? 0 : audioScratch[2 * i];
      right[i] = mute ? 0 : audioScratch[2 * i + 1];
    }
  };
  node.connect(audioCtx.destination);
}

async function toggleFullscreen() {
  try {
    if (document.fullscreenElement === canvas) await document.exitFullscreen();
    else await canvas.requestFullscreen();
  } catch (e) { status('Fullscreen unavailable: ' + e); }
}
fullscreenBtn.addEventListener('click', toggleFullscreen);
document.addEventListener('fullscreenchange', () => {
  resizeCanvas();
  canvas.focus();
  status(document.fullscreenElement === canvas
    ? 'Fullscreen on — press F or Esc to exit.' : 'Fullscreen off.');
});

// Onscreen gamepad (multi-touch).
const activePointers = new Map();
function showOnscreen(visible) {
  touchRoot.classList.toggle('visible', visible);
  onscreenEl.checked = visible;
}
function bindOnscreenControls() {
  for (const button of touchRoot.querySelectorAll('[data-key]')) {
    const key = button.dataset.key;
    button.addEventListener('pointerdown', (event) => {
      event.preventDefault();
      activePointers.set(event.pointerId, key);
      try { button.setPointerCapture(event.pointerId); } catch (_) {}
      button.classList.add('pressed');
      core.key_down(key);
      if (audioCtx && audioCtx.state === 'suspended') audioCtx.resume();
    });
    const release = (event) => {
      if (activePointers.get(event.pointerId) === key) {
        core.key_up(key);
        activePointers.delete(event.pointerId);
      }
      button.classList.remove('pressed');
    };
    button.addEventListener('pointerup', release);
    button.addEventListener('pointercancel', release);
    button.addEventListener('lostpointercapture', release);
  }
}
bindOnscreenControls();
showOnscreen(navigator.maxTouchPoints > 0 || 'ontouchstart' in window);
onscreenEl.addEventListener('change', () => showOnscreen(onscreenEl.checked));

const keyMap = {
  ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down',
  KeyZ: 'cross', KeyX: 'circle', KeyA: 'square', KeyD: 'triangle',
  Enter: 'start', ShiftLeft: 'select', ShiftRight: 'select',
  KeyQ: 'l1', KeyE: 'r1', KeyW: 'l2', KeyR: 'r2',
};
window.addEventListener('keydown', (e) => {
  if (e.code === 'KeyF') { toggleFullscreen(); e.preventDefault(); return; }
  const name = keyMap[e.code];
  if (name) { core.key_down(name); e.preventDefault(); }
});
window.addEventListener('keyup', (e) => {
  const name = keyMap[e.code];
  if (name) { core.key_up(name); e.preventDefault(); }
});
window.addEventListener('resize', resizeCanvas);
resizeCanvas();

if ('serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('./sw.js').catch(() => {});
  });
}
