use super::AppearanceVectors;
use super::{CannonReadiness, Preservation};
use player::appearance::{
    Appearance, AppearanceFrame, AppearanceRules, CannonDelay, FramePart, HurtCount,
};
use player::pose::Action;
use serde::Deserialize;
use types::item_controls::{ItemControlAnswer, ItemControlOutcome, ItemSwitchEligibility};
use types::supplies::{Ammo, Selectable};
use types::{Set, set_of};

use super::{
    Library, UNTOUCHED_COLOURS, VectorContent, VectorFile, VectorInputs, animation, frame,
    initialized, kept, moving_content, play, read_file,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CannonHistory {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(crate) _entries: Vec<String>,
    initial_delay: u8,
    #[serde(default)]
    preserve_other_appearance: Preservation,
    steps: vector_file::NonEmpty<HistoryStep>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ShotMode {
    Ordinary,
    OneShot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SelectionMovement {
    Kept,
    Switched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum WorldTime {
    Running,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryStep {
    kind: Operation,
    item_before: Option<SelectionName>,
    item_after: Option<SelectionName>,
    eligibility: Option<ItemSwitchEligibility>,
    one_shot_before: Option<ShotMode>,
    one_shot_after: Option<ShotMode>,
    switched: Option<SelectionMovement>,
    world_paused: Option<WorldTime>,
    event: Option<UnrelatedEvent>,
    expected_delay: u8,
    expected_may_follow: CannonReadiness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SelectionName {
    None,
    Missiles,
    SuperMissiles,
    PowerBombs,
    Grapple,
    Xray,
}

impl SelectionName {
    const fn item(self) -> Option<Selectable> {
        match self {
            Self::None => None,
            Self::Missiles => Some(Selectable::Ammo(Ammo::Missiles)),
            Self::SuperMissiles => Some(Selectable::Ammo(Ammo::SuperMissiles)),
            Self::PowerBombs => Some(Selectable::Ammo(Ammo::PowerBombs)),
            Self::Grapple => Some(Selectable::GrappleBeam),
            Self::Xray => Some(Selectable::XRayScope),
        }
    }
}

impl HistoryStep {
    fn answer(&self) -> ItemControlAnswer {
        ItemControlAnswer {
            before: self
                .item_before
                .expect("expected the identity the controls start from")
                .item(),
            after: self
                .item_after
                .expect("expected the identity the controls leave")
                .item(),
            eligibility: self
                .eligibility
                .expect("expected whether the controls may switch"),
        }
    }

    fn validate(&self) {
        let controls = matches!(self.kind, Operation::Controls | Operation::EarlyControls);
        let identities = controls || self.kind == Operation::OutsideSelection;
        let fields = "expected each field only on the operations that give it";
        assert_eq!(self.item_before.is_some(), identities, "{fields}: {self:?}");
        assert_eq!(self.item_after.is_some(), identities, "{fields}: {self:?}");
        assert_eq!(self.eligibility.is_some(), controls, "{fields}: {self:?}");
        assert_eq!(
            self.event.is_some(),
            self.kind == Operation::Unrelated,
            "{fields}: {self:?}"
        );
        if !controls {
            assert_eq!(self.one_shot_before, None, "{fields}: {self:?}");
            assert_eq!(self.one_shot_after, None, "{fields}: {self:?}");
            assert_eq!(self.switched, None, "{fields}: {self:?}");
            assert_eq!(self.world_paused, None, "{fields}: {self:?}");
        }
        assert_ne!(
            CannonDelay::new(self.expected_delay),
            None,
            "expected a delay of 0 to 2 frames: {self:?}"
        );
    }
}

fn borrowed<'a>(file: &'a VectorFile, id: &str) -> &'a VectorInputs {
    let vector = file.vector.iter().find(|vector| vector.id == id);
    assert_ne!(
        vector.map(|found| &found.id),
        None,
        "expected an animation vector {id}"
    );
    &vector.unwrap().inputs
}

struct HistoryFrameAction {
    parts: Set<FramePart>,
    item_controls: ItemControlOutcome,
}

fn frame_of<'a>(
    step: &HistoryStep,
    file: &VectorFile,
    library: &'a Library,
) -> Option<(AppearanceFrame, VectorContent<'a>)> {
    let standing = VectorInputs {
        pose: super::upright(player::pose::Action::Still),
        ..VectorInputs::default()
    };
    let running = VectorInputs {
        pose: super::upright(player::pose::Action::Running),
        ..VectorInputs::default()
    };
    let play_frame = |given: &VectorInputs, action: HistoryFrameAction| {
        let played = AppearanceFrame {
            item_controls: action.item_controls,
            ..frame(given, action.parts)
        };
        (played, moving_content("a cannon frame", given, library))
    };
    Some(match step.kind {
        Operation::Controls => play_frame(
            &standing,
            HistoryFrameAction {
                parts: Set::default(),
                item_controls: ItemControlOutcome::Ran(step.answer()),
            },
        ),
        Operation::Skip => play_frame(
            &standing,
            HistoryFrameAction {
                parts: Set::default(),
                item_controls: ItemControlOutcome::Skipped,
            },
        ),
        Operation::Initialize => play_frame(
            &standing,
            HistoryFrameAction {
                parts: set_of([FramePart::Initialization]),
                item_controls: ItemControlOutcome::Skipped,
            },
        ),
        Operation::EarlyControls | Operation::OutsideSelection | Operation::Draw => {
            return None;
        }
        Operation::Unrelated => match step.event.expect("expected an unrelated event") {
            UnrelatedEvent::PoseChange => play_frame(
                borrowed(file, "C-start"),
                HistoryFrameAction {
                    parts: set_of([FramePart::Movement]),
                    item_controls: ItemControlOutcome::Skipped,
                },
            ),
            UnrelatedEvent::ClipChange => play_frame(
                borrowed(file, "C-end"),
                HistoryFrameAction {
                    parts: set_of([FramePart::Movement]),
                    item_controls: ItemControlOutcome::Skipped,
                },
            ),
            UnrelatedEvent::PassageWithoutInitialization => play_frame(
                &running,
                HistoryFrameAction {
                    parts: set_of([FramePart::PassageEntry]),
                    item_controls: ItemControlOutcome::Skipped,
                },
            ),
        },
    })
}

fn alone(appearance: Appearance, step: &HistoryStep, at: &str) -> Appearance {
    let outcome = match step.kind {
        Operation::EarlyControls => Some(ItemControlOutcome::Ran(step.answer())),
        Operation::Skip => Some(ItemControlOutcome::Skipped),
        Operation::Controls
        | Operation::Initialize
        | Operation::OutsideSelection
        | Operation::Unrelated
        | Operation::Draw => None,
    };
    assert_ne!(
        outcome, None,
        "{at}: expected early controls or a skip, found {:?}",
        step.kind
    );
    let after = appearance.after_item_controls(outcome.unwrap());
    assert_eq!(
        after,
        Appearance {
            cannon: after.cannon,
            ..appearance
        },
        "{at}: expected her appearance State unchanged apart from the delay"
    );
    after
}

fn unchanged_by(
    appearance: Appearance,
    after: Appearance,
    step: &HistoryStep,
    at: &str,
) -> Appearance {
    if step.kind == Operation::Initialize {
        assert_eq!(
            after,
            initialized(),
            "{at}: expected her whole State at initialization"
        );
        initialized()
    } else {
        appearance
    }
}

fn run_history(history: &CannonHistory, file: &VectorFile, library: &Library) {
    let id = &history.id;
    let initial = CannonDelay::new(history.initial_delay);
    assert_ne!(
        initial, None,
        "{id}: expected an initial delay of 0 to 2 frames"
    );
    let cannon = initial.unwrap();
    let mut appearance = Appearance {
        animation: animation(2, 3, 1, 1),
        kept_action: Action::Spinning,
        cannon,
        colours: UNTOUCHED_COLOURS,
        hurt_count: HurtCount::NONE,
        drawn_energy: initialized().drawn_energy,
        dust: None,
    };
    let fresh = initialized();
    let other = "expected a clip, palette and kept action other than a fresh Samus's";
    assert_ne!(appearance.animation, fresh.animation, "{id}: {other}");
    assert_ne!(appearance.colours, fresh.colours, "{id}: {other}");
    assert_ne!(appearance.kept_action, fresh.kept_action, "{id}: {other}");
    let mut drawn = appearance.cannon;
    for (at, step) in history.steps.iter().enumerate() {
        step.validate();
        if history.preserve_other_appearance != Preservation::Preserve {
            assert_ne!(
                step.kind,
                Operation::EarlyControls,
                "{id} step {at}: expected early controls only where other appearance is kept"
            );
        }
        if history.preserve_other_appearance == Preservation::Preserve {
            appearance = alone(appearance, step, &format!("{id} step {at}"));
        } else if let Some((frame, content)) = frame_of(step, file, library) {
            let super::ObservedFrame { after, outputs } =
                play(appearance, &frame, &content, &AppearanceRules::VANILLA);
            let unchanged = unchanged_by(appearance, after, step, &format!("{id} step {at}"));
            assert_eq!(
                after.colours, unchanged.colours,
                "{id} step {at}: expected her colours unchanged"
            );
            assert_eq!(
                after.kept_action, unchanged.kept_action,
                "{id} step {at}: expected her kept action unchanged"
            );
            assert_eq!(
                outputs.offers().nth(1),
                None,
                "{id} step {at}: expected a passage's sound at most"
            );
            drawn = after.cannon;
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
            delay.can_follow(),
            step.expected_may_follow == CannonReadiness::Ready,
            "{id} step {at}: expected readiness as `expected_may_follow` gives it"
        );
        if step.kind == Operation::Draw {
            assert_eq!(
                drawn.can_follow(),
                step.expected_may_follow == CannonReadiness::Ready,
                "{id} step {at}: expected the picture to read readiness as the frame left it"
            );
        }
    }
}

#[test]
fn every_cannon_history() {
    let AppearanceVectors { file, library } = read_file();
    for history in &file.cannon_readiness {
        assert_ne!(history.source, "", "{}: expected a source", history.id);
        run_history(history, &file, &library);
    }
    assert_ne!(
        file.cannon_readiness.len(),
        0,
        "file.cannon_readiness must not be empty"
    );
}

#[test]
fn strict_cannon_parser_rejects_unknown_fields_and_names() {
    let text = "id='test'\nsource='constructed'\nentries=[]\ninitial_delay=0\nsteps=[{kind='draw',expected_delay=0,expected_may_follow='Ready'}]";
    let refused = "expected the parser to refuse it";
    assert_eq!(
        toml::from_str::<CannonHistory>(text).err(),
        None,
        "expected a well-formed history to read"
    );
    assert_eq!(
        toml::from_str::<CannonHistory>(&format!("{text}\nunknown=1"))
            .ok()
            .map(|admitted| admitted.initial_delay),
        None,
        "an unknown key: {refused}"
    );
    assert_eq!(
        toml::from_str::<CannonHistory>(&text.replace("kind='draw'", "kind='draw',unknown=1"))
            .ok()
            .map(|admitted| admitted.steps.first().kind),
        None,
        "an unknown step key: {refused}"
    );
    assert_eq!(
        toml::from_str::<CannonHistory>(&text.replace("kind='draw'", "kind='redraw'"))
            .ok()
            .map(|admitted| admitted.steps.first().kind),
        None,
        "an unknown kind: {refused}"
    );
    assert_eq!(
        toml::from_str::<CannonHistory>(&text.replace(
            "kind='draw'",
            "kind='outside_selection',item_before='Missile',item_after='None'"
        ))
        .ok()
        .map(|admitted| admitted.steps.first().item_before),
        None,
        "an unknown item: {refused}"
    );
}

#[test]
fn the_vector_file_refuses_an_unknown_key() {
    let refused = "expected the parser to refuse it";
    assert_eq!(
        toml::from_str::<VectorFile>(&format!(
            "unknown=1\n{}",
            vector_file::read("samus-appearance").unwrap()
        ))
        .ok()
        .map(|admitted| admitted.cannon_readiness.first().steps.first().kind),
        None,
        "an unknown key of the file: {refused}"
    );
}

#[test]
fn the_delay_is_built_and_restored_only_in_its_range() {
    for frames in 0..=2 {
        let delay = CannonDelay::new(frames).expect("expected each delay of 0 to 2 frames");
        assert_eq!(delay.remaining(), frames, "expected the delay built");
        assert_eq!(
            delay.can_follow(),
            frames == 0,
            "expected readiness at 0 alone"
        );
        let appearance = Appearance {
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
}

#[test]
fn an_out_of_range_saved_cannon_delay_is_refused() {
    let initial = initialized();
    let text = toml::to_string(&initial).expect("expected the appearance State to save");
    assert_ne!(
        text.find("\"Two\""),
        None,
        "expected the delay of 2 saved: {text}"
    );
    assert_eq!(
        toml::from_str::<Appearance>(&text.replace("\"Two\"", "\"Three\""))
            .ok()
            .map(|admitted| admitted.cannon.remaining()),
        None,
        "expected a restored delay of 3 refused"
    );
}
