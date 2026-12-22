use render::plane::PlaneTransform;
use types::Pair;

use crate::state::video::{Mode7, Registers, Scroll, Video};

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

pub(crate) const fn room_affine(video: &mut Video, prepared: Mode7, displayed: Mode7) {
    video.batch.registers.mode7.matrix = prepared.matrix;
    video.batch.registers.mode7.centre = prepared.centre;
    video.committed.mode7.matrix = displayed.matrix;
    video.committed.mode7.centre = displayed.centre;
}

#[cfg(test)]
mod tests;
