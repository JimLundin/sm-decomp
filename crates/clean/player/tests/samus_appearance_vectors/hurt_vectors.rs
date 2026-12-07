use enum_map::EnumMap;
use player::appearance::{
    AppearanceFrame, AppearanceRules, AppearanceState, Figure, FrameOutputs, FramePart,
    GrappleActivity, HurtCount, MoveEvent, PaletteObservations, PaletteOpportunity, PulseColours,
    PulseObservations, PulseOutcome, Pulsed, Reading, RoomColours, Suit, Unrecognized,
};
use player::pose::{Action, Aim, Gun, Legs, Pose, Sprite};
use render::{Colour, RowColours};
use serde::Deserialize;
use types::{Facing, Set, Turn, WholeEnergy};

use super::{
    Library, VectorContent, VectorInputs, action, asked, frame, named, play, read_file, sounds,
    untouched, whole_energy,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum HurtPart {
    Initialization,
    Movement,
    Palette,
    Drawing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HurtVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    parts: Vec<HurtPart>,
    before: Before,
    energy_fell: bool,
    push_started: bool,
    #[serde(default)]
    cinematic: bool,
    pose_after: Option<PoseAfter>,
    #[serde(default)]
    items: Vec<String>,
    grapple: Option<GrappleActivity>,
    #[serde(default)]
    unavailable: Vec<Unavailable>,
    #[serde(default)]
    outcome: Outcome,
    after: After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Unavailable {
    Suit,
    Grapple,
    RoomColours,
    Levels,
    Effects,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum Outcome {
    #[default]
    Pulsed,
    Unrecognized,
}

impl Outcome {
    const fn expected(self) -> PulseOutcome {
        match self {
            Self::Pulsed => Ok(Pulsed),
            Self::Unrecognized => Err(Unrecognized),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    count: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PoseAfter {
    body: String,
    action: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    count: u8,
    row: Fixture,
    sounds: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnEnergyVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    parts: Vec<HurtPart>,
    before: Drawn,
    energy: u16,
    #[serde(default)]
    push_started: bool,
    after: Drawn,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Drawn {
    drawn_energy: u16,
    count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Fixture {
    Before,
    Hurt,
    Suit,
    Grey,
}

const FIXTURES: [Fixture; 4] = [Fixture::Before, Fixture::Hurt, Fixture::Suit, Fixture::Grey];

const fn red_level(fixture: Fixture) -> u16 {
    match fixture {
        Fixture::Before => 1,
        Fixture::Hurt => 2,
        Fixture::Suit => 3,
        Fixture::Grey => 4,
    }
}

const OTHER_SUITS: [u16; 2] = [5, 6];

fn row(red: u16) -> RowColours {
    RowColours(std::array::from_fn(|slot| {
        let slot = u16::try_from(slot).expect("expected a row's colour below 16");
        Colour::from_channels([red, slot, 0])
    }))
}

pub fn invented_pulse_colours() -> PulseColours {
    let [varia, gravity] = OTHER_SUITS.map(row);
    PulseColours {
        hurt: row(red_level(Fixture::Hurt)),
        suits: EnumMap::from_fn(|suit| match suit {
            Suit::Power => row(red_level(Fixture::Suit)),
            Suit::Varia => varia,
            Suit::Gravity => gravity,
        }),
        cinematic_grey: row(red_level(Fixture::Grey)),
    }
}

fn pulse_action(name: &str) -> Action {
    if name == "Turning" {
        Action::Turning(Turn::Ground)
    } else {
        action(name)
    }
}

fn figure_after(given: Option<&PoseAfter>) -> Figure {
    let (body, action) = given.map_or((types::Body::Upright, Action::Running), |pose| {
        (named(&pose.body), pulse_action(&pose.action))
    });
    Figure {
        pose: Pose {
            body,
            action,
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: Sprite::Plain,
    }
}

const READ_POSE: &str = "Upright Running Right Forward";

const MOVING_CLIP: &str = "stand";

fn reading<T>(value: T, fact: Unavailable, unavailable: &[Unavailable]) -> Reading<T> {
    if unavailable.contains(&fact) {
        Reading::Unreadable
    } else {
        Reading::Read(value)
    }
}

fn observations(grapple: GrappleActivity, unavailable: &[Unavailable]) -> PaletteOpportunity {
    PaletteOpportunity::Observed(PaletteObservations {
        pulse: PulseObservations {
            suit: reading(Suit::Power, Unavailable::Suit, unavailable),
            grapple: reading(grapple, Unavailable::Grapple, unavailable),
        },
        room_colours: reading(RoomColours::Standard, Unavailable::RoomColours, unavailable),
        levels: reading(Set::default(), Unavailable::Levels, unavailable),
        effects: reading(Set::default(), Unavailable::Effects, unavailable),
    })
}

fn hurt_frame(
    id: &str,
    parts: &[HurtPart],
    given: &VectorInputs,
    figure: Figure,
    push_started: bool,
    palette: PaletteOpportunity,
) -> AppearanceFrame {
    let mut frame = frame(given, Set::default());
    frame.inputs.figure = figure;
    frame.inputs.figure_after = figure;
    frame.inputs.moves[MoveEvent::PushStarted] = push_started;
    for &part in parts {
        let once = |had: &mut bool| {
            assert!(!*had, "{id}: expected {part:?} once");
            *had = true;
        };
        match part {
            HurtPart::Initialization => once(&mut frame.parts[FramePart::Initialization]),
            HurtPart::Movement => once(&mut frame.parts[FramePart::Movement]),
            HurtPart::Drawing => once(&mut frame.parts[FramePart::Drawing]),
            HurtPart::Palette => {
                assert_eq!(
                    frame.palette,
                    PaletteOpportunity::Absent,
                    "{id}: expected {part:?} once"
                );
                frame.palette = palette;
            }
        }
    }
    frame
}

fn hurt_content(figure: Figure, library: &Library) -> VectorContent<'_> {
    VectorContent {
        clips: vec![(figure, library.clip(MOVING_CLIP))],
        library,
    }
}

fn row_after(outputs: &FrameOutputs, id: &str) -> Fixture {
    let Some(colours) = outputs.her_colours else {
        return Fixture::Before;
    };
    FIXTURES
        .into_iter()
        .find(|&fixture| row(red_level(fixture)) == colours)
        .unwrap_or_else(|| panic!("{id}: expected her row to take a fixture, found {colours:?}"))
}

fn hurt_count(frames: u8) -> HurtCount {
    HurtCount::new(frames)
        .unwrap_or_else(|| panic!("expected a hurt count of 0 to 59, found {frames}"))
}

fn run(vector: &HurtVector, library: &Library) {
    let id = &vector.id;
    let given = VectorInputs {
        pose: READ_POSE.to_owned(),
        items: vector.items.clone(),
        cinematic: vector.cinematic,
        ..VectorInputs::default()
    };
    let energy = whole_energy(given.energy);
    let kept = if vector.energy_fell {
        whole_energy(given.energy.saturating_add(1))
    } else {
        energy
    };
    let before = AppearanceState {
        hurt_count: hurt_count(vector.before.count),
        drawn_energy: kept,
        ..untouched()
    };
    let figure = figure_after(vector.pose_after.as_ref());
    let grapple = vector.grapple.unwrap_or(GrappleActivity::Dormant);
    let frame = hurt_frame(
        id,
        &vector.parts,
        &given,
        figure,
        vector.push_started,
        observations(grapple, &vector.unavailable),
    );
    let content = hurt_content(figure, library);
    let (after, outputs) = play(before, &frame, &content, &AppearanceRules::VANILLA);
    let source = &vector.source;
    assert_eq!(
        after.hurt_count,
        hurt_count(vector.after.count),
        "{id} ({source}): expected the hurt count `after` gives"
    );
    let drawn = if vector.parts.contains(&HurtPart::Drawing) {
        energy
    } else {
        kept
    };
    assert_eq!(
        after.drawn_energy, drawn,
        "{id}: expected the energy her drawing keeps"
    );
    assert_eq!(
        (after.kept_action, after.cannon, after.dust),
        (before.kept_action, before.cannon, before.dust),
        "{id}: expected her kept action, cannon and puff as they were"
    );
    assert_eq!(
        row_after(&outputs, id),
        vector.after.row,
        "{id}: expected her row as `after` gives it"
    );
    assert_eq!(
        asked(&outputs),
        sounds(&vector.after.sounds),
        "{id}: expected, in order, what the speaker plays as `after` lists it"
    );
    assert_eq!(outputs.contact, None, "{id}: expected no graphical contact");
    let outcome = vector
        .parts
        .contains(&HurtPart::Palette)
        .then(|| vector.outcome.expected());
    assert_eq!(
        outputs.hurt_colours, outcome,
        "{id}: expected the pulse's outcome as `outcome` gives it"
    );
}

fn run_drawn(vector: &DrawnEnergyVector, library: &Library) {
    let (id, source) = (&vector.id, &vector.source);
    let given = VectorInputs {
        pose: READ_POSE.to_owned(),
        energy: vector.energy,
        ..VectorInputs::default()
    };
    let before = AppearanceState {
        hurt_count: hurt_count(vector.before.count),
        drawn_energy: whole_energy(vector.before.drawn_energy),
        ..untouched()
    };
    let figure = super::figure(READ_POSE);
    let frame = hurt_frame(
        id,
        &vector.parts,
        &given,
        figure,
        vector.push_started,
        observations(GrappleActivity::Dormant, &[]),
    );
    let content = hurt_content(figure, library);
    let (after, _) = play(before, &frame, &content, &AppearanceRules::VANILLA);
    let expected = (
        whole_energy(vector.after.drawn_energy),
        hurt_count(vector.after.count),
    );
    assert_eq!(
        (after.drawn_energy, after.hurt_count),
        expected,
        "{id} ({source}): expected the energy her drawing keeps and the hurt count `after` gives"
    );
    let only_initialized = vector.parts.contains(&HurtPart::Initialization)
        && !vector.parts.contains(&HurtPart::Movement)
        && !vector.parts.contains(&HurtPart::Palette);
    if only_initialized {
        let (drawn_energy, hurt_count) = expected;
        assert_eq!(
            after,
            AppearanceState {
                drawn_energy,
                hurt_count,
                ..AppearanceState::initialized(whole_energy(vector.energy))
            },
            "{id}: expected the rest of her State as initialization gives it"
        );
    }
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied hurt colours frames executed"
)]
fn every_hurt_colours_frame_passes() {
    let (file, library) = read_file();
    assert!(
        !file.hurt_colours.is_empty(),
        "expected hurt colours frames in the file"
    );
    for vector in &file.hurt_colours {
        assert_ne!(vector.source, "", "{}: expected a source", vector.id);
        run(vector, &library);
    }
    println!("{} hurt colours frames passed", file.hurt_colours.len());
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied frames of the energy her drawing keeps"
)]
fn every_drawn_energy_frame_passes() {
    let (file, library) = read_file();
    assert!(
        !file.drawn_energy.is_empty(),
        "expected frames of the energy her drawing keeps in the file"
    );
    for vector in &file.drawn_energy {
        assert_ne!(vector.source, "", "{}: expected a source", vector.id);
        run_drawn(vector, &library);
    }
    println!("{} drawn energy frames passed", file.drawn_energy.len());
}

#[test]
fn the_drawn_energy_restores_only_in_range() {
    let state = AppearanceState::initialized(WholeEnergy::MAX);
    let text = toml::to_string(&state).expect("expected the State to save");
    assert!(
        text.contains("drawn_energy = 32767"),
        "expected the energy her drawing keeps saved: {text}"
    );
    assert!(
        toml::from_str::<AppearanceState>(
            &text.replace("drawn_energy = 32767", "drawn_energy = 32768")
        )
        .is_err(),
        "expected an energy of 32768 refused"
    );
}

#[test]
fn the_hurt_count_restores_only_in_range() {
    let state = AppearanceState {
        hurt_count: hurt_count(HurtCount::MOST),
        ..AppearanceState::initialized(WholeEnergy::ZERO)
    };
    let text = toml::to_string(&state).expect("expected the State to save");
    assert!(
        text.contains("hurt_count = 59"),
        "expected the hurt count saved: {text}"
    );
    assert!(
        toml::from_str::<AppearanceState>(&text.replace("hurt_count = 59", "hurt_count = 60"))
            .is_err(),
        "expected a hurt count of 60 refused"
    );
    assert_eq!(HurtCount::new(60), None, "expected 60 refused");
}
