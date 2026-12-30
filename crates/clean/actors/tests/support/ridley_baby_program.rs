use crate::Admission;
use actors::ColourRun;
use actors::bosses::ridley::baby::{
    Baby, BabyChoice, BabyColours, BabyFamily, BabyFigure, BabyLook, BabyProgram, BabyShow,
    BabySignal,
};
use actors::bosses::ridley::colours::RidleyColours;
use actors::bosses::ridley::flight::Fight;
use actors::bosses::ridley::getaway::progress::GetawayState;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::bosses::ridley::phase::{RidleyPassage, RidleyPhase};
use actors::bosses::ridley::waking::RemainingTurns;
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, Drawn, RidleyFrame, RidleyRun, RidleySetup};
use actors::clock::Participation;
use actors::door::DoorProgram;
use actors::population::rules::Rules;
use enum_map::EnumMap;
use render::{Colour, ColourOwner, SeenColours};
use serde::Deserialize;
use sound::{CueId, EffectOffer, SoundGroup};
use types::Pair;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times};

use super::population::PALETTE_OWNERS;
use super::ridley_picture_program::{
    PlaybackCut, RecordedTurn, RidleyTrace, after_turn, round_trip,
};
use super::source::Source;
use crate::{frame, point, point_row};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum BabyRoutineName {
    New,
    Fidget,
    Glow,
}

pub(crate) struct BabyRoutinePosition {
    pub(crate) routine: BabyRoutineName,
    pub(crate) step: Option<usize>,
}

impl BabyRoutineName {
    pub(crate) fn figure(self, step: Option<usize>) -> Option<BabyFigure> {
        match self {
            Self::New => {
                assert_eq!(step, None, "a new baby has no figure");
                None
            }
            Self::Fidget => Some(BabyFigure::Fidget(step.unwrap())),
            Self::Glow => Some(BabyFigure::Glow(step.unwrap())),
        }
    }
}

impl BabyRoutinePosition {
    pub(crate) const fn from_figure(figure: Option<BabyFigure>) -> Self {
        match figure {
            None => Self {
                routine: BabyRoutineName::New,
                step: None,
            },
            Some(BabyFigure::Fidget(step)) => Self {
                routine: BabyRoutineName::Fidget,
                step: Some(step),
            },
            Some(BabyFigure::Glow(step)) => Self {
                routine: BabyRoutineName::Glow,
                step: Some(step),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredShow {
    routine: BabyRoutineName,
    step: usize,
    look: Option<BabyLook>,
    hold: Option<Frames>,
    colour: Option<BabyColours>,
}

impl AuthoredShow {
    fn edit(&self, rows: &mut Program<BabyFamily>) {
        let figure = self.routine.figure(Some(self.step)).unwrap();
        let at = named_show(figure, rows);
        let HeldBaby {
            shows: BabyShow {
                figure: shown,
                look,
            },
            hold,
        } = rows
            .step(at)
            .and_then(HeldBaby::read)
            .expect("an authored row names a show");
        let edited = Step::Show {
            shows: BabyShow {
                figure: shown,
                look: self.look.unwrap_or(look),
            },
            hold: self.hold.unwrap_or(hold),
        };

        replace_row(rows, at, edited);
        if let Some(colour) = self.colour {
            assert_eq!(figure, BabyFigure::Glow(self.step));
            let StepIndex(index) = at;
            recolour_entrance(rows, StepIndex(index.checked_sub(1).unwrap()), colour);
        }
    }
}

fn recolour_entrance(rows: &mut Program<BabyFamily>, entrance: StepIndex, colour: BabyColours) {
    assert_ne!(
        rows.step(entrance).and_then(signalled_colours),
        None,
        "a glow show follows its colour signal"
    );
    replace_row(rows, entrance, Step::Signal(BabySignal::Colours(colour)));
}

fn replace_row(rows: &mut Program<BabyFamily>, at: StepIndex, row: Step<BabyFamily>) {
    assert_ne!(rows.replace_step(at, row), None, "the edited row exists");
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedBaby {
    routine: BabyRoutineName,
    step: Option<usize>,
    hold: Option<Frames>,
    position: Option<[u16; 2]>,
}

impl SavedBaby {
    pub(crate) fn admitted(&self, program: &BabyProgram) -> Baby {
        let position = self.position.map(point);
        let baby = match (self.routine.figure(self.step), self.hold) {
            (None, None) => Some(Baby {
                position,
                ..Baby::NEW
            }),
            (Some(figure), Some(hold)) => Some(Baby {
                cursor: Some(Cursor {
                    at: At::On(figure.step(program).unwrap()),
                    hold,
                    counter: None,
                }),
                position,
            }),
            _ => None,
        }
        .expect("only a held baby names its remaining hold");
        baby.restore(program).unwrap()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum BossPhase {
    CoastingAbove,
    GetawayReady,
    FlyingPast,
}

impl BossPhase {
    fn observed(phase: RidleyPhase) -> Self {
        match phase {
            RidleyPhase::CoastingAbove(_) => Some(Self::CoastingAbove),
            RidleyPhase::Getaway(GetawayState::GetawayReady(_)) => Some(Self::GetawayReady),
            RidleyPhase::Getaway(GetawayState::FlyingPast(_)) => Some(Self::FlyingPast),
            RidleyPhase::Getaway(GetawayState::WarningReady)
            | RidleyPhase::Attacking(_)
            | RidleyPhase::Awake
            | RidleyPhase::BodyFading { .. }
            | RidleyPhase::EyeFading { .. }
            | RidleyPhase::Retreating
            | RidleyPhase::FakeRetreat
            | RidleyPhase::Holding
            | RidleyPhase::InFlight(_)
            | RidleyPhase::ReadyToRoar { .. }
            | RidleyPhase::Roaring { .. }
            | RidleyPhase::Waiting { .. } => None,
        }
        .expect("the boss is coasting above, ready or flying past")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BossStart {
    phase: BossPhase,
    coast_runs: u8,
    position: [u16; 2],
    fraction: [u8; 2],
}

impl BossStart {
    fn actor(&self, ridley: CeresRidley) -> CeresRidley {
        assert_eq!(self.phase, BossPhase::CoastingAbove);
        let [x, y] = self.fraction;
        CeresRidley {
            phase: RidleyPhase::CoastingAbove(RemainingTurns::new(self.coast_runs).unwrap()),
            picture: Some(super::ridley_picture_program::TAKEOFF_SETTLED),
            position: point(self.position),
            fraction: Pair { x, y },
            ..ridley
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum BabyEvent {
    Cry,
    #[serde(untagged)]
    Colours(BabyColours),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct BabyAfter {
    routine: BabyRoutineName,
    step: Option<usize>,
    hold: Option<Frames>,
    runs: Option<u16>,
    look: Option<BabyLook>,
    position: Option<[u16; 2]>,
    events: Vec<BabyEvent>,
    boss_phase: Option<BossPhase>,
}

fn baby_cry(offer: EffectOffer) -> BabyEvent {
    let result = super::effects::resolve(offer, CueId::CeresBabyCry);
    assert_eq!(
        (result.queue, result.allowance.cues()),
        (SoundGroup::Contact, 6)
    );
    BabyEvent::Cry
}

impl BabyAfter {
    fn check(
        &self,
        record: &RecordedTurn<Opportunity>,
        content: &RidleyContent,
        site: &PlaybackCut,
    ) {
        let PlaybackCut { id, cut } = site;
        let ridley = record.after;
        let run = record.receipt.as_ref();
        let baby = ridley.baby;
        let program = &content.baby_program;
        let show = baby.showing(program);
        let BabyRoutinePosition { routine, step } =
            BabyRoutinePosition::from_figure(show.map(|shown| shown.figure));
        let colours = run.and_then(|turn_result| turn_result.colours);
        let events = run
            .into_iter()
            .filter_map(|turn_result| turn_result.baby_cry)
            .map(baby_cry)
            .chain(colours.map(BabyEvent::Colours))
            .collect();
        let actual = Self {
            routine,
            step,
            hold: baby.cursor.map(|cursor| cursor.hold),
            runs: baby.runs_shown(program),
            look: show.map(|shown| shown.look),
            position: baby.position.map(point_row),
            events,
            boss_phase: self.boss_phase.map(|_| BossPhase::observed(ridley.phase)),
        };
        assert_eq!(&actual, self, "{id} cut {cut}: held baby");
        self.check_picture(record, content, site);
    }

    fn check_picture(
        &self,
        record: &RecordedTurn<Opportunity>,
        content: &RidleyContent,
        site: &PlaybackCut,
    ) {
        let PlaybackCut { id, cut } = site;
        let drawing = self
            .look
            .zip(self.position)
            .filter(|_| self.boss_phase != Some(BossPhase::FlyingPast))
            .map(|(look, position)| Drawn {
                look,
                position: point(position),
            });
        assert_eq!(
            record.after.drawing(content).baby,
            drawing,
            "{id} cut {cut}: draw"
        );
        let expected = self.events.iter().filter_map(|&event| match event {
            BabyEvent::Colours(colours) => Some(baby_run(content, colours)),
            BabyEvent::Cry => None,
        });
        let actual = record
            .receipt
            .iter()
            .flat_map(|turn_result| turn_result.colour_runs(content, PALETTE_OWNERS))
            .filter(|laid| laid.set == RidleyColours::Baby)
            .map(|laid| laid.run);
        assert_eq!(
            Vec::from_iter(actual),
            Vec::from_iter(expected),
            "{id} cut {cut}: the baby's palette run"
        );
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    advance: Option<Participation>,
    body: Option<[u16; 2]>,
    random: Option<u16>,
    after: BabyAfter,
}

impl Opportunity {
    fn run(&self, ridley: CeresRidley, cut: usize, setup: RidleySetup<'_>) -> Option<RidleyRun> {
        match self.advance {
            Some(Participation::Skipped) => None,
            Some(Participation::Ran) | None => Some(self.offered(ridley, cut, setup)),
        }
    }

    fn offered(&self, ridley: CeresRidley, cut: usize, setup: RidleySetup<'_>) -> RidleyRun {
        let random = self.random.unwrap_or_default();
        let base = frame(
            cut.try_into().unwrap(),
            random,
            None,
            Fight {
                her_energy: 99,
                hits_taken: 0,
            },
        );
        match self.body {
            Some(body) => {
                let moved = CeresRidley {
                    position: point(body),
                    ..ridley
                };
                let frame = RidleyFrame {
                    passage: RidleyPassage::UnderWay,
                    ..base
                };
                moved.run(frame, setup)
            }
            None => ridley.run(base, setup),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum SavedForm {
    Cursor,
    Settled,
    New,
}

#[derive(Debug, Deserialize)]
enum CursorPlace {
    Before,
    On,
}

#[derive(Debug, Deserialize)]
enum ProgramRow {
    Choice,
    FirstGlowColour,
    BeyondEnd,
}

impl ProgramRow {
    fn index(&self, program: &BabyProgram) -> StepIndex {
        match self {
            Self::BeyondEnd => StepIndex(program.rows().steps().len()),
            Self::Choice => StepIndex(
                program
                    .rows()
                    .steps()
                    .iter()
                    .position(is_parity_choice)
                    .unwrap(),
            ),
            Self::FirstGlowColour => StepIndex(
                program
                    .rows()
                    .steps()
                    .iter()
                    .position(|row| matches!(row, Step::Signal(BabySignal::Colours(_))))
                    .unwrap(),
            ),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusedBaby {
    form: SavedForm,
    at: Option<CursorPlace>,
    routine: Option<BabyRoutineName>,
    step: Option<usize>,
    row: Option<ProgramRow>,
    hold: Option<u16>,
    repeat: Option<Times>,
    position: Option<[u16; 2]>,
}

impl RefusedBaby {
    fn figure(&self) -> BabyFigure {
        self.routine.unwrap().figure(self.step).unwrap()
    }

    fn check(&self, content: &RidleyContent) {
        let program = &content.baby_program;
        match self.form {
            SavedForm::Cursor => self.check_cursor(content),
            SavedForm::Settled => {
                let index = self.figure().step(program).unwrap();
                let saved = format!("cursor = {{ Settled = {} }}", index.0);
                assert_ne!(
                    toml::from_str::<Baby>(&saved).err(),
                    None,
                    "admitted {self:?}"
                );
            }
            SavedForm::New => self.check_new(content),
        }
    }

    fn check_new(&self, content: &RidleyContent) {
        match self.hold {
            Some(hold) => {
                let saved = format!("hold = {hold}");
                assert_ne!(
                    toml::from_str::<Baby>(&saved).err(),
                    None,
                    "admitted {self:?}"
                );
            }
            None => {
                let ridley = CeresRidley {
                    baby: Baby {
                        position: Some(point(self.position.unwrap())),
                        ..Baby::NEW
                    },
                    ..placed()
                };
                assert_eq!(
                    round_trip(ridley, content).map(|admitted| admitted.baby.position),
                    None,
                    "admitted {self:?}"
                );
            }
        }
    }

    fn index(&self, program: &BabyProgram) -> StepIndex {
        match &self.row {
            Some(row) => row.index(program),
            None => self.figure().step(program).unwrap(),
        }
    }

    fn check_cursor(&self, content: &RidleyContent) {
        let program = &content.baby_program;
        let index = self.index(program);
        match Frames::new(self.hold.unwrap()) {
            Some(hold) => self.check_held(content, index, hold),
            None => assert_eq!(self.hold, Some(0)),
        }
    }

    fn check_held(&self, content: &RidleyContent, index: StepIndex, hold: Frames) {
        let at = match self.at.as_ref().unwrap() {
            CursorPlace::Before => At::Before(index),
            CursorPlace::On => At::On(index),
        };
        let ridley = CeresRidley {
            baby: Baby {
                cursor: Some(Cursor {
                    at,
                    hold,
                    counter: self.repeat,
                }),
                position: self.position.map(point),
            },
            ..placed()
        };
        assert_eq!(
            round_trip(ridley, content).map(|admitted| admitted.baby.cursor),
            None,
            "admitted {self:?}"
        );
    }
}

fn baby_run(content: &RidleyContent, colours: BabyColours) -> ColourRun {
    let SeenColours(seen) = content.baby_sets[colours];
    ColourRun {
        over: ColourOwner::Actor(PALETTE_OWNERS.baby),
        colours: seen.to_vec(),
    }
}

fn named_show(figure: BabyFigure, rows: &Program<BabyFamily>) -> StepIndex {
    StepIndex(
        rows.steps()
            .iter()
            .position(|row| matches!(row, Step::Show { shows, .. } if shows.figure == figure))
            .unwrap(),
    )
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum NamedRow {
    FirstFidget,
    Choice,
    BeyondEnd,
}

impl NamedRow {
    fn index(self, rows: &Program<BabyFamily>) -> StepIndex {
        match self {
            Self::FirstFidget => named_show(BabyFigure::Fidget(0), rows),
            Self::Choice => StepIndex(rows.steps().iter().position(is_parity_choice).unwrap()),
            Self::BeyondEnd => StepIndex(rows.steps().len()),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "edit", deny_unknown_fields)]
enum BabyEdit {
    Repeat {
        after: NamedRow,
        target: NamedRow,
        count: Times,
        admitted: Admission,
    },
    End {
        after: NamedRow,
        admitted: Admission,
    },
    OddChoice {
        target: NamedRow,
        admitted: Admission,
    },
    EvenChoice {
        target: NamedRow,
        admitted: Admission,
    },
    DuplicateName {
        routine: BabyRoutineName,
        step: usize,
        name: usize,
        admitted: Admission,
    },
}

impl BabyEdit {
    fn check(self) {
        let mut rows = crate::ridley_fixture::baby_rows();
        let admitted = match self {
            Self::Repeat {
                after,
                target,
                count,
                admitted,
            } => {
                insert_repeat(&mut rows, after, target, count);
                admitted
            }
            Self::End { after, admitted } => {
                let index = after.index(&rows).next();
                insert_step(&mut rows, index, Step::End);
                admitted
            }
            Self::OddChoice { target, admitted } => {
                let odd = target.index(&rows);
                retarget_odd(&mut rows, odd);
                admitted
            }
            Self::EvenChoice { target, admitted } => {
                let even = target.index(&rows);
                retarget_even(&mut rows, even);
                admitted
            }
            Self::DuplicateName {
                routine,
                step,
                name,
                admitted,
            } => {
                rename_duplicate(&mut rows, routine, Rename { step, name });
                admitted
            }
        };
        self.check_admission(rows, admitted);
    }

    fn check_admission(&self, rows: Program<BabyFamily>, admitted: Admission) {
        assert_eq!(
            BabyProgram::new(rows).is_some(),
            admitted == Admission::Admitted,
            "{self:?}"
        );
    }
}

fn insert_repeat(rows: &mut Program<BabyFamily>, after: NamedRow, target: NamedRow, count: Times) {
    let from = target.index(rows);
    let index = after.index(rows).next();
    insert_step(rows, index, Step::Repeat { from, times: count });
}

#[derive(Clone, Copy)]
struct Rename {
    step: usize,
    name: usize,
}

fn rename_duplicate(rows: &mut Program<BabyFamily>, routine: BabyRoutineName, rename: Rename) {
    let index = named_show(routine.figure(Some(rename.step)).unwrap(), rows);
    let renamed = routine.figure(Some(rename.name)).unwrap();
    let HeldBaby { shows, hold } = rows
        .step(index)
        .and_then(HeldBaby::read)
        .expect("the edit names a show");
    let show = BabyShow {
        figure: renamed,
        ..shows
    };
    replace_row(rows, index, Step::Show { shows: show, hold });
}

fn retarget_odd(rows: &mut Program<BabyFamily>, odd: StepIndex) {
    let ParityRow { at, choice } = parity_row(rows);
    replace_row(rows, at, Step::Family(BabyChoice { odd, ..choice }));
}

fn retarget_even(rows: &mut Program<BabyFamily>, even: StepIndex) {
    let ParityRow { at, choice } = parity_row(rows);
    replace_row(rows, at, Step::Family(BabyChoice { even, ..choice }));
}

fn is_parity_choice(row: &Step<BabyFamily>) -> bool {
    matches!(row, Step::Family(_))
}

struct ParityRow {
    at: StepIndex,
    choice: BabyChoice,
}

fn parity_row(rows: &Program<BabyFamily>) -> ParityRow {
    let at = rows
        .steps()
        .iter()
        .position(is_parity_choice)
        .expect("the row is the parity choice");
    let choice = rows.steps().get(at).and_then(parity_of);
    ParityRow {
        at: StepIndex(at),
        choice: choice.expect("the row is the parity choice"),
    }
}

const fn parity_of(row: &Step<BabyFamily>) -> Option<BabyChoice> {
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

const fn signalled_colours(row: &Step<BabyFamily>) -> Option<BabyColours> {
    match row {
        &Step::Signal(BabySignal::Colours(colours)) => Some(colours),
        Step::Signal(BabySignal::Cry)
        | Step::Show { .. }
        | Step::Family(_)
        | Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Spawn(_)
        | Step::End => None,
    }
}

#[derive(Clone, Copy)]
struct HeldBaby {
    shows: BabyShow,
    hold: Frames,
}

impl HeldBaby {
    const fn read(row: &Step<BabyFamily>) -> Option<Self> {
        match row {
            &Step::Show { shows, hold } => Some(Self { shows, hold }),
            Step::Family(_)
            | Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::End => None,
        }
    }
}

fn check_invalid(rows: &vector_file::NonEmpty<RefusedBaby>, content: &RidleyContent) {
    for row in rows {
        row.check(content);
    }
}

fn check_content_edits(edits: &vector_file::NonEmpty<BabyEdit>) {
    for edit in edits {
        edit.check();
    }
}

fn insert_step(program: &mut Program<BabyFamily>, index: StepIndex, step: Step<BabyFamily>) {
    let shift = |target: StepIndex| {
        if target >= index {
            target.next()
        } else {
            target
        }
    };
    let Program(rows) = program;
    for row in rows.iter_mut() {
        *row = match *row {
            Step::Family(BabyChoice { odd, even }) => Step::Family(BabyChoice {
                odd: shift(odd),
                even: shift(even),
            }),
            Step::Goto(target) => Step::Goto(shift(target)),
            Step::Show { .. }
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::End => row.clone(),
        };
    }
    let StepIndex(at) = index;
    rows.insert(at, step);
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BabyProgramVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    #[serde(default)]
    authored: Vec<AuthoredShow>,
    case: BabyCase,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum BabyCase {
    Trace(BabyTrace),
    Invalid(vector_file::NonEmpty<RefusedBaby>),
    Content(vector_file::NonEmpty<BabyEdit>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BabyTrace {
    before: SavedBaby,
    boss: Option<BossStart>,
    steps: vector_file::NonEmpty<Opportunity>,
    restore_after: vector_file::NonEmpty<usize>,
}

fn placed() -> CeresRidley {
    CeresRidley::place(RidleyOutcome::Undefeated)
        .unwrap()
        .ridley
}

fn with_palette(reference: &RidleyContent) -> RidleyContent {
    RidleyContent {
        baby_sets: EnumMap::from_fn(test_glow),
        ..reference.clone()
    }
}

fn test_glow(colours: BabyColours) -> SeenColours {
    let shade = match colours {
        BabyColours::Glow1 => 41,
        BabyColours::Glow2 => 42,
        BabyColours::Glow3 => 43,
        BabyColours::Rest => 44,
    };
    let colour = Colour::new(shade).unwrap();
    SeenColours([colour; 15])
}

impl BabyProgramVector {
    pub(crate) fn check(&self, reference: &RidleyContent, doors: &DoorProgram, rules: Rules) {
        let palette = with_palette(reference);
        let mut rows = reference.baby_program.rows().clone();
        for row in &self.authored {
            row.edit(&mut rows);
        }
        let content = RidleyContent {
            baby_program: BabyProgram::new(rows).unwrap(),
            ..palette
        };
        match &self.case {
            BabyCase::Invalid(invalid) => check_invalid(invalid, &content),
            BabyCase::Content(edits) => check_content_edits(edits),
            BabyCase::Trace(trace) => trace.check(
                &self.id,
                RidleySetup {
                    content: &content,
                    rules,
                    door_program: doors,
                },
            ),
        }
    }
}

impl BabyTrace {
    fn initial(&self, content: &RidleyContent) -> CeresRidley {
        let with_baby = CeresRidley {
            baby: self.before.admitted(&content.baby_program),
            ..placed()
        };
        match &self.boss {
            Some(active) => active.actor(with_baby),
            None => with_baby,
        }
    }

    fn check(&self, id: &str, turn_content: RidleySetup<'_>) {
        let Self {
            boss,
            steps,
            restore_after,
            ..
        } = self;
        let content = turn_content.content;
        let mut trace = RidleyTrace {
            id: id.to_owned(),
            initial: self.initial(content),
            turns: Vec::new(),
        };
        for (index, turn) in steps.iter().enumerate() {
            let cut = index.saturating_add(1);
            assert_eq!(turn.body.is_none(), boss.is_some());
            assert_eq!(turn.after.boss_phase.is_some(), boss.is_some());
            let prior = trace.latest();
            let run = turn.run(prior, cut, turn_content);
            let record = RecordedTurn {
                row: turn.clone(),
                after: after_turn(prior, run.as_ref()),
                receipt: run,
            };
            let site = PlaybackCut {
                id: id.to_owned(),
                cut,
            };
            turn.after.check(&record, turn_content.content, &site);
            trace.turns.push(record);
        }
        let replay_turn = |turn: &Opportunity, current, step: usize| {
            turn.run(current, step.strict_add(1), turn_content)
        };
        for &start in restore_after {
            trace.check_replay(start, content, replay_turn);
        }
    }
}

struct BabyHoldCase {
    remaining: u16,
    expected_runs: u16,
}

const BABY_HOLDS: [BabyHoldCase; 4] = [
    BabyHoldCase {
        remaining: 65_535,
        expected_runs: 1,
    },
    BabyHoldCase {
        remaining: 65_534,
        expected_runs: 2,
    },
    BabyHoldCase {
        remaining: 2,
        expected_runs: 65_534,
    },
    BabyHoldCase {
        remaining: 1,
        expected_runs: 65_535,
    },
];

pub(crate) fn check_longest_hold() {
    let mut rows = crate::ridley_fixture::baby_rows();
    AuthoredShow {
        routine: BabyRoutineName::Fidget,
        step: 0,
        look: Some(BabyLook::Third),
        hold: Frames::new(u16::MAX),
        colour: None,
    }
    .edit(&mut rows);
    let program = BabyProgram::new(rows).unwrap();
    let run = CeresRidley {
        position: point([1, 65_535]),
        ..placed()
    }
    .hold_baby(0, &program);
    assert_eq!(run.ridley.baby.cursor.unwrap().hold.get(), 65_535);
    assert_eq!(run.ridley.baby.position, Some(point([65_521, 21])));
    assert_eq!((run.sounds, run.colours), (Vec::<EffectOffer>::new(), None));
    let at = At::On(BabyFigure::Fidget(0).step(&program).unwrap());
    for BabyHoldCase {
        remaining: hold,
        expected_runs: runs,
    } in BABY_HOLDS
    {
        let baby = Baby {
            cursor: Some(Cursor {
                at,
                hold: Frames::new(hold).unwrap(),
                counter: None,
            }),
            position: None,
        };
        let restored = toml::from_str::<Baby>(&toml::to_string(&baby).unwrap()).unwrap();
        assert_eq!(restored.restore(&program), Some(baby));
        assert_eq!(restored.runs_shown(&program), Some(runs));
        assert_eq!(restored.showing(&program).unwrap().look, BabyLook::Third);
    }
}
