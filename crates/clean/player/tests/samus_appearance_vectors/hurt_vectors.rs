use super::AppearanceVectors;
use enum_map::EnumMap;
use player::appearance::{
    Appearance, AppearanceFrame, AppearanceRules, Figure, FrameOutputs, FramePart, GrappleActivity,
    HurtCount, MoveEvent, PaletteObservations, PaletteOpportunity, PulseColours, PulseObservations,
    Pulsed, Reading, RoomColours, Unrecognized,
};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use render::{Colour, RowColours};
use serde::Deserialize;
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectOccasion, EffectOffer, EffectSender,
    OfferCurrent, SoundGroup,
};
use types::suit::Suit;
use types::{Facing, Set, WholeEnergy};

use super::{
    Library, VectorContent, VectorInputs, frame, play, read_file, suit_reading, untouched,
    whole_energy,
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
pub(crate) struct HurtVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    parts: Vec<HurtPart>,
    before: Before,
    energy_fell: super::EnergyChange,
    push_started: player::movement::PushStart,
    cinematic: Option<player::movement::MovementCinematic>,
    pose_after: Option<PoseAfter>,
    #[serde(default)]
    items: Vec<types::Item>,
    grapple: Option<GrappleActivity>,
    completed_suit: Option<String>,
    pulse_suit: Option<String>,
    #[serde(default)]
    unavailable: Vec<Unavailable>,
    outcome: Outcome,
    after: After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Unavailable {
    Grapple,
    RoomColours,
    Levels,
    Effects,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Outcome {
    Pulsed,
    Unrecognized,
}

impl Outcome {
    const fn expected(self) -> Result<Pulsed, Unrecognized> {
        match self {
            Self::Pulsed => Ok(Pulsed::Hurt),
            Self::Unrecognized => Err(Unrecognized::Unreadable),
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
    body: Body,
    action: Action,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    count: u8,
    row: Fixture,
    sounds: Vec<CueId>,
    allowances: Option<Vec<u8>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DrawnEnergyVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    parts: Vec<HurtPart>,
    before: Drawn,
    energy: u16,
    push_started: Option<player::movement::PushStart>,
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
    Varia,
    Gravity,
}

const FIXTURES: [Fixture; 6] = [
    Fixture::Before,
    Fixture::Hurt,
    Fixture::Suit,
    Fixture::Grey,
    Fixture::Varia,
    Fixture::Gravity,
];

const fn red_level(fixture: Fixture) -> u16 {
    match fixture {
        Fixture::Before => 1,
        Fixture::Hurt => 2,
        Fixture::Suit => 3,
        Fixture::Grey => 4,
        Fixture::Varia => 5,
        Fixture::Gravity => 6,
    }
}

fn row(red: u16) -> RowColours {
    RowColours(std::array::from_fn(|slot| {
        let colour_slot = u16::try_from(slot).expect("expected a row's colour below 16");
        Colour::from_channels([red, colour_slot, 0])
    }))
}

pub(crate) fn invented_pulse_colours() -> PulseColours {
    PulseColours {
        hurt: row(red_level(Fixture::Hurt)),
        suits: EnumMap::from_fn(|suit| match suit {
            Suit::Power => row(red_level(Fixture::Suit)),
            Suit::Varia => row(red_level(Fixture::Varia)),
            Suit::Gravity => row(red_level(Fixture::Gravity)),
        }),
        cinematic_grey: row(red_level(Fixture::Grey)),
    }
}

fn figure_after(given: Option<&PoseAfter>) -> Figure {
    let &PoseAfter { body, action } = match given {
        Some(pose) => pose,
        None => &PoseAfter {
            body: Body::Upright,
            action: Action::Running,
        },
    };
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

const READ_POSE: Figure = super::upright(Action::Running);

const MOVING_CLIP: &str = "stand";

fn observed<T>(value: T, fact: Unavailable, unavailable: &[Unavailable]) -> Reading<T> {
    if unavailable.contains(&fact) {
        Reading::Unreadable
    } else {
        Reading::Read(value)
    }
}

struct ObservedSuits {
    completed: Reading<Suit>,
    pulse: Reading<Suit>,
}

fn observations(
    suits: &ObservedSuits,
    grapple: GrappleActivity,
    unavailable: &[Unavailable],
) -> PaletteOpportunity {
    PaletteOpportunity::Observed(PaletteObservations {
        completed_suit: suits.completed,
        pulse: PulseObservations {
            suit: suits.pulse,
            grapple: observed(grapple, Unavailable::Grapple, unavailable),
        },
        room_colours: observed(RoomColours::Standard, Unavailable::RoomColours, unavailable),
        levels: observed(Set::default(), Unavailable::Levels, unavailable),
        effects: observed(Set::default(), Unavailable::Effects, unavailable),
    })
}

fn hurt_inputs(given: &VectorInputs, push: player::movement::PushStart) -> AppearanceFrame {
    let mut frame = frame(given, Set::default());
    if push == player::movement::PushStart::Started {
        frame.inputs.moves.insert(MoveEvent::PushStarted);
    } else {
        frame.inputs.moves.remove(MoveEvent::PushStarted);
    }
    frame
}

fn hurt_frame(
    id: &str,
    parts: &[HurtPart],
    frame: AppearanceFrame,
    palette: PaletteOpportunity,
) -> AppearanceFrame {
    parts
        .iter()
        .fold(frame, |built, &part| with_part(id, built, part, palette))
}

fn with_part(
    id: &str,
    frame: AppearanceFrame,
    part: HurtPart,
    palette: PaletteOpportunity,
) -> AppearanceFrame {
    match part {
        HurtPart::Initialization => with_frame_part(id, frame, part, FramePart::Initialization),
        HurtPart::Movement => with_frame_part(id, frame, part, FramePart::Movement),
        HurtPart::Drawing => with_frame_part(id, frame, part, FramePart::Drawing),
        HurtPart::Palette => {
            assert_eq!(
                frame.palette,
                PaletteOpportunity::Absent,
                "{id}: expected {part:?} once"
            );
            AppearanceFrame { palette, ..frame }
        }
    }
}

fn with_frame_part(
    id: &str,
    mut frame: AppearanceFrame,
    part: HurtPart,
    frame_part: FramePart,
) -> AppearanceFrame {
    assert_eq!(
        frame.parts.membership(frame_part),
        types::Membership::Absent,
        "{id}: expected {part:?} once"
    );
    frame.parts.insert(frame_part);
    frame
}

fn hurt_content(figure: Figure, library: &Library) -> VectorContent {
    library.content(Vec::from([super::clip_for(
        figure,
        library.clip(MOVING_CLIP),
    )]))
}

fn row_after(outputs: &FrameOutputs, id: &str) -> Fixture {
    let Some(colours) = outputs.samus_colours else {
        return Fixture::Before;
    };
    let taken = FIXTURES
        .into_iter()
        .find(|&fixture| row(red_level(fixture)) == colours);
    assert_ne!(
        taken, None,
        "{id}: expected her row to take a fixture, found {colours:?}"
    );
    taken.unwrap()
}

fn hurt_count(frames: u8) -> HurtCount {
    let count = HurtCount::new(frames);
    assert_ne!(
        count, None,
        "expected a hurt count of 0 to 59, found {frames}"
    );
    count.unwrap()
}

const SPIN_RESTARTS: [CueId; 3] = [CueId::PlainSpin, CueId::SpaceJump, CueId::ScrewAttack];

fn hurt_offer(cue: CueId) -> EffectOffer {
    if cue == CueId::Hurt {
        EffectOffer::usual(cue)
    } else {
        assert_ne!(SPIN_RESTARTS.iter().position(|&spin| spin == cue), None);
        EffectOffer::new(cue, EffectOccasion::HurtSpinRestart)
    }
}

fn check_sounds(vector: &HurtVector, outputs: &FrameOutputs) {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let id = &vector.id;
    let expected: Vec<EffectOffer> = vector
        .after
        .sounds
        .iter()
        .copied()
        .map(hurt_offer)
        .collect();
    assert_eq!(
        outputs.offers().collect::<Vec<_>>(),
        expected,
        "{id}: expected the listed offers in order"
    );
    if let Some(allowances) = &vector.after.allowances {
        let bank = EffectBank::new(&[EffectBankRow::new(
            CueId::ScrewAttack,
            SoundGroup::Action,
            EffectOccasion::HurtSpinRestart,
            CueAllowance::Six,
        )])
        .unwrap();
        let mut sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
        let actual: Vec<u8> = outputs
            .offers()
            .map(|offer| sender.offer(offer).unwrap().allowance.cues())
            .collect();
        assert_eq!(&actual, allowances, "{id}: expected the offers' allowances");
    }
}

fn hurt_given(vector: &HurtVector, figure: Figure) -> VectorInputs {
    VectorInputs {
        pose: super::StartingFigure { figure },
        items: vector.items.clone(),
        cinematic: vector
            .cinematic
            .unwrap_or(player::movement::MovementCinematic::Inactive),
        ..VectorInputs::default()
    }
}

fn kept_energy(vector: &HurtVector, given: &VectorInputs) -> WholeEnergy {
    if vector.energy_fell == super::EnergyChange::Fell {
        whole_energy(given.energy.whole.saturating_add(1))
    } else {
        whole_energy(given.energy.whole)
    }
}

fn vector_frame(vector: &HurtVector, given: &VectorInputs) -> AppearanceFrame {
    let grapple = vector.grapple.unwrap_or(GrappleActivity::Dormant);
    hurt_frame(
        &vector.id,
        &vector.parts,
        hurt_inputs(given, vector.push_started),
        observations(
            &ObservedSuits {
                completed: suit_reading(vector.completed_suit.as_deref()),
                pulse: suit_reading(vector.pulse_suit.as_deref()),
            },
            grapple,
            &vector.unavailable,
        ),
    )
}

fn run(vector: &HurtVector, library: &Library) {
    let id = &vector.id;
    let figure = figure_after(vector.pose_after.as_ref());
    let given = hurt_given(vector, figure);
    let energy = whole_energy(given.energy.whole);
    let kept = kept_energy(vector, &given);
    let before = Appearance {
        hurt_count: hurt_count(vector.before.count),
        drawn_energy: kept,
        ..untouched()
    };
    let frame = vector_frame(vector, &given);
    let content = hurt_content(figure, library);
    let player::appearance::AppearanceUpdate { after, outputs } =
        play(before, &frame, &content, &AppearanceRules::VANILLA);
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
    let unchanged = "expected her kept action, cannon and puff as they were";
    assert_eq!(after.kept_action, before.kept_action, "{id}: {unchanged}");
    assert_eq!(after.cannon, before.cannon, "{id}: {unchanged}");
    assert_eq!(after.dust, before.dust, "{id}: {unchanged}");
    check_outputs(vector, &outputs, id);
}

fn check_outputs(vector: &HurtVector, outputs: &FrameOutputs, id: &str) {
    assert_eq!(
        row_after(outputs, id),
        vector.after.row,
        "{id}: expected her row as `after` gives it"
    );
    check_sounds(vector, outputs);
    assert_eq!(outputs.contact, None, "{id}: expected no graphical contact");
    let outcome = if vector.parts.contains(&HurtPart::Palette) {
        Some(vector.outcome.expected())
    } else {
        None
    };
    assert_eq!(
        outputs.hurt_colours, outcome,
        "{id}: expected the pulse's outcome as `outcome` gives it"
    );
}

fn drawn_frame(vector: &DrawnEnergyVector) -> AppearanceFrame {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let given = VectorInputs {
        pose: super::StartingFigure { figure: READ_POSE },
        energy: super::StartingEnergy {
            whole: vector.energy,
        },
        ..VectorInputs::default()
    };
    hurt_frame(
        &vector.id,
        &vector.parts,
        hurt_inputs(
            &given,
            vector
                .push_started
                .unwrap_or(player::movement::PushStart::NoPush),
        ),
        observations(
            &ObservedSuits {
                completed: suit_reading(None),
                pulse: suit_reading(None),
            },
            GrappleActivity::Dormant,
            &[],
        ),
    )
}

fn run_drawn(vector: &DrawnEnergyVector, library: &Library) {
    let id = &vector.id;
    let source = &vector.source;
    let before = Appearance {
        hurt_count: hurt_count(vector.before.count),
        drawn_energy: whole_energy(vector.before.drawn_energy),
        ..untouched()
    };
    let figure = READ_POSE;
    let frame = drawn_frame(vector);
    let content = hurt_content(figure, library);
    let after = play(before, &frame, &content, &AppearanceRules::VANILLA).after;
    let expected = Appearance {
        drawn_energy: whole_energy(vector.after.drawn_energy),
        hurt_count: hurt_count(vector.after.count),
        ..after
    };
    assert_eq!(
        after, expected,
        "{id} ({source}): expected the energy her drawing keeps and the hurt count `after` gives"
    );
    if vector.parts.contains(&HurtPart::Initialization)
        && !vector.parts.contains(&HurtPart::Movement)
        && !vector.parts.contains(&HurtPart::Palette)
    {
        assert_eq!(
            after,
            Appearance {
                drawn_energy: expected.drawn_energy,
                hurt_count: expected.hurt_count,
                ..Appearance::initialized(whole_energy(vector.energy))
            },
            "{id}: expected the rest of her State as initialization gives it"
        );
    }
}

#[test]
fn every_hurt_colours_frame_passes() {
    let AppearanceVectors { file, library } = read_file();
    assert_ne!(
        file.hurt_colours.len(),
        0,
        "expected hurt colours frames in the file"
    );
    for vector in &file.hurt_colours {
        assert_ne!(vector.source, "", "{}: expected a source", vector.id);
        run(vector, &library);
    }
    assert_ne!(
        file.hurt_colours.len(),
        0,
        "file.hurt_colours must not be empty"
    );
}

#[test]
fn every_drawn_energy_frame_passes() {
    let AppearanceVectors { file, library } = read_file();
    assert_ne!(
        file.drawn_energy.len(),
        0,
        "expected frames of the energy her drawing keeps in the file"
    );
    for vector in &file.drawn_energy {
        assert_ne!(vector.source, "", "{}: expected a source", vector.id);
        run_drawn(vector, &library);
    }
    assert_ne!(
        file.drawn_energy.len(),
        0,
        "file.drawn_energy must not be empty"
    );
}

#[test]
fn the_drawn_energy_restores_only_in_range() {
    let state = Appearance::initialized(WholeEnergy::MAX);
    let text = toml::to_string(&state).expect("expected the State to save");
    assert_ne!(
        text.find("drawn_energy = 32767"),
        None,
        "expected the energy her drawing keeps saved: {text}"
    );
    assert_eq!(
        toml::from_str::<Appearance>(&text.replace("drawn_energy = 32767", "drawn_energy = 32768"))
            .ok()
            .map(|restored| restored.drawn_energy),
        None,
        "expected an energy of 32768 refused"
    );
}

#[test]
fn the_hurt_count_restores_only_in_range() {
    let state = Appearance {
        hurt_count: hurt_count(HurtCount::MOST),
        ..Appearance::initialized(WholeEnergy::ZERO)
    };
    let text = toml::to_string(&state).expect("expected the State to save");
    assert_ne!(
        text.find("hurt_count = 59"),
        None,
        "expected the hurt count saved: {text}"
    );
    assert_eq!(
        toml::from_str::<Appearance>(&text.replace("hurt_count = 59", "hurt_count = 60"))
            .ok()
            .map(|restored| restored.hurt_count),
        None,
        "expected a hurt count of 60 refused"
    );
    assert_eq!(HurtCount::new(60), None, "expected 60 refused");
}
