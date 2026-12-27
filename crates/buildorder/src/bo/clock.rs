//! Game times as people write them.

use replay::build_order::{MS_PER_FRAME, frame_to_ms};

/// Reads a time written "m:ss" (seconds may have a fraction, "1:05.5"), or
/// "h:mm:ss", as a frame.
pub fn parse_clock(text: &str) -> Option<u32> {
    let mut secs = 0.0f64;
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.trim().is_empty()) {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        let v: f64 = p.trim().parse().ok().filter(|v: &f64| *v >= 0.0)?;
        // Only the seconds may have a fraction, and they stay under a minute.
        if i + 1 < parts.len() && (v.fract() != 0.0 || (i > 0 && v >= 60.0)) {
            return None;
        }
        if i + 1 == parts.len() && parts.len() > 1 && v >= 60.0 {
            return None;
        }
        secs = secs * 60.0 + v;
    }
    // The first frame whose clock reads the time written: 0:15 is frame 358 (15.036 s), not 357 (14.994 s),
    // which `clock` would show as 0:14.
    let frames = secs * 1000.0 / f64::from(MS_PER_FRAME);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number from 0, and a time too long stops at the last frame"
    )]
    let frame = (frames - 1e-9).ceil().max(0.0) as u32;
    Some(frame)
}

/// "m:ss" of a frame.
pub fn clock(frame: u32) -> String {
    let s = frame_to_ms(frame) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}
