use actors::door::figure::{Figure, FigureLook};
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorVariant,
    OpeningSound, Presentation, RidleyDraw, Solidity, Visibility,
};
use enum_map::{EnumMap, enum_map};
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
    let mut rows = Vec::new();
    let left = ordinary(&mut rows, DoorVariant::DoorLeft).starting;
    let right = ordinary(&mut rows, DoorVariant::DoorRight);
    let shaft = shaft(&mut rows, left);
    let ridley = ridley(&mut rows, right.closed);
    let wall_left = wall(&mut rows, DoorVariant::WallLeft);
    let wall_right = wall(&mut rows, DoorVariant::WallRight);
    let entries = enum_map! {
        DoorVariant::DoorLeft => push(&mut rows, Step::Goto(left)),
        DoorVariant::DoorRight => push(&mut rows, Step::Goto(right.starting)),
        DoorVariant::ShaftDoor => shaft,
        DoorVariant::RidleyDoor => push(&mut rows, Step::Goto(ridley)),
        DoorVariant::WallLeft => wall_left,
        DoorVariant::WallRight => wall_right,
    };
    FixtureRows {
        entries,
        rows: Program(rows),
    }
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

fn ordinary(rows: &mut Vec<Step<DoorFamily>>, variant: DoorVariant) -> OrdinaryEntries {
    use DoorCondition::SamusNear;
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};

    let start = rows.len();
    let at = |offset| StepIndex(start.checked_add(offset).unwrap());
    let show = |phase, look, hold| visible(variant, phase, look, hold);
    let passable = |phase, look, facing| {
        let figure = Figure { look, facing };
        show_row(variant, phase, figure, HIDDEN_PASSABLE.held_for(POLL))
    };
    let facing = variant.facing();
    let open_look = if facing == Side::Left { Closed } else { Open };
    let closed = at(CLOSED);
    rows.extend([
        passable(Phase::Starting, Closed, Side::Right),
        choice(SamusNear, at(OPEN), closed),
        show(Phase::Closed, Closed, POLL),
        choice(SamusNear, at(OPENING_CUE), closed),
        Step::Signal(OpeningSound),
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
    ]);
    let starting = StepIndex(start);
    OrdinaryEntries { starting, closed }
}

fn shaft(rows: &mut Vec<Step<DoorFamily>>, left: StepIndex) -> StepIndex {
    let variant = DoorVariant::ShaftDoor;
    let barrier = push(
        rows,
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
    );
    rows.push(Step::Goto(barrier));
    push(rows, choice(DoorCondition::RidleyHasFled, barrier, left))
}

fn ridley(rows: &mut Vec<Step<DoorFamily>>, closed: StepIndex) -> StepIndex {
    let start = StepIndex(rows.len());
    rows.extend(ridley_slam());
    let locked = push(rows, ridley_locked());
    rows.push(choice(DoorCondition::RidleyDefeated, closed, locked));
    start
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

fn wall(rows: &mut Vec<Step<DoorFamily>>, variant: DoorVariant) -> StepIndex {
    let facing = variant.facing();
    let first = rows.len();
    let standing = StepIndex(first);
    let unseen = StepIndex(first.checked_add(2).unwrap());
    let visibility = StepIndex(first.checked_add(4).unwrap());
    rows.extend([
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
    ]);
    push(rows, Step::Goto(visibility))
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

fn push(rows: &mut Vec<Step<DoorFamily>>, step: Step<DoorFamily>) -> StepIndex {
    let at = StepIndex(rows.len());
    rows.push(step);
    at
}
