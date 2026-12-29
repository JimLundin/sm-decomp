#![cfg(test)]

use core::num;

use camera::{
    Ascent, Camera, CameraTime, Frame, Heights, LeadChanges, LeadSetting, Leads, Motion,
    MotionOutputs, Reading, RememberedPosition, Room, RoomBuild, RoomError, Rules, Samus, Travel,
    TurnsRound, ViewPosition,
};
use camera::{PlacementY, VerticalFraction};
use serde::Deserialize;
use types::{Facing, Fixed, Pair, Parts, Px, ScreenKind, fixed};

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
    lead: LeadSetting,
    lead_set: Option<LeadSetting>,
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
    ahead: Option<Leads>,
    push: Option<Px>,
    margin: Option<Px>,
}

impl AdjustedRules {
    fn rules(self) -> Rules {
        let reference = Rules::REFERENCE;
        Rules {
            extra: match self.extra {
                Some(extra) => extra,
                None => reference.extra,
            },
            ahead: match self.ahead {
                Some(ahead) => ahead,
                None => reference.ahead,
            },
            push: match self.push {
                Some(push) => push,
                None => reference.push,
            },
            margin: match self.margin {
                Some(margin) => margin,
                None => reference.margin,
            },
            ..reference
        }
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
    room_build: RoomBuild,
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

#[derive(Debug, PartialEq, Deserialize)]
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
    heights: Heights,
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
            before
        } else {
            self.moved_reading()
        }
    }

    fn moved_reading(&self) -> Reading {
        let turned = if [self.skid, self.moonwalk, self.push].contains(&Travel::Backwards) {
            Travel::Backwards
        } else {
            Travel::WithFacing
        };
        Reading {
            travel: if turned == self.leap {
                Travel::WithFacing
            } else {
                Travel::Backwards
            },
            ascent: self.ascent,
        }
    }
}

#[derive(Debug)]
enum RoomShapeError {
    UnevenRows,
    InvalidDimensions,
}

impl core::fmt::Display for RoomShapeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::UnevenRows => "room rows differ in width",
            Self::InvalidDimensions => "invalid room dimensions",
        })
    }
}

impl CameraRoom {
    fn laid_out(shape: RoomShape, width: usize) -> Result<Self, RoomShapeError> {
        let size = Pair {
            x: width,
            y: shape.screens.len(),
        };
        let screens: Vec<ScreenKind> = shape
            .screens
            .into_iter()
            .flatten()
            .chain(shape.below)
            .collect();
        let room = Room::new(screens.len(), size, shape.heights)
            .map_err(|_| RoomShapeError::InvalidDimensions)?;
        Ok(Self { room, screens })
    }
}

impl TryFrom<RoomShape> for CameraRoom {
    type Error = RoomShapeError;

    fn try_from(shape: RoomShape) -> Result<Self, Self::Error> {
        let width = shape.screens.first().len();
        if shape.screens.iter().any(|row| row.len() != width) {
            Err(RoomShapeError::UnevenRows)
        } else {
            Self::laid_out(shape, width)
        }
    }
}

fn vectors() -> VectorFile {
    vector_file::load("world-camera").expect("the vector file reads")
}

fn show(p: Pair<Fixed>) -> String {
    let part = |v: Fixed| format!("{:04X}.{:04X}", v.pixel().0, v.sub());
    format!("[{}, {}]", part(p.x), part(p.y))
}

fn run(v: Vector) -> Result<(), String> {
    let id = &v.id;
    assert_eq!(
        v.source,
        Source::Constructed,
        "{id}: full frames are constructed"
    );
    let frame = Frame {
        samus: v.samus.samus(),
        room: &v.room.room,
        screens: &v.room.screens,
        lead: LeadChanges {
            room_build: RoomBuild::Unchanged,
            boss_sets: v.lead_set,
        },
        time: v.time,
    };
    let before_camera = v.before.camera(v.lead);
    let got = before_camera.step(&v.rules.rules(), &frame);
    let lead_after = match v.lead_set {
        Some(lead) => lead,
        None => v.lead,
    };
    let last_after = match v.after.last {
        Some(last) => last,
        None => v.samus.reading(before_camera.last_read()),
    };
    let after_camera = v.after.camera(lead_after);
    let wrong = camera_differences(&got, lead_after, last_after, &after_camera);
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("{id}: {}", wrong.join("; ")))
    }
}

fn camera_differences(
    got: &Camera,
    lead_after: LeadSetting,
    last_after: Reading,
    after_camera: &Camera,
) -> Vec<String> {
    [
        if got.lead() == lead_after {
            None
        } else {
            Some(format!(
                "lead: expected {lead_after:?}, got {:?}",
                got.lead()
            ))
        },
        if got.last_read() == last_after {
            None
        } else {
            Some(format!(
                "last: expected {last_after:?}, got {:?}",
                got.last_read()
            ))
        },
    ]
    .into_iter()
    .flatten()
    .chain(view_differences(got, after_camera))
    .collect()
}

fn view_differences(got: &Camera, after_camera: &Camera) -> Vec<String> {
    [
        if got.position() == after_camera.position() {
            None
        } else {
            Some(format!(
                "camera: expected {}, got {}",
                show(after_camera.position()),
                show(got.position())
            ))
        },
        if got.seen() == after_camera.seen() {
            None
        } else {
            Some(format!(
                "seen: expected {}, got {}",
                show(after_camera.seen()),
                show(got.seen())
            ))
        },
        if got.vertical_fraction() == after_camera.vertical_fraction() {
            None
        } else {
            Some(format!(
                "vertical_fraction: expected {:?}, got {:?}",
                after_camera.vertical_fraction(),
                got.vertical_fraction()
            ))
        },
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn followed(camera: Camera, zero: Fixed, samus_y: Fixed, placed: Option<u16>) -> Camera {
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

fn check_receipt(v: &DistanceVector) {
    match v.source {
        Source::Recorded => {
            assert_ne!(
                v.row.as_ref().zip(v.frame),
                None,
                "{}: recorded observation identified",
                v.id
            );
        }
        Source::Constructed => {
            assert_eq!(v.row, None, "{}: constructed receipt", v.id);
            assert_eq!(v.frame, None, "{}: constructed receipt", v.id);
        }
    }
}

fn run_distance(v: &DistanceVector) -> Result<(), String> {
    check_receipt(v);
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
        } => followed(camera, zero, samus_y, placed),
        Operation::Retain => camera.with_view(view).with_remembered(remembered),
        Operation::Initialize => Camera::initialise(view, remembered),
    };
    let actual = got.vertical_fraction();
    let expected = VerticalFraction(v.after);
    if actual == expected {
        Ok(())
    } else {
        let VerticalFraction(wanted) = expected;
        let VerticalFraction(observed) = actual;
        Err(format!(
            "{}: vertical_fraction: expected {wanted}, got {observed}",
            v.id
        ))
    }
}

fn run_lead(v: &LeadVector) -> Result<(), String> {
    assert_eq!(
        v.source,
        Source::Constructed,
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
    if got == expected {
        Ok(())
    } else {
        Err(format!(
            "{}: lead: expected {expected:?}, got {got:?}",
            v.id
        ))
    }
}

#[test]
fn every_vector_passes() {
    let file = vectors();
    let results = file
        .vector
        .into_iter()
        .map(run)
        .chain(file.distance_vector.iter().map(run_distance))
        .chain(file.lead_vector.iter().map(run_lead));
    let _ = vector_file::check_cases(results.collect()).expect("every vector case passes");
}

const ONE: &str = r#"
[[vector]]
id = "one"
source = "constructed"
entries = ["Settling"]
room = { screens = [["Open"]], heights = { while_not_rising = 104, while_rising = 150 } }
lead = "Ahead"
time = "Running"
before = { camera = { x = 0x0000_0000, y = 0x0000_0000 }, seen = { x = 0x0000_0000, y = 0x0000_0000 } }
samus = { position = { x = 0x0000_0000, y = 0x0000_0000 }, facing = "Right" }
after = { camera = { x = 0x0000_0000, y = 0x0000_0000 }, seen = { x = 0x0000_0000, y = 0x0000_0000 } }
"#;

struct TextEdit {
    from: &'static str,
    to: &'static str,
}

const REFUSED_EDITS: &[TextEdit] = &[
    TextEdit {
        from: "[[vector]]",
        to: "extra = 1\n[[vector]]",
    },
    TextEdit {
        from: "id = \"one\"",
        to: "id = \"one\"\nextra = 1",
    },
    TextEdit {
        from: "while_rising = 150 }",
        to: "while_rising = 150 }, extra = 1",
    },
    TextEdit {
        from: "before = { camera",
        to: "before = { extra = 1, camera",
    },
    TextEdit {
        from: "facing = \"Right\"",
        to: "facing = \"Right\", extra = 1",
    },
    TextEdit {
        from: "after = { camera",
        to: "after = { extra = 1, camera",
    },
    TextEdit {
        from: "\"constructed\"",
        to: "\"unknown\"",
    },
    TextEdit {
        from: "[[\"Open\"]]",
        to: "[[\"X\"]]",
    },
    TextEdit {
        from: "[[\"Open\"]]",
        to: "[[\"Open\"], []]",
    },
    TextEdit {
        from: "[[\"Open\"]]",
        to: "[]",
    },
    TextEdit {
        from: "\"Right\"",
        to: "\"Up\"",
    },
    TextEdit {
        from: "facing = \"Right\"",
        to: "facing = \"Right\", backwards = \"Backwards\"",
    },
    TextEdit {
        from: "facing = \"Right\"",
        to: "facing = \"Right\", skid = [\"Backwards\"]",
    },
    TextEdit {
        from: "facing = \"Right\"",
        to: "facing = \"Right\", skid = \"yes\"",
    },
    TextEdit {
        from: "after = { camera",
        to: "after = { last = { travel = \"Backwards\" }, camera",
    },
    TextEdit {
        from: "source",
        to: "lead_set = \"Far\"\nsource",
    },
    TextEdit {
        from: "lead = \"Ahead\"",
        to: "lead = \"Far\"",
    },
    TextEdit {
        from: "0x0000_0000",
        to: "\"0000.0000\"",
    },
    TextEdit {
        from: "0x0000_0000",
        to: "0x1_0000_0000",
    },
    TextEdit {
        from: "source",
        to: "rules = { extra = 0x0001_0000, unknown = 1 }\nsource",
    },
    TextEdit {
        from: "source",
        to: "rules = { extra = \"0.0\" }\nsource",
    },
    TextEdit {
        from: "facing = \"Right\"",
        to: "facing = \"Right\", placed = 65536",
    },
    TextEdit {
        from: "facing = \"Right\"",
        to: "facing = \"Right\", placed = \"0001.8000\"",
    },
];

#[test]
fn a_key_or_a_name_the_shape_doesnt_know_fails_the_read() {
    let refusal = |text: &str| toml::from_str::<VectorFile>(text).err();
    assert_eq!(refusal(ONE), None, "the vector reads as it stands");
    for TextEdit { from, to } in REFUSED_EDITS {
        assert_ne!(refusal(&ONE.replacen(from, to, 1)), None, "{to} reads");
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
