use crate::support::admission::Programs;
use actors::bosses::ridley::RidleySetup;
use actors::bosses::ridley::waking::RemainingTurns;
use actors::population::ActorContent;
use core::num::Wrapping;
use vector_file::NonEmpty;

use actors::bosses::ridley::baby::{Baby, BabyFamily, BabyFigure};
use actors::bosses::ridley::fight::picture::FightPictureInputs;
use actors::bosses::ridley::flight::Fight;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::bosses::ridley::phase::{Attack, FlightPhase, RidleyPassage, RidleyPhase};
use actors::bosses::ridley::picture_program::{
    PictureFamily, PictureHold, PictureProgramKind, PictureProgress, PictureSignal, RidleyPicture,
    RidleyPictureShow, RidleyPictures, RoarPresence,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, Drawn, RidleyFrame, RidleyRun};
use actors::door::DoorProgram;
use actors::population::inputs::GameFrames;
use actors::population::roster::{HeadActor, StationActor, StationActors};
use actors::population::rules::Rules;
use serde::Deserialize;
use sound::{CueId, EffectOffer};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times};
use types::{Pair, Px};

use crate::{Admission, Roaring, ridley_fixture};
use actors::clock::Participation;

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum RidleyPhaseName {
    Awake,
    CoastingAbove,
    GetawayReady,
    BodyFading,
    EyeFading,
    FakeRetreat,
    Fireballs,
    TakingOff,
    Holding,
    Hovering,
    Lunge,
    ReadyToRoar,
    Retreating,
    Rising,
    Roaring,
    Slowing,
    Swoop,
    Waiting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RowName {
    Waiting,
    Cue,
    Opening,
    Wide,
    Closing,
    Resting,
    Poised,
    FirstHop,
    SecondHop,
    Lift,
    Raised,
    Settled,
    BeyondEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PictureEvent {
    Cue,
    Hop,
    Lift,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShowRow {
    program: PictureProgramKind,
    row: RowName,
    hold: Option<Frames>,
}

pub(crate) const ROAR_SETTLED: RidleyPicture = RidleyPicture {
    program: PictureProgramKind::Roar,
    progress: PictureProgress::Settled,
};

pub(super) const TAKEOFF_SETTLED: RidleyPicture = RidleyPicture {
    program: PictureProgramKind::Takeoff,
    progress: PictureProgress::Settled,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredRow {
    program: PictureProgramKind,
    row: RowName,
    hold: Option<u16>,
    look: Option<RidleyLook>,
    hop: Option<[i16; 2]>,
    lift_speed: Option<i16>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    phase: RidleyPhaseName,
    position: [u16; 2],
    fraction: [u8; 2],
    speed: [i16; 2],
    baby_held: [u16; 2],
    wait: Option<u8>,
    show: Option<ShowRow>,
    look: Option<RidleyLook>,
    roaring: Option<Roaring>,
    events: Option<Vec<PictureEvent>>,
    parts_anchor: Option<[u16; 2]>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnRow {
    advance: Option<Participation>,
    random: Option<u16>,
    fight: Option<Fight>,
    after: Snapshot,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum SavedForm {
    Timed,
    Settled,
    Absent,
}

#[derive(Clone, Copy)]
enum PicturedForm {
    Timed,
    Settled,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum CursorPlace {
    Before,
    On,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InvalidRow {
    phase: RidleyPhaseName,
    program: Option<PictureProgramKind>,
    row: Option<RowName>,
    at: Option<CursorPlace>,
    hold: Option<u16>,
    count: Option<u16>,
    form: Option<SavedForm>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PictureProgramVector {
    pub id: String,
    pub entries: Vec<String>,
    #[serde(default)]
    authored: Vec<AuthoredRow>,
    case: PictureCase,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum PictureCase {
    Trace(PictureTrace),
    Invalid(vector_file::NonEmpty<InvalidRow>),
    Content(vector_file::NonEmpty<PictureEdit>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureTrace {
    before: Snapshot,
    restore_after: NonEmpty<usize>,
    steps: vector_file::NonEmpty<TurnRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureEdit {
    program: PictureProgramKind,
    remove: Option<PictureEvent>,
    add: Option<PictureEvent>,
    before: Option<RowName>,
    move_hop_from: Option<RowName>,
    row: Option<RowName>,
    presence: Option<RoarPresence>,
    admitted: Admission,
}

impl PictureEdit {
    fn check(&self) {
        let mut roar = ridley_fixture::rows(PictureProgramKind::Roar);
        let mut takeoff = ridley_fixture::rows(PictureProgramKind::Takeoff);
        let program = match self.program {
            PictureProgramKind::Roar => &mut roar,
            PictureProgramKind::Takeoff => &mut takeoff,
        };
        let Program(rows) = program;
        if let Some(remove) = self.remove {
            let StepIndex(index) = remove.signal_index(rows);
            let _ = rows.remove(index);
        }
        if let Some(add) = self.add {
            let StepIndex(before) = step_index(self.program, self.before.unwrap(), rows);
            let signal = match add {
                PictureEvent::Cue => PictureSignal::Roar,
                PictureEvent::Hop => PictureSignal::Hop(Pair { x: 2, y: -3 }),
                PictureEvent::Lift => PictureSignal::Lift(-320),
            };
            rows.insert(before, Step::Signal(signal));
        }
        if let Some(from) = self.move_hop_from {
            self.move_hop(program, from);
        }
        if let Some(row) = self.row {
            self.change_presence(program, row);
        }
        assert_eq!(
            RidleyPictures::new(roar, takeoff).is_some(),
            self.admitted == Admission::Admitted,
            "{self:?}"
        );
    }

    fn move_hop(&self, rows: &mut Program<PictureFamily>, from: RowName) {
        let entrance = |program: &Program<PictureFamily>, row| {
            let StepIndex(show) = step_index(self.program, row, program.steps());
            let index = show.checked_sub(1).unwrap();
            assert_eq!(
                program.steps().get(index).and_then(signalled_event),
                Some(PictureEvent::Hop)
            );
            index
        };
        let entrance_row = entrance(rows, from);
        let Program(steps) = rows;
        let hop = steps.remove(entrance_row);
        let to = entrance(rows, self.before.unwrap());
        let Program(destination) = rows;
        destination.insert(to, hop);
    }

    fn change_presence(&self, rows: &mut Program<PictureFamily>, row: RowName) {
        let at = step_index(self.program, row, rows.steps());
        let HeldPicture { shows, hold } = rows
            .step(at)
            .and_then(HeldPicture::read)
            .expect("the edit names a held show");
        let changed = RidleyPictureShow {
            roaring: self.presence.unwrap(),
            ..shows
        };
        let held = HeldPicture {
            shows: changed,
            hold,
        };
        replace_row(rows, at, held.step());
    }
}

impl PictureEvent {
    fn signal_index(self, rows: &[Step<PictureFamily>]) -> StepIndex {
        StepIndex(
            rows.iter()
                .position(|step| signalled_event(step) == Some(self))
                .unwrap(),
        )
    }
}

const fn signalled_event(step: &Step<PictureFamily>) -> Option<PictureEvent> {
    match step {
        Step::Signal(PictureSignal::Lift(_)) => Some(PictureEvent::Lift),
        Step::Signal(PictureSignal::Hop(_)) => Some(PictureEvent::Hop),
        Step::Signal(PictureSignal::Roar) => Some(PictureEvent::Cue),
        Step::Show { .. }
        | Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Spawn(_)
        | Step::Family(_)
        | Step::End => None,
    }
}

#[test]
fn roar_cue_must_enter_opening() {
    let kind = PictureProgramKind::Roar;
    let mut roar = ridley_fixture::rows(kind);
    let takeoff = ridley_fixture::rows(PictureProgramKind::Takeoff);
    let opening = step_index(kind, RowName::Opening, roar.steps());
    widen_opening(&mut roar, opening);
    assert_ne!(
        RidleyPictures::new(roar.clone(), takeoff.clone()),
        None,
        "RidleyPictures::new(roar.clone(), takeoff.clone()) must not be None"
    );

    quiet_opening(&mut roar, opening);
    let Program(rows) = &mut roar;
    let StepIndex(cue_at) = PictureEvent::Cue.signal_index(rows);
    let cue = rows.remove(cue_at);
    let StepIndex(wide) = step_index(kind, RowName::Wide, rows);
    rows.insert(wide, cue);

    assert_eq!(
        RidleyPictures::new(roar, takeoff),
        None,
        "RidleyPictures::new(roar, takeoff) must be None"
    );
}

fn widen_opening(roar: &mut Program<PictureFamily>, opening: StepIndex) {
    let HeldPicture { shows, .. } = roar
        .step(opening)
        .and_then(HeldPicture::read)
        .expect("Opening names a timed show");
    let wide = HeldPicture {
        shows: RidleyPictureShow {
            look: RidleyLook::Wide,
            ..shows
        },
        hold: PictureHold::Timed(Frames::of::<3>()),
    };
    replace_row(roar, opening, wide.step());
}

fn quiet_opening(roar: &mut Program<PictureFamily>, opening: StepIndex) {
    let HeldPicture { shows, hold } = roar
        .step(opening)
        .and_then(HeldPicture::read)
        .expect("Opening names a show");
    let quiet = HeldPicture {
        shows: RidleyPictureShow {
            roaring: RoarPresence::Quiet,
            ..shows
        },
        hold,
    };
    replace_row(roar, opening, quiet.step());
}

fn check_invalid(rows: &vector_file::NonEmpty<InvalidRow>, content: &RidleyContent) {
    for row in rows {
        row.check(content);
    }
}

fn check_content_edits(edits: &vector_file::NonEmpty<PictureEdit>) {
    for edit in edits {
        edit.check();
    }
}

fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

pub(super) fn phase(name: RidleyPhaseName, wait: Option<u8>) -> RidleyPhase {
    match name {
        RidleyPhaseName::ReadyToRoar => RidleyPhase::ReadyToRoar {
            wait: RemainingTurns::new(wait.unwrap()).unwrap(),
        },
        RidleyPhaseName::Roaring => RidleyPhase::Roaring {
            wait: RemainingTurns::new(wait.unwrap()).unwrap(),
        },
        RidleyPhaseName::TakingOff
        | RidleyPhaseName::Rising
        | RidleyPhaseName::Hovering
        | RidleyPhaseName::Retreating
        | RidleyPhaseName::FakeRetreat
        | RidleyPhaseName::Lunge
        | RidleyPhaseName::Awake
        | RidleyPhaseName::CoastingAbove
        | RidleyPhaseName::GetawayReady
        | RidleyPhaseName::BodyFading
        | RidleyPhaseName::EyeFading
        | RidleyPhaseName::Fireballs
        | RidleyPhaseName::Holding
        | RidleyPhaseName::Slowing
        | RidleyPhaseName::Swoop
        | RidleyPhaseName::Waiting => waitless_phase(name, wait),
    }
}

fn waitless_phase(name: RidleyPhaseName, wait: Option<u8>) -> RidleyPhase {
    let phase = match name {
        RidleyPhaseName::TakingOff => Some(RidleyPhase::InFlight(FlightPhase::TakingOff)),
        RidleyPhaseName::Rising => Some(RidleyPhase::InFlight(FlightPhase::Rising)),
        RidleyPhaseName::Hovering => Some(RidleyPhase::InFlight(FlightPhase::Hovering)),
        RidleyPhaseName::Retreating => Some(RidleyPhase::Retreating),
        RidleyPhaseName::FakeRetreat => Some(RidleyPhase::FakeRetreat),
        RidleyPhaseName::Lunge => Some(RidleyPhase::Attacking(Attack::Lunge)),
        RidleyPhaseName::ReadyToRoar
        | RidleyPhaseName::Roaring
        | RidleyPhaseName::Awake
        | RidleyPhaseName::CoastingAbove
        | RidleyPhaseName::GetawayReady
        | RidleyPhaseName::BodyFading
        | RidleyPhaseName::EyeFading
        | RidleyPhaseName::Fireballs
        | RidleyPhaseName::Holding
        | RidleyPhaseName::Slowing
        | RidleyPhaseName::Swoop
        | RidleyPhaseName::Waiting => None,
    };
    assert_ne!(phase, None, "unexpected picture checkpoint phase {name:?}");
    assert_eq!(wait, None, "phase {name:?} has no wait");
    phase.unwrap()
}

#[derive(Debug, PartialEq, Eq)]
enum RowSelection {
    ShowOrdinal(usize),
    Signal(PictureEvent),
    BeyondEnd,
}

fn step_index(kind: PictureProgramKind, row: RowName, rows: &[Step<PictureFamily>]) -> StepIndex {
    use PictureProgramKind::{Roar, Takeoff};
    use RowName::{
        BeyondEnd, Closing, Cue, FirstHop, Lift, Opening, Poised, Raised, Resting, SecondHop,
        Settled, Waiting, Wide,
    };

    let selection = match (kind, row) {
        (_, BeyondEnd) => Some(RowSelection::BeyondEnd),
        (Roar, Cue) => Some(RowSelection::Signal(PictureEvent::Cue)),
        (Takeoff, Lift) => Some(RowSelection::Signal(PictureEvent::Lift)),
        (Roar, Waiting) | (Takeoff, Poised) => Some(RowSelection::ShowOrdinal(0)),
        (Roar, Opening) | (Takeoff, FirstHop) => Some(RowSelection::ShowOrdinal(1)),
        (Roar, Wide) | (Takeoff, SecondHop) => Some(RowSelection::ShowOrdinal(2)),
        (Roar, Closing) | (Takeoff, Raised) => Some(RowSelection::ShowOrdinal(3)),
        (Roar, Resting) | (Takeoff, Settled) => Some(RowSelection::ShowOrdinal(4)),
        _ => None,
    };
    assert_ne!(selection, None, "{row:?} is not in {kind:?}");
    match selection.unwrap() {
        RowSelection::ShowOrdinal(ordinal) => {
            let (index, _) = rows
                .iter()
                .enumerate()
                .filter(|(_, step)| matches!(step, Step::Show { .. }))
                .nth(ordinal)
                .unwrap();
            StepIndex(index)
        }
        RowSelection::Signal(event) => event.signal_index(rows),
        RowSelection::BeyondEnd => StepIndex(rows.len()),
    }
}

impl ShowRow {
    pub(crate) fn picture(&self, content: &RidleyContent) -> RidleyPicture {
        let rows = content.picture_program(self.program).rows();
        let index = step_index(self.program, self.row, rows.steps());
        let progress = match self.hold {
            Some(hold) => PictureProgress::Timed(Cursor {
                at: At::On(index),
                hold,
                counter: None,
            }),
            None => settled_at(rows, index),
        };
        RidleyPicture {
            program: self.program,
            progress,
        }
    }
}

fn settled_at(rows: &Program<PictureFamily>, index: StepIndex) -> PictureProgress {
    assert_eq!(
        rows.step(index)
            .and_then(HeldPicture::read)
            .map(|held| held.hold),
        Some(PictureHold::Settled)
    );
    PictureProgress::Settled
}

impl AuthoredRow {
    fn edit(&self, rows: &mut Program<PictureFamily>) {
        let at = step_index(self.program, self.row, rows.steps());
        let HeldPicture {
            shows: RidleyPictureShow { look, roaring },
            hold,
        } = rows
            .step(at)
            .and_then(HeldPicture::read)
            .expect("an authored row names a show");
        let chosen_hold = match self.hold {
            Some(frames) => {
                assert_ne!(hold, PictureHold::Settled);
                PictureHold::Timed(Frames::new(frames).unwrap())
            }
            None => hold,
        };
        replace_row(
            rows,
            at,
            Step::Show {
                shows: RidleyPictureShow {
                    look: self.look.unwrap_or(look),
                    roaring,
                },
                hold: chosen_hold,
            },
        );
        self.edit_entrance(rows, at);
    }

    fn edit_entrance(&self, rows: &mut Program<PictureFamily>, show: StepIndex) {
        if let Some([x, y]) = self.hop {
            let entrance = row_before(show);
            assert_eq!(
                rows.step(entrance).and_then(signalled_event),
                Some(PictureEvent::Hop)
            );
            replace_row(
                rows,
                entrance,
                Step::Signal(PictureSignal::Hop(Pair { x, y })),
            );
        }
        if let Some(speed) = self.lift_speed {
            let entrance = row_before(show);
            assert_eq!(
                rows.step(entrance).and_then(signalled_event),
                Some(PictureEvent::Lift)
            );
            replace_row(rows, entrance, Step::Signal(PictureSignal::Lift(speed)));
        }
    }
}

const fn baby_hold(row: &Step<BabyFamily>) -> Option<Frames> {
    match row {
        &Step::Show { hold, .. } => Some(hold),
        Step::Family(_)
        | Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::End => None,
    }
}

fn row_before(StepIndex(index): StepIndex) -> StepIndex {
    StepIndex(index.checked_sub(1).unwrap())
}

fn replace_row(rows: &mut Program<PictureFamily>, at: StepIndex, row: Step<PictureFamily>) {
    assert_ne!(rows.replace_step(at, row), None, "the edited row exists");
}

impl Snapshot {
    fn actor(&self, content: &RidleyContent) -> CeresRidley {
        let initial = placed();
        let phase = phase(self.phase, self.wait);
        let picture = self.show.as_ref().map(|show| show.picture(content));
        let position = point(self.position);
        let [x, y] = self.fraction;
        let [speed_x, speed_y] = self.speed;
        let step = BabyFigure::Fidget(0).step(&content.baby_program).unwrap();
        let hold = content
            .baby_program
            .rows()
            .step(step)
            .and_then(baby_hold)
            .expect("the fixture starts on the first fidget show");
        CeresRidley {
            phase,
            picture,
            position,
            fraction: Pair { x, y },
            speed: Pair {
                x: Wrapping(speed_x),
                y: Wrapping(speed_y),
            },
            baby: Baby {
                cursor: Some(Cursor {
                    at: At::On(step),
                    hold,
                    counter: None,
                }),
                position: Some(point(self.baby_held)),
            },
            ..initial
        }
        .restore(content)
        .expect("an admitted starting checkpoint")
    }
}

impl RecordedTurn<TurnRow> {
    fn check_pose(&self, content: &RidleyContent, site: &PlaybackCut) {
        let PlaybackCut { id, cut: step } = site;
        let ridley = self.after;
        let expected = &self.row.after;
        assert_eq!(
            ridley.phase,
            phase(expected.phase, expected.wait),
            "{id} turn {step}: phase and wait"
        );
        assert_eq!(
            ridley.picture,
            expected.show.as_ref().map(|show| show.picture(content)),
            "{id} turn {step}: picture"
        );
        assert_eq!(
            ridley.position,
            point(expected.position),
            "{id} turn {step}: position"
        );
        assert_eq!(
            [ridley.fraction.x, ridley.fraction.y],
            expected.fraction,
            "{id} turn {step}: fraction"
        );
        assert_eq!(
            [ridley.speed.x.0, ridley.speed.y.0],
            expected.speed,
            "{id} turn {step}: speed"
        );
        assert_eq!(
            ridley.baby.position,
            Some(point(expected.baby_held)),
            "{id} turn {step}: baby anchor"
        );
    }

    fn check(&self, before: CeresRidley, content: &RidleyContent, site: &PlaybackCut) {
        let PlaybackCut { id, cut: step } = site;
        let ridley = self.after;
        let run = self.receipt.as_ref();
        let expected = &self.row.after;
        self.check_pose(content, site);
        assert_eq!(
            ridley.drawing(content).ridley,
            expected.look.map(|look| Drawn {
                look,
                position: point(expected.position)
            }),
            "{id} turn {step}: body draw"
        );
        assert_eq!(
            Some(if ridley.is_roaring(content) {
                Roaring::Roaring
            } else {
                Roaring::Quiet
            }),
            expected.roaring,
            "{id} turn {step}: roaring"
        );
        let events = run
            .map(|current| picture_events(before, current))
            .unwrap_or_default();
        assert_eq!(
            Some(&events),
            expected.events.as_ref(),
            "{id} turn {step}: events"
        );
        if let Some(anchor) = expected.parts_anchor {
            check_parts_anchor(
                run.expect("parts are offered on actor turns"),
                point(anchor),
            );
        }
    }
}

fn check_parts_anchor(run: &RidleyRun, expected: Pair<Px>) {
    let parts = run.parts.unwrap();
    assert_eq!(parts.wing.unwrap().anchor, expected, "wing anchor");
    let [base, ..] = run.ridley.flight_tail.unwrap().segments;
    let root = Pair {
        x: expected.x + Wrapping(32) + Wrapping(base.offset.x.cast_unsigned()),
        y: expected.y + Wrapping(16) + Wrapping(base.offset.y.cast_unsigned()),
    };
    assert_eq!(
        parts.tail.unwrap().anchors.last().copied(),
        Some(root),
        "tail anchor"
    );
}

fn roar_cue(offer: EffectOffer) -> PictureEvent {
    let result = super::effects::resolve(offer, CueId::RidleyRoar);
    assert_eq!(
        (result.queue, result.allowance.cues()),
        (sound::SoundGroup::Ambient, 6)
    );
    PictureEvent::Cue
}

fn picture_events(before: CeresRidley, run: &RidleyRun) -> Vec<PictureEvent> {
    let cues = run
        .sounds
        .iter()
        .filter(|offer| offer.cue == CueId::RidleyRoar)
        .copied()
        .map(roar_cue);
    let hop = run
        .parts
        .and_then(|parts| parts.wing)
        .filter(|wing| wing.anchor != run.ridley.position)
        .map(|_| PictureEvent::Hop);
    let lift = match (before.phase, run.ridley.phase) {
        (
            RidleyPhase::InFlight(FlightPhase::TakingOff),
            RidleyPhase::InFlight(FlightPhase::Rising),
        ) => Some(PictureEvent::Lift),
        _ => None,
    };
    cues.chain(hop).chain(lift).collect()
}

fn placed() -> CeresRidley {
    CeresRidley::place(RidleyOutcome::Undefeated)
        .unwrap()
        .ridley
}

pub(crate) fn round_trip(ridley: CeresRidley, content: &RidleyContent) -> Option<CeresRidley> {
    let roster = StationActors::new(Vec::from([StationActor::Head(Box::new(
        HeadActor::Ridley(ridley),
    ))]))
    .unwrap();
    let saved = toml::to_string(&roster).unwrap();
    let restored: StationActors = toml::from_str(&saved).unwrap();
    restored
        .admit(&ActorContent {
            ridley: content,
            ..Programs::reference().content()
        })
        .ok()?;
    restored.ridley().copied()
}

pub(crate) fn after_turn(ridley: CeresRidley, receipt: Option<&RidleyRun>) -> CeresRidley {
    match receipt {
        Some(run) => run.ridley,
        None => ridley,
    }
}

pub(super) struct RecordedTurn<T> {
    pub row: T,
    pub after: CeresRidley,
    pub receipt: Option<RidleyRun>,
}

pub(super) struct PlaybackCut {
    pub id: String,
    pub cut: usize,
}

pub(super) struct RidleyTrace<T> {
    pub id: String,
    pub initial: CeresRidley,
    pub turns: Vec<RecordedTurn<T>>,
}

impl<T> RidleyTrace<T> {
    pub(super) fn latest(&self) -> CeresRidley {
        match self.turns.last() {
            Some(turn) => turn.after,
            None => self.initial,
        }
    }

    pub(super) fn check_replays(
        &self,
        restore_after: &NonEmpty<usize>,
        content: &RidleyContent,
        mut turn: impl FnMut(&T, CeresRidley, usize) -> Option<RidleyRun>,
    ) {
        for &start in restore_after {
            self.check_replay(start, content, &mut turn);
        }
    }

    fn check_replay(
        &self,
        start: usize,
        content: &RidleyContent,
        mut turn: impl FnMut(&T, CeresRidley, usize) -> Option<RidleyRun>,
    ) {
        let id = &self.id;
        let (past, remaining) = self
            .turns
            .split_at_checked(start)
            .expect("the checkpoint cut exists");
        let checkpoint = match past.last() {
            Some(last) => last.after,
            None => self.initial,
        };
        let resumed = round_trip(checkpoint, content).expect("an admitted checkpoint");
        assert_eq!(resumed, checkpoint, "{id} checkpoint {start}");
        for (offset, record) in remaining.iter().enumerate() {
            let step = start.strict_add(offset);
            let before = match offset
                .checked_sub(1)
                .and_then(|previous| remaining.get(previous))
            {
                Some(previous) => previous.after,
                None => resumed,
            };
            let run = turn(&record.row, before, step);
            let ridley = after_turn(before, run.as_ref());
            let cut = step.strict_add(1);
            assert_eq!(
                ridley, record.after,
                "{id} checkpoint {start}, cut {cut}: actor"
            );
            assert_eq!(
                run, record.receipt,
                "{id} checkpoint {start}, cut {cut}: receipt"
            );
        }
    }
}

impl InvalidRow {
    fn check(&self, content: &RidleyContent) {
        let initial = placed();
        let wait = if matches!(
            self.phase,
            RidleyPhaseName::Roaring | RidleyPhaseName::ReadyToRoar
        ) {
            Some(0)
        } else {
            None
        };
        let phased = CeresRidley {
            phase: phase(self.phase, wait),
            ..initial
        };
        let saved = match self.form.unwrap_or(SavedForm::Timed) {
            SavedForm::Absent => {
                assert_eq!(self.program, None);
                assert_eq!(self.row, None);
                assert_eq!(self.at, None);
                assert_eq!(self.hold, None);
                assert_eq!(self.count, None);
                Some(phased)
            }
            SavedForm::Timed => self.pictured(phased, content, PicturedForm::Timed),
            SavedForm::Settled => self.pictured(phased, content, PicturedForm::Settled),
        };
        if let Some(ridley) = saved {
            assert_eq!(
                round_trip(ridley, content).map(|admitted| admitted.picture),
                None,
                "admitted {self:?}"
            );
        }
    }

    fn pictured(
        &self,
        phased: CeresRidley,
        content: &RidleyContent,
        form: PicturedForm,
    ) -> Option<CeresRidley> {
        let program = self.program.unwrap();
        let rows = content.picture_program(program).rows();
        let index = step_index(program, self.row.unwrap(), rows.steps());
        let progress = match form {
            PicturedForm::Timed => self.timed(index)?,
            PicturedForm::Settled => {
                assert_eq!(self.at, None);
                assert_eq!(self.hold, None);
                assert_eq!(self.count, None);
                settled_at(rows, index)
            }
        };
        Some(CeresRidley {
            picture: Some(RidleyPicture { program, progress }),
            ..phased
        })
    }

    fn timed(&self, index: StepIndex) -> Option<PictureProgress> {
        match Frames::new(self.hold.unwrap()) {
            Some(hold) => Some(PictureProgress::Timed(Cursor {
                at: match self.at.as_ref().unwrap() {
                    CursorPlace::Before => At::Before(index),
                    CursorPlace::On => At::On(index),
                },
                hold,
                counter: self.count.map(|count| Times::new(count).unwrap()),
            })),
            None => {
                assert_eq!(
                    self.hold,
                    Some(0),
                    "only zero hold is refused before the cursor is built"
                );
                None
            }
        }
    }
}

const UNHURT_FIGHT: Fight = Fight {
    samus_energy: 99,
    hits_taken: 0,
};

impl TurnRow {
    fn run(&self, ridley: CeresRidley, step: usize, content: RidleySetup<'_>) -> Option<RidleyRun> {
        if self.advance == Some(Participation::Skipped) {
            None
        } else {
            Some(ridley.run(
                RidleyFrame {
                    random: self.random.unwrap_or(0),
                    samus: None,
                    fight: self.fight.unwrap_or(UNHURT_FIGHT),
                    passage: RidleyPassage::Clear,
                    finished: GameFrames(step.try_into().unwrap()),
                    picture: FightPictureInputs::LEFT_UNHURT,
                },
                content,
            ))
        }
    }
}

impl PictureProgramVector {
    pub(crate) fn check(&self, reference: &RidleyContent, doors: &DoorProgram, rules: Rules) {
        let content = RidleyContent {
            pictures: RidleyPictures::new(
                self.rows(PictureProgramKind::Roar),
                self.rows(PictureProgramKind::Takeoff),
            )
            .expect("admitted authored content"),
            ..reference.clone()
        };
        match &self.case {
            PictureCase::Invalid(rows) => check_invalid(rows, &content),
            PictureCase::Content(edits) => check_content_edits(edits),
            PictureCase::Trace(trace) => trace.check(
                &self.id,
                RidleySetup {
                    content: &content,
                    rules,
                    door_program: doors,
                },
            ),
        }
    }

    fn rows(&self, kind: PictureProgramKind) -> Program<PictureFamily> {
        let mut rows = ridley_fixture::rows(kind);
        for row in self.authored.iter().filter(|row| row.program == kind) {
            row.edit(&mut rows);
        }
        rows
    }
}

fn check_pause(record: &RecordedTurn<TurnRow>, prior: CeresRidley, site: &PlaybackCut) {
    let PlaybackCut { id, cut } = site;
    if record.receipt.is_none() {
        assert_eq!(
            record.after, prior,
            "{id} turn {cut}: a pause preserves the full actor"
        );
    }
}

impl PictureTrace {
    fn check(&self, id: &str, turn_content: RidleySetup<'_>) {
        let Self {
            before,
            restore_after,
            steps,
        } = self;
        let content = turn_content.content;
        let mut trace = RidleyTrace {
            id: id.to_owned(),
            initial: before.actor(content),
            turns: Vec::new(),
        };
        for (step, row) in steps.iter().enumerate() {
            let prior = trace.latest();
            let cut = step.saturating_add(1);
            let run = row.run(prior, step, turn_content);
            let ridley = after_turn(prior, run.as_ref());
            let record = RecordedTurn {
                row: row.clone(),
                after: ridley,
                receipt: run,
            };
            let site = PlaybackCut {
                id: id.to_owned(),
                cut,
            };
            record.check(prior, content, &site);
            check_pause(&record, prior, &site);
            trace.turns.push(record);
        }
        trace.check_replays(restore_after, content, |row, prior, step| {
            row.run(prior, step, turn_content)
        });
    }
}

#[derive(Clone, Copy)]
struct HeldPicture {
    shows: RidleyPictureShow,
    hold: PictureHold,
}

impl HeldPicture {
    const fn read(step: &Step<PictureFamily>) -> Option<Self> {
        match step {
            &Step::Show { shows, hold } => Some(Self { shows, hold }),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        }
    }

    const fn step(self) -> Step<PictureFamily> {
        Step::Show {
            shows: self.shows,
            hold: self.hold,
        }
    }
}

struct LookOwnershipCase {
    progress: PictureProgress,
    authored: RidleyLook,
}

pub(crate) fn check_look_ownership(reference: RidleyContent) {
    let program = PictureProgramKind::Takeoff;
    let content = RidleyContent {
        pictures: RidleyPictures::new(
            ridley_fixture::rows(PictureProgramKind::Roar),
            settled_takeoff(),
        )
        .unwrap(),
        ..reference
    };
    let rising = CeresRidley {
        phase: RidleyPhase::InFlight(FlightPhase::Rising),
        ..placed()
    };
    for case in [
        LookOwnershipCase {
            progress: ShowRow {
                program,
                row: RowName::Raised,
                hold: Some(Frames::of::<17>()),
            }
            .picture(&content)
            .progress,
            authored: RidleyLook::TakeOff1,
        },
        LookOwnershipCase {
            progress: PictureProgress::Settled,
            authored: RidleyLook::TakeOff2,
        },
    ] {
        check_restored_look(case, rising, &content);
    }
    check_past_end(rising, &content);
}

fn settled_takeoff() -> Program<PictureFamily> {
    let mut rows = ridley_fixture::rows(PictureProgramKind::Takeoff);
    let HeldPicture { shows, hold } = rows
        .steps()
        .last()
        .and_then(HeldPicture::read)
        .filter(|held| held.hold == PictureHold::Settled)
        .expect("the takeoff ends with a settled show");
    let last = StepIndex(rows.steps().len().saturating_sub(1));
    replace_row(
        &mut rows,
        last,
        HeldPicture {
            shows: RidleyPictureShow {
                look: RidleyLook::TakeOff2,
                ..shows
            },
            hold,
        }
        .step(),
    );
    rows
}

fn check_restored_look(
    LookOwnershipCase { progress, authored }: LookOwnershipCase,
    rising: CeresRidley,
    content: &RidleyContent,
) {
    let program = PictureProgramKind::Takeoff;
    let ridley = CeresRidley {
        picture: Some(RidleyPicture { program, progress }),
        ..rising
    };
    let restored = round_trip(ridley, content).unwrap();
    assert_eq!(restored.look, None);
    assert_eq!(restored.look(content), Some(authored));

    let duplicate = CeresRidley {
        look: Some(authored),
        ..restored
    };
    assert_eq!(
        round_trip(duplicate, content).map(|admitted| admitted.look),
        None
    );
    let conflicting = CeresRidley {
        look: Some(RidleyLook::Wide),
        ..restored
    };
    assert_eq!(
        round_trip(conflicting, content).map(|admitted| admitted.look),
        None
    );
}

fn check_past_end(rising: CeresRidley, content: &RidleyContent) {
    let program = PictureProgramKind::Takeoff;
    let past_end = CeresRidley {
        look: Some(RidleyLook::Wide),
        picture: Some(RidleyPicture {
            program,
            progress: PictureProgress::Timed(Cursor {
                at: At::On(StepIndex(
                    content.picture_program(program).rows().steps().len(),
                )),
                hold: Frames::ONE,
                counter: None,
            }),
        }),
        ..rising
    };
    assert_eq!(
        round_trip(past_end, content).map(|admitted| admitted.picture),
        None
    );
    assert_eq!(past_end.look(content), None);
    assert_eq!(past_end.drawing(content).ridley, None);

    let without_picture = CeresRidley {
        picture: None,
        ..past_end
    };
    assert_eq!(
        round_trip(without_picture, content).map(|admitted| admitted.picture),
        None
    );
}
