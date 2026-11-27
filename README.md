# Crash Bandicoot — Rust / WGPU browser port

A Rust reimplementation path for **Crash Bandicoot (USA)**, presented through
**WGPU** in the browser with native widescreen support and a **30 fps**
presentation cap. The emulation engine is
[`RustStation`](https://github.com/Prodigy75000/RustStation) (GPL-3.0-or-later),
vendored here as a git submodule; this project adds the WGPU renderer, the
browser front-end, the ownership check and the 30 fps pacing.

## You must own the game

No disc data is bundled. In the page you select your own
`Crash Bandicoot (USA).bin`. It is hashed in the browser with SHA-256 and
compared to the genuine image's fingerprint
(`35d4b837108adc4c5313a45c0f203aa76bc0911873204e908512187379eb98ec`).
A wrong or modified image is rejected before the emulator starts. No BIOS is
required: RustStation's clean-room HLE kernel boots the disc.

Clone with submodules: `git clone --recurse-submodules <repo-url>`.

## Why this engine

`psx-core` is a clean-room Rust PS1 machine: R3000A CPU + COP0, GTE, GPU,
MDEC, SPU, CD-ROM, DMA, timers, controllers, memory cards and an HLE kernel.
It boots commercial discs (including Crash Team Racing) with no BIOS file.
The browser port uses its interpreter path — static recompilation emits native
C and cannot run in WASM; the native `crash-native` verifier exercises the same
core on the desktop.

## Build & run

```powershell
./build-web.ps1                       # needs wasm-bindgen-cli 0.2.130
cd web
python -m http.server 8080 --bind 127.0.0.1
```

Open `http://127.0.0.1:8080/`, choose your `.bin`, press **Start**. The page is
also an installable PWA (manifest + service worker) for Android Chrome.

Native boot verification:

```powershell
$env:CRASH_DISC = "C:\path\to\Crash Bandicoot (USA).bin"
cargo run --release -p crash-native -- $env:CRASH_DISC 240
cargo test --workspace
```

## 30 fps

`loop()` in `web/app.js` presents at most one frame every 33 ms. Each tick runs
two NTSC frames of the emulator, so the game advances at full speed while the
GPU only presents 30 images per second. This is the "nothing insane" target.

## Controls

| Key | Button |
| --- | --- |
| Arrow keys | D-pad |
| Z | Cross |
| X | Circle |
| A | Square |
| D | Triangle |
| Enter | Start |
| Shift | Select |
| Q / E | L1 / R1 |
| W / R | L2 / R2 |
| F | Toggle fullscreen |

Touch devices get an onscreen gamepad automatically; it is toggleable for
everyone. Multi-touch is supported.

## Layout

```
crash-web/
  crates/crash-common/   disc identity, widescreen geometry, pad mapping
  crates/psx-gpu/        WGPU renderer + WGSL blit shader
  crates/crash-native/   headless boot verifier + tests
  crates/crash-wasm/     wasm-bindgen browser entry
  web/                   HTML/JS/CSS, manifest, service worker
  RustStation/           upstream PS1 core (git submodule, GPL-3.0-or-later)
```

All source is GPL-3.0-or-later because the upstream core is GPL-3.0-or-later.
