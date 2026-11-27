//! Headless verification that a genuine disc boots in the RustStation core.

use crash_common::{cue_for, validate_disc};
use psx_core::{disc::Disc, video::Standard, Psx};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: crash-native <disc.bin> [frames]")?;
    let frames: u32 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(240);
    let bytes = std::fs::read(&path)?;
    let info = validate_disc(&bytes).map_err(|e| e.to_string())?;
    eprintln!("disc accepted: sha256={}", info.sha256);

    let mut psx = Psx::new(psx_core::hle::rom()).map_err(|e| e.to_string())?;
    let disc = Disc::from_memory(
        &cue_for("disc.bin"),
        vec![bytes],
    )
    .map_err(|e| e.to_string())?;
    eprintln!("disc: {} tracks, {} sectors", disc.tracks.len(), disc.length);
    psx.bus.cdrom.disc = Some(disc);
    psx.bus.sio.pads[0].buttons = 0xFFFF;

    let mut first_hash = None;
    let mut last_hash = 0u64;
    let mut audio = 0usize;
    for frame in 0..frames {
        if (60..72).contains(&frame) {
            psx.bus.sio.pads[0].buttons &= !(1 << psx_core::sio::button::START);
        }
        psx.run_frame_at(Standard::Ntsc);
        audio += psx.bus.spu.out.iter().filter(|&&s| s != 0).count();
        psx.bus.spu.out.clear();
        if frame % 30 == 0 {
            let w = psx.bus.gpu.display_width();
            let h = psx.bus.gpu.display_height();
            let mut fb = vec![0u32; (w * h) as usize];
            psx.bus.gpu.framebuffer(&mut fb);
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            for p in &fb {
                hash ^= *p as u64;
                hash = hash.wrapping_mul(0x1000_0000_01b3);
            }
            if first_hash.is_none() {
                first_hash = Some(hash);
            }
            last_hash = hash;
            eprintln!("frame {frame:>4}: {w}x{h} hash={hash:016x}");
        }
    }
    eprintln!("first={:016x} last={:016x} audible_i16={audio}", first_hash.unwrap_or(0), last_hash);
    let tty = psx.take_tty();
    eprintln!("tty: {}", tty.trim());
    Ok(())
}
