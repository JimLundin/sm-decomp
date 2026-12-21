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
    time: CameraTime,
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
    room_build: RoomBuild,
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
    last: Option<Reading>,
}

impl State {
    fn camera(&self, lead: LeadSetting) -> Camera {
        Camera::restore(
            ViewPosition(pair(self.camera)),
            RememberedPosition(pair(self.seen)),
            VerticalFraction(self.vertical_fraction),
            lead,
        )
        .with_reading(self.last.unwrap_or_default())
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
    motion: MotionGate,
    #[serde(default)]
    ascent: Ascent,
    #[serde(default)]
    placed: Option<u16>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Deserialize)]
enum MotionGate {
    #[default]
    Runs,
    Held,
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
            ascent: self.ascent,
        };
        Samus {
            position: pair(self.position),
            facing: self.facing,
            motion: if self.motion == MotionGate::Held {
                Motion::Held
            } else {
                Motion::Runs(outputs)
            },
        }
    }

    fn reading(&self, before: Reading) -> Reading {
        if self.motion == MotionGate::Held {
            return before;
        }
        let turned = [self.skid, self.moonwalk, self.push].contains(&Travel::Backwards);
        let backwards = if self.leap == Travel::Backwards {
            !turned
        } else {
            turned
        };
        Reading {
            travel: if backwards {
                Travel::Backwards
            } else {
                Travel::WithFacing
            },
            ascent: self.ascent,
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
    fn room(self) -> (Room, Vec<ScreenKind>) {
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
        let screens: Vec<_> = self
            .screens
            .into_iter()
            .flat_map(|row| row.0)
            .chain(below)
            .collect();
        let [while_not_rising, while_rising] = self.heights;
        let heights = Heights {
            while_not_rising: num::Wrapping(while_not_rising),
            while_rising: num::Wrapping(while_rising),
        };
        (
            Room::new(screens.len(), size, heights).expect("a valid room"),
            screens,
        )
    }
}

fn vectors() -> VectorFile {
    vector_file::load("world-camera").expect("the vector file reads")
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
        time,
        before,
        samus,
        after,
        rules,
    } = v;
    assert!(
        matches!(source, Source::Constructed),
        "{id}: full frames are constructed"
    );
    let (room, screens) = room.room();
    let frame = Frame {
        samus: samus.samus(),
        room: &room,
        screens: &screens,
        lead: LeadChanges {
            room_build: RoomBuild::Unchanged,
            boss_sets: lead_set,
        },
        time,
    };
    let before = before.camera(lead);
    let got = before.step(&rules.rules(), &frame);
    let lead_after = lead_set.unwrap_or(lead);
    let last_after = 'expected: {
        let Some(last) = after.last else {
            break 'expected samus.reading(before.last_read());
        };
        last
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
                "{}: recorded observation identified",
                v.id
            );
        }
        Source::Constructed => {
            assert!(
                v.row.is_none() && v.frame.is_none(),
                "{}: constructed receipt",
                v.id
            );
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
                1,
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
                    screens: &[ScreenKind::Open],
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
        "{}: lead cases are constructed",
        v.id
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
            room_build: v.room_build,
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
    let results = file
        .vector
        .into_iter()
        .map(run)
        .chain(file.distance_vector.into_iter().map(run_distance))
        .chain(file.lead_vector.into_iter().map(run_lead));
    vector_file::check_cases(
        results.map(|(id, result)| result.map_err(|error| format!("{id}: {error}"))),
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
        (
            "facing = \"Right\"",
            "facing = \"Right\", backwards = \"Backwards\"",
        ),
        (
            "facing = \"Right\"",
            "facing = \"Right\", skid = [\"Backwards\"]",
        ),
        ("facing = \"Right\"", "facing = \"Right\", skid = \"yes\""),
        (
            "after = { camera",
            "after = { last = { travel = \"Backwards\" }, camera",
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
    let heights = Heights {
        while_not_rising: num::Wrapping(112),
        while_rising: num::Wrapping(160),
    };
    let build = |count, x, y| Room::new(count, Pair { x, y }, heights).err();
    assert_eq!(build(1, 0, 1), Some(RoomError::NoScreens));
    assert_eq!(build(1, 1, 0), Some(RoomError::NoScreens));
    assert_eq!(build(3, 2, 2), Some(RoomError::MissingScreens));
    assert_eq!(build(257, 257, 1), Some(RoomError::TooLarge));
    assert_eq!(build(257, 1, 257), Some(RoomError::TooLarge));
    assert_eq!(build(257, 256, 1), None);
}
