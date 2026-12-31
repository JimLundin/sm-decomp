use render::plane::PlaneTransform;
use types::Pair;
use types::ceres_shaft::ShaftView;

use crate::state::video::{Mode7, Mode7Select, Registers, Scroll, Video};

pub(super) struct PlaneRegisters {
    pub(super) mode7: Mode7,
    pub(super) scroll: Scroll,
}

pub(super) const fn prepare(
    transform: PlaneTransform,
    origin: Pair<i16>,
    select: Mode7Select,
) -> PlaneRegisters {
    let matrix = transform.matrix;
    PlaneRegisters {
        mode7: Mode7 {
            matrix: [matrix.a, matrix.b, matrix.c, matrix.d],
            centre: [origin.x, origin.y],
            select,
        },
        scroll: Scroll {
            x: transform.scroll.x.cast_unsigned(),
            y: transform.scroll.y.cast_unsigned(),
        },
    }
}

impl Registers {
    pub(super) const fn show_plane(&mut self, plane: &PlaneRegisters) {
        let [_, second, third, fourth] = self.scroll;
        self.mode7 = plane.mode7;
        self.scroll = [plane.scroll, second, third, fourth];
    }
}

pub const fn write(registers: &mut Registers, transform: PlaneTransform, origin: Pair<i16>) {
    let plane = prepare(transform, origin, registers.mode7.select);
    registers.show_plane(&plane);
}

pub(crate) const fn room_affine(video: &mut Video, prepared: ShaftView, displayed: ShaftView) {
    video.batch.registers.mode7.apply_affine(prepared);
    video.committed.mode7.apply_affine(displayed);
}

#[cfg(test)]
mod tests;

impl Mode7 {
    const fn apply_affine(&mut self, update: ShaftView) {
        self.matrix = update.matrix;
        self.centre = [
            update.pivot.x.0.cast_signed(),
            update.pivot.y.0.cast_signed(),
        ];
    }
}
