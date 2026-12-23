use render::plane::PlaneTransform;
use types::Pair;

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

impl PlaneRegisters {
    pub(super) const fn in_registers(&self, registers: Registers) -> Registers {
        let [_, second, third, fourth] = registers.scroll;
        Registers {
            mode7: self.mode7,
            scroll: [self.scroll, second, third, fourth],
            ..registers
        }
    }
}

pub const fn write(registers: &mut Registers, transform: PlaneTransform, origin: Pair<i16>) {
    *registers = prepare(transform, origin, registers.mode7.select).in_registers(*registers);
}

pub(crate) const fn room_affine(video: &mut Video, prepared: Mode7, displayed: Mode7) {
    video.batch.registers.mode7.apply_affine(prepared);
    video.committed.mode7.apply_affine(displayed);
}

#[cfg(test)]
mod tests;

impl Mode7 {
    const fn apply_affine(&mut self, update: Self) {
        self.matrix = update.matrix;
        self.centre = update.centre;
    }
}
