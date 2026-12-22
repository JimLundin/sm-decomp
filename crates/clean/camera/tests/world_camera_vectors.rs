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
    vector: vector_file::NonEmpty<Vector>,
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
    room: CameraRoom,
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
    extra: Option<Fixed>,
    ahead: Option<[u16; 2]>,
    push: Option<u16>,
    margin: Option<u16>,
}

impl AdjustedRules {
    fn rules(self) -> Rules {
        let mut rules = Rules::REFERENCE;
        if let Some(extra) = self.extra {
            rules.extra = extra;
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
#[serde(deny_unknown_fields)]
enum Operation {
    Follow {
        samus_y: Fixed,
        seen_y: Fixed,
        placed: Option<u16>,
    },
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
    screens: vector_file::NonEmpty<Vec<ScreenKind>>,
    #[serde(default)]
    below: Vec<ScreenKind>,
    heights: [u16; 2],
}

#[derive(Deserialize)]
#[serde(try_from = "RoomShape")]
struct CameraRoom {
    room: Room,
    screens: Vec<ScreenKind>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    camera: Pair<Fixed>,
    seen: Pair<Fixed>,
    #[serde(default)]
    vertical_fraction: u16,
    #[serde(default)]
    last: Option<Reading>,
}

impl State {
    fn camera(&self, lead: LeadSetting) -> Camera {
        Camera::restore(
            ViewPosition(self.camera),
            RememberedPosition(self.seen),
            VerticalFraction(self.vertical_fraction),
            lead,
        )
        .with_reading(self.last.unwrap_or_default())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SamusShape {
    position: Pair<Fixed>,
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
            position: self.position,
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

impl TryFrom<RoomShape> for CameraRoom {
    type Error = &'static str;

    fn try_from(shape: RoomShape) -> Result<Self, Self::Error> {
        let width = shape.screens.first().len();
        if shape.screens.iter().any(|row| row.len() != width) {
            return Err("room rows differ in width");
        }
        let size = Pair {
            x: width,
            y: shape.screens.len(),
        };
        let screens: Vec<_> = shape
            .screens
            .into_iter()
            .flatten()
            .chain(shape.below)
            .collect();
        let [while_not_rising, while_rising] = shape.heights;
        let heights = Heights {
            while_not_rising: num::Wrapping(while_not_rising),
            while_rising: num::Wrapping(while_rising),
        };
        let room =
            Room::new(screens.len(), size, heights).map_err(|_| "invalid room dimensions")?;
        Ok(Self { room, screens })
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
    let CameraRoom {
        room: interior,
        screens,
    } = room;
    let frame = Frame {
        samus: samus.samus(),
        room: &interior,
        screens: &screens,
        lead: LeadChanges {
            room_build: RoomBuild::Unchanged,
            boss_sets: lead_set,
        },
        time,
    };
    let before_camera = before.camera(lead);
    let got = before_camera.step(&rules.rules(), &frame);
    let lead_after = lead_set.unwrap_or(lead);
    let last_after = 'expected: {
        let Some(last) = after.last else {
            break 'expected samus.reading(before_camera.last_read());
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
    let after_camera = after.camera(lead_after);
    if got.position() != after_camera.position() {
        wrong.push(format!(
            "camera: expected {}, got {}",
            show(after_camera.position()),
            show(got.position())
        ));
    }
    if got.seen() != after_camera.seen() {
        wrong.push(format!(
            "seen: expected {}, got {}",
            show(after_camera.seen()),
            show(got.seen())
        ));
    }
    if got.vertical_fraction() != after_camera.vertical_fraction() {
        wrong.push(format!(
            "vertical_fraction: expected {:?}, got {:?}",
            after_camera.vertical_fraction(),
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
        y: match v.operation {
            Operation::Follow { seen_y, .. } => seen_y,
            Operation::Retain | Operation::Initialize => zero,
        },
    });
    let camera = Camera::restore(
        view,
        remembered,
        VerticalFraction(v.before),
        LeadSetting::Ahead,
    );
    let got = match v.operation {
        Operation::Follow {
            samus_y, placed, ..
        } => {
            let room = Room::new(
                1,
                Pair { x: 1, y: 1 },
                Heights {
                    while_not_rising: num::Wrapping(0),
                    while_rising: num::Wrapping(0),
                },
            )
            .unwrap();
            camera.step(
                &Rules::REFERENCE,
                &Frame {
                    samus: Samus {
                        position: Pair {
                            x: zero,
                            y: samus_y,
                        },
                        facing: Facing::Right,
                        motion: Motion::Runs(MotionOutputs {
                            placed: placed.map(PlacementY),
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
    let _ = vector_file::check_cases(
        results.map(|(id, result)| result.map_err(|error| format!("{id}: {error}"))),
    )
    .expect("every vector case passes");
}

const ONE: &str = r#"
[[vector]]
id = "one"
source = "constructed"
entries = ["Settling"]
room = { screens = [["Open"]], heights = [104, 150] }
before = { camera = { x = 0x0000_0000, y = 0x0000_0000 }, seen = { x = 0x0000_0000, y = 0x0000_0000 } }
samus = { position = { x = 0x0000_0000, y = 0x0000_0000 }, facing = "Right" }
after = { camera = { x = 0x0000_0000, y = 0x0000_0000 }, seen = { x = 0x0000_0000, y = 0x0000_0000 } }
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
        ("[[\"Open\"]]", "[[\"X\"]]"),
        ("[[\"Open\"]]", "[[\"Open\"], []]"),
        ("[[\"Open\"]]", "[]"),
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
        ("0x0000_0000", "\"0000.0000\""),
        ("0x0000_0000", "0x1_0000_0000"),
        (
            "source",
            "rules = { extra = 0x0001_0000, unknown = 1 }\nsource",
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
