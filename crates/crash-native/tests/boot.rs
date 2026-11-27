//! Boots the player's genuine Crash disc and asserts the machine renders and
//! produces audio. Skips when CRASH_DISC is unset (no game data in the repo).

use crash_common::{cue_for, validate_disc};
use psx_core::{disc::Disc, video::Standard, Psx};

#[test]
fn boots_crash_bandicoot() {
    let Ok(path) = std::env::var("CRASH_DISC") else {
        eprintln!("CRASH_DISC not set - skipping boot test");
        return;
    };
    let Ok(bytes) = std::fs::read(path) else {
        eprintln!("disc not readable - skipping boot test");
        return;
    };
    validate_disc(&bytes).expect("genuine disc must validate");

    let mut psx = Psx::new(psx_core::hle::rom()).expect("HLE BIOS");
    let disc = Disc::from_memory(&cue_for("disc.bin"), vec![bytes])
        .expect("in-memory disc");
    psx.bus.cdrom.disc = Some(disc);
    psx.bus.sio.pads[0].buttons = 0xFFFF;

    let mut hashes = Vec::new();
    let mut audible = 0usize;
    for frame in 0..240 {
        if (60..72).contains(&frame) {
            psx.bus.sio.pads[0].buttons &= !(1 << psx_core::sio::button::START);
        }
        psx.run_frame_at(Standard::Ntsc);
        audible += psx.bus.spu.out.iter().filter(|&&s| s != 0).count();
        psx.bus.spu.out.clear();
        if frame % 60 == 0 {
            let w = psx.bus.gpu.display_width();
            let h = psx.bus.gpu.display_height();
            let mut fb = vec![0u32; (w * h) as usize];
            psx.bus.gpu.framebuffer(&mut fb);
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            for p in &fb {
                hash ^= *p as u64;
                hash = hash.wrapping_mul(0x1000_0000_01b3);
            }
            hashes.push(hash);
        }
    }

    assert!(hashes.len() > 1, "no frames were rendered");
    assert!(hashes.last() != hashes.first(), "the game never advanced past the boot screen");
    assert!(audible > 0, "the SPU produced no audible samples");
    println!("Crash booted: hashes={hashes:x?} audible_i16={audible}");
}
