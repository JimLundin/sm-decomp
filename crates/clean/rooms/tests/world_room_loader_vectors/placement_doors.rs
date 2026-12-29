use actors::door::phase::{Phase, Quarter};
use actors::door::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorVariant,
    OpeningSound, Presentation, RidleyDraw, Solidity, Visibility,
};
use types::program::{Frames, Program, Step, StepIndex};

pub(crate) fn program() -> DoorProgram {
    let mut rows = Vec::new();
    let left = ordinary(&mut rows, DoorVariant::DoorLeft);
    let right = ordinary(&mut rows, DoorVariant::DoorRight);
    let shaft = shaft(&mut rows, left.entry);
    let ridley = ridley(&mut rows, right.closed);
    let wall_left = wall(&mut rows, DoorVariant::WallLeft);
    let wall_right = wall(&mut rows, DoorVariant::WallRight);
    DoorProgram::new(
        enum_map::EnumMap::from_fn(|variant| match variant {
            DoorVariant::DoorLeft => left.entry,
            DoorVariant::DoorRight => right.entry,
            DoorVariant::ShaftDoor => shaft,
            DoorVariant::RidleyDoor => ridley,
            DoorVariant::WallLeft => wall_left,
            DoorVariant::WallRight => wall_right,
        }),
        Program(rows),
    )
    .expect("the population fixture has admitted door entrances")
}

fn next_indices<const N: usize>(rows: &[Step<DoorFamily>]) -> [StepIndex; N] {
    let start = rows.len();
    core::array::from_fn(|index| StepIndex(start.strict_add(index)))
}

const QUARTERS: [Quarter; 4] = [
    Quarter::First,
    Quarter::Second,
    Quarter::Third,
    Quarter::Fourth,
];

struct OrdinaryDoorEntries {
    entry: StepIndex,
    closed: StepIndex,
}

fn ordinary(rows: &mut Vec<Step<DoorFamily>>, variant: DoorVariant) -> OrdinaryDoorEntries {
    let show = |phase| invisible(variant, phase, DoorHold::Poll(Frames::ONE));
    let [entry, _, closed, _, cue, _, _, _, _, open, _, closing, ..] = next_indices::<16>(rows);
    let [opening_1, opening_2, opening_3, opening_4] =
        QUARTERS.map(|quarter| sliding(variant, Phase::Opening(quarter)));
    let [closing_1, closing_2, closing_3, closing_4] =
        QUARTERS.map(|quarter| sliding(variant, Phase::Closing(quarter)));
    rows.extend([
        show(Phase::Starting),
        choice(DoorCondition::SamusNear, open, closed),
        show(Phase::Closed),
        choice(DoorCondition::SamusNear, cue, closed),
        Step::Signal(OpeningSound),
        opening_1,
        opening_2,
        opening_3,
        opening_4,
        show(Phase::Open),
        choice(DoorCondition::SamusNear, open, closing),
        closing_1,
        closing_2,
        closing_3,
        closing_4,
        Step::Goto(closed),
    ]);
    OrdinaryDoorEntries { entry, closed }
}

fn shaft(rows: &mut Vec<Step<DoorFamily>>, ordinary_left: StepIndex) -> StepIndex {
    let [entry, wall, _] = next_indices(rows);
    rows.extend([
        choice(DoorCondition::RidleyHasFled, wall, ordinary_left),
        fixed(DoorVariant::ShaftDoor, Phase::Wall),
        Step::Goto(wall),
    ]);
    entry
}

fn ridley(rows: &mut Vec<Step<DoorFamily>>, ordinary_closed: StepIndex) -> StepIndex {
    let variant = DoorVariant::RidleyDoor;
    let [slam_1, slam_2, slam_3, slam_4] = QUARTERS.map(|quarter| slamming(variant, quarter));
    let [entry, _, _, _, _, _, locked, _] = next_indices(rows);
    rows.extend([
        fixed(variant, Phase::Lingering),
        slam_1,
        slam_2,
        slam_3,
        slam_4,
        fixed(variant, Phase::Slammed),
        fixed(variant, Phase::Locked),
        choice(DoorCondition::RidleyDefeated, ordinary_closed, locked),
    ]);
    entry
}

fn wall(rows: &mut Vec<Step<DoorFamily>>, variant: DoorVariant) -> StepIndex {
    let [entry, standing, _, unseen, _] = next_indices(rows);
    rows.extend([
        choice(DoorCondition::Getaway, standing, unseen),
        fixed(variant, Phase::Standing),
        Step::Goto(entry),
        fixed(variant, Phase::Unseen),
        Step::Goto(entry),
    ]);
    entry
}

fn sliding(variant: DoorVariant, phase: Phase) -> Step<DoorFamily> {
    invisible(variant, phase, DoorHold::Slide(Frames::ONE))
}

fn slamming(variant: DoorVariant, quarter: Quarter) -> Step<DoorFamily> {
    invisible(
        variant,
        Phase::Slamming(quarter),
        DoorHold::Slam(Frames::ONE),
    )
}

fn fixed(variant: DoorVariant, phase: Phase) -> Step<DoorFamily> {
    invisible(variant, phase, DoorHold::Fixed(Frames::ONE))
}

fn invisible(variant: DoorVariant, phase: Phase, hold: DoorHold) -> Step<DoorFamily> {
    let ridley_draw = if matches!(phase, Phase::Slammed | Phase::Locked) {
        RidleyDraw::WithRidley
    } else {
        RidleyDraw::Separate
    };
    Step::Show {
        shows: DoorShow::new(
            variant,
            Presentation {
                phase,
                figure: None,
                visibility: Visibility::Hidden,
                solidity: Solidity::Passable,
            },
            ridley_draw,
        )
        .expect("an admissible presentation"),
        hold,
    }
}

const fn choice(when: DoorCondition, then: StepIndex, otherwise: StepIndex) -> Step<DoorFamily> {
    Step::Family(DoorChoice {
        when,
        then,
        otherwise,
    })
}
