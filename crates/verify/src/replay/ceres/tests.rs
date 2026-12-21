use super::{Slot, expected};
use crate::replay::compare::Observation;
use actors::door::{RidleyDraw, Solidity, Visibility};

fn write(wram: &mut [u8], at: usize, value: u16) {
    wram[at..at.saturating_add(2)].copy_from_slice(&value.to_le_bytes());
}

fn captured_door() -> Vec<u8> {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    for (at, value) in [
        (0x0F78, 0xE23F),
        (0x0F92, 0xF57C),
        (0x0F94, 2),
        (0x0F8E, 0xFAA7),
        (0x0F86, 0x8500),
    ] {
        write(&mut wram, at, value);
    }
    wram
}

#[test]
fn expected_flags_and_figure_are_observed_independently_of_phase()
-> Result<(), crate::replay::result::Outcome> {
    let mut wram = captured_door();
    write(&mut wram, 0x0F8E, 0xFA13);
    write(&mut wram, 0x0F86, 0x8000);
    write(&mut wram, 0x0FAA, 1);
    let observed = expected(&wram, Slot::try_from(0).unwrap()).unwrap();
    let closed = super::Figure {
        facing: types::Side::Right,
        look: super::FigureLook::Closed,
    };
    assert!(observed.contains(&Observation::encoded("ceres.figure", &Some(closed))?));
    assert!(observed.contains(&Observation::encoded("ceres.shown", &Visibility::Shown)?));
    assert!(observed.contains(&Observation::encoded("ceres.solid", &Solidity::Solid)?));
    assert!(observed.contains(&Observation::encoded(
        "ceres.drawn-with-ridley",
        &RidleyDraw::WithRidley,
    )?));
    Ok(())
}
