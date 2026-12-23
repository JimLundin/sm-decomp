use actors::door::phase::{Phase, Quarter};
use actors::door::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorVariant,
    OpeningSound, Presentation, RidleyDraw, Solidity, Visibility,
};
use enum_map::enum_map;
use types::program::{Frames, Program, Step, StepIndex};

type Row = Step<DoorFamily>;

pub(crate) fn program() -> DoorProgram {
    let mut rows = Vec::new();
    let left = ordinary(&mut rows, DoorVariant::DoorLeft);
    let right = ordinary(&mut rows, DoorVariant::DoorRight);
    let shaft = shaft(&mut rows, left.entry);
    let ridley = ridley(&mut rows, right.closed);
    let wall_left = wall(&mut rows, DoorVariant::WallLeft);
    let wall_right = wall(&mut rows, DoorVariant::WallRight);
    DoorProgram::new(
        enum_map! {
            DoorVariant::DoorLeft => left.entry,
            DoorVariant::DoorRight => right.entry,
            DoorVariant::ShaftDoor => shaft,
            DoorVariant::RidleyDoor => ridley,
            DoorVariant::WallLeft => wall_left,
            DoorVariant::WallRight => wall_right,
        },
        Program(rows),
    )
    .expect("the population fixture has admitted door entrances")
}

fn append<const N: usize>(
    rows: &mut Vec<Row>,
    part: impl FnOnce([StepIndex; N]) -> [Row; N],
) -> [StepIndex; N] {
    let start = rows.len();
    let indices = core::array::from_fn(|index| StepIndex(start.strict_add(index)));
    rows.extend(part(indices));
    indices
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

fn ordinary(rows: &mut Vec<Row>, variant: DoorVariant) -> OrdinaryDoorEntries {
    let show = |phase| invisible(variant, phase, DoorHold::Poll(Frames::ONE));
    let slide = |phase| invisible(variant, phase, DoorHold::Slide(Frames::ONE));
    let [entry, _, closed, ..] = append::<16>(
        rows,
        |[_, _, closed, _, cue, _, _, _, _, open, _, closing, ..]| {
            let [opening_1, opening_2, opening_3, opening_4] =
                QUARTERS.map(|quarter| slide(Phase::Opening(quarter)));
            let [closing_1, closing_2, closing_3, closing_4] =
                QUARTERS.map(|quarter| slide(Phase::Closing(quarter)));
            [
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
            ]
        },
    );
    OrdinaryDoorEntries { entry, closed }
}

fn shaft(rows: &mut Vec<Row>, ordinary_left: StepIndex) -> StepIndex {
    let [entry, ..] = append(rows, |[_, wall, _]| {
        [
            choice(DoorCondition::RidleyHasFled, wall, ordinary_left),
            fixed(DoorVariant::ShaftDoor, Phase::Wall),
            Step::Goto(wall),
        ]
    });
    entry
}

fn ridley(rows: &mut Vec<Row>, ordinary_closed: StepIndex) -> StepIndex {
    let variant = DoorVariant::RidleyDoor;
    let [slam_1, slam_2, slam_3, slam_4] = QUARTERS.map(|quarter| {
        invisible(
            variant,
            Phase::Slamming(quarter),
            DoorHold::Slam(Frames::ONE),
        )
    });
    let [entry, ..] = append(rows, |[_, _, _, _, _, _, locked, _]| {
        [
            fixed(variant, Phase::Lingering),
            slam_1,
            slam_2,
            slam_3,
            slam_4,
            fixed(variant, Phase::Slammed),
            fixed(variant, Phase::Locked),
            choice(DoorCondition::RidleyDefeated, ordinary_closed, locked),
        ]
    });
    entry
}

fn wall(rows: &mut Vec<Row>, variant: DoorVariant) -> StepIndex {
    let [entry, ..] = append(rows, |[entry, standing, _, unseen, _]| {
        [
            choice(DoorCondition::Getaway, standing, unseen),
            fixed(variant, Phase::Standing),
            Step::Goto(entry),
            fixed(variant, Phase::Unseen),
            Step::Goto(entry),
        ]
    });
    entry
}

fn fixed(variant: DoorVariant, phase: Phase) -> Row {
    invisible(variant, phase, DoorHold::Fixed(Frames::ONE))
}

fn invisible(variant: DoorVariant, phase: Phase, hold: DoorHold) -> Row {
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

const fn choice(when: DoorCondition, then: StepIndex, otherwise: StepIndex) -> Row {
    Step::Family(DoorChoice {
        when,
        then,
        otherwise,
    })
}
