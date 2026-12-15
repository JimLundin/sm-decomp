#![cfg(test)]

use core::num;

use camera::{
    Ascent, Camera, CameraTime, Frame, Heights, LeadChanges, LeadSetting, Leads, Motion,
    MotionOutputs, Reading, RememberedPosition, Room, RoomBuild, RoomError, Rules, Samus, Travel,
    TurnsRound, ViewPosition,
};
use camera::{PlacementY, VerticalFraction};
use serde::Deserialize;
use types::{Facing, Fixed, Pair, Parts, ScreenKind, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    #[serde(default)]
    distance_vector: Vec<DistanceVector>,
    #[serde(default)]
    lead_vector: Vec<LeadVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    room: RoomShape,
    #[serde(default)]
    lead: LeadSetting,
    #[serde(default)]
    lead_set: Option<LeadSetting>,
    #[serde(default)]
    time_stopped: CameraTime,
    before: State,
    samus: SamusShape,
    after: State,
    #[serde(default)]
    rules: AdjustedRules,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct AdjustedRules {
    extra: Option<Ps>,
    ahead: Option<[u16; 2]>,
    push: Option<u16>,
    margin: Option<u16>,
}

impl AdjustedRules {
    fn rules(self) -> Rules {
        let mut rules = Rules::REFERENCE;
        if let Some(extra) = self.extra {
            rules.extra = extra.0;
        }
        if let Some([right, left]) = self.ahead {
            rules.ahead = Leads {
                right: num::Wrapping(right),
                left: num::Wrapping(left),
            };
        }
        if let Some(push) = self.push {
            rules.push = num::Wrapping(push);
        }
        if let Some(margin) = self.margin {
            rules.margin = num::Wrapping(margin);
        }
        rules
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DistanceVector {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    row: Option<String>,
    frame: Option<u32>,
    operation: Operation,
    before: u16,
    after: u16,
    samus_y: Option<Ps>,
    seen_y: Option<Ps>,
    placed: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeadVector {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: LeadSetting,
    #[serde(default)]
    room_built: RoomBuild,
    #[serde(default)]
    lead_set: Option<LeadSetting>,
    after: LeadSetting,
}

#[derive(Deserialize)]
enum Operation {
    Follow,
    Retain,
    Initialize,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomShape {
    screens: Vec<Screens>,
    #[serde(default)]
    below: Option<Screens>,
    heights: [u16; 2],
}

#[derive(Deserialize)]
#[serde(try_from = "String")]
struct Screens(Vec<ScreenKind>);

impl TryFrom<String> for Screens {
    type Error = String;

    fn try_from(screens: String) -> Result<Self, String> {
        screens
            .chars()
            .map(|c| match c {
                'C' => Ok(ScreenKind::Closed),
                'O' => Ok(ScreenKind::Open),
                'S' => Ok(ScreenKind::Short),
                other => Err(format!("unknown screen {other}")),
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    camera: [Ps; 2],
    seen: [Ps; 2],
    #[serde(default)]
    vertical_fraction: u16,
    #[serde(default)]
    last: Option<Last>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Last {
    backwards: Travel,
    rising: Ascent,
}

impl From<Last> for Reading {
    fn from(last: Last) -> Self {
        Self {
            travel: last.backwards,
            ascent: last.rising,
        }
    }
}

impl State {
    fn camera(&self, lead: LeadSetting) -> Camera {
        Camera::restore(
            ViewPosition(pair(self.camera)),
            RememberedPosition(pair(self.seen)),
            VerticalFraction(self.vertical_fraction),
            lead,
        )
        .with_reading(self.last.map(Reading::from).unwrap_or_default())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SamusShape {
    position: [Ps; 2],
    facing: Facing,
    #[serde(default)]
    skid: Travel,
    #[serde(default)]
    moonwalk: Travel,
    #[serde(default)]
    push: Travel,
    #[serde(default)]
    leap: Travel,
    #[serde(default)]
    held: MotionGate,
    #[serde(default)]
    rising: Ascent,
    #[serde(default)]
    placed: Option<u16>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "bool")]
enum MotionGate {
    #[default]
    Running,
    Held,
}

impl From<bool> for MotionGate {
    fn from(held: bool) -> Self {
        if held { Self::Held } else { Self::Running }
    }
}

impl SamusShape {
    fn samus(&self) -> Samus {
        let outputs = MotionOutputs {
            placed: self.placed.map(PlacementY),
            turns: TurnsRound {
                skid: self.skid,
                moonwalk: self.moonwalk,
                push: self.push,
            },
            leap: self.leap,
            ascent: self.rising,
        };
        Samus {
            position: pair(self.position),
            facing: self.facing,
            motion: if self.held == MotionGate::Held {
                Motion::Held
            } else {
                Motion::Runs(outputs)
            },
        }
    }

    fn reading(&self, before: Reading) -> Reading {
        if self.held == MotionGate::Held {
            return before;
        }
        let turned = bool::from(self.skid) || bool::from(self.moonwalk) || bool::from(self.push);
        let backwards = if self.leap == Travel::Backwards {
            !turned
        } else {
            turned
        };
        Reading {
            travel: Travel::from(backwards),
            ascent: self.rising,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "String")]
struct Ps(Fixed);

impl TryFrom<String> for Ps {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        let four_hex_digits = |p: &str| p.len() == 4 && p.chars().all(|c| c.is_ascii_hexdigit());
        let part = |p: &str| u16::from_str_radix(p, 16).ok();
        s.split_once('.')
            .filter(|&(p, sub)| four_hex_digits(p) && four_hex_digits(sub))
            .and_then(|(p, sub)| Some(fixed(num::Wrapping(part(p)?), part(sub)?)))
            .map(Self)
            .ok_or_else(|| format!("not a P.S quantity: {s}"))
    }
}

const fn pair([x, y]: [Ps; 2]) -> Pair<Fixed> {
    Pair { x: x.0, y: y.0 }
}

impl RoomShape {
    fn room(self) -> Room {
        let width = match self.screens.as_slice() {
            [first, ..] => first.0.len(),
            [] => 0,
        };
        assert!(
            self.screens.iter().all(|row| row.0.len() == width),
            "rows of one width"
        );
        let size = Pair {
            x: width,
            y: self.screens.len(),
        };
        let below = self.below.map(|b| b.0).unwrap_or_default();
        let run = self.screens.into_iter().flat_map(|row| row.0).chain(below);
        let [while_not_rising, while_rising] = self.heights;
        let heights = Heights {
            while_not_rising: num::Wrapping(while_not_rising),
            while_rising: num::Wrapping(while_rising),
        };
        Room::new(run.collect(), size, heights).expect("a valid room")
    }
}

fn vectors() -> VectorFile {
    match toml::from_str::<VectorFile>(&vector_file::read("world-camera").unwrap()) {
        Ok(file) => file,
        Err(e) => panic!("the vector file doesn't read: {e}"),
    }
}

fn show(p: Pair<Fixed>) -> String {
    let part = |v: Fixed| format!("{:04X}.{:04X}", v.pixel().0, v.sub());
    format!("[{}, {}]", part(p.x), part(p.y))
}

fn run(v: Vector) -> (String, Result<(), String>) {
    let Vector {
        id,
        source,
        _entries: _,
        room,
        lead,
        lead_set,
        time_stopped,
        before,
        samus,
        after,
        rules,
    } = v;
    assert!(
        matches!(source, Source::Constructed),
        "full frames are constructed"
    );
    let room = room.room();
    let frame = Frame {
        samus: samus.samus(),
        room: &room,
        lead: LeadChanges {
            room_build: RoomBuild::Unchanged,
            boss_sets: lead_set,
        },
        time: time_stopped,
    };
    let before = before.camera(lead);
    let got = before.step(&rules.rules(), &frame);
    let lead_after = lead_set.unwrap_or(lead);
    let last_after = 'expected: {
        let Some(last) = after.last else {
            break 'expected samus.reading(before.last_read());
        };
        Reading::from(last)
    };
    let mut wrong = Vec::new();
    if got.lead() != lead_after {
        wrong.push(format!(
            "lead: expected {lead_after:?}, got {:?}",
            got.lead()
        ));
    }
    if got.last_read() != last_after {
        wrong.push(format!(
            "last: expected {last_after:?}, got {:?}",
            got.last_read()
        ));
    }
    let after = after.camera(lead_after);
    if got.position() != after.position() {
        wrong.push(format!(
            "camera: expected {}, got {}",
            show(after.position()),
            show(got.position())
        ));
    }
    if got.seen() != after.seen() {
        wrong.push(format!(
            "seen: expected {}, got {}",
            show(after.seen()),
            show(got.seen())
        ));
    }
    if got.vertical_fraction() != after.vertical_fraction() {
        wrong.push(format!(
            "vertical_fraction: expected {:?}, got {:?}",
            after.vertical_fraction(),
            got.vertical_fraction()
        ));
    }
    let result = if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    };
    (id, result)
}

fn run_distance(v: DistanceVector) -> (String, Result<(), String>) {
    match v.source {
        Source::Recorded => {
            assert!(
                v.row.is_some() && v.frame.is_some(),
                "recorded observation identified"
            );
        }
        Source::Constructed => {
            assert!(v.row.is_none() && v.frame.is_none(), "constructed receipt");
        }
    }
    let zero = fixed(num::Wrapping(0), 0);
    let view = ViewPosition(Pair { x: zero, y: zero });
    let remembered = RememberedPosition(Pair {
        x: zero,
        y: v.seen_y.unwrap_or(Ps(zero)).0,
    });
    let camera = Camera::restore(
        view,
        remembered,
        VerticalFraction(v.before),
        LeadSetting::Ahead,
    );
    let got = match v.operation {
        Operation::Follow => {
            let room = Room::new(
                Vec::from([ScreenKind::Open]),
                Pair { x: 1, y: 1 },
                Heights {
                    while_not_rising: num::Wrapping(0),
                    while_rising: num::Wrapping(0),
                },
            )
            .unwrap();
            assert!(v.seen_y.is_some(), "following needs remembered y");
            camera.step(
                &Rules::REFERENCE,
                &Frame {
                    samus: Samus {
                        position: Pair {
                            x: zero,
                            y: v.samus_y.unwrap().0,
                        },
                        facing: Facing::Right,
                        motion: Motion::Runs(MotionOutputs {
                            placed: v.placed.map(PlacementY),
                            turns: TurnsRound::default(),
                            leap: Travel::WithFacing,
                            ascent: Ascent::NotRising,
                        }),
                    },
                    room: &room,
                    lead: LeadChanges::NONE,
                    time: CameraTime::Running,
                },
            )
        }
        Operation::Retain => camera.with_view(view).with_remembered(remembered),
        Operation::Initialize => Camera::initialise(view, remembered),
    };
    let actual = got.vertical_fraction().0;
    let result = if actual == v.after {
        Ok(())
    } else {
        Err(format!(
            "vertical_fraction: expected {}, got {actual}",
            v.after
        ))
    };
    (v.id, result)
}

fn run_lead(v: LeadVector) -> (String, Result<(), String>) {
    assert!(
        matches!(v.source, Source::Constructed),
        "lead cases are constructed"
    );
    let zero = fixed(num::Wrapping(0), 0);
    let origin = Pair { x: zero, y: zero };
    let camera = Camera::restore(
        ViewPosition(origin),
        RememberedPosition(origin),
        VerticalFraction::ZERO,
        v.before,
    );
    let got = camera
        .change_lead(LeadChanges {
            room_build: v.room_built,
            boss_sets: v.lead_set,
        })
        .lead();
    let expected = v.after;
    let result = if got == expected {
        Ok(())
    } else {
        Err(format!("lead: expected {expected:?}, got {got:?}"))
    };
    (v.id, result)
}

#[test]
fn every_vector_passes() {
    let file = vectors();
    let results: Vec<_> = file
        .vector
        .into_iter()
        .map(run)
        .chain(file.distance_vector.into_iter().map(run_distance))
        .chain(file.lead_vector.into_iter().map(run_lead))
        .collect();
    assert!(!results.is_empty(), "the file holds vectors");
    let failures: Vec<String> = results
        .iter()
        .filter_map(|(id, r)| r.as_ref().err().map(|e| format!("{id}: {e}")))
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} vectors fail:\n{}",
        failures.len(),
        results.len(),
        failures.join("\n")
    );
}

const ONE: &str = r#"
[[vector]]
id = "one"
source = "constructed"
entries = ["Settling"]
room = { screens = ["O"], heights = [104, 150] }
before = { camera = ["0000.0000", "0000.0000"], seen = ["0000.0000", "0000.0000"] }
samus = { position = ["0000.0000", "0000.0000"], facing = "Right" }
after = { camera = ["0000.0000", "0000.0000"], seen = ["0000.0000", "0000.0000"] }
"#;

#[test]
fn a_key_or_a_name_the_shape_doesnt_know_fails_the_read() {
    let reads = |text: &str| toml::from_str::<VectorFile>(text).is_ok();
    assert!(reads(ONE), "the vector reads as it stands");
    let changes = [
        ("[[vector]]", "extra = 1\n[[vector]]"),
        ("id = \"one\"", "id = \"one\"\nextra = 1"),
        ("heights = [104, 150]", "heights = [104, 150], extra = 1"),
        ("before = { camera", "before = { extra = 1, camera"),
        ("facing = \"Right\"", "facing = \"Right\", extra = 1"),
        ("after = { camera", "after = { extra = 1, camera"),
        ("\"constructed\"", "\"unknown\""),
        ("[\"O\"]", "[\"X\"]"),
        ("\"Right\"", "\"Up\""),
        ("facing = \"Right\"", "facing = \"Right\", backwards = true"),
        ("facing = \"Right\"", "facing = \"Right\", skid = \"yes\""),
        (
            "after = { camera",
            "after = { last = { backwards = true }, camera",
        ),
        ("source", "lead_set = \"Far\"\nsource"),
        ("source", "lead = \"Far\"\nsource"),
        ("\"0000.0000\"", "\"0.0\""),
        (
            "source",
            "rules = { extra = \"0001.0000\", unknown = 1 }\nsource",
        ),
        ("source", "rules = { extra = \"0.0\" }\nsource"),
        ("facing = \"Right\"", "facing = \"Right\", placed = 65536"),
        (
            "facing = \"Right\"",
            "facing = \"Right\", placed = \"0001.8000\"",
        ),
    ];
    for (from, to) in changes {
        assert!(!reads(&ONE.replacen(from, to, 1)), "{to} reads");
    }
}

#[test]
fn a_room_is_built_only_from_a_run_that_holds_it() {
    use types::ScreenKind::Open;
    let heights = Heights {
        while_not_rising: num::Wrapping(112),
        while_rising: num::Wrapping(160),
    };
    let build =
        |run: Vec<ScreenKind>, x: usize, y: usize| Room::new(run, Pair { x, y }, heights).err();
    assert_eq!(build(vec![Open], 0, 1), Some(RoomError::NoScreens));
    assert_eq!(build(vec![Open], 1, 0), Some(RoomError::NoScreens));
    assert_eq!(build(vec![Open; 3], 2, 2), Some(RoomError::MissingScreens));
    assert_eq!(build(vec![Open; 257], 257, 1), Some(RoomError::TooLarge));
    assert_eq!(build(vec![Open; 257], 1, 257), Some(RoomError::TooLarge));
    assert_eq!(build(vec![Open; 257], 256, 1), None);
}
