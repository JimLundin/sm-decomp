#![cfg(test)]

mod screen_vectors;

use scenes::boot::{
    BEFORE_LOGO, BRIGHTENING, CutEnd, DIMMING, DriverUpload, FinishedFrames, Level, Levels,
    LogoHoldFrames, Outcome, PowerOnFrame, PowerOnState, Rules, SETTLING, SOUND_LOADING,
    ScreenLight, step,
};
use screen_vectors::Source;
use serde::Deserialize;
use types::program::{At, Cursor, Frames, StepIndex, Times};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    handoff: vector_file::NonEmpty<HandoffVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(default)]
    rules: RulesRecord,
    before: StateRecord,
    steps: vector_file::NonEmpty<Opportunity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    work: CutEnd,
    upload: Option<DriverUpload>,
    after: AfterRecord,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RulesRecord {
    fade_step: Option<Levels>,
    hold: Option<LogoHoldFrames>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum StageRecord {
    BeforeLogo,
    Brightening,
    Held,
    Dimming,
    SoundLoading,
    Settling,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum ScreenRecord {
    Blank,
    Lit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRecord {
    stage: StageRecord,
    hold_left: Option<LogoHoldFrames>,
    screen: ScreenRow,
    frames: FinishedFrames,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Receiver {
    Title,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleRecord {
    hand_on: Receiver,
    screen: ScreenRow,
    frames: FinishedFrames,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AfterRecord {
    Title(TitleRecord),
    State(StateRecord),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandoffVector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: StateRecord,
    work: CutEnd,
    handoff: HandoffRecord,
    #[serde(rename = "after")]
    _after: TitleAfter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandoffRecord {
    receiver: Receiver,
    #[serde(rename = "first_work")]
    _first_work: FirstWork,
    screen: ScreenRow,
    frames: FinishedFrames,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum FirstWork {
    ThisCut,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum TitlePlace {
    Loading,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleAfter {
    #[serde(rename = "owner")]
    _owner: Receiver,
    #[serde(rename = "place")]
    _place: TitlePlace,
    #[serde(rename = "screen")]
    _screen: ScreenRow,
    #[serde(rename = "frames")]
    _frames: FinishedFrames,
}

fn rules(record: &RulesRecord) -> Rules {
    Rules {
        fade_step: match record.fade_step {
            Some(step) => step,
            None => Rules::REFERENCE.fade_step,
        },
        hold: match record.hold {
            Some(hold) => hold,
            None => Rules::REFERENCE.hold,
        },
    }
}

fn state(record: &StateRecord, rules: Rules) -> PowerOnState {
    let found = match (&record.stage, record.hold_left) {
        (StageRecord::BeforeLogo, None) => Some(BEFORE_LOGO),
        (StageRecord::Brightening, None) => Some(BRIGHTENING),
        (StageRecord::Held, Some(left)) => {
            Some(rules.logo_hold_at(left).expect("an admitted hold"))
        }
        (StageRecord::Dimming, None) => Some(DIMMING),
        (StageRecord::SoundLoading, None) => Some(SOUND_LOADING),
        (StageRecord::Settling, None) => Some(SETTLING),
        _ => None,
    };
    assert_ne!(
        found, None,
        "hold_left is given with \"held\" and only then"
    );
    let position = found.expect("hold_left is given with held and only then");
    PowerOnState {
        position,
        screen: record.screen.light(),
        frames: record.frames,
    }
}

#[derive(Deserialize, Clone, Copy)]
struct ScreenRow {
    kind: ScreenRecord,
    level: Level,
}

impl ScreenRow {
    const fn light(self) -> ScreenLight {
        match self.kind {
            ScreenRecord::Blank => ScreenLight::Blank(self.level),
            ScreenRecord::Lit => ScreenLight::Lit(self.level),
        }
    }
}

fn check_outcome(actual: Outcome, wanted: &AfterRecord, rules: Rules, id: &str) {
    match wanted {
        AfterRecord::State(expected_state) => {
            let state = powered_on(actual);
            assert_ne!(state, None, "{id}: expected boot to continue");
            check_state(
                state.expect("expected boot to continue"),
                expected_state,
                rules,
                id,
            );
        }
        AfterRecord::Title(expected_title) => {
            let TitleRecord {
                hand_on: Receiver::Title,
                ..
            } = expected_title;
            assert_eq!(
                actual,
                Outcome::TitleBegins {
                    screen: expected_title.screen.light(),
                    frames: expected_title.frames,
                },
                "{id}: expected boot release with its light and frame count"
            );
        }
    }
}

fn check_state(actual: PowerOnState, wanted: &StateRecord, rules: Rules, id: &str) {
    let hold_left = rules.logo_hold_left(actual.position);
    assert_eq!(
        hold_left.map(|frames| frames.0),
        wanted.hold_left.map(|frames| frames.0),
        "{id}: hold left",
    );
    assert_eq!(
        stage_at(actual.position, hold_left),
        wanted.stage,
        "{id}: position"
    );
    assert_eq!(actual.screen, wanted.screen.light(), "{id}: light");
    assert_eq!(actual.frames, wanted.frames, "{id}: frame count");
}

fn stage_at(position: Cursor, hold_left: Option<LogoHoldFrames>) -> StageRecord {
    let found = match position {
        BEFORE_LOGO => Some(StageRecord::BeforeLogo),
        BRIGHTENING => Some(StageRecord::Brightening),
        DIMMING => Some(StageRecord::Dimming),
        SOUND_LOADING => Some(StageRecord::SoundLoading),
        SETTLING => Some(StageRecord::Settling),
        _ if hold_left.is_some() => Some(StageRecord::Held),
        _ => None,
    };
    assert_ne!(found, None, "unrecognized boot position {position:?}");
    found.expect("unrecognized boot position")
}

fn frame(work: CutEnd, upload: Option<DriverUpload>) -> PowerOnFrame {
    PowerOnFrame {
        work,
        upload: upload.unwrap_or(DriverUpload::Continuing),
    }
}

fn vectors() -> VectorFile {
    vector_file::load("screens-boot").expect("the vector file reads")
}

const fn powered_on(outcome: Outcome) -> Option<PowerOnState> {
    match outcome {
        Outcome::PowerOn(state) => Some(state),
        Outcome::TitleBegins { .. } => None,
    }
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::for_each_case(vectors().vector, check_vector)
        .expect("the vector suite contains cases");
}

fn check_vector(vector: Vector) {
    let rules = rules(&vector.rules);
    let start = state(&vector.before, rules);
    let steps = Vec::from_iter(vector.steps);
    let id = &vector.id;
    if let Some((last, leading)) = steps.split_last() {
        let restored = leading
            .iter()
            .fold(start, |state, next| continued(rules, state, next, id));
        let actual = step(rules, restored, frame(last.work, last.upload));
        check_outcome(actual, &last.after, rules, id);
    }
}

fn continued(
    rules: Rules,
    restored: PowerOnState,
    opportunity: &Opportunity,
    id: &str,
) -> PowerOnState {
    let actual = step(rules, restored, frame(opportunity.work, opportunity.upload));
    check_outcome(actual, &opportunity.after, rules, id);
    let powered = powered_on(actual);
    assert_ne!(
        powered, None,
        "{id}: the series continues after leaving boot"
    );
    let state = powered.expect("the series continues after leaving boot");
    let checkpoint = toml::to_string(&state).unwrap();
    toml::from_str(&checkpoint).unwrap()
}

#[test]
fn handoff_carries_the_power_on_values() {
    for record in vectors().handoff {
        let HandoffRecord {
            receiver: Receiver::Title,
            ..
        } = record.handoff;
        assert_eq!(record.work, CutEnd::Finished, "{}", record.id);
        let rules = Rules::REFERENCE;
        let outcome = step(
            rules,
            state(&record.before, rules),
            frame(record.work, None),
        );
        assert_eq!(
            outcome,
            Outcome::TitleBegins {
                screen: record.handoff.screen.light(),
                frames: record.handoff.frames,
            },
            "{} does not hand on to the title",
            record.id
        );
    }
}

#[test]
fn restored_settling_carries_light_and_count_without_counting_release() {
    let state = PowerOnState {
        position: SETTLING,
        screen: ScreenLight::FULL,
        frames: FinishedFrames(u16::MAX),
    };
    assert_eq!(
        step(
            Rules::REFERENCE,
            state,
            PowerOnFrame::without_upload_end(CutEnd::Finished)
        ),
        Outcome::TitleBegins {
            screen: state.screen,
            frames: state.frames
        },
    );
}

#[test]
fn power_on_begins_before_the_logo() {
    assert_eq!(
        PowerOnState::AT_POWER_ON,
        PowerOnState {
            position: BEFORE_LOGO,
            screen: ScreenLight::Blank(Level::FULL),
            frames: FinishedFrames::ZERO,
        }
    );
}

#[test]
fn checkpoint_admits_each_boot_place_and_the_configured_hold_range() {
    let refused_places: Vec<Cursor> = [BEFORE_LOGO, BRIGHTENING, DIMMING, SOUND_LOADING, SETTLING]
        .into_iter()
        .filter(|&position| !Rules::REFERENCE.can_admit_position(position))
        .collect();
    assert_eq!(refused_places, []);
    let LogoHoldFrames(reference_hold) = Rules::REFERENCE.hold;
    for count in [0, 1, reference_hold, u16::MAX] {
        let rules = Rules {
            hold: LogoHoldFrames(count),
            ..Rules::REFERENCE
        };
        let refused_holds: Vec<Cursor> = [0, count.saturating_sub(1), count]
            .into_iter()
            .map(|frames| rules.logo_hold_at(LogoHoldFrames(frames)).unwrap())
            .filter(|&position| !rules.can_admit_position(position))
            .collect();
        assert_eq!(refused_holds, [], "hold {count}");
    }
}

#[test]
fn checkpoint_rejects_unrelated_rows_counters_and_malformed_holds() {
    let rules = Rules {
        hold: LogoHoldFrames(3),
        ..Rules::REFERENCE
    };
    let whole = rules.logo_hold_at(rules.hold).unwrap();
    let active = rules.logo_hold_at(LogoHoldFrames(0)).unwrap();
    let settling = StepIndex(5);
    assert_eq!(
        SETTLING.at,
        At::Before(settling),
        "settling is a pending row"
    );
    let brightening = StepIndex(1);
    assert_eq!(
        BRIGHTENING.at,
        At::Before(brightening),
        "brightening is a pending row"
    );
    let no_hold = Rules {
        hold: LogoHoldFrames(0),
        ..rules
    };
    let admitted: Vec<Cursor> = unrelated_positions(whole, active, settling, brightening)
        .into_iter()
        .filter(|&position| rules.can_admit_position(position))
        .chain(Some(active).filter(|&position| no_hold.can_admit_position(position)))
        .collect();
    assert_eq!(admitted, []);
}

fn unrelated_positions(
    whole: Cursor,
    active: Cursor,
    settling: StepIndex,
    brightening: StepIndex,
) -> [Cursor; 9] {
    let counter = Times::new(1);
    [
        Cursor {
            at: At::Before(settling.next()),
            ..SETTLING
        },
        Cursor {
            at: At::On(StepIndex(usize::MAX)),
            ..active
        },
        Cursor {
            at: At::On(brightening),
            ..BRIGHTENING
        },
        Cursor {
            counter,
            ..SETTLING
        },
        Cursor { counter, ..whole },
        Cursor { counter, ..active },
        Cursor {
            hold: Frames::of::<2>(),
            ..BRIGHTENING
        },
        Cursor {
            hold: Frames::of::<2>(),
            ..whole
        },
        Cursor {
            hold: Frames::of::<4>(),
            ..active
        },
    ]
}
