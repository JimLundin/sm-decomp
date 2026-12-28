use core::num;

use serde::{Deserialize, Serialize};

use types::{Fixed, Pair, ZERO, bounded::Bounded, bounded_quantity};

const QUARTER_TURN: i8 = 64;
const HALF_TURN: u8 = 128;
const RATIO_ONE: u16 = 256;
const MAX_ZOOM: u16 = 32_767;

const QUARTER_SINE: [i16; 65] = [
    0, 6, 12, 18, 25, 31, 37, 43, 49, 56, 62, 68, 74, 80, 86, 92, 97, 103, 109, 115, 120, 126, 131,
    136, 142, 147, 152, 157, 162, 167, 171, 176, 181, 185, 189, 193, 197, 201, 205, 209, 212, 216,
    219, 222, 225, 228, 231, 234, 236, 238, 241, 243, 244, 246, 248, 249, 251, 252, 253, 254, 254,
    255, 255, 255, 256,
];

const PHASE_COUNT: usize = 1 << u8::BITS;
const SINE: [i16; PHASE_COUNT] = {
    let mut coefficients = [0; PHASE_COUNT];
    let mut remaining: &mut [i16] = &mut coefficients;
    let mut phase = 0_u8;
    while let [next, rest @ ..] = remaining {
        *next = PlaneAngle(phase).reflected_sine();
        remaining = rest;
        phase = phase.saturating_add(1);
    }
    coefficients
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaneAngle(pub u8);

impl PlaneAngle {
    pub const SQUARE: Self = Self(0);

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn turned(self, by: i8) -> Self {
        Self(self.0.wrapping_add_signed(by))
    }

    #[must_use]
    pub const fn sine(self) -> i16 {
        match SINE.split_at_checked(types::bounded::byte_index(self.0)) {
            Some((_, &[coefficient, ..])) => coefficient,
            Some(_) | None => 0,
        }
    }

    const fn reflected_sine(self) -> i16 {
        let within_half = self.0 % HALF_TURN;
        let quarter = QUARTER_TURN.cast_unsigned();
        let step = if within_half <= quarter {
            within_half
        } else {
            HALF_TURN.strict_sub(within_half)
        };
        let size = match QUARTER_SINE.split_at_checked(types::bounded::byte_index(step)) {
            Some((_, &[first, ..])) => first,
            Some((_, [])) | None => 0,
        };
        if self.0 < HALF_TURN {
            size
        } else {
            size.strict_neg()
        }
    }

    #[must_use]
    pub const fn cosine(self) -> i16 {
        self.turned(QUARTER_TURN).sine()
    }
}

bounded_quantity! {
    pub struct PlaneZoom(Bounded<u16, 0, MAX_ZOOM>) as u16;
}

impl PlaneZoom {
    pub const NONE: Self = Self(Bounded::LOWEST);
    pub const AT_SIZE: Self = Self(Bounded::constant::<RATIO_ONE>());

    #[must_use]
    pub const fn held(number: u16) -> Self {
        match Self::new(number) {
            Some(zoom) => zoom,
            None => Self(Bounded::HIGHEST),
        }
    }

    #[must_use]
    pub const fn shifted(self, by: i16) -> Self {
        Self::held(self.get().saturating_add_signed(by))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanePose {
    pub angle: PlaneAngle,
    pub zoom: PlaneZoom,
    pub scroll: Pair<Fixed>,
}

impl PlanePose {
    pub const CLEARED: Self = Self {
        angle: PlaneAngle::SQUARE,
        zoom: PlaneZoom::NONE,
        scroll: Pair { x: ZERO, y: ZERO },
    };

    #[must_use]
    pub const fn at(angle: PlaneAngle, zoom: PlaneZoom, pixels: Pair<i16>) -> Self {
        Self {
            angle,
            zoom,
            scroll: Pair {
                x: fixed_at(pixels.x),
                y: fixed_at(pixels.y),
            },
        }
    }

    #[must_use]
    pub const fn whole_pixels(self) -> Pair<i16> {
        Pair {
            x: whole_pixel(self.scroll.x),
            y: whole_pixel(self.scroll.y),
        }
    }
}

#[must_use]
pub const fn fixed_at(pixel: i16) -> Fixed {
    let [high, low] = pixel.to_be_bytes();
    num::Wrapping(u32::from_be_bytes([high, low, 0, 0]))
}

#[must_use]
pub const fn whole_pixel(num::Wrapping(bits): Fixed) -> i16 {
    let [high, low, ..] = bits.to_be_bytes();
    i16::from_be_bytes([high, low])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneMatrix {
    pub a: i16,
    pub b: i16,
    pub c: i16,
    pub d: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneTransform {
    pub matrix: PlaneMatrix,
    pub scroll: Pair<i16>,
}

#[must_use]
pub const fn transform(pose: PlanePose) -> PlaneTransform {
    let along = scaled(pose.angle.cosine(), pose.zoom);
    let across = scaled(pose.angle.sine(), pose.zoom);
    PlaneTransform {
        matrix: PlaneMatrix {
            a: along,
            b: across,
            c: across.wrapping_neg(),
            d: along,
        },
        scroll: pose.whole_pixels(),
    }
}

const fn scaled(ratio: i16, zoom: PlaneZoom) -> i16 {
    let coefficient = widened(ratio)
        .strict_mul(widened(zoom.get().cast_signed()))
        .div_euclid(widened(RATIO_ONE.cast_signed()));
    let [.., high, low] = coefficient.to_be_bytes();
    i16::from_be_bytes([high, low])
}

const fn widened(value: i16) -> i32 {
    let [high, low] = value.to_be_bytes();
    let sign = if value < 0 { u8::MAX } else { 0 };
    i32::from_be_bytes([sign, sign, high, low])
}

#[cfg(test)]
mod tests;
