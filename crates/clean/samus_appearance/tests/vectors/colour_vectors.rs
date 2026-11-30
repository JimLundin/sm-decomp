use std::collections::BTreeMap;

use samus_appearance::{
    AppearanceState, CannonDelay, ChargeGlowPosition, ColourEffect, ColourSequences,
    DryColourOutcome, DryColourReset, Frame, FrameOutputs, HurtCount, LiquidLevel,
    PaletteObservations, PaletteOpportunity, PulseObservations, Reading, Rules, Suit, Unrecognized,
    VisorDelay, VisorStep, update,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use types::{Action, Colour, PALETTE_SLOTS, Palette, Palettes, Set};

use super::{Library, VectorInputs, animation, frame, initialized, named, read_file};

const LEVELS: u16 = 32;

const PULSING: u8 = 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourVectors {
    observations: toml::Table,
    invented_palettes: BTreeMap<String, u16>,
    history: Vec<History>,
    boundary: Vec<Boundary>,
}

impl ColourVectors {
    fn palette(&self, name: &str) -> Palette {
        let red = *self
            .invented_palettes
            .get(name)
            .unwrap_or_else(|| panic!("expected an invented bank {name}"));
        assert!(
            red < LEVELS,
            "{name}: expected red within a channel's 0 to 31"
        );
        Palette(std::array::from_fn(|slot| {
            let slot = u16::try_from(slot).expect("expected a palette slot below 256");
            Colour::from_channels([red, slot % LEVELS, slot / LEVELS])
        }))
    }

    fn opportunity(
        &self,
        history: &History,
        replacement: &toml::Table,
    ) -> (PaletteOpportunity, HurtCount) {
        let mut input = self.observations.clone();
        for (key, value) in history.observed.iter().chain(replacement) {
            assert!(
                input.insert(key.clone(), value.clone()).is_some(),
                "{}: expected a replacement of a shared observation, found {key}",
                history.id
            );
        }
        let input: Observations = toml::Value::Table(input)
            .try_into()
            .expect("expected the observations the file's header names");
        (input.opportunity(), input.hurt_count())
    }
}

fn frame_inputs(pose_after: &str, items: &[String]) -> VectorInputs {
    VectorInputs {
        pose: pose_after.to_owned(),
        items: items.to_vec(),
        ..VectorInputs::default()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    pose_after: String,
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    observed: toml::Table,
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
    replacements: Vec<toml::Table>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Outcome {
    Refused,
    Unrecognized,
}

impl Outcome {
    const fn expected(self) -> DryColourOutcome {
        match self {
            Self::Refused => Ok(DryColourReset::Refused),
            Self::Unrecognized => Err(Unrecognized),
        }
    }
}

fn boundary_case(history: &History, replacement: &toml::Table) -> (VectorInputs, toml::Table) {
    let mut observations = replacement.clone();
    let pose_after = observations.remove("pose_after").map_or_else(
        || history.pose_after.clone(),
        |text| {
            text.as_str()
                .expect("expected a boundary pose written as text")
                .to_owned()
        },
    );
    let items = observations
        .remove("items")
        .map_or_else(
            || Ok(history.items.clone()),
            toml::Value::try_into::<Vec<String>>,
        )
        .expect("expected boundary items written as names");
    (frame_inputs(&pose_after, &items), observations)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the vector format supplies independent owner facts as flags"
)]
struct Observations {
    suit: Suit,
    room_colours: String,
    water_present: bool,
    lava_present: bool,
    grapple: String,
    stored_glow: bool,
    weapon_charging: bool,
    override_colours: bool,
    special_colours: bool,
    speed_glow: bool,
    hit_colour_pulse: bool,
}

const UNAVAILABLE: &str = "Unavailable";

fn reading<T: DeserializeOwned>(name: &str) -> Reading<T> {
    if name == UNAVAILABLE {
        Reading::Unreadable
    } else {
        Reading::Read(named(name))
    }
}

impl Observations {
    fn opportunity(&self) -> PaletteOpportunity {
        PaletteOpportunity::Observed(PaletteObservations {
            pulse: PulseObservations {
                suit: Reading::Read(self.suit),
                grapple: reading(&self.grapple),
            },
            room_colours: reading(&self.room_colours),
            levels: Reading::Read(
                [
                    (LiquidLevel::Water, self.water_present),
                    (LiquidLevel::Lava, self.lava_present),
                ]
                .into_iter()
                .collect(),
            ),
            effects: Reading::Read(
                [
                    (ColourEffect::StoredGlow, self.stored_glow),
                    (ColourEffect::WeaponCharging, self.weapon_charging),
                    (ColourEffect::OverrideColours, self.override_colours),
                    (ColourEffect::SpecialColours, self.special_colours),
                    (ColourEffect::SpeedGlow, self.speed_glow),
                ]
                .into_iter()
                .collect(),
            ),
        })
    }

    fn hurt_count(&self) -> HurtCount {
        let frames = if self.hit_colour_pulse { PULSING } else { 0 };
        HurtCount::new(frames).expect("expected a hurt count in range")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    appearance: AppearanceState,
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
        appearance: AppearanceState {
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

fn play_frame(
    mut kept: Kept,
    inputs: &VectorInputs,
    opportunity: PaletteOpportunity,
    updates: &[PaletteUpdate],
    vectors: &ColourVectors,
    library: &Library,
) -> (Kept, FrameOutputs) {
    for update in updates {
        let colours = vectors.palette(&update.colours);
        match update.bank {
            Bank::Current => kept.palettes.current = colours,
            Bank::Target => kept.palettes.target = colours,
        }
    }
    let frame = Frame {
        palette: opportunity,
        ..frame(inputs, Set::default())
    };
    let content = library.without_clips();
    let (appearance, outputs) = update(kept.appearance, &frame, &content, &Rules::VANILLA)
        .expect("expected a frame without movement to read no clip");
    let after = restored(&Kept {
        appearance,
        palettes: kept.palettes,
    });
    (after, outputs)
}

fn applications(outputs: &FrameOutputs) -> usize {
    match outputs.dry_colours {
        Some(Ok(DryColourReset::Applied)) => 1,
        Some(Ok(DryColourReset::Refused) | Err(Unrecognized)) | None => 0,
    }
}

fn pulsed(kept: &Kept) -> Kept {
    let count = kept.appearance.hurt_count;
    let mut after = kept.clone();
    if count.frames() == PULSING {
        after.appearance.hurt_count =
            HurtCount::new(PULSING + 1).expect("expected a hurt count in range");
    }
    after
}

fn check_quiet(before: &Kept, after: &Kept, outputs: &FrameOutputs, id: &str) {
    assert!(outputs.sounds.is_empty(), "{id}: expected no requests");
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
    let (opportunity, hurt) = vectors.opportunity(history, &toml::Table::new());
    let before = start(vectors, history, hurt);
    let mut expected_palettes = before.palettes.clone();
    for update in &history.palette_updates {
        let colours = vectors.palette(&update.colours);
        match update.bank {
            Bank::Current => expected_palettes.current = colours,
            Bank::Target => expected_palettes.target = colours,
        }
    }
    let inputs = frame_inputs(&history.pose_after, &history.items);
    let (after, outputs) = play_frame(
        before.clone(),
        &inputs,
        opportunity,
        &history.palette_updates,
        vectors,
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
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied palette histories"
)]
fn every_ordinary_palette_history() {
    let (file, library) = read_file();
    let vectors = &file.ordinary_dry_colours;
    for history in &vectors.history {
        assert_ne!(history.source, "", "{}: expected a source", history.id);
        run_history(vectors, history, &library);
    }
    println!(
        "{} ordinary dry colour histories passed",
        vectors.history.len()
    );
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of independent palette refusals"
)]
fn every_refusal_boundary_leaves_everything() {
    let (file, library) = read_file();
    let vectors = &file.ordinary_dry_colours;
    assert!(
        !vectors.boundary.is_empty(),
        "expected boundary sets in the file"
    );
    let mut cases = 0_usize;
    for boundary in &vectors.boundary {
        assert_ne!(boundary.source, "", "{}: expected a source", boundary.id);
        let history = vectors
            .history
            .iter()
            .find(|history| history.id == boundary.based_on)
            .unwrap_or_else(|| panic!("{}: expected a history {}", boundary.id, boundary.based_on));
        for replacement in &boundary.replacements {
            let case = format!("{}: {replacement:?}", boundary.id);
            let (inputs, observations) = boundary_case(history, replacement);
            let (opportunity, hurt) = vectors.opportunity(history, &observations);
            let before = start(vectors, history, hurt);
            let (after, outputs) =
                play_frame(before.clone(), &inputs, opportunity, &[], vectors, &library);
            assert_eq!(
                outputs.dry_colours,
                Some(boundary.outcome.expected()),
                "{case}: expected the outcome `outcome` gives"
            );
            assert_eq!(
                applications(&outputs),
                boundary.applications,
                "{case}: expected the applications `applications` gives"
            );
            assert_eq!(
                after,
                pulsed(&before),
                "{case}: expected the State and both banks as they were, but for the pulse"
            );
            check_quiet(&before, &after, &outputs, &case);
            cases = cases.saturating_add(1);
        }
    }
    println!(
        "{cases} independent ordinary colour boundary cases passed in {} sets",
        vectors.boundary.len()
    );
}

#[test]
fn palettes_restore_only_whole_and_representable() {
    assert!(
        Colour::new(0x8000).is_none(),
        "expected a sixteenth bit refused"
    );
    assert!(
        Palette::try_from(vec![Colour::BLACK; PALETTE_SLOTS - 1]).is_err(),
        "expected 255 colours refused"
    );
    assert!(
        Palette::try_from(vec![Colour::BLACK; PALETTE_SLOTS + 1]).is_err(),
        "expected 257 colours refused"
    );
    let (file, _) = read_file();
    let vectors = &file.ordinary_dry_colours;
    let kept = start(
        vectors,
        vectors.history.first().expect("expected a history"),
        HurtCount::NONE,
    );
    let text = toml::to_string(&kept).expect("expected the State and palettes to save");
    assert!(
        text.contains("current = [1,"),
        "expected the current bank saved: {text}"
    );
    assert!(
        toml::from_str::<Kept>(&text.replace("current = [1,", "current = [32768,")).is_err(),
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
        assert!(
            toml::from_str::<ColourSequences>(&beyond).is_err(),
            "expected {key} of 256 refused"
        );
    }
}
