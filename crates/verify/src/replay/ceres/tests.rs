use super::{Slot, expected};
use crate::replay::compare::Observation;
use crate::replay::tests::FixtureWram;
use actors::door::{RidleyDraw, Solidity, Visibility};

fn captured_door() -> FixtureWram {
    FixtureWram::blank()
        .word(0x0F78, 0xE23F)
        .word(0x0F92, 0xF57C)
        .word(0x0F94, 2)
        .word(0x0F8E, 0xFAA7)
        .word(0x0F86, 0x8500)
}

#[test]
fn expected_flags_and_figure_are_observed_independently_of_phase()
-> Result<(), crate::replay::result::Outcome> {
    let wram = captured_door()
        .word(0x0F8E, 0xFA13)
        .word(0x0F86, 0x8000)
        .word(0x0FAA, 1)
        .bytes();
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
