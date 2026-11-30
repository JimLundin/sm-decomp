//! The hurt colours frames and the energy her drawing keeps: each one frame with the parts the
//! file names, played through the one update with her appearance State saved and restored
//! around it. Her row's colours are invented fixtures, told apart by their red level.

use enum_map::EnumMap;
use samus_appearance::{
    AppearanceState, Figure, Frame, FrameOutputs, FramePart, GrappleActivity, HurtCount, MoveEvent,
    PaletteObservations, PaletteOpportunity, PulseColours, PulseObservations, PulseOutcome, Pulsed,
    Reading, RoomColours, Rules, Suit, Unrecognized,
};
use serde::Deserialize;
use types::{
    Action, Aim, Colour, Facing, Gun, Legs, Pose, RowColours, Set, Sprite, Turn, WholeEnergy,
};

use super::{
    Library, VectorContent, VectorInputs, action, asked, frame, named, play, read_file, sounds,
    untouched, whole_energy,
};

/// A part of a hurt frame, as the file names it: of the frame's parts, those her hurt colours
/// run in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum HurtPart {
    /// Her initialization: the energy her drawing keeps becomes her energy.
    Initialization,
    /// Her movement: a push's start.
    Movement,
    /// The palette opportunity: the pulse.
    Palette,
    /// Her normal drawing: a fall's judgement and the energy her drawing keeps.
    Drawing,
}

/// One frame of her hurt colours, as the file's header gives it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HurtVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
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

/// A fact of the palette opportunity the file gives as unreadable: the pulse's own two, or the
/// reset's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Unavailable {
    /// The suit selection, the pulse's own.
    Suit,
    /// The grapple's activity, the pulse's own.
    Grapple,
    /// The room's colour treatment, the reset's.
    RoomColours,
    /// The water and lava levels, the reset's.
    Levels,
    /// The colour effects, the reset's.
    Effects,
}

/// What the pulse ends in, as the file names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum Outcome {
    /// The pulse decided the frame.
    #[default]
    Pulsed,
    /// The frame is outside what `HurtColours` decides.
    Unrecognized,
}

impl Outcome {
    /// The frame's pulse outcome this names.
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

/// Her pose as the frame ends, by its body and action; the rest as the default's.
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

/// One frame of the energy her drawing keeps, as the file's header gives it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnEnergyVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    parts: Vec<HurtPart>,
    before: Drawn,
    energy: u16,
    #[serde(default)]
    push_started: bool,
    after: Drawn,
}

/// The energy her drawing keeps and the hurt count.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Drawn {
    drawn_energy: u16,
    count: u8,
}

/// An invented row of 16 colours, as the file names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Fixture {
    /// Her row before the frame.
    Before,
    /// Her hurt colours.
    Hurt,
    /// Her Power suit's colours.
    Suit,
    /// The cinematic's grey colours.
    Grey,
}

/// Every fixture the file names.
const FIXTURES: [Fixture; 4] = [Fixture::Before, Fixture::Hurt, Fixture::Suit, Fixture::Grey];

/// The red level of each invented row; the other suits' rows, which no frame shows, have their
/// own.
const fn red_level(fixture: Fixture) -> u16 {
    match fixture {
        Fixture::Before => 1,
        Fixture::Hurt => 2,
        Fixture::Suit => 3,
        Fixture::Grey => 4,
    }
}

/// The Varia and Gravity suits' invented rows' red levels.
const OTHER_SUITS: [u16; 2] = [5, 6];

/// An invented row: colour `i` holds red at `red`, green `i` and blue 0, so every colour of a
/// row and every row differs.
fn row(red: u16) -> RowColours {
    RowColours(std::array::from_fn(|slot| {
        let slot = u16::try_from(slot).expect("expected a row's colour below 16");
        Colour::from_channels([red, slot, 0])
    }))
}

/// The invented colours of her hurt pulse, the content every frame of the file reads.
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

/// An action as the file writes it for a hurt frame. The file writes a turn without the turn
/// she is in; the rule reads only whether she spins, so it stands here as a turn on the ground.
fn pulse_action(name: &str) -> Action {
    if name == "Turning" {
        Action::Turning(Turn::Ground)
    } else {
        action(name)
    }
}

/// Her figure as the frame ends: the file's body and action, or upright running by default,
/// facing right, unaimed, in the plain sprite.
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

/// The pose the frame's inputs are read with, before her figure as the frame ends replaces it.
const READ_POSE: &str = "Upright Running Right Forward";

/// The invented clip her movement plays in these frames, for her figure; no hurt frame
/// compares her animation, and this clip asks for no sound.
const MOVING_CLIP: &str = "stand";

/// A fact of the opportunity: `value`, or unreadable where `unavailable` names `fact`.
fn reading<T>(value: T, fact: Unavailable, unavailable: &[Unavailable]) -> Reading<T> {
    if unavailable.contains(&fact) {
        Reading::Unreadable
    } else {
        Reading::Read(value)
    }
}

/// The palette opportunity's observations in these frames: the Power suit, standard room
/// colours, no liquid, no colour effect, and the grapple `grapple`, each read but those
/// `unavailable` names.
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

/// The frame of `given` with the hurt `parts` the file names, each once, in `figure` all
/// frame, a push started where `push_started` says, and the palette opportunity `palette`,
/// where it has one.
fn hurt_frame(
    id: &str,
    parts: &[HurtPart],
    given: &VectorInputs,
    figure: Figure,
    push_started: bool,
    palette: PaletteOpportunity,
) -> Frame {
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

/// The content of a hurt frame: the moving clip for `figure`, the paces and the pulse colours.
fn hurt_content(figure: Figure, library: &Library) -> VectorContent<'_> {
    VectorContent {
        clips: vec![(figure, library.clip(MOVING_CLIP))],
        library,
    }
}

/// The fixture her row holds after the frame: the one the frame gave it, or "before" where it
/// left her row as it is.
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

/// One hurt frame from its count, its parts as the file names them: the count, her row and
/// what the speaker plays as `after` lists it, the energy her drawing keeps her energy where
/// the frame has her normal drawing, her kept action, cannon and puff as they were, and no
/// graphical contact, and the pulse's outcome as `outcome` names it where the frame has the
/// palette opportunity, whose facts `unavailable` names are unreadable. Her energy is below the
/// energy her drawing keeps by one where the file says it fell.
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
    let (after, outputs) = play(before, &frame, &content, &Rules::VANILLA);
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

/// One frame of the energy her drawing keeps, its parts as the file names them: the energy her
/// drawing keeps and the hurt count as `after` gives them, and at an initialization with
/// neither her movement nor the palette opportunity, the rest of her State as initialization
/// gives it.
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
    let (after, _) = play(before, &frame, &content, &Rules::VANILLA);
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

/// The energy her drawing keeps saves as its number and restores only within 0 to 32767.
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

/// The hurt count saves as its number and restores only within 0 to 59.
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
