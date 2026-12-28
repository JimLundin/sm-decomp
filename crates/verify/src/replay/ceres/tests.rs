use super::{Slot, expected};
use crate::replay::compare::Observation;
use crate::replay::tests::write_word;
use actors::door::{RidleyDraw, Solidity, Visibility};

fn captured_door() -> Vec<u8> {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    write_word(&mut wram, 0x0F78, 0xE23F);
    write_word(&mut wram, 0x0F92, 0xF57C);
    write_word(&mut wram, 0x0F94, 2);
    write_word(&mut wram, 0x0F8E, 0xFAA7);
    write_word(&mut wram, 0x0F86, 0x8500);
    wram
}

#[test]
fn expected_flags_and_figure_are_observed_independently_of_phase()
-> Result<(), crate::replay::result::Outcome> {
    let mut wram = captured_door();
    write_word(&mut wram, 0x0F8E, 0xFA13);
    write_word(&mut wram, 0x0F86, 0x8000);
    write_word(&mut wram, 0x0FAA, 1);
    let observed = expected(&wram, Slot::try_from(0).unwrap()).unwrap();
    let closed = super::Figure {
        facing: types::Side::Right,
        look: super::FigureLook::Closed,
    };
    for wanted in [
        Observation::encoded("ceres.figure", &Some(closed))?,
        Observation::encoded("ceres.shown", &Visibility::Shown)?,
        Observation::encoded("ceres.solid", &Solidity::Solid)?,
        Observation::encoded("ceres.drawn-with-ridley", &RidleyDraw::WithRidley)?,
    ] {
        assert_ne!(
            observed.iter().position(|row| row == &wanted),
            None,
            "{wanted:?} must be observed"
        );
    }
    Ok(())
}
