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
    let (entries, rows) = reference_rows();
    DoorProgram::new(entries, rows).expect("the reference door program is valid")
}

pub(crate) fn reference_rows() -> (EnumMap<DoorVariant, StepIndex>, Program<DoorFamily>) {
    let mut rows = Vec::new();
    let left = ordinary(&mut rows, DoorVariant::DoorLeft);
    let right = ordinary(&mut rows, DoorVariant::DoorRight);
    let shaft = shaft(&mut rows, left);
    let ridley = ridley(&mut rows, StepIndex(right.0.checked_add(CLOSED).unwrap()));
    let wall_left = wall(&mut rows, DoorVariant::WallLeft);
    let wall_right = wall(&mut rows, DoorVariant::WallRight);
    let entries = enum_map! {
        DoorVariant::DoorLeft => push(&mut rows, Step::Goto(left)),
        DoorVariant::DoorRight => push(&mut rows, Step::Goto(right)),
        DoorVariant::ShaftDoor => shaft,
        DoorVariant::RidleyDoor => push(&mut rows, Step::Goto(ridley)),
        DoorVariant::WallLeft => wall_left,
        DoorVariant::WallRight => wall_right,
    };
    (entries, Program(rows))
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

fn ordinary(rows: &mut Vec<Step<DoorFamily>>, variant: DoorVariant) -> StepIndex {
    use DoorCondition::SamusNear;
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};

    let start = rows.len();
    let at = |offset| StepIndex(start.checked_add(offset).unwrap());
    let facing = variant.facing();
    let show = |phase, look, hold| visible(variant, phase, look, hold);
    let open_look = if facing == Side::Left { Closed } else { Open };
    rows.extend([
        show_row(
            variant,
            Phase::Starting,
            (Closed, Side::Right),
            (POLL, PASSABLE),
        ),
        choice(SamusNear, at(OPEN), at(CLOSED)),
        show(Phase::Closed, Closed, POLL),
        choice(SamusNear, at(OPENING_CUE), at(CLOSED)),
        Step::Signal(OpeningSound),
        show(Phase::Opening(Quarter::First), Ajar1, SLIDE),
        show(Phase::Opening(Quarter::Second), Ajar2, SLIDE),
        show(Phase::Opening(Quarter::Third), Ajar3, SLIDE),
        show(Phase::Opening(Quarter::Fourth), Open, SLIDE),
        show_row(variant, Phase::Open, (open_look, facing), (POLL, PASSABLE)),
        choice(SamusNear, at(OPEN), at(CLOSING)),
        show(Phase::Closing(Quarter::First), Open, SLIDE),
        show(Phase::Closing(Quarter::Second), Ajar3, SLIDE),
        show(Phase::Closing(Quarter::Third), Ajar2, SLIDE),
        show(Phase::Closing(Quarter::Fourth), Ajar1, SLIDE),
        Step::Goto(at(CLOSED)),
    ]);
    StepIndex(start)
}

fn shaft(rows: &mut Vec<Step<DoorFamily>>, left: StepIndex) -> StepIndex {
    let variant = DoorVariant::ShaftDoor;
    let barrier = push(
        rows,
        show_row(
            variant,
            Phase::Wall,
            (FigureLook::Closed, Side::Left),
            (
                ONE,
                (Visibility::Hidden, Solidity::Solid, RidleyDraw::Separate),
            ),
        ),
    );
    rows.push(Step::Goto(barrier));
    push(rows, choice(DoorCondition::RidleyHasFled, barrier, left))
}

fn ridley(rows: &mut Vec<Step<DoorFamily>>, closed: StepIndex) -> StepIndex {
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};

    let variant = DoorVariant::RidleyDoor;
    let start = StepIndex(rows.len());
    rows.extend([
        show_row(
            variant,
            Phase::Lingering,
            (Open, Side::Right),
            (TWO, PASSABLE),
        ),
        visible(variant, Phase::Slamming(Quarter::First), Open, SLAM),
        visible(variant, Phase::Slamming(Quarter::Second), Ajar3, SLAM),
        visible(variant, Phase::Slamming(Quarter::Third), Ajar2, SLAM),
        visible(variant, Phase::Slamming(Quarter::Fourth), Ajar1, SLAM),
        show_row(
            variant,
            Phase::Slammed,
            (Closed, Side::Right),
            (
                ONE,
                (Visibility::Shown, Solidity::Solid, RidleyDraw::WithRidley),
            ),
        ),
    ]);
    let locked = push(
        rows,
        show_row(
            variant,
            Phase::Locked,
            (Closed, Side::Right),
            (
                TWO,
                (Visibility::Hidden, Solidity::Solid, RidleyDraw::WithRidley),
            ),
        ),
    );
    rows.push(choice(DoorCondition::RidleyDefeated, closed, locked));
    start
}

fn wall(rows: &mut Vec<Step<DoorFamily>>, variant: DoorVariant) -> StepIndex {
    let figure = (FigureLook::Side, variant.facing());
    let standing = StepIndex(rows.len());
    let unseen = StepIndex(standing.0.checked_add(2).unwrap());
    let visibility = StepIndex(standing.0.checked_add(4).unwrap());
    rows.extend([
        show_row(
            variant,
            Phase::Standing,
            figure,
            (
                ONE,
                (Visibility::Shown, Solidity::Passable, RidleyDraw::Separate),
            ),
        ),
        Step::Goto(visibility),
        show_row(variant, Phase::Unseen, figure, (ONE, PASSABLE)),
        Step::Goto(visibility),
        choice(DoorCondition::Getaway, standing, unseen),
    ]);
    push(rows, Step::Goto(visibility))
}

const PASSABLE: (Visibility, Solidity, RidleyDraw) =
    (Visibility::Hidden, Solidity::Passable, RidleyDraw::Separate);

fn visible(
    variant: DoorVariant,
    phase: Phase,
    look: FigureLook,
    hold: DoorHold,
) -> Step<DoorFamily> {
    show_row(
        variant,
        phase,
        (look, variant.facing()),
        (
            hold,
            (Visibility::Shown, Solidity::Solid, RidleyDraw::Separate),
        ),
    )
}

fn show_row(
    variant: DoorVariant,
    phase: Phase,
    (look, facing): (FigureLook, Side),
    (hold, (visibility, solidity, ridley_draw)): (DoorHold, (Visibility, Solidity, RidleyDraw)),
) -> Step<DoorFamily> {
    Step::Show {
        shows: DoorShow::new(
            variant,
            Presentation {
                phase,
                figure: Some(Figure { look, facing }),
                visibility,
                solidity,
            },
            ridley_draw,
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
