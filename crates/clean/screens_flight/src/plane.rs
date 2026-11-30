use std::f64::consts::TAU;

use types::flight::{Angle, Plane, Zoom};

const QUARTER_TURN: u8 = 64;
const HALF_TURN: u8 = 128;
const WHOLE_TURN: u16 = 256;
const UNIT: i16 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneTransform {
    pub a: i16,
    pub b: i16,
    pub c: i16,
    pub d: i16,
}

#[must_use]
pub fn transform(plane: &Plane) -> PlaneTransform {
    let cosine = scaled(
        sine(Angle(plane.angle.0.wrapping_add(QUARTER_TURN))),
        plane.zoom,
    );
    let sine = scaled(sine(plane.angle), plane.zoom);
    PlaneTransform {
        a: cosine,
        b: sine,
        c: sine.saturating_neg(),
        d: cosine,
    }
}

fn scaled(trig: i16, zoom: Zoom) -> i16 {
    let product = i32::from(trig).wrapping_mul(i32::from(zoom.get()));
    let value = product.div_euclid(i32::from(UNIT));
    i16::try_from(value).unwrap_or(if value < 0 { i16::MIN } else { i16::MAX })
}

fn sine(angle: Angle) -> i16 {
    let within_half = angle.0 % HALF_TURN;
    let size = quarter_sine(within_half.min(HALF_TURN.wrapping_sub(within_half)));
    if angle.0 < HALF_TURN {
        size
    } else {
        size.saturating_neg()
    }
}

fn quarter_sine(angle: u8) -> i16 {
    let exact = f64::from(UNIT) * (TAU * f64::from(angle) / f64::from(WHOLE_TURN)).sin();
    (0..=UNIT)
        .rev()
        .find(|&whole| f64::from(whole) <= exact)
        .unwrap_or(0)
}
