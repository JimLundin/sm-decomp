use core::num::Wrapping;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::program::{self, At, Cursor, Event, Flow, Frames, NoRow, Program, Step, StepIndex};
use types::{Pair, Px};

use crate::bosses::ridley::outcome::RidleyOutcome;
use crate::door::figure::Figure;
use crate::door::kind::{DoorKind, DoorVariant};
use crate::door::phase::{Phase, Quarter};
use crate::population::inputs::Inputs;
use crate::population::rules::Rules;
use crate::population::stage::Stage;
use crate::refusal::ActorContentError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Visibility {
    Shown,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Solidity {
    Solid,
    Passable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RidleyDraw {
    Separate,
    WithRidley,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub phase: Phase,
    pub figure: Option<Figure>,
    pub visibility: Visibility,
    pub solidity: Solidity,
}

impl Presentation {
    #[must_use]
    pub const fn ridley_draw(self, kind: DoorKind) -> RidleyDraw {
        if matches!(
            (kind, self.phase),
            (DoorKind::RidleyDoor, Phase::Slammed | Phase::Locked)
        ) {
            RidleyDraw::WithRidley
        } else {
            RidleyDraw::Separate
        }
    }
}

const PLACED: Presentation = Presentation {
    phase: Phase::Placed,
    figure: None,
    visibility: Visibility::Shown,
    solidity: Solidity::Solid,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DoorShowRow", into = "DoorShowRow")]
pub struct DoorShow {
    variant: DoorVariant,
    presentation: Presentation,
}

impl DoorShow {
    #[must_use]
    pub fn new(
        variant: DoorVariant,
        presentation: Presentation,
        ridley_draw: RidleyDraw,
    ) -> Option<Self> {
        let kind = match presentation.phase {
            Phase::Closed
            | Phase::Closing(_)
            | Phase::Open
            | Phase::Opening(_)
            | Phase::Starting => Some(DoorKind::Door),
            Phase::Lingering | Phase::Locked | Phase::Slammed | Phase::Slamming(_) => {
                Some(DoorKind::RidleyDoor)
            }
            Phase::Standing | Phase::Unseen => Some(DoorKind::GetawayWall),
            Phase::Wall => Some(DoorKind::ShaftDoor),
            Phase::Placed => None,
        }?;
        if variant.kind() != kind || presentation.ridley_draw(kind) != ridley_draw {
            None
        } else {
            Some(Self {
                variant,
                presentation,
            })
        }
    }

    #[must_use]
    pub const fn variant(self) -> DoorVariant {
        self.variant
    }

    #[must_use]
    pub const fn presentation(self) -> Presentation {
        self.presentation
    }

    fn can_show(self, variant: DoorVariant) -> bool {
        variant.can_show_as(self.variant)
            && !(variant == DoorVariant::RidleyDoor && self.presentation.phase == Phase::Starting)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "DoorShow")]
struct DoorShowRow {
    variant: DoorVariant,
    presentation: PresentationRow,
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "Presentation")]
struct PresentationRow {
    phase: Phase,
    figure: Option<Figure>,
    visibility: Visibility,
    solidity: Solidity,
    ridley_draw: RidleyDraw,
}

impl TryFrom<DoorShowRow> for DoorShow {
    type Error = ActorContentError;

    fn try_from(row: DoorShowRow) -> Result<Self, Self::Error> {
        let PresentationRow {
            phase,
            figure,
            visibility,
            solidity,
            ridley_draw,
        } = row.presentation;
        Self::new(
            row.variant,
            Presentation {
                phase,
                figure,
                visibility,
                solidity,
            },
            ridley_draw,
        )
        .ok_or(ActorContentError::DoorShow)
    }
}

impl From<DoorShow> for DoorShowRow {
    fn from(show: DoorShow) -> Self {
        let Presentation {
            phase,
            figure,
            visibility,
            solidity,
        } = show.presentation;
        Self {
            variant: show.variant,
            presentation: PresentationRow {
                phase,
                figure,
                visibility,
                solidity,
                ridley_draw: show.presentation.ridley_draw(show.variant.kind()),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorHold {
    Fixed(Frames),
    Poll(Frames),
    Slide(Frames),
    Slam(Frames),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HoldKind {
    Fixed,
    Poll,
    Slide,
    Slam,
}

impl HoldKind {
    const fn for_phase(phase: Phase) -> Option<Self> {
        match phase {
            Phase::Starting | Phase::Closed | Phase::Open => Some(Self::Poll),
            Phase::Opening(_) | Phase::Closing(_) => Some(Self::Slide),
            Phase::Slamming(_) => Some(Self::Slam),
            Phase::Lingering
            | Phase::Slammed
            | Phase::Locked
            | Phase::Standing
            | Phase::Unseen
            | Phase::Wall => Some(Self::Fixed),
            Phase::Placed => None,
        }
    }
}

impl DoorHold {
    const fn kind(self) -> HoldKind {
        match self {
            Self::Fixed(_) => HoldKind::Fixed,
            Self::Poll(_) => HoldKind::Poll,
            Self::Slide(_) => HoldKind::Slide,
            Self::Slam(_) => HoldKind::Slam,
        }
    }

    fn can_fit_phase(self, phase: Phase) -> bool {
        HoldKind::for_phase(phase) == Some(self.kind())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorCondition {
    SamusNear,
    RidleyHasFled,
    RidleyDefeated,
    Getaway,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorChoice {
    pub when: DoorCondition,
    pub then: StepIndex,
    pub otherwise: StepIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningSound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorFamily;

impl program::Family for DoorFamily {
    type Shows = DoorShow;
    type Hold = DoorHold;
    type Signal = OpeningSound;
    type Spawn = NoRow;
    type Own = DoorChoice;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DoorProgramRows")]
pub struct DoorProgram {
    entries: EnumMap<DoorVariant, StepIndex>,
    rows: Program<DoorFamily>,
}

#[derive(Deserialize)]
#[serde(rename = "DoorProgram")]
struct DoorProgramRows {
    entries: EnumMap<DoorVariant, StepIndex>,
    rows: Program<DoorFamily>,
}

impl TryFrom<DoorProgramRows> for DoorProgram {
    type Error = ActorContentError;

    fn try_from(program: DoorProgramRows) -> Result<Self, Self::Error> {
        Self::new(program.entries, program.rows).ok_or(ActorContentError::DoorProgram)
    }
}

impl DoorProgram {
    #[must_use]
    pub fn new(
        entries: EnumMap<DoorVariant, StepIndex>,
        rows: Program<DoorFamily>,
    ) -> Option<Self> {
        let program = Self { entries, rows };
        if program.has_fitting_rows() && program.can_admit_turns() {
            Some(program)
        } else {
            None
        }
    }

    fn has_fitting_rows(&self) -> bool {
        self.rows
            .steps()
            .iter()
            .enumerate()
            .all(|(index, row)| self.can_fit_step(StepIndex(index), row))
    }

    fn can_fit_step(&self, at: StepIndex, row: &Step<DoorFamily>) -> bool {
        match row {
            Step::Show { shows, hold } => {
                hold.can_fit_phase(shows.presentation.phase) && self.has_step(at.next())
            }
            Step::Signal(_) => self.has_step(at.next()),
            &Step::Goto(to) => self.has_step(to),
            Step::Family(choice) => self.has_step(choice.then) && self.has_step(choice.otherwise),
            Step::End | Step::Repeat { .. } | Step::Spawn(_) => false,
        }
    }

    fn has_step(&self, at: StepIndex) -> bool {
        self.rows.step(at).is_some()
    }

    fn can_admit_turns(&self) -> bool {
        self.entries
            .iter()
            .all(|(variant, &entry)| self.can_admit_variant(variant, entry))
    }

    fn can_admit_variant(&self, variant: DoorVariant, entry: StepIndex) -> bool {
        self.can_admit_entrance(variant, At::Before(entry), Phase::Placed)
            && self
                .rows
                .steps()
                .iter()
                .enumerate()
                .all(|(index, row)| self.can_admit_step(variant, StepIndex(index), row))
    }

    fn can_admit_step(&self, variant: DoorVariant, at: StepIndex, row: &Step<DoorFamily>) -> bool {
        match row {
            Step::Show { shows, .. } => {
                !shows.can_show(variant)
                    || self.can_admit_entrance(variant, At::On(at), shows.presentation.phase)
            }
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => true,
        }
    }

    fn can_admit_entrance(&self, variant: DoorVariant, at: At, phase: Phase) -> bool {
        let rules = Rules::default();
        let position = Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        };
        let cursor = Cursor {
            at,
            hold: Frames::ONE,
            counter: None,
        };
        let far = Pair {
            x: Wrapping(rules.reach),
            ..position
        };
        let case = EntranceCase {
            variant,
            cursor,
            phase,
        };
        entrance_inputs([position, far])
            .into_iter()
            .map(|inputs| DoorTurn::new(position, inputs, &rules))
            .all(|turn| self.can_admit_turn(case, turn))
    }

    fn can_admit_turn(&self, case: EntranceCase, mut turn: DoorTurn) -> bool {
        let EntranceCase {
            variant,
            cursor,
            phase,
        } = case;
        let expected = turn.expected_entrance(variant.kind(), phase);
        let ran = program::run(cursor, self.rows(), &mut turn);
        let show = ran
            .after
            .and_then(|next_cursor| self.rows.showing(next_cursor));
        let cue_count = ran
            .handed
            .iter()
            .filter(|event| matches!(event, Event::Signal(_)))
            .count();
        matches!(show, Some(visible)
            if visible.can_show(variant) && visible.presentation.phase == expected.phase)
            && cue_count == expected.cue.as_slice().len()
    }

    #[must_use]
    pub fn entry(&self, variant: DoorVariant) -> StepIndex {
        self.entries[variant]
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<DoorFamily> {
        &self.rows
    }

    #[must_use]
    pub fn can_admit(&self, variant: DoorVariant, cursor: Cursor) -> bool {
        self.presentation(variant, cursor).is_some()
    }

    pub(super) fn presentation(
        &self,
        variant: DoorVariant,
        cursor: Cursor,
    ) -> Option<&Presentation> {
        match (cursor.counter, cursor.at) {
            (None, At::Before(at)) if at == self.entry(variant) => Some(&PLACED),
            (Some(_), _) | (None, At::Before(_)) => None,
            (None, At::On(_)) => self
                .rows
                .showing(cursor)
                .filter(|show| show.can_show(variant))
                .map(|show| &show.presentation),
        }
    }
}

fn entrance_inputs(her_positions: [Pair<Px>; 2]) -> Vec<Inputs> {
    [Stage::Calm, Stage::Getaway, Stage::Escape]
        .into_iter()
        .flat_map(|stage| stage_inputs(stage, her_positions))
        .collect()
}

fn stage_inputs(stage: Stage, [near, far]: [Pair<Px>; 2]) -> [Inputs; 4] {
    let inputs = |ridley, her| Inputs {
        her,
        stage,
        ridley,
        random: 0,
        shake_frames_left: 0,
    };
    [
        inputs(RidleyOutcome::Undefeated, near),
        inputs(RidleyOutcome::Undefeated, far),
        inputs(RidleyOutcome::Defeated, near),
        inputs(RidleyOutcome::Defeated, far),
    ]
}

pub(super) struct DoorTurn {
    position: Pair<Px>,
    inputs: Inputs,
    timing: DoorTiming,
}

struct DoorTiming {
    reach: u16,
    poll: Option<Frames>,
    slide: Option<Frames>,
    slam: Option<Frames>,
}

#[derive(Clone, Copy)]
struct EntranceCase {
    variant: DoorVariant,
    cursor: Cursor,
    phase: Phase,
}

struct DoorEntrance {
    phase: Phase,
    cue: Option<OpeningSound>,
}

impl DoorEntrance {
    const fn quiet(phase: Phase) -> Self {
        Self { phase, cue: None }
    }
}

impl DoorTurn {
    pub(crate) const fn new(position: Pair<Px>, inputs: Inputs, rules: &Rules) -> Self {
        Self {
            position,
            inputs,
            timing: DoorTiming {
                reach: rules.reach,
                poll: rules.poll,
                slide: rules.hold,
                slam: rules.slam,
            },
        }
    }

    fn expected_entrance(&self, kind: DoorKind, phase: Phase) -> DoorEntrance {
        match phase {
            Phase::Placed => DoorEntrance::quiet(self.first_phase(kind)),
            Phase::Starting => DoorEntrance::quiet(self.near_phase(Phase::Open, Phase::Closed)),
            Phase::Open => {
                DoorEntrance::quiet(self.near_phase(Phase::Open, Phase::Closing(Quarter::First)))
            }
            Phase::Closed => self.closed_entrance(),
            Phase::Closing(Quarter::Fourth) => DoorEntrance::quiet(Phase::Closed),
            Phase::Opening(Quarter::First) => DoorEntrance::quiet(Phase::Opening(Quarter::Second)),
            Phase::Opening(Quarter::Second) => DoorEntrance::quiet(Phase::Opening(Quarter::Third)),
            Phase::Opening(Quarter::Third) => DoorEntrance::quiet(Phase::Opening(Quarter::Fourth)),
            Phase::Opening(Quarter::Fourth) => DoorEntrance::quiet(Phase::Open),
            Phase::Closing(Quarter::First) => DoorEntrance::quiet(Phase::Closing(Quarter::Second)),
            Phase::Closing(Quarter::Second) => DoorEntrance::quiet(Phase::Closing(Quarter::Third)),
            Phase::Closing(Quarter::Third) => DoorEntrance::quiet(Phase::Closing(Quarter::Fourth)),
            Phase::Lingering => DoorEntrance::quiet(Phase::Slamming(Quarter::First)),
            Phase::Slamming(Quarter::First) => {
                DoorEntrance::quiet(Phase::Slamming(Quarter::Second))
            }
            Phase::Slamming(Quarter::Second) => {
                DoorEntrance::quiet(Phase::Slamming(Quarter::Third))
            }
            Phase::Slamming(Quarter::Third) => {
                DoorEntrance::quiet(Phase::Slamming(Quarter::Fourth))
            }
            Phase::Slamming(Quarter::Fourth) => DoorEntrance::quiet(Phase::Slammed),
            Phase::Slammed => DoorEntrance::quiet(Phase::Locked),
            Phase::Locked => DoorEntrance::quiet(self.locked_phase()),
            Phase::Standing | Phase::Unseen => DoorEntrance::quiet(self.wall_phase()),
            Phase::Wall => DoorEntrance::quiet(Phase::Wall),
        }
    }

    fn near_phase(&self, near: Phase, far: Phase) -> Phase {
        if self.is_met(DoorCondition::SamusNear) {
            near
        } else {
            far
        }
    }

    fn closed_entrance(&self) -> DoorEntrance {
        if self.is_met(DoorCondition::SamusNear) {
            DoorEntrance {
                phase: Phase::Opening(Quarter::First),
                cue: Some(OpeningSound),
            }
        } else {
            DoorEntrance::quiet(Phase::Closed)
        }
    }

    fn locked_phase(&self) -> Phase {
        if self.is_met(DoorCondition::RidleyDefeated) {
            Phase::Closed
        } else {
            Phase::Locked
        }
    }

    fn shaft_phase(&self) -> Phase {
        if self.is_met(DoorCondition::RidleyHasFled) {
            Phase::Wall
        } else {
            Phase::Starting
        }
    }

    fn first_phase(&self, kind: DoorKind) -> Phase {
        match kind {
            DoorKind::ShaftDoor => self.shaft_phase(),
            DoorKind::Door => Phase::Starting,
            DoorKind::RidleyDoor => Phase::Lingering,
            DoorKind::GetawayWall => self.wall_phase(),
        }
    }

    fn wall_phase(&self) -> Phase {
        if self.is_met(DoorCondition::Getaway) {
            Phase::Standing
        } else {
            Phase::Unseen
        }
    }

    fn is_met(&self, condition: DoorCondition) -> bool {
        match condition {
            DoorCondition::SamusNear => self.inputs.is_near(self.position, self.timing.reach),
            DoorCondition::RidleyHasFled => self.inputs.stage.has_ridley_fled(),
            DoorCondition::RidleyDefeated => self.inputs.ridley == RidleyOutcome::Defeated,
            DoorCondition::Getaway => self.inputs.stage == Stage::Getaway,
        }
    }
}

impl program::Owner<DoorFamily> for DoorTurn {
    fn frames(&self, &hold: &DoorHold) -> Frames {
        match hold {
            DoorHold::Fixed(frames) => frames,
            DoorHold::Poll(frames) => self.timing.poll.unwrap_or(frames),
            DoorHold::Slide(frames) => self.timing.slide.unwrap_or(frames),
            DoorHold::Slam(frames) => self.timing.slam.unwrap_or(frames),
        }
    }

    fn carry_out(&mut self, choice: &DoorChoice) -> Flow {
        Flow::Goto(if self.is_met(choice.when) {
            choice.then
        } else {
            choice.otherwise
        })
    }
}
