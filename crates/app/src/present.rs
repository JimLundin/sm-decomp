//! The composed picture as the window's pixels: each dot BGRX, at its line's brightness, twice
//! across and twice down.

use data::video::NORMAL_LINES;
use runtime::compose::Picture;

/// Pixels per dot, across and down.
const SCALE: usize = 2;
/// The window's width in pixels.
pub const WIDTH: usize = runtime::compose::WIDTH * SCALE;
/// The window's height in pixels: the lines a frame without overscan shows.
pub const HEIGHT: usize = NORMAL_LINES * SCALE;
/// Bytes per pixel.
pub const BYTES: usize = 4;

/// `picture`'s first lines as the window's BGRX pixels, into `out`.
pub fn pixels(picture: &Picture, out: &mut Vec<u8>) {
    out.clear();
    let lines = picture
        .dots
        .as_chunks::<{ runtime::compose::WIDTH }>()
        .0
        .iter()
        .zip(&picture.brightness)
        .zip(&picture.forced_blank)
        .take(NORMAL_LINES);
    for ((dots, &brightness), &blank) in lines {
        let level = if blank { 0 } else { u32::from(brightness) };
        let row: Vec<u8> = dots
            .iter()
            .flat_map(|&dot| [pixel(dot, level); SCALE])
            .flatten()
            .collect();
        for _ in 0..SCALE {
            out.extend_from_slice(&row);
        }
    }
}

/// A BGR555 colour at brightness `level` of 15.
fn pixel(colour: u16, level: u32) -> [u8; BYTES] {
    let channel = |shift: u16| {
        let five = u32::from((colour >> shift) & 31);
        let eight = (five << 3) | (five >> 2);
        u8::try_from(eight.saturating_mul(level) / 15).unwrap_or(u8::MAX)
    };
    [channel(10), channel(5), channel(0), 0]
}

#[cfg(test)]
mod tests {
    use super::{BYTES, HEIGHT, WIDTH, pixels};
    use runtime::compose::Picture;

    #[test]
    fn a_dot_fills_two_by_two_pixels_at_its_lines_brightness() {
        let mut picture = Picture::default();
        if let Some(dot) = picture.dots.get_mut(1) {
            *dot = 0x7c1f;
        }
        picture.brightness = [15; data::video::MAX_LINES];
        if let Some(blank) = picture.forced_blank.get_mut(1) {
            *blank = true;
        }
        let mut out = Vec::new();
        pixels(&picture, &mut out);
        assert_eq!(out.len(), WIDTH * HEIGHT * BYTES);
        let at = |x: usize, y: usize| out.get((y * WIDTH + x) * BYTES..(y * WIDTH + x + 1) * BYTES);
        assert_eq!(at(2, 0), Some(&[255, 0, 255, 0][..]));
        assert_eq!(at(3, 1), Some(&[255, 0, 255, 0][..]));
        assert_eq!(at(0, 0), Some(&[0, 0, 0, 0][..]));
        assert_eq!(at(2, 2), Some(&[0, 0, 0, 0][..]));
    }
}
