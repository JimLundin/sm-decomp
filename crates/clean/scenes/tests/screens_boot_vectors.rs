#![cfg(test)]

use scenes::boot::{
    CutEnd, DriverUpload, FinishedFrames, Level, Levels, LogoHoldFrames, Outcome, PowerOnFrame,
    PowerOnStage, PowerOnState, Rules, ScreenLight, step,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "kebab-case")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(default)]
    rules: RulesRecord,
    before: StateRecord,
    finished: bool,
    #[serde(default)]
    upload_ended: bool,
    after: AfterRecord,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RulesRecord {
    fade_step: Option<u8>,
    hold: Option<u16>,
}

#[derive(Deserialize, Clone, Copy)]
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
    hold_left: Option<u16>,
    screen: (ScreenRecord, u8),
    frames: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleRecord {
    unsupported: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AfterRecord {
    Title(TitleRecord),
    State(StateRecord),
}

fn rules(record: &RulesRecord) -> Rules {
    let mut rules = Rules::REFERENCE;
    if let Some(levels) = record.fade_step {
        rules.fade_step = Levels::new(levels).expect("a fade step of 1 to 15");
    }
    if let Some(hold) = record.hold {
        rules.hold = LogoHoldFrames(hold);
    }
    rules
}

fn state(record: &StateRecord) -> PowerOnState {
    let stage = match (record.stage, record.hold_left) {
        (StageRecord::BeforeLogo, None) => PowerOnStage::BeforeLogo,
        (StageRecord::Brightening, None) => PowerOnStage::Brightening,
        (StageRecord::Held, Some(left)) => PowerOnStage::Held(LogoHoldFrames(left)),
        (StageRecord::Dimming, None) => PowerOnStage::Dimming,
        (StageRecord::SoundLoading, None) => PowerOnStage::SoundLoading,
        (StageRecord::Settling, None) => PowerOnStage::Settling,
        _ => panic!("hold_left is given with \"held\" and only then"),
    };
    let level = Level::new(record.screen.1).expect("a level of 0 to 15");
    let screen = match record.screen.0 {
        ScreenRecord::Blank => ScreenLight::Blank(level),
        ScreenRecord::Lit => ScreenLight::Lit(level),
    };
    PowerOnState {
        stage,
        screen,
        frames: FinishedFrames(record.frames),
    }
}

fn expected(record: &AfterRecord) -> Outcome {
    match record {
        AfterRecord::Title(TitleRecord { unsupported: true }) => Outcome::TitleBegins,
        AfterRecord::Title(TitleRecord { unsupported: false }) => panic!("unsupported = false"),
        AfterRecord::State(after) => Outcome::PowerOn(state(after)),
    }
}

fn frame_end(vector: &Vector) -> PowerOnFrame {
    PowerOnFrame {
        work: if vector.finished {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        },
        upload: if vector.upload_ended {
            DriverUpload::Ended
        } else {
            DriverUpload::Continuing
        },
    }
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-boot").unwrap())
        .expect("the vector file reads")
        .vector
}

#[test]
fn every_vector_passes() {
    let failures: Vec<String> = vectors()
        .iter()
        .filter_map(|vector| {
            let actual = step(
                rules(&vector.rules),
                state(&vector.before),
                frame_end(vector),
            );
            let wanted = expected(&vector.after);
            if actual == wanted {
                return None;
            }
            Some(format!(
                "{} ({:?}): expected {wanted:?}, got {actual:?}",
                vector.id, vector.source
            ))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn power_on_begins_before_the_logo() {
    assert_eq!(
        PowerOnState::AT_POWER_ON,
        PowerOnState {
            stage: PowerOnStage::BeforeLogo,
            screen: ScreenLight::Blank(Level::FULL),
            frames: FinishedFrames::ZERO,
        }
    );
}
