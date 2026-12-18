#![cfg(test)]

use core::cell::Cell as Counter;
use core::num::Wrapping;
use enum_map::EnumMap;
use play::{EarlyMiniMap, Player, PlayerTurn, Running, RunningFrame};
use player::appearance::{
    AppearanceContent, AppearanceRules, Charge, Clip, Control, Figure, Hold, Instruction, Liquid,
    Pace, Paces, PulseColours, PulseObservations, Reading, SoundsWaiting, Step,
};
use player::movement::{GetawaySlowdown, MovementRules};
use player::pose::{Action, Aim, FiringDirection, Gun, Legs, Pose, Sprite};
use player::{PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use render::{Colour, RowColours};
use serde::Deserialize;
use types::item_controls::ItemControlOutcome;
use types::{Body, Buttons, Facing, Pair, Position, Radius, Set, WholeEnergy, ZERO};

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
    map_observed: MapMask,
    holds: Option<u32>,
    advances: Option<u32>,
    contact: Option<u32>,
    wrap: Option<u32>,
    map_position_differs: Option<MapDistinction>,
    map_cells: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum MapMask {
    Unobserved,
    Observed,
}

impl From<bool> for MapMask {
    fn from(observed: bool) -> Self {
        if observed {
            Self::Observed
        } else {
            Self::Unobserved
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum MapDistinction {
    Equal,
    Differs,
}

impl From<bool> for MapDistinction {
    fn from(differs: bool) -> Self {
        if differs { Self::Differs } else { Self::Equal }
    }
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
    map: Participation,
    map_position: Option<[u16; 2]>,
    camera_position_input: Option<[u16; 2]>,
    player_refusal: Option<String>,
    appearance_calls: u32,
    camera_calls: u32,
    candidate: Candidate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Participation {
    Absent,
    Present,
}

impl From<bool> for Participation {
    fn from(present: bool) -> Self {
        if present { Self::Present } else { Self::Absent }
    }
}

impl From<Participation> for EarlyMiniMap {
    fn from(map: Participation) -> Self {
        match map {
            Participation::Present => Self::Present,
            Participation::Absent => Self::Absent,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Candidate {
    Installs,
    Withheld,
}

impl From<bool> for Candidate {
    fn from(installs: bool) -> Self {
        if installs {
            Self::Installs
        } else {
            Self::Withheld
        }
    }
}

const ENTRY: &str = "RunningFrame";
const RECORDED_ROW: &str = "Ceres running";
const EARLY_FRACTION: u16 = 0x4000;
const COMPLETED_FRACTION: u16 = 0xC000;

fn read_vectors() -> Vec<RunningVector> {
    let text = vector_file::read("running-frame").expect("expected the running-frame vectors");
    toml::from_str::<VectorFile>(&text)
        .expect("expected the running-frame vectors to parse")
        .running_frame
}

fn recorded() -> Vec<Recorded> {
    let rows: Vec<_> = read_vectors()
        .into_iter()
        .filter_map(|vector| match vector {
            RunningVector::Recorded(row) => Some(row),
            RunningVector::Constructed(_) => None,
        })
        .collect();
    assert_eq!(rows.len(), 4, "expected four recorded running frames");
    rows
}

fn constructed() -> Vec<Constructed> {
    let rows: Vec<_> = read_vectors()
        .into_iter()
        .filter_map(|vector| match vector {
            RunningVector::Constructed(row) => Some(row),
            RunningVector::Recorded(_) => None,
        })
        .collect();
    assert_eq!(rows.len(), 3, "expected three constructed running frames");
    for row in &rows {
        assert_eq!(row.entries, [ENTRY], "{}: entries", row.id);
        assert!(
            row.source.starts_with("constructed: "),
            "{}: source",
            row.id
        );
    }
    rows
}

fn recorded_named<'a>(rows: &'a [Recorded], id: &str) -> &'a Recorded {
    rows.iter()
        .find(|row| row.id == id)
        .unwrap_or_else(|| panic!("expected the recorded window {id}"))
}

const fn within(row: &Recorded, frame: Option<u32>) -> bool {
    match frame {
        Some(frame) => row.first <= frame && frame <= row.last,
        None => false,
    }
}

fn window_length(row: &Recorded) -> Option<u32> {
    row.last.checked_sub(row.first)?.checked_add(1)
}

const fn ordinary_fields_absent(row: &Recorded) -> bool {
    row.holds.is_none() && row.advances.is_none() && row.contact.is_none() && row.wrap.is_none()
}

#[test]
fn recorded_windows_keep_their_roles_fields_and_masks() {
    let rows = recorded();
    for row in &rows {
        assert_eq!(row.entries, [ENTRY], "{}: entries", row.id);
        assert_eq!(
            row.source,
            format!("recorded: {RECORDED_ROW}"),
            "{}: source",
            row.id
        );
        assert_eq!(row.row, RECORDED_ROW, "{}: row", row.id);
        assert!(row.first <= row.last, "{}: a consecutive range", row.id);
    }

    let running = recorded_named(&rows, "R-running");
    assert_eq!(running.map_observed, MapMask::Unobserved, "R-running: mask");
    for (field, frame) in [("contact", running.contact), ("wrap", running.wrap)] {
        assert!(
            within(running, frame),
            "R-running: {field} within its window"
        );
    }
    let holds = running.holds.expect("expected R-running's holds");
    let advances = running.advances.expect("expected R-running's advances");
    assert!(
        holds > 0 && advances > 0,
        "R-running: both holds and advances"
    );
    assert_eq!(
        holds.checked_add(advances),
        window_length(running),
        "R-running: holds and advances fill its window"
    );
    assert_eq!(
        running.map_position_differs, None,
        "R-running: no map distinction"
    );
    assert_eq!(running.map_cells, None, "R-running: no map extent");

    let release = recorded_named(&rows, "R-running-release");
    assert_eq!(
        release.map_observed,
        MapMask::Unobserved,
        "R-running-release: mask"
    );
    assert!(
        release.first < release.last,
        "R-running-release: a range of frames"
    );
    assert!(
        release.first > running.last || release.last < running.first,
        "R-running-release: its own range, apart from R-running"
    );
    assert!(
        ordinary_fields_absent(release),
        "R-running-release: no ordinary fields"
    );
    assert_eq!(
        release.map_position_differs, None,
        "R-running-release: no map distinction"
    );
    assert_eq!(release.map_cells, None, "R-running-release: no map extent");

    let distinct = recorded_named(&rows, "R-map-distinct");
    let equal = recorded_named(&rows, "R-map-equal");
    for (row, distinction) in [
        (distinct, MapDistinction::Differs),
        (equal, MapDistinction::Equal),
    ] {
        assert_eq!(row.map_observed, MapMask::Observed, "{}: mask", row.id);
        assert_eq!(row.first, row.last, "{}: one cut", row.id);
        assert_eq!(
            row.map_position_differs,
            Some(distinction),
            "{}: distinction",
            row.id
        );
        assert!(row.map_cells.is_some(), "{}: observed map extent", row.id);
        assert!(
            ordinary_fields_absent(row),
            "{}: no ordinary fields",
            row.id
        );
    }
    assert_ne!(
        distinct.first, equal.first,
        "the two map cuts are distinct frames"
    );
    assert_eq!(
        distinct.map_cells, equal.map_cells,
        "the two map cuts share one map extent"
    );
}

fn at([x, y]: [u16; 2]) -> Position {
    Pair {
        x: types::px(Wrapping(x)),
        y: types::px(Wrapping(y)),
    }
}

fn at_fraction([x, y]: [u16; 2], fraction: u16) -> Position {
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

fn running_from(previous: [u16; 2]) -> State {
    let mut state = State::appears(at(previous), Facing::Right, energy());
    state.figure = RUNNING;
    state.movement.pose = RUNNING.pose;
    state
}

fn hold(frames: u8) -> Hold {
    Hold::new(frames).expect("expected a hold of 1 to 127 frames")
}

struct Clips {
    stride: Option<Clip>,
    paces: Paces,
    pulse_colours: PulseColours,
}

impl Clips {
    fn of(stride: Option<Clip>) -> Self {
        let pace = || Pace(Vec::from([hold(3), hold(3)]));
        let black = RowColours([Colour::BLACK; 16]);
        Self {
            stride,
            paces: Paces {
                plain: pace(),
                boosted: EnumMap::from_fn(|_| pace()),
            },
            pulse_colours: PulseColours {
                hurt: black,
                suits: EnumMap::from_fn(|_| black),
                cinematic_grey: black,
            },
        }
    }

    fn striding() -> Self {
        Self::of(Some(Clip {
            instructions: Vec::from([
                Instruction::Show(hold(1)),
                Instruction::Show(hold(1)),
                Instruction::Control(Control::Again(Step::FIRST)),
            ]),
            kick: None,
            fast_fall: None,
            rising: None,
            contacts: std::collections::BTreeSet::new(),
        }))
    }

    fn missing() -> Self {
        Self::of(None)
    }
}

impl AppearanceContent for Clips {
    fn clip(&self, _: &Figure) -> Option<&Clip> {
        self.stride.as_ref()
    }

    fn paces(&self) -> &Paces {
        &self.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.pulse_colours
    }
}

struct OpenFloor;

impl player::HerPoses for OpenFloor {
    fn radius(&self, _: Pose) -> Option<Radius> {
        Some(Pair {
            x: Wrapping(5),
            y: Wrapping(21),
        })
    }

    fn cannon_heading(&self, _: Pose) -> Option<FiringDirection> {
        None
    }
}

impl types::World for OpenFloor {
    type Reason = core::convert::Infallible;

    fn span(&self, _: types::Span) -> impl FnMut() -> Result<types::Block, Self::Reason> {
        || Ok(types::Block::Air)
    }

    fn lets_through(&self, _: types::Cell, _: types::Way) -> Result<bool, Self::Reason> {
        Ok(false)
    }

    fn solid_enemies(&self) -> &[types::Hitbox] {
        &[]
    }
}

fn running_right() -> PlayerFrame {
    PlayerFrame {
        held: types::button::RIGHT,
        pressed: Buttons::default(),
        items: Set::default(),
        parity: types::Parity::Even,
        liquid: Liquid::NONE,
        sounds_waiting: SoundsWaiting::new(0).expect("expected 0 sounds waiting in range"),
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

fn player<'a>(
    state: &'a State,
    clips: &'a Clips,
    rules: &'a MovementRules,
) -> Player<'a, OpenFloor, OpenFloor, Clips> {
    Player {
        state,
        world: &OpenFloor,
        content: PlayerContent {
            movement: &OpenFloor,
            appearance: clips,
            movement_rules: rules,
            appearance_rules: &AppearanceRules::VANILLA,
        },
    }
}

struct ConstructedTurn<'a> {
    report: PlayerReport,
    turns: &'a Counter<u32>,
}

impl PlayerTurn for ConstructedTurn<'_> {
    type Refusal = core::convert::Infallible;

    fn turn(self, _: &PlayerFrame) -> Result<PlayerReport, Self::Refusal> {
        self.turns.set(self.turns.get().wrapping_add(1));
        Ok(self.report)
    }
}

fn camera_calls(running: Option<&Running>) -> u32 {
    u32::from(running.is_some())
}

fn constructed_report(state: &State, early: Position, completed: Position) -> PlayerReport {
    let clips = Clips::striding();
    let rules = MovementRules::default();
    let mut report = player(state, &clips, &rules)
        .turn(&running_right())
        .expect("expected her turn on open floor");
    report.samus.position = completed;
    report
        .outcome
        .as_mut()
        .expect("expected a movement outcome")
        .position_after_moves = early;
    report
}

#[test]
fn admitted_frames_supply_the_exact_early_and_completed_positions() {
    for row in constructed()
        .into_iter()
        .filter(|row| row.candidate == Candidate::Installs)
    {
        let id = &row.id;
        let state = running_from(row.previous_position);
        let early = at_fraction(
            row.early_position.expect("expected an early position"),
            EARLY_FRACTION,
        );
        let completed = at_fraction(
            row.completed_position
                .expect("expected a completed position"),
            COMPLETED_FRACTION,
        );
        let report = constructed_report(&state, early, completed);
        let turns = Counter::new(0);
        let frame = RunningFrame {
            player: ConstructedTurn {
                report: report.clone(),
                turns: &turns,
            },
            map: row.map.into(),
        };
        let running = frame.run(&running_right()).unwrap();

        assert_eq!(turns.get(), row.appearance_calls, "{id}: appearance calls");
        assert_eq!(
            camera_calls(Some(&running)),
            row.camera_calls,
            "{id}: camera calls"
        );
        assert_eq!(
            row.map_position.is_some(),
            row.map == Participation::Present,
            "{id}: a map position exactly when the map takes part"
        );
        let map = row
            .map_position
            .map(|place| at_fraction(place, EARLY_FRACTION));
        assert_eq!(
            running.mini_map(),
            map,
            "{id}: the early position, fractions kept"
        );
        let camera = row.camera_position_input.expect("expected a camera input");
        assert_eq!(
            running.camera().samus.position,
            at_fraction(camera, COMPLETED_FRACTION),
            "{id}: camera position"
        );
        assert_eq!(
            running.camera().outcome,
            report.outcome,
            "{id}: completed motion"
        );
        assert_ne!(
            running.camera().samus.position,
            at(row.previous_position),
            "{id}: camera reads the completed position, not the previous one"
        );
        assert_eq!(running.into_candidate(), report, "{id}: candidate");
    }
}

#[test]
fn a_refused_player_candidate_supplies_nothing() {
    for row in constructed()
        .into_iter()
        .filter(|row| row.candidate == Candidate::Withheld)
    {
        let id = &row.id;
        assert_eq!(row.player_refusal.as_deref(), Some("carried clip"), "{id}");
        assert_eq!(row.map_position, None, "{id}: no map sample");
        assert_eq!(row.camera_position_input, None, "{id}: no camera sample");
        let state = running_from(row.previous_position);
        let clips = Clips::missing();
        let rules = MovementRules::default();
        let frame = RunningFrame {
            player: player(&state, &clips, &rules),
            map: row.map.into(),
        };
        let refused = frame.run(&running_right());

        assert_eq!(refused, Err(Unplayed::Clip(RUNNING)), "{id}: refusal");
        assert_eq!(row.appearance_calls, 0, "{id}: appearance calls");
        assert_eq!(
            camera_calls(refused.as_ref().ok()),
            row.camera_calls,
            "{id}: camera calls"
        );
    }
}

#[test]
fn the_running_turn_reaches_appearance_once() {
    for map in [EarlyMiniMap::Present, EarlyMiniMap::Absent] {
        let state = running_from([22, 17]);
        let clips = Clips::striding();
        let rules = MovementRules::default();
        let once = state
            .frame(
                &running_right(),
                &OpenFloor,
                player(&state, &clips, &rules).content,
            )
            .unwrap();
        let frame = RunningFrame {
            player: player(&state, &clips, &rules),
            map,
        };
        let running = frame.run(&running_right()).unwrap();

        let expected = (map == EarlyMiniMap::Present).then_some(once.after_moves());
        assert_eq!(running.mini_map(), expected, "{map:?}: map");
        assert_ne!(
            once.appearance, state.appearance,
            "{map:?}: Appearance advanced"
        );
        assert_eq!(
            running.into_candidate(),
            once,
            "{map:?}: one whole player turn"
        );
    }
}
