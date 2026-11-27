//! Shared logic for the Crash Bandicoot browser port.
//!
//! The disc is *checked*, never included: we hash the BIN/CUE image the player
//! selects and compare it to the published SHA-256 of Crash Bandicoot (USA).
//! No game data is compiled into this project.

use std::fmt;

use sha2::{Digest, Sha256};

/// Exact size of `Crash Bandicoot (USA).bin`.
pub const CRASH_SIZE: usize = 632_083_536;

/// SHA-256 of the genuine North-American disc image.
pub const CRASH_SHA256: &str =
    "35d4b837108adc4c5313a45c0f203aa76bc0911873204e908512187379eb98ec";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscError {
    BadSize(usize),
    BadHash { expected: String, actual: String },
}

impl fmt::Display for DiscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSize(n) => write!(
                f,
                "disc image is {n} bytes; expected the 632,083,536-byte Crash Bandicoot (USA) image"
            ),
            Self::BadHash { expected, actual } => write!(
                f,
                "disc checksum mismatch (got {actual}, expected {expected}); \
                 supply an unmodified copy of the game you own"
            ),
        }
    }
}

impl std::error::Error for DiscError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscInfo {
    pub sha256: String,
    pub size: usize,
}

/// Validate a player-supplied disc image. The bytes stay with the caller.
pub fn validate_disc(bytes: &[u8]) -> Result<DiscInfo, DiscError> {
    if bytes.len() != CRASH_SIZE {
        return Err(DiscError::BadSize(bytes.len()));
    }
    let actual = hex(&Sha256::digest(bytes));
    if actual != CRASH_SHA256 {
        return Err(DiscError::BadHash {
            expected: CRASH_SHA256.to_string(),
            actual,
        });
    }
    Ok(DiscInfo { sha256: actual, size: bytes.len() })
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 15) as usize] as char);
    }
    s
}

/// Minimal cue sheet for a single MODE2/2352 image, used when the player only
/// selects the `.bin` file.
pub fn cue_for(file_name: &str) -> String {
    format!(
        "FILE \"{file_name}\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n"
    )
}

// ---------------------------------------------------------------------------
// Widescreen geometry
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectMode {
    Native,
    FourThree,
    SixteenNine,
    SixteenTen,
    TwentyOneNine,
    Stretch,
}

impl AspectMode {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" | "3:2" | "ps1" => Some(Self::Native),
            "4:3" => Some(Self::FourThree),
            "16:9" | "sixteennine" => Some(Self::SixteenNine),
            "16:10" => Some(Self::SixteenTen),
            "21:9" | "ultrawide" => Some(Self::TwentyOneNine),
            "stretch" | "fill" => Some(Self::Stretch),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::FourThree => "4:3",
            Self::SixteenNine => "16:9",
            Self::SixteenTen => "16:10",
            Self::TwentyOneNine => "21:9",
            Self::Stretch => "stretch",
        }
    }

    pub fn ratio(self) -> f32 {
        match self {
            Self::Native | Self::FourThree => 4.0 / 3.0,
            Self::SixteenNine => 16.0 / 9.0,
            Self::SixteenTen => 16.0 / 10.0,
            Self::TwentyOneNine => 21.0 / 9.0,
            Self::Stretch => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Fit a source image of `src_w x src_h` into a canvas at `mode`.
pub fn fit_viewport(
    canvas_w: u32,
    canvas_h: u32,
    src_w: u32,
    src_h: u32,
    mode: AspectMode,
    integer_scale: bool,
) -> Viewport {
    if canvas_w == 0 || canvas_h == 0 || src_w == 0 || src_h == 0 {
        return Viewport { x: 0, y: 0, width: 0, height: 0 };
    }
    if mode == AspectMode::Stretch {
        return Viewport { x: 0, y: 0, width: canvas_w, height: canvas_h };
    }

    let target = mode.ratio();
    let (area_w, area_h) = if canvas_w as f32 / canvas_h as f32 > target {
        let h = canvas_h;
        ((h as f32 * target).round() as u32, h)
    } else {
        let w = canvas_w;
        (w, (w as f32 / target).round() as u32)
    };
    let area_x = (canvas_w - area_w.min(canvas_w)) / 2;
    let area_y = (canvas_h - area_h.min(canvas_h)) / 2;

    let mut scale = (area_w as f32 / src_w as f32).min(area_h as f32 / src_h as f32);
    if integer_scale && scale >= 1.0 {
        scale = scale.floor().max(1.0);
    }
    let w = (src_w as f32 * scale).round() as u32;
    let h = (src_h as f32 * scale).round() as u32;

    Viewport {
        x: area_x + area_w.saturating_sub(w) / 2,
        y: area_y + area_h.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

// ---------------------------------------------------------------------------
// Pad: bit *indices*, matching RustStation's psx_core::sio::button constants.
// ---------------------------------------------------------------------------

pub mod pad {
    pub const SELECT: u16 = 0;
    pub const L3: u16 = 1;
    pub const R3: u16 = 2;
    pub const START: u16 = 3;
    pub const UP: u16 = 4;
    pub const RIGHT: u16 = 5;
    pub const DOWN: u16 = 6;
    pub const LEFT: u16 = 7;
    pub const L2: u16 = 8;
    pub const R2: u16 = 9;
    pub const L1: u16 = 10;
    pub const R1: u16 = 11;
    pub const TRIANGLE: u16 = 12;
    pub const CIRCLE: u16 = 13;
    pub const CROSS: u16 = 14;
    pub const SQUARE: u16 = 15;

    /// Translate a UI/keyboard name into an active-low pad mask contribution.
    pub fn bit(name: &str) -> Option<u16> {
        let index = match name.trim().to_ascii_lowercase().as_str() {
            "select" => SELECT,
            "start" | "enter" => START,
            "up" | "arrowup" => UP,
            "right" | "arrowright" => RIGHT,
            "down" | "arrowdown" => DOWN,
            "left" | "arrowleft" => LEFT,
            "l1" => L1,
            "r1" => R1,
            "l2" => L2,
            "r2" => R2,
            "triangle" | "t" => TRIANGLE,
            "circle" | "o" | "x" => CIRCLE,
            "cross" | "c" | "z" => CROSS,
            "square" | "s" => SQUARE,
            _ => return None,
        };
        Some(1u16 << index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_disc_data() {
        assert!(matches!(validate_disc(&[0u8; 16]), Err(DiscError::BadSize(16))));
        let mut fake = vec![0u8; CRASH_SIZE];
        assert!(matches!(validate_disc(&fake), Err(DiscError::BadHash { .. })));
        fake[1000] = 1;
        assert!(validate_disc(&fake).is_err());
    }

    #[test]
    fn validates_the_real_disc_when_supplied() {
        let Ok(path) = std::env::var("CRASH_DISC") else { return };
        let Ok(bytes) = std::fs::read(path) else { return };
        let info = validate_disc(&bytes).expect("genuine Crash disc must validate");
        assert_eq!(info.sha256, CRASH_SHA256);
        let mut corrupt = bytes;
        corrupt[1_000_000] ^= 0xFF;
        assert!(matches!(validate_disc(&corrupt), Err(DiscError::BadHash { .. })));
    }

    #[test]
    fn cue_is_generated() {
        assert!(cue_for("disc.bin").contains("TRACK 01 MODE2/2352"));
    }

    #[test]
    fn widescreen_fits_4_3_source() {
        let v = fit_viewport(1920, 1080, 320, 240, AspectMode::SixteenNine, false);
        assert_eq!(v, Viewport { x: 240, y: 0, width: 1440, height: 1080 });
        let v = fit_viewport(800, 600, 320, 240, AspectMode::Native, true);
        assert_eq!(v, Viewport { x: 80, y: 60, width: 640, height: 480 });
        let v = fit_viewport(800, 600, 320, 240, AspectMode::Stretch, false);
        assert_eq!(v, Viewport { x: 0, y: 0, width: 800, height: 600 });
    }

    #[test]
    fn pad_names_map_to_ruststation_indices() {
        assert_eq!(pad::bit("cross"), Some(1 << pad::CROSS));
        assert_eq!(pad::bit("Enter"), Some(1 << pad::START));
        assert_eq!(pad::bit("bogus"), None);
    }
}
