use player::appearance::{
    AppearanceFrame, AppearanceRules, AppearanceState, CannonDelay, FramePart, HurtCount,
};
use player::pose::Action;
use serde::{Deserialize, Deserializer};
use types::item_controls::{ItemControlAnswer, ItemControlOutcome};
use types::supplies::{Ammo, Selectable};
use types::{Set, set_of};

use super::{
    Library, UNTOUCHED_COLOURS, VectorContent, VectorFile, VectorInputs, animation, frame,
    initialized, kept, moving_content, play, read_file,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CannonHistory {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    initial_delay: u8,
    #[serde(default)]
    preserve_other_appearance: bool,
    steps: Vec<HistoryStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Controls,
    EarlyControls,
    Skip,
    Initialize,
    OutsideSelection,
    Unrelated,
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum UnrelatedEvent {
    PoseChange,
    ClipChange,
    PassageWithoutInitialization,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryStep {
    kind: Operation,
    item_before: Option<SelectionName>,
    item_after: Option<SelectionName>,
    eligible: Option<bool>,
    one_shot_before: Option<bool>,
    one_shot_after: Option<bool>,
    switched: Option<bool>,
    world_paused: Option<bool>,
    event: Option<UnrelatedEvent>,
    expected_delay: u8,
    expected_may_follow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SelectionName(Option<Selectable>);

impl<'de> Deserialize<'de> for SelectionName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        let item = match name.as_str() {
            "None" => None,
            "Missiles" => Some(Selectable::Ammo(Ammo::Missiles)),
            "SuperMissiles" => Some(Selectable::Ammo(Ammo::SuperMissiles)),
            "PowerBombs" => Some(Selectable::Ammo(Ammo::PowerBombs)),
            "Grapple" => Some(Selectable::GrappleBeam),
            "Xray" => Some(Selectable::XRayScope),
            other => {
                return Err(serde::de::Error::unknown_variant(
                    other,
                    &[
                        "None",
                        "Missiles",
                        "SuperMissiles",
                        "PowerBombs",
                        "Grapple",
                        "Xray",
                    ],
                ));
            }
        };
        Ok(Self(item))
    }
}

impl HistoryStep {
    fn answer(&self) -> ItemControlAnswer {
        ItemControlAnswer {
            before: self
                .item_before
                .expect("expected the identity the controls start from")
                .0,
            after: self
                .item_after
                .expect("expected the identity the controls leave")
                .0,
            eligible: self
                .eligible
                .expect("expected whether the controls may switch"),
        }
    }

    fn validate(&self) {
        let controls = matches!(self.kind, Operation::Controls | Operation::EarlyControls);
        let identities = controls || self.kind == Operation::OutsideSelection;
        let fields = "expected each field only on the operations that give it";
        assert_eq!(self.item_before.is_some(), identities, "{fields}: {self:?}");
        assert_eq!(self.item_after.is_some(), identities, "{fields}: {self:?}");
        assert_eq!(self.eligible.is_some(), controls, "{fields}: {self:?}");
        assert_eq!(
            self.event.is_some(),
            self.kind == Operation::Unrelated,
            "{fields}: {self:?}"
        );
        let controls_only = [
            self.one_shot_before,
            self.one_shot_after,
            self.switched,
            self.world_paused,
        ];
        assert!(
            controls || controls_only.iter().all(Option::is_none),
            "{fields}: {self:?}"
        );
        assert!(
            CannonDelay::new(self.expected_delay).is_some(),
            "expected a delay of 0 to 2 frames: {self:?}"
        );
    }
}

fn borrowed<'a>(file: &'a VectorFile, id: &str) -> &'a VectorInputs {
    &file
        .vector
        .iter()
        .find(|vector| vector.id == id)
        .unwrap_or_else(|| panic!("expected an animation vector {id}"))
        .inputs
}

fn frame_of<'a>(
    step: &HistoryStep,
    file: &VectorFile,
    library: &'a Library,
) -> Option<(AppearanceFrame, VectorContent<'a>)> {
    let standing = VectorInputs {
        pose: "Upright Still Right Forward".to_owned(),
        ..VectorInputs::default()
    };
    let running = VectorInputs {
        pose: "Upright Running Right Forward".to_owned(),
        ..VectorInputs::default()
    };
    let (given, parts, item_controls): (&VectorInputs, Set<FramePart>, ItemControlOutcome) =
        match step.kind {
            Operation::Controls => (
                &standing,
                Set::default(),
                ItemControlOutcome::Ran(step.answer()),
            ),
            Operation::Skip => (&standing, Set::default(), ItemControlOutcome::Skipped),
            Operation::Initialize => (
                &standing,
                set_of([FramePart::Initialization]),
                ItemControlOutcome::Skipped,
            ),
            Operation::EarlyControls | Operation::OutsideSelection | Operation::Draw => {
                return None;
            }
            Operation::Unrelated => match step.event.expect("expected an unrelated event") {
                UnrelatedEvent::PoseChange => (
                    borrowed(file, "C-start"),
                    set_of([FramePart::Movement]),
                    ItemControlOutcome::Skipped,
                ),
                UnrelatedEvent::ClipChange => (
                    borrowed(file, "C-end"),
                    set_of([FramePart::Movement]),
                    ItemControlOutcome::Skipped,
                ),
                UnrelatedEvent::PassageWithoutInitialization => (
                    &running,
                    set_of([FramePart::PassageEntry]),
                    ItemControlOutcome::Skipped,
                ),
            },
        };
    let played = AppearanceFrame {
        item_controls,
        ..frame(given, parts)
    };
    Some((played, moving_content("a cannon frame", given, library)))
}

/// An item-controls opportunity with the rest of her appearance turn absent: a skip is an
/// opportunity whose controls don't run. Her whole State stays apart from the delay.
fn alone(appearance: AppearanceState, step: &HistoryStep, at: &str) -> AppearanceState {
    let outcome = match step.kind {
        Operation::EarlyControls => ItemControlOutcome::Ran(step.answer()),
        Operation::Skip => ItemControlOutcome::Skipped,
        other @ (Operation::Controls
        | Operation::Initialize
        | Operation::OutsideSelection
        | Operation::Unrelated
        | Operation::Draw) => panic!("{at}: expected early controls or a skip, found {other:?}"),
    };
    let after = appearance.after_item_controls(outcome);
    assert_eq!(
        after,
        AppearanceState {
            cannon: after.cannon,
            ..appearance
        },
        "{at}: expected her appearance State unchanged apart from the delay"
    );
    after
}

fn run_history(history: &CannonHistory, file: &VectorFile, library: &Library) {
    let id = &history.id;
    let mut appearance = AppearanceState {
        animation: animation(2, 3, 1, 1),
        kept_action: Action::Spinning,
        cannon: CannonDelay::new(history.initial_delay)
            .unwrap_or_else(|| panic!("{id}: expected an initial delay of 0 to 2 frames")),
        colours: UNTOUCHED_COLOURS,
        hurt_count: HurtCount::NONE,
        drawn_energy: initialized().drawn_energy,
        dust: None,
    };
    let fresh = initialized();
    assert!(
        appearance.animation != fresh.animation
            && appearance.colours != fresh.colours
            && appearance.kept_action != fresh.kept_action,
        "{id}: expected a clip, palette and kept action other than a fresh Samus's"
    );
    let mut drawn = appearance.cannon.may_follow();
    for (at, step) in history.steps.iter().enumerate() {
        step.validate();
        if history.preserve_other_appearance {
            appearance = alone(appearance, step, &format!("{id} step {at}"));
        } else if step.kind == Operation::EarlyControls {
            panic!("{id} step {at}: expected early controls only where other appearance is kept");
        } else if let Some((frame, content)) = frame_of(step, file, library) {
            let (after, outputs) = play(appearance, &frame, &content, &AppearanceRules::VANILLA);
            let unchanged = if step.kind == Operation::Initialize {
                assert_eq!(
                    after,
                    initialized(),
                    "{id} step {at}: expected her whole State at initialization"
                );
                initialized()
            } else {
                appearance
            };
            assert_eq!(
                after.colours, unchanged.colours,
                "{id} step {at}: expected her colours unchanged"
            );
            assert_eq!(
                after.kept_action, unchanged.kept_action,
                "{id} step {at}: expected her kept action unchanged"
            );
            assert!(
                outputs.sounds.len() <= 1,
                "{id} step {at}: expected a passage's sound at most"
            );
            drawn = outputs.cannon_may_follow;
            appearance = after;
        } else {
            appearance = kept(appearance);
        }
        let delay = appearance.cannon;
        assert_eq!(
            delay.remaining(),
            step.expected_delay,
            "{id} step {at}: expected the delay `expected_delay` gives"
        );
        assert_eq!(
            delay.may_follow(),
            step.expected_may_follow,
            "{id} step {at}: expected readiness as `expected_may_follow` gives it"
        );
        if step.kind == Operation::Draw {
            assert_eq!(
                drawn, step.expected_may_follow,
                "{id} step {at}: expected the picture to read readiness as the frame left it"
            );
        }
    }
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied cannon histories"
)]
fn every_cannon_history() {
    let (file, library) = read_file();
    for history in &file.cannon_readiness {
        assert_ne!(history.source, "", "{}: expected a source", history.id);
        run_history(history, &file, &library);
    }
    println!(
        "{} cannon readiness histories passed",
        file.cannon_readiness.len()
    );
}

#[test]
fn strict_cannon_parser_rejects_unknown_fields_and_names() {
    let text = "id='test'\nsource='constructed'\nentries=[]\ninitial_delay=0\nsteps=[{kind='draw',expected_delay=0,expected_may_follow=true}]";
    let refused = "expected the parser to refuse it";
    assert!(
        toml::from_str::<CannonHistory>(text).is_ok(),
        "expected a well-formed history to read"
    );
    assert!(
        toml::from_str::<CannonHistory>(&format!("{text}\nunknown=1")).is_err(),
        "an unknown key: {refused}"
    );
    assert!(
        toml::from_str::<CannonHistory>(&text.replace("kind='draw'", "kind='draw',unknown=1"))
            .is_err(),
        "an unknown step key: {refused}"
    );
    assert!(
        toml::from_str::<CannonHistory>(&text.replace("kind='draw'", "kind='redraw'")).is_err(),
        "an unknown kind: {refused}"
    );
    assert!(
        toml::from_str::<CannonHistory>(&text.replace(
            "kind='draw'",
            "kind='outside_selection',item_before='Missile',item_after='None'"
        ))
        .is_err(),
        "an unknown item: {refused}"
    );
    assert!(
        toml::from_str::<VectorFile>(&format!(
            "{}\nunknown=1",
            vector_file::read("samus-appearance").unwrap()
        ))
        .is_err(),
        "an unknown key of the file: {refused}"
    );
}

#[test]
fn the_delay_is_built_and_restored_only_in_its_range() {
    for frames in 0..=2 {
        let delay = CannonDelay::new(frames).expect("expected each delay of 0 to 2 frames");
        assert_eq!(delay.remaining(), frames, "expected the delay built");
        assert_eq!(
            delay.may_follow(),
            frames == 0,
            "expected readiness at 0 alone"
        );
        let appearance = AppearanceState {
            animation: animation(3, 7, 2, 1),
            kept_action: Action::WallJumping,
            cannon: delay,
            colours: UNTOUCHED_COLOURS,
            hurt_count: HurtCount::NONE,
            drawn_energy: initialized().drawn_energy,
            dust: None,
        };
        assert_eq!(
            kept(appearance),
            appearance,
            "expected it restored as saved"
        );
    }
    assert_eq!(CannonDelay::new(3), None, "expected a delay of 3 refused");
    assert_eq!(
        CannonDelay::new(u8::MAX),
        None,
        "expected a delay of 255 refused"
    );
    let initial = initialized();
    let text = toml::to_string(&initial).expect("expected the appearance State to save");
    assert!(
        text.contains("\"Two\""),
        "expected the delay of 2 saved: {text}"
    );
    assert!(
        toml::from_str::<AppearanceState>(&text.replace("\"Two\"", "\"Three\"")).is_err(),
        "expected a restored delay of 3 refused"
    );
}
