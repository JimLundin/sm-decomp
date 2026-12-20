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
    vector: Vec<Vector>,
    handoff: Vec<HandoffVector>,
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
    finished: Option<Finish>,
    upload_ended: Option<Upload>,
    after: Option<AfterRecord>,
    #[serde(default)]
    steps: Vec<Opportunity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    finished: Finish,
    #[serde(default)]
    upload_ended: Upload,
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
    screen: (ScreenRecord, Level),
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
    screen: (ScreenRecord, Level),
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
    finished: Finish,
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
    screen: (ScreenRecord, Level),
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
    _screen: (ScreenRecord, Level),
    #[serde(rename = "frames")]
    _frames: FinishedFrames,
}

fn rules(record: &RulesRecord) -> Rules {
    Rules {
        fade_step: record.fade_step.unwrap_or(Rules::REFERENCE.fade_step),
        hold: record.hold.unwrap_or(Rules::REFERENCE.hold),
    }
}

fn state(record: &StateRecord, rules: Rules) -> PowerOnState {
    let position = match (&record.stage, record.hold_left) {
        (StageRecord::BeforeLogo, None) => BEFORE_LOGO,
        (StageRecord::Brightening, None) => BRIGHTENING,
        (StageRecord::Held, Some(left)) => rules.logo_hold_at(left).expect("an admitted hold"),
        (StageRecord::Dimming, None) => DIMMING,
        (StageRecord::SoundLoading, None) => SOUND_LOADING,
        (StageRecord::Settling, None) => SETTLING,
        _ => panic!("hold_left is given with \"held\" and only then"),
    };
    PowerOnState {
        position,
        screen: screen(record.screen),
        frames: record.frames,
    }
}

const fn screen((kind, level): (ScreenRecord, Level)) -> ScreenLight {
    match kind {
        ScreenRecord::Blank => ScreenLight::Blank(level),
        ScreenRecord::Lit => ScreenLight::Lit(level),
    }
}

fn check_outcome(actual: Outcome, wanted: &AfterRecord, rules: Rules, id: &str) {
    match (actual, wanted) {
        (Outcome::PowerOn(state), AfterRecord::State(wanted)) => {
            check_state(state, wanted, rules, id);
        }
        (
            Outcome::TitleBegins {
                screen: light,
                frames,
            },
            AfterRecord::Title(wanted),
        ) => {
            let TitleRecord {
                hand_on: Receiver::Title,
                ..
            } = wanted;
            assert_eq!(light, screen(wanted.screen), "{id}: light at release");
            assert_eq!(frames, wanted.frames, "{id}: frame count at release");
        }
        (Outcome::PowerOn(_), AfterRecord::Title(_)) => panic!("{id}: expected boot release"),
        (Outcome::TitleBegins { .. }, AfterRecord::State(_)) => {
            panic!("{id}: expected boot to continue")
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
    assert_eq!(actual.screen, screen(wanted.screen), "{id}: light");
    assert_eq!(actual.frames, wanted.frames, "{id}: frame count");
}

fn stage_at(position: Cursor, hold_left: Option<LogoHoldFrames>) -> StageRecord {
    match position {
        BEFORE_LOGO => StageRecord::BeforeLogo,
        BRIGHTENING => StageRecord::Brightening,
        DIMMING => StageRecord::Dimming,
        SOUND_LOADING => StageRecord::SoundLoading,
        SETTLING => StageRecord::Settling,
        _ if hold_left.is_some() => StageRecord::Held,
        _ => panic!("unrecognized boot position {position:?}"),
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
struct Finish(CutEnd);

impl From<bool> for Finish {
    fn from(finished: bool) -> Self {
        Self(if finished {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
struct Upload(DriverUpload);

impl From<bool> for Upload {
    fn from(ended: bool) -> Self {
        Self(if ended {
            DriverUpload::Ended
        } else {
            DriverUpload::Continuing
        })
    }
}

impl Default for Upload {
    fn default() -> Self {
        Self(DriverUpload::Continuing)
    }
}

const fn frame(Finish(work): Finish, Upload(upload): Upload) -> PowerOnFrame {
    PowerOnFrame { work, upload }
}

fn vectors() -> VectorFile {
    vector_file::load("screens-boot").expect("the vector file reads")
}

#[test]
fn every_vector_passes() {
    vector_file::for_each_case(vectors().vector, |vector| {
        let rules = rules(&vector.rules);
        let restored = state(&vector.before, rules);
        if let (Some(finished), Some(after), []) = (
            vector.finished,
            vector.after.as_ref(),
            vector.steps.as_slice(),
        ) {
            let actual = step(
                rules,
                restored,
                frame(finished, vector.upload_ended.unwrap_or_default()),
            );
            check_outcome(actual, after, rules, &vector.id);
            return;
        }
        assert!(
            vector.finished.is_none() && vector.upload_ended.is_none() && vector.after.is_none(),
            "{}: a series keeps each opportunity under steps",
            vector.id
        );
        assert!(!vector.steps.is_empty(), "{}", vector.id);
        check_series(&vector.id, rules, restored, vector.steps);
    });
}

fn check_series(id: &str, rules: Rules, mut restored: PowerOnState, steps: Vec<Opportunity>) {
    for opportunity in steps {
        let actual = step(
            rules,
            restored,
            frame(opportunity.finished, opportunity.upload_ended),
        );
        check_outcome(actual, &opportunity.after, rules, id);
        let Outcome::PowerOn(state) = actual else {
            panic!("the vector must stay in boot");
        };
        let checkpoint = toml::to_string(&state).unwrap();
        restored = toml::from_str(&checkpoint).unwrap();
    }
}

#[test]
fn handoff_carries_the_power_on_values() {
    vector_file::for_each_case(vectors().handoff, |record| {
        let HandoffRecord {
            receiver: Receiver::Title,
            ..
        } = record.handoff;
        assert_eq!(record.finished.0, CutEnd::Finished, "{}", record.id);
        let rules = Rules::REFERENCE;
        let outcome = step(
            rules,
            state(&record.before, rules),
            frame(record.finished, Upload::default()),
        );
        let Outcome::TitleBegins {
            screen: light,
            frames,
        } = outcome
        else {
            panic!("{} does not hand on to the title", record.id);
        };
        assert_eq!(light, screen(record.handoff.screen), "{}", record.id);
        assert_eq!(frames, record.handoff.frames, "{}", record.id);
    });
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
    for position in [BEFORE_LOGO, BRIGHTENING, DIMMING, SOUND_LOADING, SETTLING] {
        assert!(Rules::REFERENCE.admits_position(position));
    }
    for count in [0, 1, Rules::REFERENCE.hold.0, u16::MAX] {
        let rules = Rules {
            hold: LogoHoldFrames(count),
            ..Rules::REFERENCE
        };
        for frames in [0, count.saturating_sub(1), count] {
            let position = rules.logo_hold_at(LogoHoldFrames(frames)).unwrap();
            assert!(rules.admits_position(position));
        }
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
    let At::Before(settling) = SETTLING.at else {
        panic!("settling is a pending row");
    };
    let At::Before(brightening) = BRIGHTENING.at else {
        panic!("brightening is a pending row");
    };
    let counter = Times::new(1);
    for position in [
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
    ] {
        assert!(!rules.admits_position(position), "{position:?}");
    }
    let no_hold = Rules {
        hold: LogoHoldFrames(0),
        ..rules
    };
    assert!(!no_hold.admits_position(active));
}
