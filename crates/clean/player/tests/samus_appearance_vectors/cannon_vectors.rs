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
    UNTOUCHED_COLOURS, VectorFile, VectorInputs, animation, frame, initialized, kept,
    moving_content, play, read_file,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CannonHistory {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    initial_delay: u8,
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

impl VectorFile {
    fn borrowed(&self, id: &str) -> &VectorInputs {
        let vector = self.vector.iter().find(|vector| vector.id == id);
        assert_ne!(
            vector.map(|found| &found.id),
            None,
            "expected an animation vector {id}"
        );
        &vector.unwrap().inputs
    }
}

enum Given {
    Standing,
    Running,
    ClipStart,
    ClipEnd,
}

struct HistoryFrameAction {
    given: Given,
    parts: Set<FramePart>,
    item_controls: ItemControlOutcome,
}

impl HistoryFrameAction {
    const fn skipped(given: Given, parts: Set<FramePart>) -> Self {
        Self {
            given,
            parts,
            item_controls: ItemControlOutcome::Skipped,
        }
    }
}

fn action_of(step: &HistoryStep) -> Option<HistoryFrameAction> {
    match step.kind {
        Operation::Controls => Some(HistoryFrameAction {
            given: Given::Standing,
            parts: Set::default(),
            item_controls: ItemControlOutcome::Ran(step.answer()),
        }),
        Operation::Skip => Some(HistoryFrameAction::skipped(Given::Standing, Set::default())),
        Operation::Initialize => Some(HistoryFrameAction::skipped(
            Given::Standing,
            set_of([FramePart::Initialization]),
        )),
        Operation::EarlyControls | Operation::OutsideSelection | Operation::Draw => None,
        Operation::Unrelated => Some(unrelated_action(
            step.event.expect("expected an unrelated event"),
        )),
    }
}

fn unrelated_action(event: UnrelatedEvent) -> HistoryFrameAction {
    match event {
        UnrelatedEvent::PoseChange => {
            HistoryFrameAction::skipped(Given::ClipStart, set_of([FramePart::Movement]))
        }
        UnrelatedEvent::ClipChange => {
            HistoryFrameAction::skipped(Given::ClipEnd, set_of([FramePart::Movement]))
        }
        UnrelatedEvent::PassageWithoutInitialization => {
            HistoryFrameAction::skipped(Given::Running, set_of([FramePart::PassageEntry]))
        }
    }
}

fn play_step(
    appearance: Appearance,
    step: &HistoryStep,
    vectors: &AppearanceVectors,
) -> Option<player::appearance::AppearanceUpdate> {
    let action = action_of(step)?;
    let standing = VectorInputs {
        pose: super::StartingFigure {
            figure: super::upright(player::pose::Action::Still),
        },
        ..VectorInputs::default()
    };
    let running = VectorInputs {
        pose: super::StartingFigure {
            figure: super::upright(player::pose::Action::Running),
        },
        ..VectorInputs::default()
    };
    let given = match action.given {
        Given::Standing => &standing,
        Given::Running => &running,
        Given::ClipStart => vectors.file.borrowed("C-start"),
        Given::ClipEnd => vectors.file.borrowed("C-end"),
    };
    let played = AppearanceFrame {
        item_controls: action.item_controls,
        ..frame(given, action.parts)
    };
    let content = moving_content("a cannon frame", given, &vectors.library);
    Some(play(
        appearance,
        &played,
        &content,
        &AppearanceRules::VANILLA,
    ))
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

#[derive(Clone, Copy)]
struct HistoryState {
    at: usize,
    appearance: Appearance,
    drawn: CannonDelay,
}

fn starting_appearance(history: &CannonHistory) -> Appearance {
    assert_ne!(history.entries.len(), 0, "{}: cites no entry", history.id);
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

fn run_history(history: &CannonHistory, vectors: &AppearanceVectors) -> usize {
    let appearance = starting_appearance(history);
    let start = HistoryState {
        at: 0,
        appearance,
        drawn: appearance.cannon,
    };
    history
        .steps
        .iter()
        .fold(start, |state, step| history.advance(state, step, vectors))
        .at
}

impl CannonHistory {
    fn advance(
        &self,
        state: HistoryState,
        step: &HistoryStep,
        vectors: &AppearanceVectors,
    ) -> HistoryState {
        let place = format!("{} step {}", self.id, state.at);
        step.validate();
        if self.preserve_other_appearance != Preservation::Preserve {
            assert_ne!(
                step.kind,
                Operation::EarlyControls,
                "{place}: expected early controls only where other appearance is kept"
            );
        }
        let next = if self.preserve_other_appearance == Preservation::Preserve {
            HistoryState {
                appearance: alone(state.appearance, step, &place),
                ..state
            }
        } else {
            played(state, step, vectors, &place)
        };
        check_delay(next, step, &place);
        HistoryState {
            at: state
                .at
                .checked_add(1)
                .expect("expected a history to fit a step count"),
            ..next
        }
    }
}

fn played(
    state: HistoryState,
    step: &HistoryStep,
    vectors: &AppearanceVectors,
    place: &str,
) -> HistoryState {
    let Some(player::appearance::AppearanceUpdate { after, outputs }) =
        play_step(state.appearance, step, vectors)
    else {
        return HistoryState {
            appearance: kept(state.appearance),
            ..state
        };
    };
    let unchanged = unchanged_by(state.appearance, after, step, place);
    assert_eq!(
        after.colours, unchanged.colours,
        "{place}: expected her colours unchanged"
    );
    assert_eq!(
        after.kept_action, unchanged.kept_action,
        "{place}: expected her kept action unchanged"
    );
    assert_eq!(
        outputs.offers().nth(1),
        None,
        "{place}: expected a passage's sound at most"
    );
    HistoryState {
        at: state.at,
        appearance: after,
        drawn: after.cannon,
    }
}

fn check_delay(state: HistoryState, step: &HistoryStep, place: &str) {
    let delay = state.appearance.cannon;
    assert_eq!(
        delay.remaining(),
        step.expected_delay,
        "{place}: expected the delay `expected_delay` gives"
    );
    assert_eq!(
        delay.can_follow(),
        step.expected_may_follow == CannonReadiness::Ready,
        "{place}: expected readiness as `expected_may_follow` gives it"
    );
    if step.kind == Operation::Draw {
        assert_eq!(
            state.drawn.can_follow(),
            step.expected_may_follow == CannonReadiness::Ready,
            "{place}: expected the picture to read readiness as the frame left it"
        );
    }
}

#[test]
fn every_cannon_history() {
    let vectors = read_file();
    for history in &vectors.file.cannon_readiness {
        assert_ne!(history.source, "", "{}: expected a source", history.id);
        assert_eq!(run_history(history, &vectors), history.steps.len());
    }
    assert_ne!(
        vectors.file.cannon_readiness.len(),
        0,
        "file.cannon_readiness must not be empty"
    );
}

#[test]
fn strict_cannon_parser_rejects_unknown_fields_and_names() {
    let text = "id='test'\nsource='constructed'\nentries=[]\ninitial_delay=0\npreserve_other_appearance='AllowChange'\nsteps=[{kind='draw',expected_delay=0,expected_may_follow='Ready'}]";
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
