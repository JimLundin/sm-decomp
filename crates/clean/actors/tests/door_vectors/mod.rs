use crate::support::admission::Programs;
use crate::support::population::{PALETTE_OWNERS, sprite_sets};
use actors::bosses::ridley::fight::picture::FightPictureStage;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::bosses::ridley::picture::RidleyPictureContent;
use actors::bosses::ridley::picture::{HisPicture, RoomAsDrawn};
use actors::clock::Participation;
use actors::door::figure::{Figure, FigureLook};
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    CeresDoor, DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorKind, DoorProgram, DoorShow,
    DoorSignal, DoorVariant, Presentation, RidleyDraw, Run,
};
use actors::population::inputs::Inputs;
use actors::population::roster::{
    DoorRules, FrameStart, SamusPresence, StationProgress, StationTurn,
};
use actors::population::{ActorContent, ActorRestoreRefusal};
use collision::DoorContact;
use core::num::NonZeroU16;
use render::budget;
use render::sprite::{SpriteFrameOrder, frame};

use serde::Deserialize;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times};
use types::{Hitbox, Pair, Px, Radius, Side};

use crate::door_fixture::{FixtureRows, reference_rows};
use crate::support::picture::{DrawnPiece, SignedPiece};
use crate::{
    Admission, After, DoorRow, PhaseName, PhaseRow, RoomActor, Rules, RulesRow, Stage,
    StationActor, StationActors, after, door_variant, phase, point, position, rules, wait,
};

#[derive(Clone, Copy)]
enum ShowFor {
    Exact(DoorVariant),
    Restored(DoorVariant),
    Named {
        facing: Side,
        kind: Option<DoorKind>,
    },
}

struct HeldShow {
    at: StepIndex,
    shows: DoorShow,
    hold: DoorHold,
}

impl HeldShow {
    const fn read(at: StepIndex, row: &Step<DoorFamily>) -> Option<Self> {
        match row {
            &Step::Show { shows, hold } => Some(Self { at, shows, hold }),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        }
    }

    const fn frames(&self) -> Frames {
        match self.hold {
            DoorHold::Fixed(n) | DoorHold::Poll(n) | DoorHold::Slide(n) | DoorHold::Slam(n) => n,
        }
    }
}

impl ShowFor {
    fn is_requested(self, assigned: DoorVariant) -> bool {
        match self {
            Self::Exact(variant) => assigned == variant,
            Self::Restored(variant) => {
                assigned == variant || assigned == DoorVariant::ordinary(variant.facing())
            }
            Self::Named { facing, kind } => {
                let actual = assigned.kind();
                assigned.facing() == facing && kind.unwrap_or(actual) == actual
            }
        }
    }

    fn is_match(self, show: &HeldShow, phase: Phase) -> bool {
        self.is_requested(show.shows.variant()) && show.shows.presentation().phase == phase
    }

    fn find(self, rows: &Program<DoorFamily>, phase: Phase) -> Option<HeldShow> {
        rows.steps()
            .iter()
            .enumerate()
            .filter_map(|(index, row)| HeldShow::read(StepIndex(index), row))
            .find(|show| self.is_match(show, phase))
    }
}

pub(crate) struct DoorRestore {
    pub(crate) variant: DoorVariant,
    pub(crate) position: Pair<Px>,
    pub(crate) phase: Phase,
    pub(crate) hold: Frames,
}

impl DoorRestore {
    pub(crate) const fn one_frame(variant: DoorVariant, position: Pair<Px>, phase: Phase) -> Self {
        Self {
            variant,
            position,
            phase,
            hold: Frames::ONE,
        }
    }
}

pub(crate) fn restored(
    program: &DoorProgram,
    DoorRestore {
        variant,
        position,
        phase,
        hold,
    }: DoorRestore,
) -> CeresDoor {
    let at = if phase == Phase::Placed {
        At::Before(program.entry(variant))
    } else {
        At::On(
            ShowFor::Restored(variant)
                .find(program.rows(), phase)
                .expect("a test show for the stated door variant")
                .at,
        )
    };
    let cursor = Cursor {
        at,
        hold,
        counter: None,
    };
    assert_eq!(
        Some(cursor).filter(|&restored| program.can_admit(variant, restored)),
        Some(cursor)
    );
    CeresDoor {
        variant,
        position,
        cursor,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MovementContactRow {
    centre: [Px; 2],
    radius: [Px; 2],
}

impl MovementContactRow {
    const fn of(hitbox: Hitbox) -> Self {
        let Pair { x, y } = hitbox.centre;
        let Pair {
            x: half_width,
            y: half_height,
        } = hitbox.radius;
        Self {
            centre: [x, y],
            radius: [half_width, half_height],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum PowerContactRow {
    Passable,
    WithoutFigure,
    Box { hitbox: MovementContactRow },
}

impl PowerContactRow {
    const fn of(contact: DoorContact) -> Self {
        match contact {
            DoorContact::Passable => Self::Passable,
            DoorContact::WithoutFigure => Self::WithoutFigure,
            DoorContact::Box(hitbox) => Self::Box {
                hitbox: MovementContactRow::of(hitbox),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DoorProgramVector {
    pub id: String,
    pub entries: Vec<String>,
    door: Option<DoorRow>,
    before: Option<PhaseRow>,
    samus: Option<[Px; 2]>,
    restore_after: Option<Vec<usize>>,
    #[serde(default)]
    rules: RulesRow,
    steps: Option<Vec<Opportunity>>,
    radius: Option<[u16; 2]>,
    authored_show: Option<AuthoredShow>,
    invalid: Option<Vec<InvalidRestore>>,
    content_admission: Option<Vec<DoorEdit>>,
    borrowed_art: Option<BorrowedArt>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    variant: DoorVariant,
    phase: PhaseName,
    step: Option<u8>,
}

impl Target {
    fn index(self, fixture: &FixtureRows) -> StepIndex {
        let phase = phase(self.phase, self.step);
        if phase == Phase::Placed {
            fixture.entries[self.variant]
        } else {
            fixture.show_index(self.variant, phase)
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "edit", deny_unknown_fields)]
enum DoorEdit {
    EntryJump {
        variant: DoorVariant,
        target: Target,
        admitted: Admission,
    },
    NearSuccessor {
        variant: DoorVariant,
        phase: PhaseName,
        target: Target,
        admitted: Admission,
    },
    NearEntryLoop {
        variant: DoorVariant,
        admitted: Admission,
    },
    StageDetour {
        variant: DoorVariant,
        first: DoorCondition,
        second: DoorCondition,
        admitted: Admission,
    },
    RidleyDraw {
        variant: DoorVariant,
        phase: PhaseName,
        ridley_draw: RidleyDraw,
        admitted: Admission,
    },
    HoldRole {
        variant: DoorVariant,
        phase: PhaseName,
        step: Option<u8>,
        role: DoorHoldRole,
        admitted: Admission,
    },
    OpeningSignals {
        variant: DoorVariant,
        phase: PhaseName,
        count: usize,
        admitted: Admission,
    },
}

impl DoorEdit {
    fn check(self) {
        let mut fixture = reference_rows();
        self.apply(&mut fixture);
        if let Some(admitted) = self.admission() {
            assert_eq!(
                program_admission(fixture.admit().as_ref()),
                admitted,
                "{self:?}"
            );
        }
    }

    fn apply(self, fixture: &mut FixtureRows) {
        match self {
            Self::EntryJump {
                variant, target, ..
            } => fixture.jump_entry(variant, target),
            Self::NearSuccessor {
                variant,
                phase: name,
                target,
                ..
            } => fixture.retarget_successor(variant, phase(name, None), target),
            Self::NearEntryLoop { variant, .. } => fixture.loop_at_entry(variant),
            Self::StageDetour {
                variant,
                first,
                second,
                ..
            } => fixture.detour_at_entry(variant, first, second),
            Self::RidleyDraw {
                variant,
                phase: name,
                ridley_draw,
                admitted,
            } => check_ridley_draw(
                fixture.held(variant, phase(name, None)).shows,
                ridley_draw,
                admitted,
            ),
            Self::HoldRole {
                variant,
                phase: name,
                step,
                role,
                ..
            } => fixture.hold_role(variant, phase(name, step), role),
            Self::OpeningSignals {
                variant,
                phase: name,
                count,
                ..
            } => fixture.signal_opening(variant, phase(name, None), count),
        }
    }

    const fn admission(self) -> Option<Admission> {
        match self {
            Self::RidleyDraw { .. } => None,
            Self::EntryJump { admitted, .. }
            | Self::NearSuccessor { admitted, .. }
            | Self::NearEntryLoop { admitted, .. }
            | Self::StageDetour { admitted, .. }
            | Self::HoldRole { admitted, .. }
            | Self::OpeningSignals { admitted, .. } => Some(admitted),
        }
    }
}

impl FixtureRows {
    fn jump_entry(&mut self, variant: DoorVariant, target: Target) {
        let to = target.index(self);
        self.replace(self.entries[variant], Step::Goto(to));
    }

    fn retarget_successor(&mut self, variant: DoorVariant, named: Phase, target: Target) {
        let show = self.show_index(variant, named);
        let to = target.index(self);
        let next = show.next();
        let choice =
            door_choice(self.rows.step(next).unwrap()).expect("a branch follows the named show");
        assert_eq!(choice.when, DoorCondition::SamusNear);
        self.replace(next, Step::Family(DoorChoice { then: to, ..choice }));
    }

    fn held(&self, variant: DoorVariant, named: Phase) -> HeldShow {
        ShowFor::Exact(variant).find(&self.rows, named).unwrap()
    }

    fn hold_role(&mut self, variant: DoorVariant, named: Phase, role: DoorHoldRole) {
        let held = self.held(variant, named);
        self.replace(
            held.at,
            Step::Show {
                shows: held.shows,
                hold: role.held(held.frames()),
            },
        );
    }

    fn signal_opening(&mut self, variant: DoorVariant, named: Phase, count: usize) {
        let show = self.show_index(variant, named);
        self.replace_opening_signals(show, count);
    }
}

impl FixtureRows {
    fn enter_at(&mut self, variant: DoorVariant, at: StepIndex) {
        self.entries = self
            .entries
            .map(|named, entry| if named == variant { at } else { entry });
    }

    fn replace(&mut self, at: StepIndex, row: Step<DoorFamily>) {
        assert_ne!(self.rows.replace_step(at, row), None);
    }

    fn show_index(&self, variant: DoorVariant, phase: Phase) -> StepIndex {
        ShowFor::Exact(variant).find(&self.rows, phase).unwrap().at
    }

    fn loop_at_entry(&mut self, variant: DoorVariant) {
        let at = self.entries[variant];
        let starting = target_of_jump(self.rows.step(at).unwrap())
            .expect("the reference entry jumps to its first show");
        self.replace(
            at,
            Step::Family(DoorChoice {
                when: DoorCondition::SamusNear,
                then: at,
                otherwise: starting,
            }),
        );
    }

    fn detour_at_entry(
        &mut self,
        variant: DoorVariant,
        first: DoorCondition,
        second: DoorCondition,
    ) {
        let at = self.entries[variant];
        let starting = target_of_jump(self.rows.step(at).expect("expected the door entry"))
            .expect("the reference entry jumps to its first show");
        let detour = StepIndex(self.rows.steps().len());
        let Program(rows) = &mut self.rows;
        rows.push(Step::Family(DoorChoice {
            when: second,
            then: starting,
            otherwise: at,
        }));
        self.replace(
            at,
            Step::Family(DoorChoice {
                when: first,
                then: detour,
                otherwise: starting,
            }),
        );
    }

    fn replace_opening_signals(&mut self, show: StepIndex, count: usize) {
        let choice_at = show.next();
        let choice = door_choice(
            self.rows
                .step(choice_at)
                .expect("expected the opening choice"),
        )
        .expect("a branch follows the named show");
        let first_cue = self
            .rows
            .step(choice.then)
            .expect("expected the opening cue");
        assert_eq!(first_cue, &Step::Signal(DoorSignal::OpeningSound));
        let opening = choice.then.next();
        let opening_show = self.rows.step(opening).expect("expected the opening show");
        assert_eq!(
            HeldShow::read(opening, opening_show).map(|held| held.shows.presentation().phase),
            Some(Phase::Opening(Quarter::First))
        );
        let entrance = StepIndex(self.rows.steps().len());
        let Program(rows) = &mut self.rows;
        rows.extend(std::iter::repeat_n(
            Step::Signal(DoorSignal::OpeningSound),
            count,
        ));
        rows.push(Step::Goto(opening));
        self.replace(
            choice_at,
            Step::Family(DoorChoice {
                then: entrance,
                ..choice
            }),
        );
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum DoorHoldRole {
    Fixed,
    Poll,
    Slide,
    Slam,
}

impl DoorHoldRole {
    const fn held(self, frames: Frames) -> DoorHold {
        match self {
            Self::Fixed => DoorHold::Fixed(frames),
            Self::Poll => DoorHold::Poll(frames),
            Self::Slide => DoorHold::Slide(frames),
            Self::Slam => DoorHold::Slam(frames),
        }
    }
}

const fn door_choice(row: &Step<DoorFamily>) -> Option<DoorChoice> {
    match row {
        &Step::Family(choice) => Some(choice),
        Step::Show { .. }
        | Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::End => None,
    }
}

const fn target_of_jump(row: &Step<DoorFamily>) -> Option<StepIndex> {
    match row {
        &Step::Goto(to) => Some(to),
        Step::Show { .. }
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::Family(_)
        | Step::End => None,
    }
}

#[derive(serde::Serialize)]
struct ShowInput {
    variant: DoorVariant,
    presentation: PresentationInput,
}

#[derive(serde::Serialize)]
struct PresentationInput {
    phase: Phase,
    figure: Option<Figure>,
    visibility: actors::door::Visibility,
    solidity: actors::door::Solidity,
    ridley_draw: RidleyDraw,
}

const fn program_admission(program: Option<&DoorProgram>) -> Admission {
    match program {
        Some(_) => Admission::Admitted,
        None => Admission::Refused,
    }
}

const fn show_admission(show: Option<DoorShow>) -> Admission {
    match show {
        Some(_) => Admission::Admitted,
        None => Admission::Refused,
    }
}

fn check_ridley_draw(shows: DoorShow, draw: RidleyDraw, admitted: Admission) {
    let edited = DoorShow::new(shows.variant(), shows.presentation(), draw);
    assert_eq!(show_admission(edited), admitted, "{shows:?} with {draw:?}");

    let presentation = shows.presentation();
    let authored = ShowInput {
        variant: shows.variant(),
        presentation: PresentationInput {
            phase: presentation.phase,
            figure: presentation.figure,
            visibility: presentation.visibility,
            solidity: presentation.solidity,
            ridley_draw: draw,
        },
    };
    let text = toml::to_string(&authored).unwrap();
    assert_eq!(
        show_admission(toml::from_str::<DoorShow>(&text).ok()),
        admitted,
        "{shows:?} with {draw:?} through deserialization"
    );
}

fn check_content_edits(edits: &[DoorEdit]) {
    assert_ne!(edits.len(), 0, "edits must not be empty");
    for &edit in edits {
        edit.check();
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BorrowedArt {
    door: Vec<SignedPiece>,
    ajar: Vec<SignedPiece>,
    expected_pieces: Vec<DrawnPiece>,
}

fn before_animation() -> HisPicture {
    HisPicture {
        parts: None,
        order: FightPictureStage::BeforeOrdinaryAnimation.order(),
        body: None,
        baby: None,
    }
}

fn door_room(door: CeresDoor, program: &DoorProgram) -> RoomAsDrawn {
    RoomAsDrawn {
        view: point([0, 0]),
        door: door.position_beside_ridley(program),
        shaking: 0,
    }
}

impl BorrowedArt {
    fn check_presentations(&self, doors: &[CeresDoor], program: &DoorProgram) {
        for &door in doors {
            self.check(door, program);
        }
    }

    fn check(&self, door: CeresDoor, program: &DoorProgram) {
        let names: Vec<&str> = self
            .door
            .iter()
            .chain(&self.ajar)
            .map(|piece| piece.name.as_str())
            .collect();
        let stand_in =
            |pieces: &[SignedPiece]| crate::support::picture::signed_figure(pieces, &names);
        let art = actors::bosses::ridley::art::RidleyArt {
            door: stand_in(&self.door),
            ..crate::support::picture::empty_art()
        };
        if door.figure(program).unwrap().look == FigureLook::Ajar2 {
            assert_ne!(stand_in(&self.ajar), art.door);
        }
        let draws = before_animation().early_draws(
            RidleyPictureContent {
                art: &art,
                owners: PALETTE_OWNERS,
            },
            door_room(door, program),
        );
        let [draw] = draws
            .requests()
            .as_array()
            .expect("the eligible door supplies a single borrowed figure");
        assert_eq!(draw.figure, art.door);
        let actual = rendered_door(draw.layer, draws.requests(), &names);
        assert_eq!(actual, self.expected_pieces);
    }
}

fn rendered_door(
    layer: render::sprite::SpriteLayer,
    requests: &[render::sprite::SpriteDrawRequest],
    names: &[&str],
) -> Vec<DrawnPiece> {
    let rendered = frame(
        budget::Rules::REFERENCE,
        &sprite_sets(),
        &SpriteFrameOrder::only(layer),
        requests,
    )
    .unwrap();
    Vec::from_iter(
        rendered
            .writes
            .iter()
            .map(|piece| crate::support::picture::drawn_piece(piece, names)),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    advance: Option<Participation>,
    samus: Option<[Px; 2]>,
    stage: Option<Stage>,
    ridley_outcome: Option<RidleyOutcome>,
    random: Option<u16>,
    shaking: Option<u16>,
    after: After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredShow {
    phase: PhaseName,
    hold: Frames,
    figure: Figure,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InvalidRestore {
    at: AtName,
    row: RowName,
    kind: Option<DoorKind>,
    facing: Option<Side>,
    phase: Option<PhaseName>,
    step: Option<u8>,
    hold: u32,
    door_kind: Option<DoorKind>,
    door_facing: Option<Side>,
    counter: Option<Times>,
}

#[derive(Debug, Deserialize)]
enum AtName {
    Before,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RowName {
    Entry,
    Show,
    Signal,
    Choice,
    Jump,
    BeyondEnd,
}

struct Played {
    actors: StationActors,
    states: Vec<CeresDoor>,
}

struct Receipt {
    actors: StationActors,
    turn: Run,
}

struct TurnContent {
    rules: Rules,
    program: DoorProgram,
}

impl DoorProgramVector {
    pub(crate) fn check(&self) {
        match &self.content_admission {
            Some(edits) => {
                assert_eq!(self.door.as_ref().map(|door| door.position), None);
                assert_eq!(self.steps.as_ref().map(Vec::len), None);
                assert_eq!(self.invalid.as_ref().map(Vec::len), None);
                check_content_edits(edits);
            }
            None => self.check_door(),
        }
    }

    fn check_door(&self) {
        let door = self.door.as_ref().unwrap();
        let mut fixture = reference_rows();
        let variant = door_variant(door.kind, door.facing);
        if let Some(authored) = &self.authored_show {
            authored.change(&mut fixture, variant);
        }
        let program = fixture.admit().unwrap();
        match &self.invalid {
            Some(rejections) => self.check_rejections(door, rejections, &program),
            None => self.check_presentations(door, &program, variant),
        }
    }

    fn check_presentations(&self, door: &DoorRow, program: &DoorProgram, variant: DoorVariant) {
        let before = self.before.as_ref().unwrap();
        let restored_door = restored(
            program,
            DoorRestore {
                variant,
                position: position(door.position),
                phase: phase(before.phase, before.step),
                hold: wait(before.wait),
            },
        );
        let steps = self.steps.as_ref().unwrap();
        let content = TurnContent {
            rules: self.turn_rules(restored_door.kind()),
            program: program.clone(),
        };
        let states = self.check_turns(roster(restored_door), steps, &content);
        if let Some(art) = &self.borrowed_art {
            let (_, visited) = states.split_first().unwrap();
            art.check_presentations(visited, program);
        }
        self.check_resumes(steps, &states, &content);
    }

    fn turn_rules(&self, kind: DoorKind) -> Rules {
        let base = rules(&self.rules);
        match self.radius {
            Some(radius) => Rules {
                door_radii: base
                    .door_radii
                    .map(|door, reach| door_radius(door, Changed { kind, radius }, reach)),
                ..base
            },
            None => base,
        }
    }

    fn check_resumes(&self, steps: &[Opportunity], states: &[CeresDoor], content: &TurnContent) {
        for &point in self.restore_after.as_ref().unwrap() {
            let remaining = steps.get(point..).expect("restore turn within the program");
            let expected = states.get(point..).expect("recorded door state suffix");
            let &saved = expected
                .first()
                .expect("the suffix starts at the saved turn");
            let restored = round_trip(saved, &content.program);
            let resumed = self.check_turns(restored, remaining, content);
            assert_eq!(resumed, expected, "{}: resume at {point}", self.id);
        }
    }

    fn check_rejections(
        &self,
        door: &DoorRow,
        rejections: &[InvalidRestore],
        program: &DoorProgram,
    ) {
        assert_eq!(self.before, None);
        assert_eq!(self.steps.as_ref().map(Vec::len), None);
        assert_eq!(self.restore_after, None);
        for invalid in rejections {
            invalid.check(door, program);
        }
    }

    fn check_turns(
        &self,
        actors: StationActors,
        steps: &[Opportunity],
        content: &TurnContent,
    ) -> Vec<CeresDoor> {
        let first = actors.doors().next().copied().unwrap();
        let played = Played {
            states: Vec::from([first]),
            actors,
        };
        steps
            .iter()
            .fold(played, |run, step| self.check_turn(run, step, content))
            .states
    }

    fn check_turn(
        &self,
        Played { actors, states }: Played,
        step: &Opportunity,
        content: &TurnContent,
    ) -> Played {
        let Receipt {
            actors: played,
            turn,
        } = step.receipt(actors, self.samus.unwrap(), content);
        let door = states.last().copied().unwrap();
        assert_eq!(
            turn.door.variant, door.variant,
            "{}: door variant at {:?}",
            self.id, door.cursor
        );
        assert_eq!(
            turn.door.position, door.position,
            "{}: door position at {:?}",
            self.id, door.cursor
        );
        let contact_rules = self.radius.map(|_| &content.rules);
        let actual = observe(&turn, contact_rules, &content.program);
        assert_eq!(actual, step.after, "{}: {:?}", self.id, turn.door.cursor);
        Played {
            actors: played,
            states: states.into_iter().chain([turn.door]).collect(),
        }
    }
}

impl Opportunity {
    fn receipt(
        &self,
        actors: StationActors,
        default_samus: [Px; 2],
        content: &TurnContent,
    ) -> Receipt {
        if self.advance == Some(Participation::Skipped) {
            let door = actors.doors().next().copied().unwrap();
            Receipt {
                turn: Run {
                    door,
                    sounds: Vec::new(),
                    shake: None,
                },
                actors,
            }
        } else {
            let start = self.start(default_samus);
            let StationTurn {
                actors: next,
                frame,
            } = actors
                .take_turns_with(
                    &start,
                    DoorRules {
                        rules: content.rules,
                        program: &content.program,
                    },
                    no_actor_turn,
                )
                .unwrap();
            let [turn]: [Run; 1] = frame.door_runs().try_into().unwrap();
            Receipt { actors: next, turn }
        }
    }

    fn start(&self, default_samus: [Px; 2]) -> FrameStart {
        FrameStart {
            samus: position(self.samus.unwrap_or(default_samus)),
            presence: SamusPresence::InTheRoom,
            progress: StationProgress {
                stage: self.stage.unwrap_or(Stage::Calm),
                ridley: self.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated),
            },
            random: self.random.unwrap_or_default(),
            shake_frames_left: self.shaking.unwrap_or(0),
        }
    }
}

fn observe(turn: &Run, contact_rules: Option<&Rules>, program: &DoorProgram) -> After {
    let door = turn.door;
    let presentation = after(door, &turn.sounds, turn.shake, program);
    match contact_rules {
        Some(rules) => After {
            movement_contact: door.blocking(rules, program).map(MovementContactRow::of),
            power_contact: door.shot_contact(rules, program).map(PowerContactRow::of),
            ..presentation
        },
        None => presentation,
    }
}

impl AuthoredShow {
    fn change(&self, fixture: &mut FixtureRows, variant: DoorVariant) {
        let phase = phase(self.phase, None);
        let original = ShowFor::Exact(variant)
            .find(&fixture.rows, phase)
            .expect("the authored change names a show in the program");
        let presentation = Presentation {
            figure: Some(self.figure),
            ..original.shows.presentation()
        };
        let shows = DoorShow::new(
            variant,
            presentation,
            presentation.ridley_draw(variant.kind()),
        )
        .expect("a change of figure preserves the phase");
        let hold = match original.hold {
            DoorHold::Fixed(_) => DoorHold::Fixed(self.hold),
            DoorHold::Poll(_) => DoorHold::Poll(self.hold),
            DoorHold::Slide(_) => DoorHold::Slide(self.hold),
            DoorHold::Slam(_) => DoorHold::Slam(self.hold),
        };
        fixture.replace(original.at, Step::Show { shows, hold });
    }
}

struct Held {
    variant: DoorVariant,
    at: At,
    hold: Frames,
}

impl InvalidRestore {
    fn check(&self, door: &DoorRow, program: &DoorProgram) {
        let default_kind = door.kind;
        let default_facing = door.facing;
        let variant = door_variant(
            self.door_kind.unwrap_or(default_kind),
            self.door_facing.unwrap_or(default_facing),
        );
        let row_variant = door_variant(
            self.kind.unwrap_or(default_kind),
            self.facing.unwrap_or(default_facing),
        );
        let index = self.index(program, row_variant);
        let at = match self.at {
            AtName::Before => At::Before(index),
            AtName::On => At::On(index),
        };
        match u16::try_from(self.hold).ok().and_then(Frames::new) {
            Some(hold) => self.check_held(door, program, Held { variant, at, hold }),
            None => assert_eq!(
                u16::try_from(self.hold).ok().and_then(NonZeroU16::new),
                None
            ),
        }
    }

    fn check_held(&self, door: &DoorRow, program: &DoorProgram, Held { variant, at, hold }: Held) {
        let roster = roster(CeresDoor {
            variant,
            position: position(door.position),
            cursor: Cursor {
                at,
                hold,
                counter: self.counter,
            },
        });
        let saved = toml::from_str::<StationActors>(&toml::to_string(&roster).unwrap()).unwrap();
        assert_eq!(
            saved.admit(&ActorContent {
                doors: program,
                ..Programs::reference().content()
            }),
            Err(ActorRestoreRefusal::Door(actors::slots::Slot::FIRST)),
            "admitted {self:?}"
        );
    }

    fn index(&self, program: &DoorProgram, variant: DoorVariant) -> StepIndex {
        let rows = program.rows().steps();
        match self.row {
            RowName::Entry => program.entry(variant),
            RowName::BeyondEnd => StepIndex(rows.len()),
            RowName::Signal => {
                let StepIndex(first) = ShowFor::Exact(variant)
                    .find(program.rows(), Phase::Opening(Quarter::First))
                    .unwrap()
                    .at;
                let previous = first.checked_sub(1).unwrap();
                let signal = StepIndex(previous);
                let signal_row = program
                    .rows()
                    .step(signal)
                    .expect("expected the preceding cue");
                assert_eq!(signal_row, &Step::Signal(DoorSignal::OpeningSound));
                signal
            }
            RowName::Show | RowName::Choice | RowName::Jump => self.restore_index(program, variant),
        }
    }

    fn restore_index(&self, program: &DoorProgram, variant: DoorVariant) -> StepIndex {
        let phase = phase(self.phase.unwrap(), self.step);
        let named = ShowFor::Named {
            facing: variant.facing(),
            kind: self.kind,
        };
        let found = named.find(program.rows(), phase);
        assert_ne!(
            found.as_ref().map(|held| held.at),
            None,
            "no show for {self:?}"
        );
        let held = found.unwrap();
        if matches!(self.row, RowName::Show) {
            held.at
        } else {
            let next = held.at.next();
            let continuation = program
                .rows()
                .step(next)
                .expect("expected the continuation");
            assert_eq!(continuation_row(continuation), Some(self.row));
            next
        }
    }
}

const fn continuation_row(step: &Step<DoorFamily>) -> Option<RowName> {
    match step {
        Step::Family(_) => Some(RowName::Choice),
        Step::Goto(_) => Some(RowName::Jump),
        Step::Show { .. } | Step::Signal(_) | Step::Spawn(_) | Step::Repeat { .. } | Step::End => {
            None
        }
    }
}

#[derive(Clone, Copy)]
struct Changed {
    kind: DoorKind,
    radius: [u16; 2],
}

fn door_radius(door: DoorKind, changed: Changed, reach: Radius) -> Radius {
    if door == changed.kind {
        point(changed.radius)
    } else {
        reach
    }
}

fn roster(door: CeresDoor) -> StationActors {
    StationActors::new(Vec::from([StationActor::Room(RoomActor::Door(door))])).unwrap()
}

fn round_trip(door: CeresDoor, program: &DoorProgram) -> StationActors {
    let saved = toml::to_string(&roster(door)).unwrap();
    let restored: StationActors = toml::from_str(&saved).unwrap();
    assert_eq!(
        restored.admit(&ActorContent {
            doors: program,
            ..Programs::reference().content()
        }),
        Ok(())
    );
    assert_eq!(restored.doors().next(), Some(&door));
    restored
}

#[test]
fn a_reachable_placement_loop_fails_content_admission() {
    let mut fixture = reference_rows();
    let variant = DoorVariant::DoorRight;
    let entry = fixture.entries[variant];
    fixture.replace(entry, Step::Goto(entry));
    assert_eq!(fixture.admit(), None, "fixture.admit() must be None");
}

struct FirstDoorShow {
    variant: DoorVariant,
    phase: Phase,
}

const FIRST_SHOWS: [FirstDoorShow; 3] = [
    FirstDoorShow {
        variant: DoorVariant::DoorLeft,
        phase: Phase::Starting,
    },
    FirstDoorShow {
        variant: DoorVariant::DoorRight,
        phase: Phase::Starting,
    },
    FirstDoorShow {
        variant: DoorVariant::RidleyDoor,
        phase: Phase::Lingering,
    },
];

fn exact_show(reference: &DoorProgram, variant: DoorVariant, phase: Phase) -> StepIndex {
    ShowFor::Exact(variant)
        .find(reference.rows(), phase)
        .unwrap()
        .at
}

fn entering_first_shows() -> FixtureRows {
    let reference = crate::door_fixture::reference();
    let mut fixture = reference_rows();
    for FirstDoorShow { variant, phase } in FIRST_SHOWS {
        fixture.enter_at(variant, exact_show(&reference, variant, phase));
    }
    fixture
}

#[test]
fn placement_can_enter_its_first_show_directly() {
    let program = entering_first_shows().admit().unwrap();
    let samus = point([320, 144]);
    let inputs = Inputs {
        samus,
        stage: Stage::Calm,
        random: 0,
        shake_frames_left: 0,
        ridley: RidleyOutcome::Undefeated,
    };
    let rules = Rules::default();
    for FirstDoorShow {
        variant,
        phase: expected,
    } in FIRST_SHOWS
    {
        let door = CeresDoor::place(variant, samus, Stage::Calm, &program).door;
        let entry = program.entry(variant);
        assert_eq!(door.cursor.at, At::Before(entry));
        assert_eq!(door.presentation(&program).unwrap().phase, Phase::Placed);
        let restored = round_trip(door, &program);
        assert_eq!(restored.doors().next(), Some(&door));
        let turn = door.run(&inputs, &rules, &program).unwrap();
        assert_eq!(turn.door.cursor.at, At::On(entry));
        assert_eq!(turn.door.presentation(&program).unwrap().phase, expected);
    }
    let placed = CeresDoor::place(DoorVariant::DoorRight, samus, Stage::Calm, &program).door;
    assert_eq!(
        Some(placed.cursor).filter(|&cursor| program.can_admit(DoorVariant::RidleyDoor, cursor)),
        None
    );
}

struct InvalidFirstShow {
    placed: DoorVariant,
    assigned: DoorVariant,
    phase: Phase,
}

const INVALID_FIRST_SHOWS: [InvalidFirstShow; 5] = [
    InvalidFirstShow {
        placed: DoorVariant::DoorLeft,
        assigned: DoorVariant::DoorLeft,
        phase: Phase::Closed,
    },
    InvalidFirstShow {
        placed: DoorVariant::DoorLeft,
        assigned: DoorVariant::DoorRight,
        phase: Phase::Starting,
    },
    InvalidFirstShow {
        placed: DoorVariant::RidleyDoor,
        assigned: DoorVariant::DoorRight,
        phase: Phase::Starting,
    },
    InvalidFirstShow {
        placed: DoorVariant::ShaftDoor,
        assigned: DoorVariant::ShaftDoor,
        phase: Phase::Wall,
    },
    InvalidFirstShow {
        placed: DoorVariant::WallLeft,
        assigned: DoorVariant::WallLeft,
        phase: Phase::Standing,
    },
];

#[test]
fn a_direct_placement_requires_its_variant_and_first_phase() {
    let reference = crate::door_fixture::reference();
    for InvalidFirstShow {
        placed,
        assigned,
        phase,
    } in INVALID_FIRST_SHOWS
    {
        let mut fixture = reference_rows();
        fixture.enter_at(placed, exact_show(&reference, assigned, phase));
        assert_eq!(
            fixture.admit(),
            None,
            "{placed:?} before {phase:?} for {assigned:?}"
        );
    }
}

#[test]
fn power_shots_have_no_answer_for_unsupported_doors_or_an_invalid_cursor() {
    let program = crate::door_fixture::reference();
    let position = point([320, 144]);
    let ridley_door = restored(
        &program,
        DoorRestore::one_frame(DoorVariant::RidleyDoor, position, Phase::Locked),
    );
    let rules = Rules::default();
    assert_ne!(
        ridley_door.blocking(&rules, &program),
        None,
        "ridley_door.blocking(&rules, &program) must not be None"
    );
    assert_eq!(ridley_door.shot_contact(&rules, &program), None);
    let wall = CeresDoor::place(DoorVariant::WallLeft, position, Stage::Getaway, &program).door;
    assert_eq!(wall.shot_contact(&rules, &program), None);
    let placed = CeresDoor::place(DoorVariant::DoorRight, position, Stage::Calm, &program).door;
    assert_eq!(
        placed.shot_contact(&rules, &program),
        Some(DoorContact::WithoutFigure)
    );
    let placed_cursor = placed.cursor;
    let door = CeresDoor {
        cursor: Cursor {
            at: At::On(program.entry(placed.variant)),
            ..placed_cursor
        },
        ..placed
    };
    assert_eq!(
        Some(door.cursor).filter(|&cursor| program.can_admit(door.variant, cursor)),
        None
    );
    assert_eq!(door.shot_contact(&rules, &program), None);
}

fn no_actor_turn(
    _: actors::slots::Slot,
    _: &actors::population::roster::StationActor,
    _: u16,
) -> Option<actors::population::roster::ActorTurn> {
    None
}
