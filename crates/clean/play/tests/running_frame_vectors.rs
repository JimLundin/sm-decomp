#![cfg(test)]

use core::num::Wrapping;
use enum_map::EnumMap;
use play::{EarlyMiniMap, Player, PlayerTurn, RunningFrame};
use player::appearance::{
    Animation, AppearanceProgram, AppearanceRules, BoostSound, BoostStage, Charge, Clip, ClipMarks,
    ClipProgress, Control, Figure, Frames, Hold, Laps, LapsLeft, Liquid, Pace, Paces,
    PulseObservations, Reading, Step,
};
use player::movement::{FloorResponse, FloorResponseKind, GetawaySlowdown, MovementRules};
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite};
use player::{PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use serde::Deserialize;
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectBatch, EffectDisposition, EffectOccasion,
    EffectOffer, EffectSender, OfferCurrent, SoundGroup, SoundsWaiting,
};
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::iter::repeat_n;
use std::sync::mpsc::{Sender, channel};
use types::item_controls::ItemControlOutcome;
use types::{Buttons, Facing, Item, Pair, Position, Set, VerticalSpeed, WholeEnergy, ZERO, set_of};

mod clip_inputs;
mod sound_motion;

use clip_inputs::Clips;
use sound_motion::{Floor, falling_runner, falling_spinner, with_boost};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    running_frame: Vec<RunningVector>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RunningVector {
    Recorded(Recorded),
    Constructed(Constructed),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recorded {
    id: String,
    entries: Vec<String>,
    source: String,
    row: String,
    first: u32,
    last: u32,
    map_observed: Option<MapObservation>,
    holds: Option<u32>,
    advances: Option<u32>,
    contact: Option<u32>,
    wrap: Option<u32>,
    map_position_differs: Option<MapPositionComparison>,
    map_cells: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    entries: Vec<String>,
    source: String,
    previous_position: [u16; 2],
    early_position: Option<[u16; 2]>,
    completed_position: Option<[u16; 2]>,
    map: EarlyMiniMap,
    map_position: Option<[u16; 2]>,
    camera_position_input: Option<[u16; 2]>,
    player_refusal: Option<String>,
    #[serde(rename = "appearance_calls")]
    _appearance_calls: u32,
    #[serde(rename = "camera_calls")]
    _camera_calls: u32,
    candidate: Candidate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum MapObservation {
    Masked,
    Compared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum MapPositionComparison {
    Different,
    Equal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Candidate {
    Installs,
    Withheld,
}

const EARLY_FRACTION: u16 = 0x4000;
const COMPLETED_FRACTION: u16 = 0xC000;

struct FrameVectors {
    recorded: Vec<Recorded>,
    constructed: Vec<Constructed>,
}

fn vectors() -> FrameVectors {
    let text = vector_file::read("running-frame").expect("expected the running-frame vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    let empty = FrameVectors {
        recorded: Vec::new(),
        constructed: Vec::new(),
    };
    let forms = file
        .running_frame
        .into_iter()
        .fold(empty, FrameVectors::with);
    assert_eq!(
        (forms.recorded.len(), forms.constructed.len()),
        (4, 3),
        "the two forms"
    );
    forms
}

impl FrameVectors {
    fn with(mut self, vector: RunningVector) -> Self {
        match vector {
            RunningVector::Recorded(row) => self.recorded.push(row),
            RunningVector::Constructed(row) => self.constructed.push(row),
        }
        self
    }
}

#[test]
fn recorded_windows_keep_their_roles_and_masks() {
    let recorded = vectors().recorded;
    check_window_shapes(&recorded);
    let [running, release, distinct, equal] = recorded
        .as_array::<4>()
        .expect("expected four recorded windows");

    let length = running.last.checked_sub(running.first).map(|span| span + 1);
    check_running_window(running, length);
    check_release_window(release, running);
    check_map_cuts(distinct, equal);
}

#[derive(Debug, PartialEq, Eq)]
enum Carried {
    Present,
    Absent,
}

const fn carried(field: Option<u32>) -> Carried {
    match field {
        Some(_) => Carried::Present,
        None => Carried::Absent,
    }
}

#[derive(Debug, PartialEq, Eq)]
struct WindowShape {
    id: String,
    map_observed: Option<MapObservation>,
    map_position_differs: Option<MapPositionComparison>,
    ordinary: [Carried; 4],
    map_cells: Carried,
}

fn window_shape(row: &Recorded) -> WindowShape {
    WindowShape {
        id: row.id.clone(),
        map_observed: row.map_observed,
        map_position_differs: row.map_position_differs,
        ordinary: [row.holds, row.advances, row.contact, row.wrap].map(carried),
        map_cells: carried(row.map_cells),
    }
}

fn check_window_shapes(recorded: &[Recorded]) {
    let shapes = Vec::from_iter(recorded.iter().map(window_shape));
    assert_eq!(
        shapes,
        expected_window_shapes(),
        "labels, masks, distinctions and the fields each window carries"
    );
}

fn expected_window_shapes() -> Vec<WindowShape> {
    Vec::from_iter(
        running_window_shapes()
            .into_iter()
            .chain(map_window_shapes()),
    )
}

fn running_window_shapes() -> [WindowShape; 2] {
    let masked = Some(MapObservation::Masked);
    [
        WindowShape {
            id: String::from("R-running"),
            map_observed: masked,
            map_position_differs: None,
            ordinary: [
                Carried::Present,
                Carried::Present,
                Carried::Present,
                Carried::Present,
            ],
            map_cells: Carried::Absent,
        },
        WindowShape {
            id: String::from("R-running-release"),
            map_observed: masked,
            map_position_differs: None,
            ordinary: none_carried(),
            map_cells: Carried::Absent,
        },
    ]
}

fn map_window_shapes() -> [WindowShape; 2] {
    let compared = Some(MapObservation::Compared);
    [
        WindowShape {
            id: String::from("R-map-distinct"),
            map_observed: compared,
            map_position_differs: Some(MapPositionComparison::Different),
            ordinary: none_carried(),
            map_cells: Carried::Present,
        },
        WindowShape {
            id: String::from("R-map-equal"),
            map_observed: compared,
            map_position_differs: Some(MapPositionComparison::Equal),
            ordinary: none_carried(),
            map_cells: Carried::Present,
        },
    ]
}

const fn none_carried() -> [Carried; 4] {
    [
        Carried::Absent,
        Carried::Absent,
        Carried::Absent,
        Carried::Absent,
    ]
}

fn check_running_window(running: &Recorded, length: Option<u32>) {
    for (sample, label) in [
        (running.contact.unwrap(), "R-running: contact"),
        (running.wrap.unwrap(), "R-running: wrap"),
    ] {
        assert_ne!(sample.cmp(&running.first), Ordering::Less, "{label}");
        assert_ne!(sample.cmp(&running.last), Ordering::Greater, "{label}");
    }
    let holds = running.holds.unwrap();
    let advances = running.advances.unwrap();
    assert_ne!(holds, 0, "R-running: holds");
    assert_ne!(advances, 0, "R-running: advances");
    assert_eq!(
        holds.checked_add(advances),
        length,
        "R-running: they fill its window"
    );
}

fn check_release_window(release: &Recorded, running: &Recorded) {
    assert_eq!(
        release.first.cmp(&release.last),
        Ordering::Less,
        "R-running-release: a consecutive range"
    );
    let running_frames = running.first..=running.last;
    assert_eq!(
        (release.first..=release.last).find(|frame| running_frames.contains(frame)),
        None,
        "R-running-release: its own range"
    );
}

fn check_map_cuts(distinct: &Recorded, equal: &Recorded) {
    for cut in [distinct, equal] {
        assert_eq!(
            cut.first, cut.last,
            "{} ({}, entries {:?}) has one cut in {}",
            cut.id, cut.source, cut.entries, cut.row
        );
    }
    assert_ne!(
        distinct.first, equal.first,
        "the map cuts are distinct frames"
    );
    assert_eq!(
        distinct.map_cells, equal.map_cells,
        "the map cuts share one map extent"
    );
}

fn at([x, y]: [u16; 2], fraction: u16) -> Position {
    Pair {
        x: types::fixed(Wrapping(x), fraction),
        y: types::fixed(Wrapping(y), fraction),
    }
}

const RUNNING: Figure = Figure {
    pose: Pose {
        body: Body::Upright,
        action: Action::Running,
        facing: Facing::Right,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    },
    sprite: Sprite::Plain,
};

fn energy() -> WholeEnergy {
    WholeEnergy::new(99).expect("expected an energy of 99 in range")
}

fn upright_from(centre: Position, action: Action) -> State {
    let base = State::appears(centre, Facing::Right, energy());
    let movement = base.movement;
    let running_pose = RUNNING.pose;
    let pose = Pose {
        action,
        ..running_pose
    };
    State {
        figure: Figure { pose, ..RUNNING },
        movement: player::movement::Samus { pose, ..movement },
        ..base
    }
}

fn hold(frames: u8) -> Hold {
    Hold::new(frames).expect("expected a hold of 1 to 127 frames")
}

fn player_content<'a>(
    clips: &'a Clips,
    movement: &'a Floor,
    rules: &'a MovementRules,
) -> PlayerContent<'a, Floor, Clips> {
    PlayerContent {
        movement,
        appearance: clips,
        movement_rules: rules,
        appearance_rules: &AppearanceRules::VANILLA,
    }
}

impl Clips {
    fn of(clip: Option<Clip>) -> Self {
        let pace = Pace(Vec::from([hold(3), hold(3)]));
        Self::new(
            clip,
            Paces {
                boosted: EnumMap::from_array([
                    pace.clone(),
                    pace.clone(),
                    pace.clone(),
                    pace.clone(),
                    pace.clone(),
                ]),
                plain: pace,
            },
        )
    }

    fn striding() -> Self {
        Self::of(Some(Clip::new(
            types::program::Program(Vec::from([
                AppearanceProgram::show(hold(1), None),
                AppearanceProgram::show(hold(1), None),
                types::program::Step::Family(Control::Again(Step::FIRST)),
            ])),
            ClipMarks::default(),
        )))
    }

    fn missing() -> Self {
        Self::of(None)
    }
}

fn running_right() -> PlayerFrame {
    PlayerFrame {
        held: types::button::RIGHT,
        pressed: Buttons::default(),
        items: Set::default().into(),
        parity: types::Parity::Even,
        liquid: Liquid::NONE,
        activities: Set::default(),
        charge: Charge::new(0).expect("expected no charge in range"),
        hurt: PulseObservations {
            suit: Reading::Unreadable,
            grapple: Reading::Unreadable,
        },
        item_controls: ItemControlOutcome::Skipped,
        view_left: Wrapping(0),
        getaway_slowdown: GetawaySlowdown::NONE,
        getaway_carry: ZERO,
        hit: None,
        energy: energy(),
    }
}

struct CountedPlayerTurn<T> {
    turn: T,
    player_turns: Sender<PlayerFrame>,
}

impl<T: PlayerTurn> PlayerTurn for CountedPlayerTurn<T> {
    type Refusal = T::Refusal;

    fn turn(
        self,
        inputs: &PlayerFrame,
        sound: BoostSound<'_>,
    ) -> Result<PlayerReport, Self::Refusal> {
        let &frame = inputs;
        self.player_turns
            .send(frame)
            .expect("expected the row runner to count the player turns");
        self.turn.turn(inputs, sound)
    }
}

struct ReportedTurn(PlayerReport);

impl PlayerTurn for ReportedTurn {
    type Refusal = core::convert::Infallible;

    fn turn(self, _: &PlayerFrame, _: BoostSound<'_>) -> Result<PlayerReport, Self::Refusal> {
        Ok(self.0)
    }
}

fn reported(state: &State, early: Position, completed: Position) -> PlayerReport {
    let clips = Clips::striding();
    let rules = MovementRules::default();
    let floor = Floor::new(None);
    let report = Player {
        state,
        world: &floor.world(),
        content: player_content(&clips, &floor, &rules),
    }
    .turn(&running_right(), BoostSound::Observed(SoundsWaiting::NONE))
    .expect("expected her turn on open floor");
    let samus = report.samus;
    let outcome = report.outcome.expect("expected a movement outcome");
    PlayerReport {
        samus: player::movement::Samus {
            position: completed,
            ..samus
        },
        outcome: Some(player::movement::Outcome {
            position_after_moves: early,
            ..outcome
        }),
        ..report
    }
}

#[test]
fn admitted_frames_route_the_exact_early_and_completed_samples() {
    let constructed = vectors().constructed;
    for row in constructed
        .iter()
        .filter(|row| row.candidate == Candidate::Installs)
    {
        check_admitted_frame(row);
    }
}

fn check_admitted_frame(row: &Constructed) {
    let id = &row.id;
    let early = at(row.early_position.unwrap(), EARLY_FRACTION);
    let completed = at(row.completed_position.unwrap(), COMPLETED_FRACTION);
    let state = upright_from(at(row.previous_position, 0), Action::Running);
    let report = reported(&state, early, completed);
    let (player_turns, turns_taken) = channel();
    let frame = RunningFrame {
        player: CountedPlayerTurn {
            turn: ReportedTurn(reported(&state, early, completed)),
            player_turns,
        },
        map: row.map,
    };
    let running = frame
        .run(&running_right(), BoostSound::Observed(SoundsWaiting::NONE))
        .unwrap();
    assert_eq!(
        turns_taken.try_iter().count(),
        1,
        "{id} ({}, entries {:?}) gets one player turn",
        row.source,
        row.entries
    );
    let map = row.map_position.map(|place| at(place, EARLY_FRACTION));
    assert_eq!(
        running.mini_map(),
        map,
        "{id}: the early sample, fractions kept"
    );
    let camera = at(row.camera_position_input.unwrap(), COMPLETED_FRACTION);
    assert_eq!(
        running.camera().samus.position,
        camera,
        "{id}: completed position"
    );
    let motion = running.camera().outcome.as_ref().unwrap();
    assert_eq!(motion.position_after_moves, early, "{id}: completed motion");
    assert_eq!(running.into_candidate(), report, "{id}: candidate");
}

#[test]
fn a_refused_player_candidate_supplies_nothing() {
    let constructed = vectors().constructed;
    for row in constructed
        .iter()
        .filter(|row| row.candidate == Candidate::Withheld)
    {
        let id = &row.id;
        assert_eq!(
            row.player_refusal.as_deref(),
            Some("carried clip"),
            "{id} ({}, entries {:?}) expects a carried clip refusal",
            row.source,
            row.entries
        );
        check_refused_turn(row);
    }
}

fn check_refused_turn(row: &Constructed) {
    let id = &row.id;
    let state = upright_from(at(row.previous_position, 0), Action::Running);
    let clips = Clips::missing();
    let rules = MovementRules::default();
    let (player_turns, turns_taken) = channel();
    let floor = Floor::new(None);
    let world = floor.world();
    let frame = RunningFrame {
        player: CountedPlayerTurn {
            turn: Player {
                state: &state,
                world: &world,
                content: player_content(&clips, &floor, &rules),
            },
            player_turns,
        },
        map: row.map,
    };
    let refusal = frame
        .run(&running_right(), BoostSound::Observed(SoundsWaiting::NONE))
        .err();
    assert_eq!(
        refusal,
        Some(Unplayed::Clip(RUNNING)),
        "{id}: the carried clip refusal"
    );
    let turns = turns_taken.try_iter().count();
    assert_eq!(turns, 1, "{id}: one refused player turn");
}

#[test]
fn the_real_player_turn_gives_the_appearance_candidate() {
    for map in [EarlyMiniMap::Present, EarlyMiniMap::Absent] {
        check_real_turn(map);
    }
}

fn check_real_turn(map: EarlyMiniMap) {
    let state = upright_from(at([22, 17], 0), Action::Running);
    let clips = Clips::striding();
    let rules = MovementRules::default();
    let inputs = running_right();
    let floor = Floor::new(None);
    let world = floor.world();
    let expected = Player {
        state: &state,
        world: &world,
        content: player_content(&clips, &floor, &rules),
    }
    .turn(&inputs, BoostSound::Observed(SoundsWaiting::NONE))
    .unwrap();
    let (player_turns, turns_taken) = channel();
    let frame = RunningFrame {
        player: CountedPlayerTurn {
            turn: Player {
                state: &state,
                world: &world,
                content: player_content(&clips, &floor, &rules),
            },
            player_turns,
        },
        map,
    };
    let running = frame
        .run(&inputs, BoostSound::Observed(SoundsWaiting::NONE))
        .unwrap();
    let turns = turns_taken.try_iter().count();
    assert_eq!(turns, 1, "{map:?}: one player turn");
    check_real_running(map, running, &expected, &state);
}

fn check_real_running(
    map: EarlyMiniMap,
    running: play::Running,
    expected: &PlayerReport,
    state: &State,
) {
    let early = match map {
        EarlyMiniMap::Present => Some(expected.after_moves()),
        EarlyMiniMap::Absent => None,
    };
    assert_eq!(running.mini_map(), early, "{map:?}: map");
    assert_ne!(
        expected.appearance, state.appearance,
        "{map:?}: Appearance advanced"
    );
    assert_eq!(
        &running.into_candidate(),
        expected,
        "{map:?}: the candidate"
    );
}

const TOUCHDOWN_SPIN_END: EffectOffer =
    EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown);
const DRAWING_SPIN_END: EffectOffer = EffectOffer::usual(CueId::SpinEnded);

fn spin_bank() -> EffectBank {
    EffectBank::new(&[
        EffectBankRow::new(
            CueId::PlainSpin,
            SoundGroup::Action,
            EffectOccasion::Usual,
            CueAllowance::Fifteen,
        ),
        EffectBankRow::new(
            CueId::SpinEnded,
            SoundGroup::Action,
            EffectOccasion::Touchdown,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            CueId::SpinEnded,
            SoundGroup::Action,
            EffectOccasion::Usual,
            CueAllowance::Fifteen,
        ),
    ])
    .unwrap()
}

fn sender_with(bank: &EffectBank, cue: CueId, waiting: u8) -> EffectSender {
    let mut sender = EffectSender::new(bank, OfferCurrent::ENABLED);
    for _ in 0..waiting {
        let _ = sender.offer(EffectOffer::usual(cue)).unwrap();
    }
    sender
}

fn spin_touchdown(landing: &PlayerReport) -> EffectOffer {
    let movement = landing.outcome.as_ref().unwrap();
    assert_eq!(
        landing.figure.pose.action,
        Action::Landing(LandedFrom::Spin)
    );
    assert_eq!(
        movement.floor_response,
        Some(FloorResponse {
            kind: FloorResponseKind::UprightTouchdown,
            speed: VerticalSpeed(types::px(Wrapping(4))),
        })
    );
    assert_eq!(movement.touchdown_requests, [TOUCHDOWN_SPIN_END]);
    TOUCHDOWN_SPIN_END
}

fn assert_airborne_unspin(airborne: &PlayerReport) {
    let airborne_motion = airborne.outcome.as_ref().unwrap();
    assert_eq!(airborne.figure.pose.action, Action::Jumping);
    assert_eq!(airborne_motion.floor_response, None);
    assert_eq!(airborne_motion.touchdown_requests, []);
}

fn drawing_spin_end(report: &PlayerReport) -> EffectOffer {
    assert_eq!(report.appearance.kept_action, Action::Spinning);
    let drawing = report.sound_offers.drawing.unwrap();
    assert_eq!(drawing, DRAWING_SPIN_END);
    drawing
}

fn assert_spin_queue(sender: &EffectSender, waiting: u8, added: usize, stage: &str) {
    let expected: VecDeque<CueId> = repeat_n(CueId::PlainSpin, usize::from(waiting))
        .chain(repeat_n(CueId::SpinEnded, added))
        .collect();
    let queue = &sender.state().senders[SoundGroup::Action].queue;
    assert_eq!(
        queue.cues(),
        &expected,
        "{waiting} waiting, {stage}: {queue:?}"
    );
}

#[test]
fn touchdown_and_drawing_keep_separate_spin_end_allowances() {
    let bank = spin_bank();
    let platform = Floor::new(Some(12));
    let air = Floor::new(None);

    for (waiting, touchdown_added, landing_added, airborne_added) in
        [(5, 1, 2, 1), (6, 0, 1, 1), (14, 0, 1, 1), (15, 0, 0, 0)]
    {
        let counts = SpinCounts {
            waiting,
            touchdown_added,
            landing_added,
            airborne_added,
        };
        let airborne_sender = sender_with(&bank, CueId::PlainSpin, waiting);
        let inputs = PlayerFrame {
            held: Buttons::default(),
            ..running_right()
        };
        let landing = spin_turn(&platform, &inputs);
        check_spin_landing(airborne_sender.clone(), counts, &landing);

        let unspin = PlayerFrame {
            held: types::button::SHOOT,
            pressed: types::button::SHOOT,
            ..inputs
        };
        let airborne = spin_turn(&air, &unspin);
        check_airborne_unspin(airborne_sender, counts, &airborne);
    }
}

#[derive(Clone, Copy)]
struct SpinCounts {
    waiting: u8,
    touchdown_added: usize,
    landing_added: usize,
    airborne_added: usize,
}

fn spin_turn(floor: &Floor, inputs: &PlayerFrame) -> PlayerReport {
    let clips = Clips::striding();
    let rules = MovementRules::default();
    let state = falling_spinner(energy());
    Player {
        state: &state,
        world: &floor.world(),
        content: player_content(&clips, floor, &rules),
    }
    .turn(inputs, BoostSound::Observed(SoundsWaiting::NONE))
    .unwrap()
}

fn check_spin_landing(mut sender: EffectSender, counts: SpinCounts, landing: &PlayerReport) {
    let touchdown = spin_touchdown(landing);
    let _ = sender.offer(touchdown).unwrap();
    assert_spin_queue(
        &sender,
        counts.waiting,
        counts.touchdown_added,
        "after touchdown",
    );

    let drawing = drawing_spin_end(landing);
    let _ = sender.offer(drawing).unwrap();
    assert_spin_queue(
        &sender,
        counts.waiting,
        counts.landing_added,
        "after drawing the landing",
    );
}

fn check_airborne_unspin(mut sender: EffectSender, counts: SpinCounts, airborne: &PlayerReport) {
    assert_airborne_unspin(airborne);
    let airborne_drawing = drawing_spin_end(airborne);
    let _ = sender.offer(airborne_drawing).unwrap();
    assert_spin_queue(
        &sender,
        counts.waiting,
        counts.airborne_added,
        "after drawing the airborne unspin",
    );
}

#[derive(Clone, Copy)]
struct ContactSound {
    cue: CueId,
    allowance: CueAllowance,
}

fn contact_row(sound: ContactSound) -> EffectBankRow {
    let ContactSound { cue, allowance } = sound;
    EffectBankRow::new(cue, SoundGroup::Contact, EffectOccasion::Usual, allowance)
}

fn boost_bank() -> EffectBank {
    EffectBank::new(
        &[
            ContactSound {
                cue: CueId::Land,
                allowance: CueAllowance::Three,
            },
            ContactSound {
                cue: CueId::Footstep,
                allowance: CueAllowance::Six,
            },
            ContactSound {
                cue: CueId::Boosting,
                allowance: CueAllowance::Six,
            },
        ]
        .map(contact_row),
    )
    .unwrap()
}

fn assert_boost(report: &PlayerReport, first_hold: Hold, laps_left: Laps) {
    let animation = report.appearance.animation;
    assert_eq!(animation.stage, BoostStage::Boosting);
    assert_eq!(
        animation.progress,
        ClipProgress::new(Step::FIRST, first_hold.frames())
    );
    assert_eq!(animation.laps_left, LapsLeft::WithBooster(laps_left));
}

#[test]
fn running_frame_uses_the_measured_count_or_the_queue_at_the_boost_offer() {
    let bank = boost_bank();
    let sender = sender_with(&bank, CueId::Footstep, 2);
    let carried = sender.state().clone();
    let contact = Step(1);
    let stage_two_hold = hold(9);
    let stage_three_hold = hold(4);
    let clips = boosted_clips(contact, stage_two_hold, stage_three_hold);
    let rules = MovementRules::default();
    let floor = Floor::new(Some(10));
    let world = floor.world();
    let state = boosted_runner(contact);
    let frame = || RunningFrame {
        player: Player {
            state: &state,
            world: &world,
            content: player_content(&clips, &floor, &rules),
        },
        map: EarlyMiniMap::Absent,
    };
    let inputs = boosted_running_right();
    let measured = SoundsWaiting::new(2).unwrap();
    let observed = frame()
        .run(&inputs, BoostSound::Observed(measured))
        .unwrap()
        .into_candidate();
    assert_boost(&observed, stage_two_hold, Laps::ONE);
    let mut sound = sender.clone().batch();
    let live = frame()
        .run(&inputs, BoostSound::Live(&mut sound))
        .unwrap()
        .into_candidate();
    assert_eq!(sender.state(), &carried);
    assert_boost(&live, stage_three_hold, Laps::ONE);
    assert_live_offers(live, &observed);
    assert_joined_batch(sound);
}

fn boosted_runner(contact: Step) -> State {
    with_boost(
        &falling_runner(energy()),
        Animation {
            stage: BoostStage::Stage3,
            laps_left: LapsLeft::WithBooster(Laps::ONE),
            progress: ClipProgress::new(contact, Frames::LAST),
        },
    )
}

fn boosted_clips(contact: Step, stage_two_hold: Hold, stage_three_hold: Hold) -> Clips {
    let Clips {
        mut clip, paces, ..
    } = Clips::striding();
    let _ = clip.as_mut().unwrap().marks.contacts.insert(contact);
    let Paces {
        plain,
        boosted: striding,
    } = paces;
    let [stage_zero, stage_one, _, _, boosting] = striding.into_array();
    let boosted = EnumMap::from_array([
        stage_zero,
        stage_one,
        Pace(Vec::from([stage_two_hold, hold(3)])),
        Pace(Vec::from([stage_three_hold, hold(3)])),
        boosting,
    ]);
    Clips::new(clip, Paces { plain, boosted })
}

fn boosted_running_right() -> PlayerFrame {
    PlayerFrame {
        held: types::button::RIGHT.union(types::button::RUN),
        items: set_of([Item::SpeedBooster]).into(),
        ..running_right()
    }
}

fn assert_live_offers(live: PlayerReport, observed: &PlayerReport) {
    assert_eq!(live.sound_offers, observed.sound_offers);
    assert_eq!(
        live.sound_offers.stride,
        Some(EffectOffer::usual(CueId::Footstep))
    );
    assert_eq!(
        live.sound_offers.clip,
        Some(EffectOffer::usual(CueId::Boosting))
    );
    let touchdown = live.outcome.unwrap().touchdown_requests;
    assert_eq!(touchdown, [EffectOffer::usual(CueId::Land)]);
}

fn assert_joined_batch(sound: EffectBatch) {
    let EffectBatch {
        sender: next,
        offers: reports,
    } = sound;
    assert_eq!(
        reports
            .iter()
            .find(|report| report.result != EffectDisposition::Joined),
        None
    );
    assert_eq!(
        reports
            .iter()
            .map(|report| report.waiting.get())
            .collect::<Vec<_>>(),
        [2, 3]
    );
    assert_eq!(
        next.state().senders[SoundGroup::Contact].queue.cues(),
        &[
            CueId::Footstep,
            CueId::Footstep,
            CueId::Footstep,
            CueId::Boosting,
        ]
    );
}
