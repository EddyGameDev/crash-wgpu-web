//! Browser entry point for Crash Bandicoot.
//!
//! The player selects their own disc image; it is validated by SHA-256 and
//! kept only in browser memory. No game data is compiled into this binary.
//! The RustStation HLE kernel boots the disc without a BIOS file.

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};

    use crash_common::{cue_for, fit_viewport, pad, validate_disc, AspectMode, CRASH_SHA256};
    use psx_core::{disc::Disc, video::Standard, Psx};
    use psx_gpu::Renderer;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::spawn_local;
    use web_sys::HtmlCanvasElement;

    thread_local! {
        static DISC: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
        static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
        static ASPECT: RefCell<AspectMode> = const { RefCell::new(AspectMode::SixteenNine) };
        static INTEGER: Cell<bool> = const { Cell::new(false) };
        static PRESSED: Cell<u16> = const { Cell::new(0) };
        static STATUS: RefCell<String> = const { RefCell::new(String::new()) };
        static AUDIO: RefCell<AudioState> = const { RefCell::new(AudioState::new()) };
    }

    struct Game {
        psx: Psx,
        renderer: Renderer,
        surface: wgpu::Surface<'static>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
        canvas: HtmlCanvasElement,
        frame: Vec<u32>,
    }

    #[wasm_bindgen]
    pub fn status() -> String {
        STATUS.with(|s| s.borrow().clone())
    }

    fn set_status(message: &str) {
        STATUS.with(|s| *s.borrow_mut() = message.to_string());
    }

    /// Fingerprint of the disc the player must supply.
    #[wasm_bindgen]
    pub fn required_sha256() -> String {
        CRASH_SHA256.to_string()
    }

    /// Hand the port the disc image the player owns. Returns its identity.
    #[wasm_bindgen]
    pub fn load_disc(data: &[u8]) -> Result<String, JsValue> {
        let info = validate_disc(data)
            .map_err(|e| JsValue::from_str(&format!("Disc check failed: {e}")))?;
        DISC.with(|slot| *slot.borrow_mut() = Some(data.to_vec()));
        Ok(format!("sha256={}", info.sha256))
    }

    #[wasm_bindgen]
    pub fn set_aspect(name: &str) -> Result<(), JsValue> {
        let mode = AspectMode::from_str(name)
            .ok_or_else(|| JsValue::from_str(&format!("unknown aspect ratio: {name}")))?;
        ASPECT.with(|slot| *slot.borrow_mut() = mode);
        Ok(())
    }

    #[wasm_bindgen]
    pub fn set_integer_scale(value: bool) {
        INTEGER.with(|slot| slot.set(value));
    }

    #[wasm_bindgen]
    pub fn key_down(name: &str) {
        if let Some(bit) = pad::bit(name) {
            PRESSED.with(|slot| slot.set(slot.get() | bit));
        }
    }

    #[wasm_bindgen]
    pub fn key_up(name: &str) {
        if let Some(bit) = pad::bit(name) {
            PRESSED.with(|slot| slot.set(slot.get() & !bit));
        }
    }

    /// Boot the disc. GPU setup is async; `step_frame` returns false until ready.
    #[wasm_bindgen]
    pub fn start(canvas: HtmlCanvasElement, aspect: &str, integer_scale: bool) -> Result<(), JsValue> {
        set_aspect(aspect)?;
        INTEGER.with(|slot| slot.set(integer_scale));

        let bytes = DISC.with(|slot| slot.borrow().clone())
            .ok_or_else(|| JsValue::from_str("load the Crash Bandicoot disc before starting"))?;
        validate_disc(&bytes)
            .map_err(|e| JsValue::from_str(&format!("Disc check failed: {e}")))?;

        let mut psx = Psx::new(psx_core::hle::rom())
            .map_err(|e| JsValue::from_str(&format!("BIOS init failed: {e}")))?;
        let disc = Disc::from_memory(&cue_for("crash.bin"), vec![bytes])
            .map_err(|e| JsValue::from_str(&format!("Disc parse failed: {e}")))?;
        psx.bus.cdrom.disc = Some(disc);
        psx.bus.sio.pads[0].buttons = 0xFFFF;

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| JsValue::from_str(&format!("could not create canvas surface: {e}")))?;

        spawn_local(async move {
            let adapter = match instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                })
                .await
            {
                Ok(a) => a,
                Err(e) => {
                    set_status(&format!("No WebGPU adapter available: {e}"));
                    return;
                }
            };
            let w = canvas.width().max(1);
            let h = canvas.height().max(1);
            let Some(config) = surface.get_default_config(&adapter, w, h) else {
                set_status("This GPU cannot present to the canvas.");
                return;
            };
            let format = config.format;
            let (device, queue) = match adapter
                .request_device(&wgpu::DeviceDescriptor::default())
                .await
            {
                Ok(pair) => pair,
                Err(e) => {
                    set_status(&format!("No WebGPU device: {e}"));
                    return;
                }
            };
            surface.configure(&device, &config);
            let renderer = Renderer::new(device.clone(), queue.clone(), format);
            GAME.with(|slot| {
                *slot.borrow_mut() = Some(Game {
                    psx,
                    renderer,
                    surface,
                    device,
                    queue,
                    config,
                    canvas,
                    frame: Vec::new(),
                });
            });
            set_status("GPU ready - running at 30 fps.");
        });
        set_status("Booting Crash Bandicoot...");
        Ok(())
    }

    /// Run two NTSC frames (full-speed game, 30 fps presentation) and draw.
    #[wasm_bindgen]
    pub fn step_frame() -> bool {
        GAME.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let Some(game) = borrow.as_mut() else { return false };
            let w = game.canvas.width().max(1);
            let h = game.canvas.height().max(1);
            if game.config.width != w || game.config.height != h {
                game.config.width = w;
                game.config.height = h;
                game.surface.configure(&game.device, &game.config);
            }

            game.psx.bus.sio.pads[0].buttons = 0xFFFF & !PRESSED.with(|p| p.get());
            game.psx.run_frame_at(Standard::Ntsc);
            game.psx.run_frame_at(Standard::Ntsc);

            let src_w = game.psx.bus.gpu.display_width();
            let src_h = game.psx.bus.gpu.display_height();
            game.frame.resize((src_w * src_h) as usize, 0);
            game.psx.bus.gpu.framebuffer(&mut game.frame);
            let viewport = fit_viewport(
                w,
                h,
                src_w,
                src_h,
                ASPECT.with(|a| *a.borrow()),
                INTEGER.with(|i| i.get()),
            );

            let texture = match game.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t)
                | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return true
                }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    game.surface.configure(&game.device, &game.config);
                    return true;
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    set_status("GPU validation error acquiring a frame.");
                    return true;
                }
            };
            let view = texture.texture.create_view(&Default::default());
            game.renderer
                .render(&view, &game.frame, src_w, src_h, viewport, (w, h));
            game.queue.present(texture);
            true
        })
    }

    // ---- Audio -----------------------------------------------------------

    const AUDIO_RATE: f64 = 44_100.0;

    struct AudioState {
        frames: Vec<i16>,
        pos: f64,
    }

    impl AudioState {
        const fn new() -> Self {
            Self { frames: Vec::new(), pos: 0.0 }
        }

        fn render(&mut self, out: &mut [f32], out_rate: u32) {
            let total = self.frames.len() / 2;
            let ratio = AUDIO_RATE / out_rate.max(1) as f64;
            let wanted = out.len() / 2;
            let mut written = 0;
            while written < wanted {
                let index = self.pos as usize;
                let frac = self.pos - index as f64;
                if index + 1 >= total {
                    break;
                }
                out[2 * written] = lerp(self.frames[2 * index], self.frames[2 * (index + 1)], frac);
                out[2 * written + 1] =
                    lerp(self.frames[2 * index + 1], self.frames[2 * (index + 1) + 1], frac);
                written += 1;
                self.pos += ratio;
            }
            for sample in out[written * 2..].iter_mut() {
                *sample = 0.0;
            }
            let consumed = (self.pos as usize).saturating_sub(1);
            if consumed > 0 {
                self.frames.drain(0..(consumed * 2).min(self.frames.len()));
                self.pos -= consumed as f64;
            }
        }
    }

    #[inline]
    fn lerp(a: i16, b: i16, t: f64) -> f32 {
        (a as f64 + (b as f64 - a as f64) * t) as f32 / 32768.0
    }

    /// Pull SPU output into `out` as interleaved stereo floats at `out_rate`.
    #[wasm_bindgen]
    pub fn audio_samples(out: &mut [f32], out_rate: u32) {
        let pcm = GAME.with(|slot| {
            let mut borrow = slot.borrow_mut();
            match borrow.as_mut() {
                Some(game) => std::mem::take(&mut game.psx.bus.spu.out),
                None => Vec::new(),
            }
        });
        AUDIO.with(|slot| {
            let mut state = slot.borrow_mut();
            state.frames.extend_from_slice(&pcm);
            state.render(out, out_rate);
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod web {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn status() -> String {
        "web-only build".to_string()
    }
    #[wasm_bindgen]
    pub fn required_sha256() -> String {
        crash_common::CRASH_SHA256.to_string()
    }
    #[wasm_bindgen]
    pub fn load_disc(_data: &[u8]) -> Result<String, JsValue> {
        Err(JsValue::from_str("compile for wasm32"))
    }
    #[wasm_bindgen]
    pub fn set_aspect(_name: &str) -> Result<(), JsValue> {
        Err(JsValue::from_str("compile for wasm32"))
    }
    #[wasm_bindgen]
    pub fn set_integer_scale(_value: bool) {}
    #[wasm_bindgen]
    pub fn key_down(_name: &str) {}
    #[wasm_bindgen]
    pub fn key_up(_name: &str) {}
    #[wasm_bindgen]
    pub fn step_frame() -> bool {
        false
    }
    #[wasm_bindgen]
    pub fn audio_samples(_out: &mut [f32], _out_rate: u32) {}
    #[wasm_bindgen]
    pub fn start(
        _canvas: web_sys::HtmlCanvasElement,
        _aspect: &str,
        _integer_scale: bool,
    ) -> Result<(), JsValue> {
        Err(JsValue::from_str("compile for wasm32"))
    }
}

pub use web::*;
