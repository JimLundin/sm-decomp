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

enum Given {
    Standing,
    Running,
    Start,
    End,
}

struct FramePlan {
    given: Given,
    action: HistoryFrameAction,
}

const fn skipped(given: Given, parts: Set<FramePart>) -> FramePlan {
    FramePlan {
        given,
        action: HistoryFrameAction {
            parts,
            item_controls: ItemControlOutcome::Skipped,
        },
    }
}

fn plan(step: &HistoryStep) -> Option<FramePlan> {
    Some(match step.kind {
        Operation::Controls => FramePlan {
            given: Given::Standing,
            action: HistoryFrameAction {
                parts: Set::default(),
                item_controls: ItemControlOutcome::Ran(step.answer()),
            },
        },
        Operation::Skip => skipped(Given::Standing, Set::default()),
        Operation::Initialize => skipped(Given::Standing, set_of([FramePart::Initialization])),
        Operation::EarlyControls | Operation::OutsideSelection | Operation::Draw => {
            return None;
        }
        Operation::Unrelated => match step.event.expect("expected an unrelated event") {
            UnrelatedEvent::PoseChange => skipped(Given::Start, set_of([FramePart::Movement])),
            UnrelatedEvent::ClipChange => skipped(Given::End, set_of([FramePart::Movement])),
            UnrelatedEvent::PassageWithoutInitialization => {
                skipped(Given::Running, set_of([FramePart::PassageEntry]))
            }
        },
    })
}

struct CannonFrame {
    frame: AppearanceFrame,
    content: VectorContent,
}

fn frame_of(step: &HistoryStep, file: &VectorFile, library: &Library) -> Option<CannonFrame> {
    let FramePlan { given, action } = plan(step)?;
    let standing = VectorInputs {
        pose: super::upright(player::pose::Action::Still),
        ..VectorInputs::default()
    };
    let running = VectorInputs {
        pose: super::upright(player::pose::Action::Running),
        ..VectorInputs::default()
    };
    let inputs = match given {
        Given::Standing => &standing,
        Given::Running => &running,
        Given::Start => borrowed(file, "C-start"),
        Given::End => borrowed(file, "C-end"),
    };
    Some(CannonFrame {
        frame: AppearanceFrame {
            item_controls: action.item_controls,
            ..frame(inputs, action.parts)
        },
        content: moving_content("a cannon frame", inputs, library),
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

fn initial_appearance(history: &CannonHistory) -> Appearance {
    let id = &history.id;
    let initial = CannonDelay::new(history.initial_delay);
    assert_ne!(
        initial, None,
        "{id}: expected an initial delay of 0 to 2 frames"
    );
    let cannon = initial.unwrap();
    let appearance = Appearance {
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
    appearance
}

fn played_step(
    appearance: Appearance,
    planned: &CannonFrame,
    step: &HistoryStep,
    label: &str,
) -> Appearance {
    let super::ObservedFrame { after, outputs } = play(
        appearance,
        &planned.frame,
        &planned.content,
        &AppearanceRules::VANILLA,
    );
    let unchanged = unchanged_by(appearance, after, step, label);
    assert_eq!(
        after.colours, unchanged.colours,
        "{label}: expected her colours unchanged"
    );
    assert_eq!(
        after.kept_action, unchanged.kept_action,
        "{label}: expected her kept action unchanged"
    );
    assert_eq!(
        outputs.offers().nth(1),
        None,
        "{label}: expected a passage's sound at most"
    );
    after
}

fn check_delay(label: &str, step: &HistoryStep, delay: CannonDelay, drawn: CannonDelay) {
    assert_eq!(
        delay.remaining(),
        step.expected_delay,
        "{label}: expected the delay `expected_delay` gives"
    );
    assert_eq!(
        delay.may_follow(),
        step.expected_may_follow == CannonReadiness::Ready,
        "{label}: expected readiness as `expected_may_follow` gives it"
    );
    if step.kind == Operation::Draw {
        assert_eq!(
            drawn.may_follow(),
            step.expected_may_follow == CannonReadiness::Ready,
            "{label}: expected the picture to read readiness as the frame left it"
        );
    }
}

fn run_history(history: &CannonHistory, file: &VectorFile, library: &Library) {
    let id = &history.id;
    let mut appearance = initial_appearance(history);
    let mut drawn = appearance.cannon;
    for (at, step) in history.steps.iter().enumerate() {
        let label = format!("{id} step {at}");
        step.validate();
        if history.preserve_other_appearance != Preservation::Preserve {
            assert_ne!(
                step.kind,
                Operation::EarlyControls,
                "{label}: expected early controls only where other appearance is kept"
            );
        }
        if history.preserve_other_appearance == Preservation::Preserve {
            appearance = alone(appearance, step, &label);
        } else if let Some(planned) = frame_of(step, file, library) {
            appearance = played_step(appearance, &planned, step, &label);
            drawn = appearance.cannon;
        } else {
            appearance = kept(appearance);
        }
        check_delay(&label, step, appearance.cannon, drawn);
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
            delay.may_follow(),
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
