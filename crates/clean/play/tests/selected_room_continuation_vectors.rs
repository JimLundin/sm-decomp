#![cfg(test)]

use core::num::Wrapping;
use hud::{
    Countdown, CountdownAnswer, CountdownExpiry, CountdownPicture, Dropped, FrameOutputs, HudState,
    MapCellSet, MiniMapWake, NewArea, OutOfPlayInputs, PassageDraws, Selection,
};
use play::{
    HudSample, OrdinaryDoors, OrdinaryRoom, OrdinarySamples, PassageRoom, PassageSamples,
    ordinary_doors, ordinary_samples, passage_samples,
};
use player::movement::Samus;
use player::pose::Aim;
use rooms::doors::{
    ContentsProgress, Doors, Exports, PassagePublication, PassageWork, Report, Rules, Scene,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use tilemap::{Run, Screens, ScreensAtStart, ScreensSize};
use types::item_controls::ItemControlOutcome;
use types::{Facing, Pair, Position, WholeEnergy, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    continuation: vector_file::NonEmpty<ContinuationVector>,
    scroll: vector_file::NonEmpty<scroll::Vector>,
    scroll_scope: vector_file::NonEmpty<scroll::scope::Vector>,
    #[serde(rename = "observation")]
    _recorded: IgnoredAny,
}

mod clip_inputs;
mod passage_fixture;
mod scroll;

use passage_fixture::{dark_palettes, quiet_passage_inputs};

#[derive(Deserialize)]
#[serde(tag = "mode", deny_unknown_fields)]
enum ContinuationVector {
    Ordinary(OrdinaryVector),
    Passage(PassageVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrdinaryVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: Source,
    refuses: Option<Visit>,
    samples: Vec<Visit>,
    reactions: Vec<Visit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: Source,
    visits: Vec<Visit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Visit {
    Pad,
    Blocks,
    Camera,
    Body,
    Hud,
    Flight,
    Reach,
    QuakeSample,
    QuakeAdvance,
    Door,
    JumpHistory,
}

const FALLIBLE: [Visit; 8] = [
    Visit::Blocks,
    Visit::Camera,
    Visit::Body,
    Visit::Hud,
    Visit::Flight,
    Visit::Reach,
    Visit::QuakeAdvance,
    Visit::Door,
];

fn vectors() -> VectorFile {
    let text = vector_file::read("selected-room-continuation")
        .expect("expected the selected room continuation vectors");
    toml::from_str(&text).expect("expected the vectors to parse")
}

fn at(x: u16, y: u16) -> Position {
    Pair {
        x: fixed(Wrapping(x), 0),
        y: fixed(Wrapping(y), 0),
    }
}

const EXPORTED_AT: Pair<u16> = Pair { x: 0xEC, y: 0x194 };

fn door_exports() -> Exports {
    let inputs = quiet_passage_inputs(
        PassageWork::Ready,
        PassagePublication::Publishes,
        ContentsProgress::Population,
    );
    let scene = Scene {
        her: at(EXPORTED_AT.x, EXPORTED_AT.y),
        seen: Pair {
            x: Wrapping(EXPORTED_AT.x),
            y: Wrapping(EXPORTED_AT.y),
        },
        camera: at(0, 0x100),
        palettes: dark_palettes(),
    };
    Doors::Play.step(scene, &inputs, &Rules::default())
}

fn hud_state() -> HudState {
    HudState::before_opening(Countdown::Dormant, &MapCellSet::default())
}

fn hud_outputs() -> FrameOutputs {
    FrameOutputs {
        selection_after_controls: Selection::None,
        item_control_outcome: ItemControlOutcome::Skipped,
        events: Vec::new(),
        countdown: CountdownAnswer {
            expiry: CountdownExpiry::NoExpiry,
            picture: CountdownPicture::Absent,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EarlierReport(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Motion(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sample {
    earlier_report: EarlierReport,
    motion: Motion,
}

struct Candidate {
    sample: Sample,
    report: player::PlayerReport,
    screens: Screens,
}

impl Candidate {
    const fn moved(&mut self) {
        self.sample = self.sample.moved();
    }

    fn unsampled() -> Self {
        let player = player::State::appears(at(0, 0), Facing::Right, energy());
        Self {
            sample: UNSAMPLED,
            report: player.held(),
            screens: Screens::at_room_start(
                ScreensSize::new(1, 1).unwrap(),
                &ScreensAtStart::Preset(Vec::from([types::ScreenKind::Open])),
                None,
            ),
        }
    }
}

const EARLIER_REPORT: EarlierReport = EarlierReport(0x5A);
const BEFORE_PAD: Motion = Motion(0);
const AFTER_PAD: Motion = Motion(1);
const AFTER_FLIGHT: Motion = Motion(2);
const AFTER_REACH: Motion = Motion(3);

const UNSAMPLED: Sample = Sample {
    earlier_report: EARLIER_REPORT,
    motion: BEFORE_PAD,
};

impl Sample {
    const fn moved(self) -> Self {
        Self {
            motion: self.motion.next(),
            ..self
        }
    }
}

impl Motion {
    const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerTurn {
    Admitted,
    Held,
}

const PLAYER_TURNS: [PlayerTurn; 2] = [PlayerTurn::Admitted, PlayerTurn::Held];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CameraSubject {
    Completed(Motion),
    Held(Motion),
}

impl CameraSubject {
    const fn expected(player: PlayerTurn) -> Self {
        match player {
            PlayerTurn::Admitted => Self::Completed(AFTER_PAD),
            PlayerTurn::Held => Self::Held(AFTER_PAD),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Camera {
    subject: CameraSubject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Body {
    report: EarlierReport,
    camera: Camera,
}

#[derive(Debug, PartialEq, Eq)]
struct Quake {
    advances: u8,
}

impl Quake {
    const fn advance(&mut self) {
        self.advances = self.advances.wrapping_add(1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DrawShake {
    before_advances: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shaken {
    after_advances: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reach {
    reached: Motion,
}

#[derive(Debug, PartialEq, Eq)]
struct Refused(Visit);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    visit: Visit,
    candidate: Option<Sample>,
}

#[derive(Debug, PartialEq)]
struct DoorRead {
    candidate: Sample,
    camera: Camera,
    hud_state: HudState,
}

struct OrdinaryReceivers {
    player: PlayerTurn,
    refuses: Option<Visit>,
    seen: Vec<Seen>,
    camera_read: Option<CameraSubject>,
    door_read: Option<DoorRead>,
}

impl OrdinaryReceivers {
    const fn new(player: PlayerTurn, refuses: Option<Visit>) -> Self {
        Self {
            player,
            refuses,
            seen: Vec::new(),
            camera_read: None,
            door_read: None,
        }
    }

    fn visit(&mut self, visit: Visit, candidate: Option<Sample>) -> Result<(), Refused> {
        self.seen.push(Seen { visit, candidate });
        if self.refuses == Some(visit) {
            Err(Refused(visit))
        } else {
            Ok(())
        }
    }

    fn visits(&self) -> Vec<Visit> {
        self.seen.iter().map(|seen| seen.visit).collect()
    }
}

impl OrdinaryRoom for OrdinaryReceivers {
    type Candidate = Candidate;
    type CameraSubject = CameraSubject;
    type Camera = Camera;
    type Body = Body;
    type Quake = Quake;
    type DrawShake = DrawShake;
    type QuakeEffects = Shaken;
    type Reach = Reach;
    type Refusal = Refused;

    fn pad(&mut self, candidate: &mut Candidate) {
        self.seen.push(Seen {
            visit: Visit::Pad,
            candidate: Some(candidate.sample),
        });
        candidate.moved();
    }

    fn player_report(candidate: &Candidate) -> &player::PlayerReport {
        &candidate.report
    }

    fn block_opportunity(&self) -> Run {
        Run::Runs
    }

    fn previous_camera(&self) -> camera::Camera {
        camera::Camera::initialise(
            camera::ViewPosition(at(0, 0)),
            camera::RememberedPosition(at(0, 0)),
        )
    }

    fn blocks(
        &mut self,
        candidate: &mut Candidate,
        _: tilemap::Frame<'_>,
    ) -> Result<Screens, Refused> {
        self.visit(Visit::Blocks, None)?;
        Ok(candidate.screens.clone())
    }

    fn completed_camera_subject(&self, candidate: &Candidate) -> Option<CameraSubject> {
        match self.player {
            PlayerTurn::Admitted => Some(CameraSubject::Completed(candidate.sample.motion)),
            PlayerTurn::Held => None,
        }
    }

    fn held_camera_subject(&self, candidate: &Candidate) -> CameraSubject {
        assert_eq!(
            self.player,
            PlayerTurn::Held,
            "a held subject is read only without a completed sample"
        );
        CameraSubject::Held(candidate.sample.motion)
    }

    fn camera(&mut self, subject: CameraSubject, _: &Screens) -> Result<Camera, Refused> {
        self.visit(Visit::Camera, None)?;
        self.camera_read = Some(subject);
        Ok(Camera { subject })
    }

    fn body(&mut self, candidate: &Candidate, &camera: &Camera) -> Result<Body, Refused> {
        self.visit(Visit::Body, Some(candidate.sample))?;
        Ok(Body {
            report: candidate.sample.earlier_report,
            camera,
        })
    }

    fn hud(&mut self, candidate: &Candidate) -> Result<HudSample, Refused> {
        self.visit(Visit::Hud, Some(candidate.sample))?;
        Ok(HudSample {
            state: hud_state(),
            outputs: hud_outputs(),
        })
    }

    fn flight(&mut self, candidate: &mut Candidate) -> Result<Quake, Refused> {
        self.visit(Visit::Flight, Some(candidate.sample))?;
        candidate.moved();
        Ok(Quake { advances: 0 })
    }

    fn reach(&mut self, candidate: &mut Candidate) -> Result<Reach, Refused> {
        self.visit(Visit::Reach, Some(candidate.sample))?;
        candidate.moved();
        Ok(Reach {
            reached: candidate.sample.motion,
        })
    }

    fn quake_sample(&mut self, quake: &Quake) -> DrawShake {
        self.seen.push(Seen {
            visit: Visit::QuakeSample,
            candidate: None,
        });
        DrawShake {
            before_advances: quake.advances,
        }
    }

    fn quake_advance(&mut self, quake: &mut Quake) -> Result<Shaken, Refused> {
        self.visit(Visit::QuakeAdvance, None)?;
        quake.advance();
        Ok(Shaken {
            after_advances: quake.advances,
        })
    }

    fn door(
        &mut self,
        candidate: &Candidate,
        &camera: &Camera,
        hud_state: &HudState,
    ) -> Result<Exports, Refused> {
        self.visit(Visit::Door, Some(candidate.sample))?;
        self.door_read = Some(DoorRead {
            candidate: candidate.sample,
            camera,
            hud_state: hud_state.clone(),
        });
        Ok(door_exports())
    }
}

const fn sampled(motion: Motion) -> Sample {
    Sample {
        earlier_report: EARLIER_REPORT,
        motion,
    }
}

const fn expected_candidate(visit: Visit) -> Option<Sample> {
    match visit {
        Visit::Pad => Some(UNSAMPLED),
        Visit::Body | Visit::Hud | Visit::Flight => Some(sampled(AFTER_PAD)),
        Visit::Reach => Some(sampled(AFTER_FLIGHT)),
        Visit::Door => Some(sampled(AFTER_REACH)),
        Visit::Blocks
        | Visit::Camera
        | Visit::QuakeSample
        | Visit::QuakeAdvance
        | Visit::JumpHistory => None,
    }
}

struct OrdinaryRun {
    room: OrdinaryReceivers,
    sample_visits: Vec<Visit>,
    reaction_visits: Vec<Visit>,
    outcome: Result<Option<OrdinaryDoors<OrdinaryReceivers>>, Refused>,
}

fn continued(
    room: &mut OrdinaryReceivers,
    ordinary: OrdinarySamples<OrdinaryReceivers>,
) -> Result<Option<OrdinaryDoors<OrdinaryReceivers>>, Refused> {
    assert_eq!(
        ordinary.hud_outputs(),
        &hud_outputs(),
        "the clock's reading"
    );
    ordinary_doors(room, ordinary).map(Some)
}

fn run_ordinary(player: PlayerTurn, refuses: Option<Visit>) -> OrdinaryRun {
    let mut room = OrdinaryReceivers::new(player, refuses);
    let samples = ordinary_samples(&mut room, Candidate::unsampled());
    let sample_visits = room.visits();
    let outcome = samples.and_then(|ordinary| continued(&mut room, ordinary));
    let reaction_visits = Vec::from_iter(room.visits().into_iter().skip(sample_visits.len()));
    OrdinaryRun {
        room,
        sample_visits,
        reaction_visits,
        outcome,
    }
}

fn check_later_work(id: &str, done: &OrdinaryDoors<OrdinaryReceivers>) {
    assert_eq!(
        done.quake,
        Quake { advances: 1 },
        "{id}: quake advanced once"
    );
    assert_eq!(
        done.draw_shake,
        DrawShake { before_advances: 0 },
        "{id}: draw offset captured before the quake advances"
    );
    assert_eq!(
        done.shaken,
        Shaken { after_advances: 1 },
        "{id}: quake effects"
    );
    assert_eq!(
        done.reach,
        Reach {
            reached: AFTER_REACH
        },
        "{id}: reach"
    );
    assert_eq!(done.doors, door_exports(), "{id}: completed door export");
}

fn check_completed(id: &str, player: PlayerTurn, run: &OrdinaryRun) {
    let completed = run.outcome.as_ref().ok().and_then(Option::as_ref);
    assert_ne!(
        completed.map(|done| &done.doors),
        None,
        "{id}: expected the completed door export"
    );
    let done = completed.expect("expected the completed door export");
    let camera = Camera {
        subject: CameraSubject::expected(player),
    };
    assert_eq!(
        done.candidate.sample,
        sampled(AFTER_REACH),
        "{id}: continued candidate"
    );
    assert_eq!(
        done.camera, camera,
        "{id}: camera follows the chosen subject"
    );
    assert_eq!(
        done.body,
        Body {
            report: EARLIER_REPORT,
            camera
        },
        "{id}: body reads the earlier report and the completed camera"
    );
    assert_eq!(done.hud_state, hud_state(), "{id}: carried HUD state");
    assert_eq!(done.hud_outputs, hud_outputs(), "{id}: carried HUD output");
    check_later_work(id, done);
    check_door_read(id, run, camera);
}

fn check_door_read(id: &str, run: &OrdinaryRun, camera: Camera) {
    let read = DoorRead {
        candidate: sampled(AFTER_REACH),
        camera,
        hud_state: hud_state(),
    };
    assert_eq!(
        run.room.door_read,
        Some(read),
        "{id}: doorway reads current movement, the completed camera and the HUD state"
    );
}

fn check_ordinary(row: &OrdinaryVector, player: PlayerTurn) {
    let id = &format!("{} {player:?}", row.id);
    let run = run_ordinary(player, row.refuses);
    assert_eq!(
        run.sample_visits, row.samples,
        "{id}: the sample phase visits only its receivers"
    );
    assert_eq!(run.reaction_visits, row.reactions, "{id}: reaction visits");
    for seen in &run.room.seen {
        assert_eq!(
            seen.candidate,
            expected_candidate(seen.visit),
            "{id}: {:?} reads the current candidate",
            seen.visit
        );
    }
    if run.sample_visits.contains(&Visit::Camera) {
        assert_eq!(
            run.room.camera_read,
            Some(CameraSubject::expected(player)),
            "{id}: camera subject chosen after the pad"
        );
    }
    match row.refuses {
        Some(refused) => {
            assert_eq!(
                run.outcome.as_ref().err(),
                Some(&Refused(refused)),
                "{id}: the refusal returns"
            );
            assert_eq!(
                run.room.visits().last(),
                Some(&refused),
                "{id}: no visit after the refusal"
            );
            assert_eq!(run.room.door_read, None, "{id}: doorway withheld");
        }
        None => check_completed(id, player, &run),
    }
}

struct PassageReceivers<'cells> {
    entered_cells: &'cells MapCellSet,
    seen: Vec<PassageSeen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PassageSeen {
    visit: Visit,
    position: Option<Position>,
    report: Report,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PadReading {
    position: Position,
    aim_after_history: Aim,
}

const HISTORY_AIM: Aim = Aim::Up;
const PAD_AIM: Aim = Aim::Down;

impl<'cells> PassageRoom for PassageReceivers<'cells> {
    type Pad = PadReading;
    type Hud = OutOfPlayInputs<'cells>;

    fn jump_history(&mut self, player: &mut player::State, report: &Report) {
        self.seen.push(PassageSeen {
            visit: Visit::JumpHistory,
            position: Some(player.movement.position),
            report: report.clone(),
        });
        player.movement.pose.aim = HISTORY_AIM;
    }

    fn pad(&mut self, movement: &mut Samus, report: &Report) -> PadReading {
        self.seen.push(PassageSeen {
            visit: Visit::Pad,
            position: Some(movement.position),
            report: report.clone(),
        });
        let reading = PadReading {
            position: movement.position,
            aim_after_history: movement.pose.aim,
        };
        movement.choices.latest.aim = PAD_AIM;
        reading
    }

    fn hud(&mut self, report: &Report) -> OutOfPlayInputs<'cells> {
        self.seen.push(PassageSeen {
            visit: Visit::Hud,
            position: None,
            report: report.clone(),
        });
        OutOfPlayInputs {
            mini_map_turned_on: MiniMapWake::TurnOn,
            new_area: NewArea::Entered(self.entered_cells),
            dropped: Dropped::Nothing,
            doors_draw: PassageDraws::Countdown,
        }
    }
}

fn energy() -> WholeEnergy {
    WholeEnergy::new(99).expect("expected an energy of 99 in range")
}

fn check_fixture_differs(id: &str, carried: &player::State, exported: Position) {
    assert_ne!(
        carried.movement.position, exported,
        "{id}: fixture positions differ"
    );
    assert_ne!(carried.movement.pose.aim, HISTORY_AIM, "{id}: fixture aim");
    assert_ne!(
        carried.movement.choices.latest.aim, PAD_AIM,
        "{id}: fixture choice"
    );
}

fn check_seen(id: &str, visits: &[PassageSeen], exports: &Exports, exported: Position) {
    for seen in visits {
        assert_eq!(
            seen.report, exports.report,
            "{id}: {:?} reads the door report",
            seen.visit
        );
        if let Some(position) = seen.position {
            assert_eq!(
                position, exported,
                "{id}: {:?} reads the exported position",
                seen.visit
            );
        }
    }
}

fn check_drawn(id: &str, drawn: &player::State, carried: &player::State, exported: Position) {
    assert_eq!(drawn.movement.position, exported, "{id}: drawn position");
    assert_eq!(
        drawn.movement.pose.aim, HISTORY_AIM,
        "{id}: jump history kept"
    );
    assert_eq!(drawn.movement.choices.latest.aim, PAD_AIM, "{id}: pad kept");
    assert_eq!(
        drawn.appearance, carried.appearance,
        "{id}: appearance carried"
    );
}

fn check_passage(row: &PassageVector) {
    let id = &row.id;
    let exports = door_exports();
    let exported = at(EXPORTED_AT.x, EXPORTED_AT.y);
    let carried = player::State::appears(at(0x10, 0x20), Facing::Left, energy());
    check_fixture_differs(id, &carried, exported);
    let entered = MapCellSet::filled(types::Membership::Present);
    let mut room = PassageReceivers {
        entered_cells: &entered,
        seen: Vec::new(),
    };
    let PassageSamples { drawn, pad, hud } = passage_samples(&mut room, carried.clone(), &exports);
    let visits: Vec<Visit> = room.seen.iter().map(|seen| seen.visit).collect();
    assert_eq!(visits, row.visits, "{id}: passage visits");
    check_seen(id, &room.seen, &exports, exported);
    check_drawn(id, &drawn, &carried, exported);
    assert_eq!(
        pad,
        PadReading {
            position: exported,
            aim_after_history: HISTORY_AIM,
        },
        "{id}: pad reads the movement after jump history"
    );
    assert_eq!(
        hud,
        OutOfPlayInputs {
            mini_map_turned_on: MiniMapWake::TurnOn,
            new_area: NewArea::Entered(&entered),
            dropped: Dropped::Nothing,
            doors_draw: PassageDraws::Countdown,
        },
        "{id}: HUD inputs borrow the adapter's cells"
    );
}

#[test]
fn each_continuation_vector_visits_its_receivers_in_order() {
    let file = vectors();
    assert_eq!(file.continuation.len(), 5, "every constructed vector");
    for row in &file.continuation {
        match row {
            ContinuationVector::Ordinary(ordinary) => check_ordinary_turns(ordinary),
            ContinuationVector::Passage(passage) => check_passage(passage),
        }
    }
}

fn check_ordinary_turns(row: &OrdinaryVector) {
    for player in PLAYER_TURNS {
        check_ordinary(row, player);
    }
}

#[test]
fn a_refusal_at_each_ordinary_receiver_withholds_every_later_one() {
    for player in PLAYER_TURNS {
        let order = run_ordinary(player, None).room.visits();
        for refused in FALLIBLE {
            let run = run_ordinary(player, Some(refused));
            let stop = order
                .iter()
                .position(|visit| visit == &refused)
                .expect("expected each fallible receiver in the full order");
            assert_eq!(
                run.room.visits(),
                order.get(..=stop).expect("the visits up to the refusal"),
                "{player:?} {refused:?}: visits up to the refusal"
            );
            assert_eq!(
                run.outcome.as_ref().err(),
                Some(&Refused(refused)),
                "{player:?} {refused:?}: refusal returned"
            );
        }
    }
}

#[test]
fn the_camera_follows_a_completed_sample_or_the_held_subject_after_the_pad() {
    for player in PLAYER_TURNS {
        let run = run_ordinary(player, None);
        assert_eq!(
            run.room.camera_read,
            Some(CameraSubject::expected(player)),
            "{player:?}: camera subject"
        );
    }
}

#[test]
fn each_scroll_vector_uses_the_live_block_and_camera_owners() {
    let file = vectors();
    assert_eq!(file.scroll.len(), 6, "every scroll continuation vector");
    for row in &file.scroll {
        scroll::check(row);
    }
}

#[test]
fn each_scroll_scope_vector_uses_the_selected_owners() {
    let file = vectors();
    assert_eq!(file.scroll_scope.len(), 4);
    for row in &file.scroll_scope {
        row.check();
    }
}
