use actors::door::phase::{Phase, Quarter};
use actors::door::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorSignal,
    DoorVariant, Presentation, RidleyDraw, Solidity, Visibility,
};
use types::program::{Frames, Program, Step, StepIndex};

pub(crate) fn program() -> DoorProgram {
    let left = ordinary(0, DoorVariant::DoorLeft);
    let right = ordinary(left.end(), DoorVariant::DoorRight);
    let shaft = shaft(right.end(), left.entries.entry);
    let ridley = ridley(shaft.end(), right.entries.closed);
    let wall_left = wall(ridley.end(), DoorVariant::WallLeft);
    let wall_right = wall(wall_left.end(), DoorVariant::WallRight);
    let entries = enum_map::EnumMap::from_fn(|variant| match variant {
        DoorVariant::DoorLeft => left.entries.entry,
        DoorVariant::DoorRight => right.entries.entry,
        DoorVariant::ShaftDoor => shaft.entries,
        DoorVariant::RidleyDoor => ridley.entries,
        DoorVariant::WallLeft => wall_left.entries,
        DoorVariant::WallRight => wall_right.entries,
    });
    let rows = left
        .steps
        .into_iter()
        .chain(right.steps)
        .chain(shaft.steps)
        .chain(ridley.steps)
        .chain(wall_left.steps)
        .chain(wall_right.steps)
        .collect();
    DoorProgram::new(entries, Program(rows))
        .expect("the population fixture has admitted door entrances")
}

struct Block<const N: usize, Entries> {
    start: usize,
    steps: [Step<DoorFamily>; N],
    entries: Entries,
}

impl<const N: usize, Entries> Block<N, Entries> {
    const fn end(&self) -> usize {
        self.start.strict_add(N)
    }
}

fn next_indices<const N: usize>(start: usize) -> [StepIndex; N] {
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

fn ordinary(start: usize, variant: DoorVariant) -> Block<16, OrdinaryDoorEntries> {
    let show = |phase| invisible(variant, phase, DoorHold::Poll(Frames::ONE));
    let [entry, _, closed, _, cue, _, _, _, _, open, _, closing, ..] = next_indices::<16>(start);
    let [opening_1, opening_2, opening_3, opening_4] =
        QUARTERS.map(|quarter| sliding(variant, Phase::Opening(quarter)));
    let [closing_1, closing_2, closing_3, closing_4] =
        QUARTERS.map(|quarter| sliding(variant, Phase::Closing(quarter)));
    let steps = [
        show(Phase::Starting),
        choice(DoorCondition::SamusNear, open, closed),
        show(Phase::Closed),
        choice(DoorCondition::SamusNear, cue, closed),
        Step::Signal(DoorSignal::OpeningSound),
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
    ];
    Block {
        start,
        steps,
        entries: OrdinaryDoorEntries { entry, closed },
    }
}

fn shaft(start: usize, ordinary_left: StepIndex) -> Block<3, StepIndex> {
    let [entry, wall, _] = next_indices(start);
    Block {
        start,
        steps: [
            choice(DoorCondition::RidleyHasFled, wall, ordinary_left),
            fixed(DoorVariant::ShaftDoor, Phase::Wall),
            Step::Goto(wall),
        ],
        entries: entry,
    }
}

fn ridley(start: usize, ordinary_closed: StepIndex) -> Block<8, StepIndex> {
    let variant = DoorVariant::RidleyDoor;
    let [slam_1, slam_2, slam_3, slam_4] = QUARTERS.map(|quarter| slamming(variant, quarter));
    let [entry, _, _, _, _, _, locked, _] = next_indices(start);
    Block {
        start,
        steps: [
            fixed(variant, Phase::Lingering),
            slam_1,
            slam_2,
            slam_3,
            slam_4,
            fixed(variant, Phase::Slammed),
            fixed(variant, Phase::Locked),
            choice(DoorCondition::RidleyDefeated, ordinary_closed, locked),
        ],
        entries: entry,
    }
}

fn wall(start: usize, variant: DoorVariant) -> Block<5, StepIndex> {
    let [entry, standing, _, unseen, _] = next_indices(start);
    Block {
        start,
        steps: [
            choice(DoorCondition::Getaway, standing, unseen),
            fixed(variant, Phase::Standing),
            Step::Goto(entry),
            fixed(variant, Phase::Unseen),
            Step::Goto(entry),
        ],
        entries: entry,
    }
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
