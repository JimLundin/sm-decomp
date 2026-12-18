#![cfg(test)]

use core::cell::Cell as Counter;
use core::num::Wrapping;
use enum_map::EnumMap;
use play::{EarlyMiniMap, Player, PlayerTurn, RunningFrame};
use player::appearance::{
    AppearanceContent, AppearanceRules, Charge, Clip, Control, Figure, Hold, Instruction, Liquid,
    Pace, Paces, PulseColours, PulseObservations, Reading, SoundsWaiting, Step,
};
use player::movement::{GetawaySlowdown, MovementRules};
use player::pose::{Action, Aim, FiringDirection, Gun, Legs, Pose, Sprite};
use player::{PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use render::{Colour, RowColours};
use serde::{Deserialize, Deserializer};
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
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "row")]
    _row: String,
    first: u32,
    last: u32,
    map_observed: Option<bool>,
    holds: Option<u32>,
    advances: Option<u32>,
    contact: Option<u32>,
    wrap: Option<u32>,
    map_position_differs: Option<bool>,
    map_cells: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    previous_position: [u16; 2],
    early_position: Option<[u16; 2]>,
    completed_position: Option<[u16; 2]>,
    #[serde(deserialize_with = "early_mini_map")]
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

fn early_mini_map<'de, D: Deserializer<'de>>(wire: D) -> Result<EarlyMiniMap, D::Error> {
    bool::deserialize(wire).map(EarlyMiniMap::from)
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

const EARLY_FRACTION: u16 = 0x4000;
const COMPLETED_FRACTION: u16 = 0xC000;

fn vectors() -> (Vec<Recorded>, Vec<Constructed>) {
    let text = vector_file::read("running-frame").expect("expected the running-frame vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    let mut recorded = Vec::new();
    let mut constructed = Vec::new();
    for vector in file.running_frame {
        match vector {
            RunningVector::Recorded(row) => recorded.push(row),
            RunningVector::Constructed(row) => constructed.push(row),
        }
    }
    assert_eq!((recorded.len(), constructed.len()), (4, 3), "the two forms");
    (recorded, constructed)
}

#[test]
fn recorded_windows_keep_their_roles_and_masks() {
    let (recorded, _) = vectors();
    let shapes: Vec<_> = recorded
        .iter()
        .map(|row| {
            let ordinary = [row.holds, row.advances, row.contact, row.wrap];
            (
                row.id.as_str(),
                row.map_observed,
                row.map_position_differs,
                ordinary.map(|field| field.is_some()),
                row.map_cells.is_some(),
            )
        })
        .collect();
    assert_eq!(
        shapes,
        [
            ("R-running", Some(false), None, [true; 4], false),
            ("R-running-release", Some(false), None, [false; 4], false),
            ("R-map-distinct", Some(true), Some(true), [false; 4], true),
            ("R-map-equal", Some(true), Some(false), [false; 4], true),
        ],
        "labels, masks, distinctions and the fields each window carries"
    );
    let [running, release, distinct, equal] = &recorded[..] else {
        panic!("expected four recorded windows");
    };

    let window = running.first..=running.last;
    let length = running.last.checked_sub(running.first).map(|span| span + 1);
    assert!(
        window.contains(&running.contact.unwrap()),
        "R-running: contact"
    );
    assert!(window.contains(&running.wrap.unwrap()), "R-running: wrap");
    let (holds, advances) = (running.holds.unwrap(), running.advances.unwrap());
    assert!(holds > 0 && advances > 0, "R-running: holds and advances");
    assert_eq!(
        holds.checked_add(advances),
        length,
        "R-running: they fill its window"
    );

    assert!(
        release.first < release.last,
        "R-running-release: a consecutive range"
    );
    assert!(
        release.first > running.last || release.last < running.first,
        "R-running-release: its own range"
    );

    for cut in [distinct, equal] {
        assert_eq!(cut.first, cut.last, "{}: one consecutive cut", cut.id);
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

fn running_from(previous: [u16; 2]) -> State {
    let mut state = State::appears(at(previous, 0), Facing::Right, energy());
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

struct CountedPlayerTurn<'a, T> {
    turn: T,
    player_turns: &'a Counter<u32>,
}

impl<T: PlayerTurn> PlayerTurn for CountedPlayerTurn<'_, T> {
    type Refusal = T::Refusal;

    fn turn(self, inputs: &PlayerFrame) -> Result<PlayerReport, Self::Refusal> {
        self.player_turns
            .set(self.player_turns.get().wrapping_add(1));
        self.turn.turn(inputs)
    }
}

struct ReportedTurn(PlayerReport);

impl PlayerTurn for ReportedTurn {
    type Refusal = core::convert::Infallible;

    fn turn(self, _: &PlayerFrame) -> Result<PlayerReport, Self::Refusal> {
        Ok(self.0)
    }
}

fn reported(state: &State, early: Position, completed: Position) -> PlayerReport {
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
fn admitted_frames_route_the_exact_early_and_completed_samples() {
    let (_, constructed) = vectors();
    for row in constructed
        .iter()
        .filter(|row| row.candidate == Candidate::Installs)
    {
        let id = &row.id;
        let early = at(row.early_position.unwrap(), EARLY_FRACTION);
        let completed = at(row.completed_position.unwrap(), COMPLETED_FRACTION);
        let report = reported(&running_from(row.previous_position), early, completed);
        let player_turns = Counter::new(0);
        let frame = RunningFrame {
            player: CountedPlayerTurn {
                turn: ReportedTurn(report.clone()),
                player_turns: &player_turns,
            },
            map: row.map,
        };
        let running = frame.run(&running_right()).unwrap();

        assert_eq!(player_turns.get(), 1, "{id}: one player turn");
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
}

#[test]
fn a_refused_player_candidate_supplies_nothing() {
    let (_, constructed) = vectors();
    for row in constructed
        .iter()
        .filter(|row| row.candidate == Candidate::Withheld)
    {
        let id = &row.id;
        assert_eq!(row.player_refusal.as_deref(), Some("carried clip"), "{id}");
        let state = running_from(row.previous_position);
        let clips = Clips::missing();
        let rules = MovementRules::default();
        let player_turns = Counter::new(0);
        let frame = RunningFrame {
            player: CountedPlayerTurn {
                turn: player(&state, &clips, &rules),
                player_turns: &player_turns,
            },
            map: row.map,
        };

        let Err(Unplayed::Clip(figure)) = frame.run(&running_right()) else {
            panic!("{id}: expected the carried clip refusal");
        };
        assert_eq!(figure, RUNNING, "{id}: the carried figure");
        assert_eq!(player_turns.get(), 1, "{id}: one refused player turn");
    }
}

#[test]
fn the_real_player_turn_gives_the_appearance_candidate() {
    for map in [EarlyMiniMap::Present, EarlyMiniMap::Absent] {
        let state = running_from([22, 17]);
        let clips = Clips::striding();
        let rules = MovementRules::default();
        let expected = player(&state, &clips, &rules)
            .turn(&running_right())
            .unwrap();
        let player_turns = Counter::new(0);
        let frame = RunningFrame {
            player: CountedPlayerTurn {
                turn: player(&state, &clips, &rules),
                player_turns: &player_turns,
            },
            map,
        };
        let running = frame.run(&running_right()).unwrap();

        assert_eq!(player_turns.get(), 1, "{map:?}: one player turn");
        let early = (map == EarlyMiniMap::Present).then_some(expected.after_moves());
        assert_eq!(running.mini_map(), early, "{map:?}: map");
        assert_ne!(
            expected.appearance, state.appearance,
            "{map:?}: Appearance advanced"
        );
        assert_eq!(running.into_candidate(), expected, "{map:?}: the candidate");
    }
}
