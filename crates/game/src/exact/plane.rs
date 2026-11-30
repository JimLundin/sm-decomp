//! The affine plane's register encoding.

use types::{Pair, plane::PlaneTransform};

use crate::state::video::{Registers, Scroll};

/// Set the matrix, drawing origin and BG1 scroll in the register mirrors.
pub const fn write(registers: &mut Registers, transform: PlaneTransform, origin: Pair<i16>) {
    let matrix = transform.matrix;
    registers.mode7.matrix = [matrix.a, matrix.b, matrix.c, matrix.d];
    registers.mode7.centre = [origin.x, origin.y];
    if let Some(layer) = registers.scroll.first_mut() {
        *layer = Scroll {
            x: transform.scroll.x.cast_unsigned(),
            y: transform.scroll.y.cast_unsigned(),
        };
    }
}
