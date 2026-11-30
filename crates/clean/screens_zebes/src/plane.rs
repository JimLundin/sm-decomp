use types::zebes::{PixelPoint, PlaneAngle, PlanePose};

const QUARTER_TURN: u8 = 64;
const HALF_TURN: u8 = 128;
const UNIT: i32 = 256;

const QUARTER_SINE: [i32; 65] = [
    0, 6, 12, 18, 25, 31, 37, 43, 49, 56, 62, 68, 74, 80, 86, 92, 97, 103, 109, 115, 120, 126, 131,
    136, 142, 147, 152, 157, 162, 167, 171, 176, 181, 185, 189, 193, 197, 201, 205, 209, 212, 216,
    219, 222, 225, 228, 231, 234, 236, 238, 241, 243, 244, 246, 248, 249, 251, 252, 253, 254, 254,
    255, 255, 255, 256,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneMatrix {
    pub a: i32,
    pub b: i32,
    pub c: i32,
    pub d: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneTransform {
    pub matrix: PlaneMatrix,
    pub scroll: PixelPoint,
    pub origin: PixelPoint,
}

fn sine(angle: PlaneAngle) -> i32 {
    let within_half = angle.0.rem_euclid(HALF_TURN);
    let index = if within_half <= QUARTER_TURN {
        within_half
    } else {
        HALF_TURN.wrapping_sub(within_half)
    };
    let size = QUARTER_SINE.get(usize::from(index)).copied().unwrap_or(0);
    if angle.0 < HALF_TURN {
        size
    } else {
        size.wrapping_neg()
    }
}

fn cosine(angle: PlaneAngle) -> i32 {
    sine(PlaneAngle(angle.0.wrapping_add(QUARTER_TURN)))
}

fn scaled(pose: PlanePose, ratio: i32) -> i32 {
    i32::from(pose.zoom.0)
        .wrapping_mul(ratio)
        .wrapping_div_euclid(UNIT)
}

#[must_use]
pub fn transform(pose: PlanePose, origin: PixelPoint) -> PlaneTransform {
    let along = scaled(pose, cosine(pose.angle));
    let across = scaled(pose, sine(pose.angle));
    PlaneTransform {
        matrix: PlaneMatrix {
            a: along,
            b: across,
            c: across.wrapping_neg(),
            d: along,
        },
        scroll: PixelPoint {
            x: pose.scroll.x.pixel,
            y: pose.scroll.y.pixel,
        },
        origin,
    }
}

#[cfg(test)]
mod tests;
