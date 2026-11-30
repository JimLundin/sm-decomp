//! The flight picture as the PPU holds it at a settled cut.

use crate::replay::compare::Observation;
use game::state::video::{Layer, Registers};
use oracle_record::PpuRegisters;

/// The oracle decides when this comparison applies. A missing mode or layer on the played
/// side is itself a difference. Both sides are sampled after the NMI, including on lag cuts.
pub(super) fn observe(
    expected: &mut Vec<Observation>,
    actual: &mut Vec<Observation>,
    record: &PpuRegisters,
    committed: &Registers,
) {
    let native = crate::ppu::registers(record);
    expected.extend(selection(&native));
    actual.extend(selection(committed));
    if visible(&native) {
        expected.extend(affine(&native));
        actual.extend(affine(committed));
    }
}

fn visible(registers: &Registers) -> bool {
    registers.mode.is_mode7()
        && registers.main_screen.contains(Layer::Bg1)
        && !registers.forced_blank
        && registers.brightness.0 != 0
}

fn selection(registers: &Registers) -> [Observation; 6] {
    let [centre_x, centre_y] = registers.mode7.centre;
    let light = registers.brightness.0 | if registers.forced_blank { 0x80 } else { 0 };
    [
        Observation::quantity(
            "flight.displayed-plane.mode",
            i64::from(registers.mode.0 & 7),
        ),
        Observation::quantity(
            "flight.displayed-plane.main",
            registers.main_screen.bits.into(),
        ),
        Observation::quantity("flight.displayed-plane.light", light.into()),
        Observation::quantity("flight.displayed-plane.centre-x", centre_x.into()),
        Observation::quantity("flight.displayed-plane.centre-y", centre_y.into()),
        Observation::quantity(
            "flight.displayed-plane.select",
            registers.mode7.select.0.into(),
        ),
    ]
}

fn affine(registers: &Registers) -> [Observation; 6] {
    let [m7a, m7b, m7c, m7d] = registers.mode7.matrix;
    let [bg1, ..] = registers.scroll;
    [
        Observation::quantity("flight.displayed-plane.a", m7a.into()),
        Observation::quantity("flight.displayed-plane.b", m7b.into()),
        Observation::quantity("flight.displayed-plane.c", m7c.into()),
        Observation::quantity("flight.displayed-plane.d", m7d.into()),
        Observation::quantity("flight.displayed-plane.bg1-hofs", bg1.x.into()),
        Observation::quantity("flight.displayed-plane.bg1-vofs", bg1.y.into()),
    ]
}

#[cfg(test)]
mod tests;
