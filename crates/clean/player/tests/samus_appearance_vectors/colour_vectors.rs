use super::AppearanceVectors;
use core::cmp::Ordering;
use std::collections::BTreeMap;

use player::appearance::{
    Appearance, AppearanceFrame, CannonDelay, ChargeGlowPosition, ColourEffect, ColourSequences,
    DryColourReset, FrameOutputs, HurtCount, LiquidLevel, PaletteObservations, PaletteOpportunity,
    PulseObservations, Reading, Unrecognized, VisorDelay, VisorStep,
};
use player::pose::Action;
use render::{Colour, PALETTE_SLOTS, Palette, Palettes};
use serde::{Deserialize, Serialize};
use types::Set;

use super::{
    Library, VectorInputs, animation, frame, initialized, read_file, reading, suit_reading,
};

const LEVELS: u16 = 32;

const PULSING: u8 = 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ColourVectors {
    observations: Observations,
    invented_palettes: BTreeMap<String, u16>,
    history: vector_file::NonEmpty<History>,
    boundary: vector_file::NonEmpty<Boundary>,
}

struct ObservedPaletteState {
    opportunity: PaletteOpportunity,
    hurt_count: HurtCount,
}

impl ColourVectors {
    fn palette(&self, name: &str) -> Palette {
        let invented = self.invented_palettes.get(name).copied();
        assert_ne!(invented, None, "expected an invented bank {name}");
        let red = invented.unwrap();
        assert_eq!(
            red.cmp(&LEVELS),
            Ordering::Less,
            "{name}: expected red within a channel's 0 to 31"
        );
        Palette(std::array::from_fn(|slot| {
            let palette_slot = u16::try_from(slot).expect("expected a palette slot below 256");
            Colour::from_channels([red, palette_slot % LEVELS, palette_slot / LEVELS])
        }))
    }

    fn observed_palette_state(
        &self,
        history: &History,
        replacement: &ObservationChanges,
    ) -> ObservedPaletteState {
        assert_ne!(history.entries.len(), 0, "{}: cites no entry", history.id);
        let input = self
            .observations
            .clone()
            .with(&history.observed)
            .with(replacement);
        ObservedPaletteState {
            opportunity: input.opportunity(),
            hurt_count: input.hurt_count(),
        }
    }
}

fn frame_inputs(pose_after: player::appearance::Figure, items: &[types::Item]) -> VectorInputs {
    VectorInputs {
        pose: super::StartingFigure { figure: pose_after },
        items: items.to_vec(),
        ..VectorInputs::default()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    id: String,
    source: String,
    entries: Vec<String>,
    pose_after: player::appearance::Figure,
    #[serde(default)]
    items: Vec<types::Item>,
    #[serde(default)]
    observed: ObservationChanges,
    before: Sequences,
    after: Sequences,
    palettes: [String; 2],
    applications: usize,
    #[serde(default)]
    palette_updates: Vec<PaletteUpdate>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sequences {
    visor_delay: u8,
    visor_step: u8,
    charge_glow_position: u8,
}

impl From<Sequences> for ColourSequences {
    fn from(given: Sequences) -> Self {
        Self {
            visor_delay: VisorDelay::new(given.visor_delay),
            visor_step: VisorStep::new(given.visor_step),
            charge_glow_position: ChargeGlowPosition::new(given.charge_glow_position),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteUpdate {
    bank: Bank,
    colours: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bank {
    Current,
    Target,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Boundary {
    id: String,
    source: String,
    based_on: String,
    outcome: Outcome,
    applications: usize,
    replacements: Vec<ObservationChanges>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Outcome {
    Refused,
    Unrecognized,
}

impl Outcome {
    const fn expected(self) -> Result<DryColourReset, Unrecognized> {
        match self {
            Self::Refused => Ok(DryColourReset::Refused),
            Self::Unrecognized => Err(Unrecognized::Unreadable),
        }
    }
}

fn boundary_case(history: &History, replacement: &ObservationChanges) -> VectorInputs {
    let &pose_after = replacement
        .pose_after
        .as_ref()
        .unwrap_or(&history.pose_after);
    let items = replacement.items.as_ref().unwrap_or(&history.items);
    frame_inputs(pose_after, items)
}

#[derive(Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
struct ObservationChanges {
    pose_after: Option<player::appearance::Figure>,
    items: Option<Vec<types::Item>>,
    completed_suit: Option<String>,
    pulse_suit: Option<String>,
    room_colours: Option<String>,
    water_present: Option<super::Presence>,
    lava_present: Option<super::Presence>,
    grapple: Option<String>,
    stored_glow: Option<super::Presence>,
    weapon_charging: Option<super::Presence>,
    override_colours: Option<super::Presence>,
    special_colours: Option<super::Presence>,
    speed_glow: Option<super::Presence>,
    hit_colour_pulse: Option<super::Presence>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(Clone)]
struct Observations {
    completed_suit: String,
    pulse_suit: Option<String>,
    room_colours: String,
    water_present: super::Presence,
    lava_present: super::Presence,
    grapple: String,
    stored_glow: super::Presence,
    weapon_charging: super::Presence,
    override_colours: super::Presence,
    special_colours: super::Presence,
    speed_glow: super::Presence,
    hit_colour_pulse: super::Presence,
}

fn authored_text(authored: Option<&String>, carried: String) -> String {
    authored.cloned().unwrap_or(carried)
}

fn authored_presence(
    authored: Option<super::Presence>,
    carried: super::Presence,
) -> super::Presence {
    authored.unwrap_or(carried)
}

impl Observations {
    fn with(self, changes: &ObservationChanges) -> Self {
        Self {
            pulse_suit: changes.pulse_suit.clone().or(self.pulse_suit),
            completed_suit: authored_text(changes.completed_suit.as_ref(), self.completed_suit),
            room_colours: authored_text(changes.room_colours.as_ref(), self.room_colours),
            water_present: authored_presence(changes.water_present, self.water_present),
            lava_present: authored_presence(changes.lava_present, self.lava_present),
            grapple: authored_text(changes.grapple.as_ref(), self.grapple),
            stored_glow: authored_presence(changes.stored_glow, self.stored_glow),
            weapon_charging: authored_presence(changes.weapon_charging, self.weapon_charging),
            override_colours: authored_presence(changes.override_colours, self.override_colours),
            special_colours: authored_presence(changes.special_colours, self.special_colours),
            speed_glow: authored_presence(changes.speed_glow, self.speed_glow),
            hit_colour_pulse: authored_presence(changes.hit_colour_pulse, self.hit_colour_pulse),
        }
    }

    fn opportunity(&self) -> PaletteOpportunity {
        PaletteOpportunity::Observed(PaletteObservations {
            completed_suit: reading(&self.completed_suit),
            pulse: PulseObservations {
                suit: suit_reading(self.pulse_suit.as_deref()),
                grapple: reading(&self.grapple),
            },
            room_colours: reading(&self.room_colours),
            levels: Reading::Read(Set::from_fn(|level| {
                (match level {
                    LiquidLevel::Water => self.water_present,
                    LiquidLevel::Lava => self.lava_present,
                }) == super::Presence::Present
            })),
            effects: Reading::Read(Set::from_fn(|effect| {
                (match effect {
                    ColourEffect::StoredGlow => self.stored_glow,
                    ColourEffect::WeaponCharging => self.weapon_charging,
                    ColourEffect::OverrideColours => self.override_colours,
                    ColourEffect::SpecialColours => self.special_colours,
                    ColourEffect::SpeedGlow => self.speed_glow,
                }) == super::Presence::Present
            })),
        })
    }

    fn hurt_count(&self) -> HurtCount {
        let frames = if self.hit_colour_pulse == super::Presence::Present {
            PULSING
        } else {
            0
        };
        HurtCount::new(frames).expect("expected a hurt count in range")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    appearance: Appearance,
    palettes: Palettes,
}

fn restored(kept: &Kept) -> Kept {
    let text = toml::to_string(kept).expect("expected the State and palettes to save");
    let fresh: Kept = toml::from_str(&text).expect("expected the State and palettes to restore");
    assert_eq!(
        toml::to_string(&fresh).expect("expected the restored State and palettes to save"),
        text,
        "expected them restored as saved"
    );
    fresh
}

fn start(vectors: &ColourVectors, history: &History, hurt: HurtCount) -> Kept {
    let [current, target] = &history.palettes;
    restored(&Kept {
        appearance: Appearance {
            animation: animation(2, 3, 1, 1),
            kept_action: Action::WallJumping,
            cannon: CannonDelay::INITIAL,
            colours: history.before.into(),
            hurt_count: hurt,
            drawn_energy: initialized().drawn_energy,
            dust: None,
        },
        palettes: Palettes {
            current: vectors.palette(current),
            target: vectors.palette(target),
        },
    })
}

struct ColourFrame {
    after: Kept,
    outputs: FrameOutputs,
}

fn play_frame(kept: Kept, frame: &AppearanceFrame, library: &Library) -> ColourFrame {
    let content = library.without_clips();
    let player::appearance::AppearanceUpdate {
        after: appearance,
        outputs,
    } = super::try_update(kept.appearance, frame, &content)
        .expect("expected a frame without movement to read no clip");
    let after = restored(&Kept {
        appearance,
        palettes: kept.palettes,
    });
    ColourFrame { after, outputs }
}

fn applications(outputs: &FrameOutputs) -> usize {
    match outputs.dry_colours {
        Some(Ok(DryColourReset::Applied)) => 1,
        Some(Ok(DryColourReset::Refused) | Err(Unrecognized::Unreadable)) | None => 0,
    }
}

fn pulsed(kept: &Kept) -> Kept {
    let count = kept.appearance.hurt_count;
    if count.frames() == PULSING {
        let appearance = kept.appearance;
        Kept {
            appearance: Appearance {
                hurt_count: HurtCount::new(PULSING + 1).expect("expected a hurt count in range"),
                ..appearance
            },
            palettes: kept.palettes.clone(),
        }
    } else {
        kept.clone()
    }
}

impl ColourVectors {
    fn shared_state(&self, history: &History) -> ObservedPaletteState {
        let shared = "expected `observed` to change only shared observations";
        assert_eq!(
            history.observed.pose_after, None,
            "{}: {shared}",
            history.id
        );
        assert_eq!(history.observed.items, None, "{}: {shared}", history.id);
        self.observed_palette_state(history, &ObservationChanges::default())
    }

    fn replayed(&self, start: Palettes, updates: &[PaletteUpdate]) -> Palettes {
        updates
            .iter()
            .fold(start, |palettes, update| self.updated(palettes, update))
    }

    fn updated(&self, palettes: Palettes, update: &PaletteUpdate) -> Palettes {
        let colours = self.palette(&update.colours);
        match update.bank {
            Bank::Current => Palettes {
                current: colours,
                ..palettes
            },
            Bank::Target => Palettes {
                target: colours,
                ..palettes
            },
        }
    }
}

fn check_quiet(before: &Kept, after: &Kept, outputs: &FrameOutputs, id: &str) {
    assert_eq!(outputs.offers().next(), None, "{id}: expected no requests");
    assert_eq!(outputs.contact, None, "{id}: expected no graphics");
    assert_eq!(
        after.appearance.animation, before.appearance.animation,
        "{id}: expected her animation unchanged"
    );
    assert_eq!(
        after.appearance.cannon, before.appearance.cannon,
        "{id}: expected her cannon delay unchanged"
    );
    assert_eq!(
        after.appearance.kept_action, before.appearance.kept_action,
        "{id}: expected her kept action unchanged"
    );
}

fn run_history(vectors: &ColourVectors, history: &History, library: &Library) {
    let id = &history.id;
    let observed = vectors.shared_state(history);
    let before = start(vectors, history, observed.hurt_count);
    let expected_palettes = vectors.replayed(before.palettes.clone(), &history.palette_updates);
    let inputs = frame_inputs(history.pose_after, &history.items);
    let ColourFrame { after, outputs } = play_frame(
        Kept {
            appearance: before.appearance,
            palettes: expected_palettes.clone(),
        },
        &AppearanceFrame {
            palette: observed.opportunity,
            ..frame(&inputs, Set::default())
        },
        library,
    );
    assert_eq!(
        after.appearance.colours,
        history.after.into(),
        "{id}: expected the three quantities `after` gives"
    );
    assert_eq!(
        after.palettes, expected_palettes,
        "{id}: expected both whole banks as the frame's producers leave them"
    );
    assert_eq!(
        after.palettes.current.0.len(),
        PALETTE_SLOTS,
        "{id}: expected 256 slots"
    );
    assert_eq!(
        applications(&outputs),
        history.applications,
        "{id}: expected the applications `applications` gives"
    );
    check_quiet(&before, &after, &outputs, id);
}

#[test]
fn every_ordinary_palette_history() {
    let AppearanceVectors { file, library } = read_file();
    let vectors = &file.ordinary_dry_colours;
    for history in &vectors.history {
        assert_ne!(history.source, "", "{}: expected a source", history.id);
        run_history(vectors, history, &library);
    }
    assert_ne!(
        vectors.history.len(),
        0,
        "vectors.history must not be empty"
    );
}

fn check_outcome(boundary: &Boundary, outputs: &FrameOutputs, case: &str) {
    assert_eq!(
        outputs.dry_colours,
        Some(boundary.outcome.expected()),
        "{case}: expected the outcome `outcome` gives"
    );
    assert_eq!(
        applications(outputs),
        boundary.applications,
        "{case}: expected the applications `applications` gives"
    );
}

fn check_replacement(
    vectors: &ColourVectors,
    boundary: &Boundary,
    replacement: &ObservationChanges,
    library: &Library,
) {
    let history = vectors
        .history
        .iter()
        .find(|history| history.id == boundary.based_on)
        .unwrap();
    let case = format!("{}: {replacement:?}", boundary.id);
    let inputs = boundary_case(history, replacement);
    let ObservedPaletteState {
        opportunity,
        hurt_count,
    } = vectors.observed_palette_state(history, replacement);
    let before = start(vectors, history, hurt_count);
    let ColourFrame { after, outputs } = play_frame(
        before.clone(),
        &AppearanceFrame {
            palette: opportunity,
            ..frame(&inputs, Set::default())
        },
        library,
    );
    check_outcome(boundary, &outputs, &case);
    assert_eq!(
        after,
        pulsed(&before),
        "{case}: expected the State and both banks as they were, but for the pulse"
    );
    check_quiet(&before, &after, &outputs, &case);
}

fn check_boundary(vectors: &ColourVectors, boundary: &Boundary, library: &Library) -> usize {
    assert_ne!(boundary.source, "", "{}: expected a source", boundary.id);
    let based_on = vectors
        .history
        .iter()
        .find(|history| history.id == boundary.based_on);
    assert_ne!(
        based_on.map(|history| &history.id),
        None,
        "{}: expected a history {}",
        boundary.id,
        boundary.based_on
    );
    for replacement in &boundary.replacements {
        check_replacement(vectors, boundary, replacement, library);
    }
    boundary.replacements.len()
}

#[test]
fn every_refusal_boundary_leaves_everything() {
    let AppearanceVectors { file, library } = read_file();
    let vectors = &file.ordinary_dry_colours;
    assert_ne!(
        vectors.boundary.len(),
        0,
        "expected boundary sets in the file"
    );
    let cases: usize = vectors
        .boundary
        .iter()
        .map(|boundary| check_boundary(vectors, boundary, &library))
        .sum();
    assert_ne!(cases.cmp(&vectors.boundary.len()), Ordering::Less);
}

#[test]
fn palettes_restore_only_whole_and_representable() {
    assert_eq!(
        Colour::new(0x8000),
        None,
        "expected a sixteenth bit refused"
    );
    assert_ne!(
        Palette::try_from(Vec::from([Colour::BLACK; PALETTE_SLOTS - 1])).err(),
        None,
        "expected 255 colours refused"
    );
    assert_ne!(
        Palette::try_from(Vec::from([Colour::BLACK; PALETTE_SLOTS + 1])).err(),
        None,
        "expected 257 colours refused"
    );
    let AppearanceVectors { file, .. } = read_file();
    let vectors = &file.ordinary_dry_colours;
    let kept = start(vectors, vectors.history.first(), HurtCount::NONE);
    let text = toml::to_string(&kept).expect("expected the State and palettes to save");
    assert_ne!(
        text.find("current = [1,"),
        None,
        "expected the current bank saved: {text}"
    );
    assert_eq!(
        toml::from_str::<Kept>(&text.replace("current = [1,", "current = [32768,"))
            .ok()
            .map(|admitted| admitted.palettes.current.0.first().copied()),
        None,
        "expected an unrepresentable restored colour refused"
    );
}

#[test]
fn colour_sequences_restore_only_in_range() {
    let sequences = ColourSequences {
        visor_delay: VisorDelay::new(u8::MAX),
        visor_step: VisorStep::new(u8::MAX),
        charge_glow_position: ChargeGlowPosition::new(u8::MAX),
    };
    let text = toml::to_string(&sequences).expect("expected the sequences to save");
    assert_eq!(
        toml::from_str::<ColourSequences>(&text).expect("expected the sequences to restore"),
        sequences,
        "expected the sequences restored as saved"
    );
    for key in ["visor_delay", "visor_step", "charge_glow_position"] {
        let beyond = text.replacen(&format!("{key} = 255"), &format!("{key} = 256"), 1);
        assert_ne!(beyond, text, "expected {key} saved as 255: {text}");
        assert_eq!(
            toml::from_str::<ColourSequences>(&beyond).ok(),
            None,
            "expected {key} of 256 refused"
        );
    }
}
