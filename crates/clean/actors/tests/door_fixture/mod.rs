use actors::door::figure::{Figure, FigureLook};
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorSignal,
    DoorVariant, Presentation, RidleyDraw, Solidity, Visibility,
};
use enum_map::EnumMap;
use types::Side;
use types::program::{Frames, Program, Step, StepIndex};

pub(crate) fn reference() -> DoorProgram {
    reference_rows()
        .admit()
        .expect("the reference door program is valid")
}

pub(crate) struct FixtureRows {
    pub entries: EnumMap<DoorVariant, StepIndex>,
    pub rows: Program<DoorFamily>,
}

impl FixtureRows {
    pub(crate) fn admit(self) -> Option<DoorProgram> {
        DoorProgram::new(self.entries, self.rows)
    }
}

pub(crate) fn reference_rows() -> FixtureRows {
    let left = ordinary(0, DoorVariant::DoorLeft);
    let right = ordinary(left.end(), DoorVariant::DoorRight);
    let shaft = shaft(right.end(), left.entries.starting);
    let ridley = ridley(shaft.end(), right.entries.closed);
    let wall_left = wall(ridley.end(), DoorVariant::WallLeft);
    let wall_right = wall(wall_left.end(), DoorVariant::WallRight);
    let gotos = gotos(
        wall_right.end(),
        [
            left.entries.starting,
            right.entries.starting,
            ridley.entries,
        ],
    );
    let [left_goto, right_goto, ridley_goto] = gotos.entries;
    let entries = EnumMap::from_array([
        left_goto,
        right_goto,
        shaft.entries,
        ridley_goto,
        wall_left.entries,
        wall_right.entries,
    ]);
    let rows = left
        .steps
        .into_iter()
        .chain(right.steps)
        .chain(shaft.steps)
        .chain(ridley.steps)
        .chain(wall_left.steps)
        .chain(wall_right.steps)
        .chain(gotos.steps)
        .collect();
    FixtureRows {
        entries,
        rows: Program(rows),
    }
}

struct Block<const N: usize, Entries> {
    start: usize,
    steps: [Step<DoorFamily>; N],
    entries: Entries,
}

impl<const N: usize, Entries> Block<N, Entries> {
    fn end(&self) -> usize {
        self.start.checked_add(N).unwrap()
    }
}

fn gotos(start: usize, targets: [StepIndex; 3]) -> Block<3, [StepIndex; 3]> {
    Block {
        start,
        steps: targets.map(Step::Goto),
        entries: core::array::from_fn(|offset| index_at(start, offset)),
    }
}

fn index_at(start: usize, offset: usize) -> StepIndex {
    StepIndex(start.checked_add(offset).unwrap())
}

const POLL: DoorHold = DoorHold::Poll(Frames::of::<2>());
const SLIDE: DoorHold = DoorHold::Slide(Frames::of::<5>());
const SLAM: DoorHold = DoorHold::Slam(Frames::of::<2>());
const ONE: DoorHold = DoorHold::Fixed(Frames::ONE);
const TWO: DoorHold = DoorHold::Fixed(Frames::of::<2>());

const CLOSED: usize = 2;
const OPENING_CUE: usize = 4;
const OPEN: usize = 9;
const CLOSING: usize = 11;

struct OrdinaryEntries {
    starting: StepIndex,
    closed: StepIndex,
}

fn ordinary(start: usize, variant: DoorVariant) -> Block<16, OrdinaryEntries> {
    use DoorCondition::SamusNear;
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};

    let at = |offset| index_at(start, offset);
    let show = |phase, look, hold| visible(variant, phase, look, hold);
    let passable = |phase, look, facing| {
        let figure = Figure { look, facing };
        show_row(variant, phase, figure, HIDDEN_PASSABLE.held_for(POLL))
    };
    let facing = variant.facing();
    let open_look = if facing == Side::Left { Closed } else { Open };
    let closed = at(CLOSED);
    Block {
        start,
        steps: [
            passable(Phase::Starting, Closed, Side::Right),
            choice(SamusNear, at(OPEN), closed),
            show(Phase::Closed, Closed, POLL),
            choice(SamusNear, at(OPENING_CUE), closed),
            Step::Signal(DoorSignal::OpeningSound),
            show(Phase::Opening(Quarter::First), Ajar1, SLIDE),
            show(Phase::Opening(Quarter::Second), Ajar2, SLIDE),
            show(Phase::Opening(Quarter::Third), Ajar3, SLIDE),
            show(Phase::Opening(Quarter::Fourth), Open, SLIDE),
            passable(Phase::Open, open_look, facing),
            choice(SamusNear, at(OPEN), at(CLOSING)),
            show(Phase::Closing(Quarter::First), Open, SLIDE),
            show(Phase::Closing(Quarter::Second), Ajar3, SLIDE),
            show(Phase::Closing(Quarter::Third), Ajar2, SLIDE),
            show(Phase::Closing(Quarter::Fourth), Ajar1, SLIDE),
            Step::Goto(closed),
        ],
        entries: OrdinaryEntries {
            starting: StepIndex(start),
            closed,
        },
    }
}

fn shaft(start: usize, left: StepIndex) -> Block<3, StepIndex> {
    let variant = DoorVariant::ShaftDoor;
    let barrier = StepIndex(start);
    Block {
        start,
        steps: [
            show_row(
                variant,
                Phase::Wall,
                Figure {
                    look: FigureLook::Closed,
                    facing: Side::Left,
                },
                Appearance {
                    visibility: Visibility::Hidden,
                    ..SHOWN_SOLID
                }
                .held_for(ONE),
            ),
            Step::Goto(barrier),
            choice(DoorCondition::RidleyHasFled, barrier, left),
        ],
        entries: index_at(start, 2),
    }
}

fn ridley(start: usize, closed: StepIndex) -> Block<8, StepIndex> {
    let [lingering, slam_1, slam_2, slam_3, slam_4, slammed] = ridley_slam();
    let locked = index_at(start, 6);
    Block {
        start,
        steps: [
            lingering,
            slam_1,
            slam_2,
            slam_3,
            slam_4,
            slammed,
            ridley_locked(),
            choice(DoorCondition::RidleyDefeated, closed, locked),
        ],
        entries: StepIndex(start),
    }
}

fn ridley_slam() -> [Step<DoorFamily>; 6] {
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};

    let variant = DoorVariant::RidleyDoor;
    [
        show_row(
            variant,
            Phase::Lingering,
            Figure {
                look: Open,
                facing: Side::Right,
            },
            HIDDEN_PASSABLE.held_for(TWO),
        ),
        visible(variant, Phase::Slamming(Quarter::First), Open, SLAM),
        visible(variant, Phase::Slamming(Quarter::Second), Ajar3, SLAM),
        visible(variant, Phase::Slamming(Quarter::Third), Ajar2, SLAM),
        visible(variant, Phase::Slamming(Quarter::Fourth), Ajar1, SLAM),
        show_row(
            variant,
            Phase::Slammed,
            Figure {
                look: Closed,
                facing: Side::Right,
            },
            SHOWN_WITH_RIDLEY.held_for(ONE),
        ),
    ]
}

fn ridley_locked() -> Step<DoorFamily> {
    show_row(
        DoorVariant::RidleyDoor,
        Phase::Locked,
        Figure {
            look: FigureLook::Closed,
            facing: Side::Right,
        },
        Appearance {
            visibility: Visibility::Hidden,
            ..SHOWN_WITH_RIDLEY
        }
        .held_for(TWO),
    )
}

fn wall(start: usize, variant: DoorVariant) -> Block<6, StepIndex> {
    let facing = variant.facing();
    let standing = StepIndex(start);
    let unseen = index_at(start, 2);
    let visibility = index_at(start, 4);
    Block {
        start,
        steps: [
            show_row(
                variant,
                Phase::Standing,
                Figure {
                    look: FigureLook::Side,
                    facing,
                },
                Appearance {
                    visibility: Visibility::Shown,
                    ..HIDDEN_PASSABLE
                }
                .held_for(ONE),
            ),
            Step::Goto(visibility),
            show_row(
                variant,
                Phase::Unseen,
                Figure {
                    look: FigureLook::Side,
                    facing,
                },
                HIDDEN_PASSABLE.held_for(ONE),
            ),
            Step::Goto(visibility),
            choice(DoorCondition::Getaway, standing, unseen),
            Step::Goto(visibility),
        ],
        entries: index_at(start, 5),
    }
}

struct Appearance {
    visibility: Visibility,
    solidity: Solidity,
    ridley_draw: RidleyDraw,
}

struct HeldAppearance {
    appearance: Appearance,
    hold: DoorHold,
}

impl Appearance {
    const fn held_for(self, hold: DoorHold) -> HeldAppearance {
        HeldAppearance {
            appearance: self,
            hold,
        }
    }
}

const HIDDEN_PASSABLE: Appearance = Appearance {
    visibility: Visibility::Hidden,
    solidity: Solidity::Passable,
    ridley_draw: RidleyDraw::Separate,
};
const SHOWN_SOLID: Appearance = Appearance {
    visibility: Visibility::Shown,
    solidity: Solidity::Solid,
    ridley_draw: RidleyDraw::Separate,
};
const SHOWN_WITH_RIDLEY: Appearance = Appearance {
    ridley_draw: RidleyDraw::WithRidley,
    ..SHOWN_SOLID
};

fn visible(
    variant: DoorVariant,
    phase: Phase,
    look: FigureLook,
    hold: DoorHold,
) -> Step<DoorFamily> {
    show_row(
        variant,
        phase,
        Figure {
            look,
            facing: variant.facing(),
        },
        SHOWN_SOLID.held_for(hold),
    )
}

fn show_row(
    variant: DoorVariant,
    phase: Phase,
    figure: Figure,
    HeldAppearance { appearance, hold }: HeldAppearance,
) -> Step<DoorFamily> {
    Step::Show {
        shows: DoorShow::new(
            variant,
            Presentation {
                phase,
                figure: Some(figure),
                visibility: appearance.visibility,
                solidity: appearance.solidity,
            },
            appearance.ridley_draw,
        )
        .expect("an admissible presentation"),
        hold,
    }
}

fn choice(when: DoorCondition, then: StepIndex, otherwise: StepIndex) -> Step<DoorFamily> {
    Step::Family(DoorChoice {
        when,
        then,
        otherwise,
    })
}
