use super::*;
use core::num;
use enum_map::{Enum, EnumMap};
use serde::Deserialize;
use serde::de::value::{Error as NameError, StrDeserializer};
use std::collections::BTreeMap;
const TEST_RADIUS: [u8; 2] = [3, 2];
const TEST_POSITION: [u32; 2] = [6_553_600, 13_107_200];
const TEST_DAMAGE: u16 = 12;
const TEST_ROOM: [u16; 2] = [4, 4];
const TEST_SLOTS: usize = 5;
const SUPPLIED_CASES: usize = 140;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    vector: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<Overrides>,
    scenario: Option<String>,
    step: Option<u16>,
    #[serde(flatten)]
    operation: Operation,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overrides {
    acceleration: Option<i16>,
    trail_interval: Option<u16>,
}
#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    Spacing {
        before: SpacingBefore,
        after: SpacingAfter,
    },
    Mode {
        before: SpacingBefore,
        after: ModeAfter,
    },
    Spawn {
        before: Box<SpawnBefore>,
        after: Box<SpawnAfter>,
    },
    Origin {
        before: Box<CannonRecord>,
        after: OriginAfter,
    },
    Drift {
        before: DriftBefore,
        after: DriftAfter,
    },
    Flight {
        before: Box<BodyRecord>,
        after: MotionAfter,
    },
    Probe {
        before: Box<ProbeBefore>,
        after: MotionAfter,
    },
    Burst {
        before: Box<BodyRecord>,
        after: Box<BodyAfter>,
    },
    Contact {
        before: ContactBefore,
        after: ContactAfter,
    },
    Diagonal {
        before: Box<DiagonalBefore>,
        after: Box<BodyAfter>,
    },
    Trail {
        before: Box<BodyRecord>,
        after: TrailAfter,
    },
    View {
        before: ViewBefore,
        after: ViewAfter,
    },
    End {
        before: EndBefore,
        after: EndAfter,
    },
    Consume {
        before: EndBefore,
        after: EndAfter,
    },
    Clip {
        before: Box<ClipBefore>,
        after: Box<BodyAfter>,
    },
    Update {
        before: Box<UpdateBefore>,
        after: Box<UpdateAfter>,
    },
    Draw {
        before: Box<DrawBefore>,
        after: DrawAfter,
    },
    CinematicMissileUpdate {
        before: Box<IntroUpdateBefore>,
        after: Box<IntroUpdateAfter>,
    },
    CinematicMissileDraw {
        before: Box<IntroDrawBefore>,
        after: IntroDrawAfter,
    },
    CinematicMissilePresentation {
        before: Box<IntroPresentationBefore>,
        after: IntroPresentationAfter,
    },
    Created {
        before: Box<CreatedBefore>,
        after: Box<CreatedAfter>,
    },
}
enum Source {
    Constructed,
    Recorded { row: String, cut: u32 },
}
impl Source {
    fn read(text: &str) -> Result<Self, String> {
        if text == "constructed" {
            return Ok(Self::Constructed);
        }
        let (row, cut) = text
            .rsplit_once(':')
            .filter(|(row, _)| !row.is_empty())
            .ok_or_else(|| format!("unknown source {text}"))?;
        let cut = cut.parse().map_err(|e| format!("source {text}: cut {e}"))?;
        Ok(Self::Recorded {
            row: row.to_owned(),
            cut,
        })
    }
}
trait Expect {
    fn check(&self, actual: &Self, path: &str) -> Result<(), String>;
}
macro_rules! exact {
    ($($t:ty),* $(,)?) => {$(
        impl Expect for $t {
            fn check(&self, actual: &Self, path: &str) -> Result<(), String> {
                if self == actual {
                    Ok(())
                } else {
                    Err(format!("{path} expected {self:?} actual {actual:?}"))
                }
            }
        }
    )*};
}
exact!(
    CannonLaunch,
    ShotStep,
    PendingAimUse,
    OriginSource,
    ShotSound,
    VerticalProbe,
    ClipStep,
    ContactResponse,
    TrailPublication,
    LifetimeView,
    SelectionChange,
    u8,
    u16,
    u32,
    usize,
    i16,
    i64,
    String,
    FiringDirection,
    ShotConsumption,
    PuffRecord,
    (String, u16, u16)
);
impl<T: Expect> Expect for [T] {
    fn check(&self, actual: &Self, path: &str) -> Result<(), String> {
        if self.len() != actual.len() {
            return Err(format!(
                "{path} expected {} items actual {}",
                self.len(),
                actual.len()
            ));
        }
        for (i, (e, a)) in self.iter().zip(actual).enumerate() {
            e.check(a, &format!("{path}[{i}]"))?;
        }
        Ok(())
    }
}
impl<T: Expect, const N: usize> Expect for [T; N] {
    fn check(&self, actual: &Self, path: &str) -> Result<(), String> {
        self.as_slice().check(actual.as_slice(), path)
    }
}
impl<T: Expect> Expect for Vec<T> {
    fn check(&self, actual: &Self, path: &str) -> Result<(), String> {
        self.as_slice().check(actual.as_slice(), path)
    }
}
macro_rules! observation {
    ($name:ident { $($field:ident: $t:ty),* $(,)? }) => {
        #[derive(Deserialize, Debug, Default, Clone, PartialEq)]
        #[serde(deny_unknown_fields)]
        struct $name {
            $($field: Option<$t>,)*
        }
        impl Expect for $name {
            fn check(&self, actual: &Self, path: &str) -> Result<(), String> {
                $(if let Some(expected) = &self.$field {
                    let at = format!("{path}.{}", stringify!($field));
                    let observed = actual
                        .$field
                        .as_ref()
                        .ok_or_else(|| format!("unknown expected key {at}"))?;
                    expected.check(observed, &at)?;
                })*
                Ok(())
            }
        }
    };
}
fn same<T: PartialEq + core::fmt::Debug>(
    expected: &T,
    actual: &T,
    path: &str,
) -> Result<(), String> {
    if expected == actual {
        Ok(())
    } else {
        Err(format!("{path} expected {expected:?} actual {actual:?}"))
    }
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum CannonLaunch {
    NoShot,
    Spawned(usize),
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum ShotStep {
    Advanced,
    Held,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum PendingAimUse {
    Consumed,
    Unused,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum OriginSource {
    NoOrigin,
    CurrentAim,
    PendingAim,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum ShotSound {
    Requested,
    Silent,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum VerticalProbe {
    Visited,
    Skipped,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum ClipStep {
    Continuing,
    Remove,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum TrailPublication {
    Waiting,
    Emitted,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum LifetimeView {
    Inside,
    Outside,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionChange {
    Retained,
    Cleared,
}
observation!(SpacingAfter { cooldown: u16 });
observation!(ModeAfter {
    cooldown: u16,
    fire_sound: ShotSound,
    shot_step: ShotStep,
});
observation!(SpawnAfter {
    launch: CannonLaunch,
    cooldown: u16,
    count: u16,
    heading: FiringDirection,
    centre: [u16; 2],
    pending_aim: PendingAimUse,
    trail: u16,
    damage: u16,
    remaining: u16,
    next: usize,
    radius: [u8; 2],
    fire_sound: ShotSound,
    invincibility: u16,
});
observation!(OriginAfter {
    origin: OriginSource,
    heading: FiringDirection,
    centre: [u16; 2],
});
observation!(DriftAfter { speed: [u16; 2] });
observation!(MotionAfter {
    position: [u32; 2],
    speed: [u16; 2],
    contact_axes: Vec<String>,
});
observation!(BodyAfter {
    heading: FiringDirection,
    position: [u32; 2],
    speed: [u16; 2],
    radius: [u8; 2],
    damage: u16,
    trail: u16,
    clip: String,
    remaining: u16,
    next: usize,
    picture: String,
    appearance: String,
    phase: String,
    impact_sound: ShotSound,
    vertical_probe: VerticalProbe,
    clip_step: ClipStep,
});
observation!(ContactAfter {
    leading: u16,
    start: u16,
    span: u16,
    visited: Vec<u16>,
    response: ContactResponse,
});
observation!(TrailAfter {
    trail: u16,
    publication: TrailPublication,
});
observation!(ViewAfter {
    lifetime_view: LifetimeView
});
observation!(EndAfter {
    phase: String,
    consumed: ShotConsumption,
    count: u16,
    trail: u16,
});
observation!(IntroShotRecord {
    slot: usize,
    kind: String,
    phase: String,
    x: u32,
    y: u32,
    speed: i16,
    trail: u16,
    damage: u16,
    hold: u16,
    next_frame: usize,
    radius: [u8; 2],
    picture: String,
});
observation!(IntroUpdateAfter {
    ammo: usize,
    cooldown: u16,
    count: u16,
    debit: usize,
    protection: u16,
    sounds: Vec<String>,
    contacts: Vec<[usize; 3]>,
    candidates: Vec<[usize; 2]>,
    shots: Vec<IntroShotRecord>,
    selection: SelectionChange,
    exhaust: Vec<[usize; 3]>,
    puffs: Vec<PuffRecord>,
    hit: usize,
});
observation!(IntroDrawAfter {
    pictures: Vec<(String, u16, u16)>,
    puffs: Vec<PuffRecord>,
});
observation!(IntroPresentationAfter {
    batches: [Vec<(String, u16, u16)>; 2],
    puffs: Vec<PuffRecord>,
});
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SpacingBefore {
    cooldown: u16,
    clock: CannonClock,
}
#[derive(Deserialize, Debug, Default, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct BodyRecord {
    heading: Option<FiringDirection>,
    position: Option<[u32; 2]>,
    speed: Option<[u16; 2]>,
    radius: Option<[u8; 2]>,
    damage: Option<u16>,
    trail: Option<u16>,
    clip: Option<String>,
    remaining: Option<u16>,
    next: Option<usize>,
    picture: Option<String>,
    appearance: Option<String>,
    centre: Option<[u16; 2]>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct CannonRecord {
    aim: Option<String>,
    previous: Option<String>,
    pending: Option<FiringDirection>,
    offset: Option<[i64; 2]>,
    moving_offset: Option<[i64; 2]>,
    offsets: Option<EnumMap<FiringDirection, [i64; 2]>>,
    moving_offsets: Option<EnumMap<FiringDirection, [i64; 2]>>,
    shoot: Option<ShootButton>,
    new_press: Option<ShootPress>,
    previous_new_press: Option<ShootPress>,
    lift: Option<u64>,
    muzzle_motion: Option<MuzzleMotion>,
    centre: Option<[u16; 2]>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct InheritanceRecord {
    whole: Option<[u16; 4]>,
    fraction: Option<[u16; 4]>,
    camera_fraction: Option<u16>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct InputRecord {
    consumed_slots: Option<Vec<usize>>,
    mode: Option<String>,
    clock: Option<CannonClock>,
    camera: Option<[u16; 2]>,
    room_screens: Option<[u16; 2]>,
    #[serde(flatten)]
    cannon: CannonRecord,
    #[serde(flatten)]
    inheritance: InheritanceRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpawnBefore {
    cooldown: u16,
    count: u16,
    damages: [u16; 5],
    radius: [u8; 2],
    damage: u16,
    #[serde(flatten)]
    cannon: CannonRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DriftBefore {
    heading: FiringDirection,
    #[serde(flatten)]
    inheritance: InheritanceRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeBefore {
    response: Option<ContactResponse>,
    #[serde(flatten)]
    body: BodyRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactBefore {
    axis: String,
    centre: u16,
    perpendicular: u16,
    radius: u8,
    perpendicular_radius: u8,
    speed: u16,
    screens: u16,
    responses: Option<Vec<ContactResponse>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiagonalBefore {
    horizontal_response: ContactResponse,
    #[serde(flatten)]
    body: BodyRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewBefore {
    centre: [u16; 2],
    camera: [u16; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EndBefore {
    phase: String,
    consumed: Option<ShotConsumption>,
    count: Option<u16>,
    trail: Option<u16>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameRecord {
    hold: u16,
    picture: String,
    radius: [u8; 2],
    appearance: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipRecord {
    frames: Vec<FrameRecord>,
    ending: String,
    repeat: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipBefore {
    #[serde(flatten)]
    body: BodyRecord,
    #[serde(flatten)]
    clip: ClipRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentRecord {
    damage: u16,
    heading_clips: Option<EnumMap<FiringDirection, String>>,
    clips: BTreeMap<String, ClipRecord>,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct ShotRecord {
    phase: String,
    consumed: Option<ShotConsumption>,
    retained_fraction: Option<[u16; 2]>,
    #[serde(flatten)]
    body: BodyRecord,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct StateRecord {
    cooldown: u16,
    count: u16,
    slots: Vec<ShotRecord>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBefore {
    state: StateRecord,
    input: InputRecord,
    content: ContentRecord,
    world: Option<Vec<Vec<ContactResponse>>>,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", deny_unknown_fields)]
enum EventRecord {
    FireSound {
        slot: usize,
    },
    Protection {
        updates: u16,
    },
    PendingAimConsumed,
    ImpactSound {
        slot: usize,
    },
    Trail {
        slot: usize,
        position: [u32; 2],
        picture: String,
        appearance: String,
    },
    MissileDebit,
    ClearSelection,
    PuffRequest {
        slot: usize,
        centre: [u16; 2],
        appearance: String,
    },
}
#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct ContactRecord {
    slot: usize,
    heading: FiringDirection,
    axis: String,
    centre: [u16; 2],
    radius: [u8; 2],
    leading: u16,
    start: u16,
    count: u16,
    visited: Vec<u16>,
}
#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct UpdateAfter {
    state: StateRecord,
    events: Vec<EventRecord>,
    contacts: Vec<ContactRecord>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawSlot {
    slot: usize,
    phase: String,
    consumed: Option<ShotConsumption>,
    #[serde(flatten)]
    body: BodyRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawBefore {
    flicker: FlickerPhase,
    view_origin: [u16; 2],
    view: Option<String>,
    slots: Vec<DrawSlot>,
    screen_centres: Option<BTreeMap<String, [u16; 2]>>,
}
#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct IntentRecord {
    slot: usize,
    picture: String,
    screen: [u16; 2],
}
#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct DrawAfter {
    flying: Vec<IntentRecord>,
    impact: Vec<IntentRecord>,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct PuffRecord {
    slot: usize,
    x: u16,
    y: u16,
    age: i64,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct IntroStateRecord {
    count: Option<u16>,
    cooldown: Option<u16>,
    shots: Option<Vec<IntroShotRecord>>,
    puffs: Option<Vec<PuffRecord>>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct IntroInputRecord {
    drift: Option<i16>,
    #[serde(default, deserialize_with = "intro_aim")]
    aim: Option<MuzzleAim>,
    width_screens: Option<u16>,
    shoot: Option<ShootButton>,
    new_press: Option<ShootPress>,
    previous_new_press: Option<ShootPress>,
    x: Option<u16>,
    y: Option<u16>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntroUpdateBefore {
    mode: Option<String>,
    release: Option<MissileRelease>,
    selection: Option<MissileSelection>,
    ammo: Option<u16>,
    point_response: Option<ContactResponse>,
    hit_slot: Option<usize>,
    #[serde(flatten)]
    state: IntroStateRecord,
    #[serde(flatten)]
    input: IntroInputRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntroDrawBefore {
    view: Option<[u16; 2]>,
    visits: usize,
    #[serde(flatten)]
    state: IntroStateRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntroPresentationBefore {
    view: Option<[u16; 2]>,
    #[serde(flatten)]
    state: IntroStateRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatedBefore {
    state: StateRecord,
    puffs: Vec<PuffRecord>,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct CreatedAfter {
    state: StateRecord,
    puffs: Vec<PuffRecord>,
    events: Vec<EventRecord>,
}
fn roundtrip(s: &State) -> Result<State, String> {
    toml::from_str(&toml::to_string(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn axes<T>([x, y]: [T; 2]) -> Pair<T> {
    Pair { x, y }
}
fn pair<T>(a: Pair<T>) -> [T; 2] {
    [a.x, a.y]
}
fn slot(index: usize) -> Result<ShotSlot, String> {
    [
        ShotSlot::Slot0,
        ShotSlot::Slot1,
        ShotSlot::Slot2,
        ShotSlot::Slot3,
        ShotSlot::Slot4,
    ]
    .get(index)
    .copied()
    .ok_or_else(|| "invalid slot".into())
}
fn heading(name: &str) -> Result<FiringDirection, String> {
    FiringDirection::deserialize(StrDeserializer::<NameError>::new(name)).map_err(|e| e.to_string())
}
fn aim(name: &str) -> Result<MuzzleAim, String> {
    match name {
        "Forbidden" => Ok(MuzzleAim::Forbidden),
        "PreviousAim" => Ok(MuzzleAim::PreviousAim),
        _ => Ok(MuzzleAim::Aimed(heading(name)?)),
    }
}
fn optional_picture(name: String) -> Option<PictureId> {
    if name == "None" {
        None
    } else {
        Some(PictureId(name))
    }
}
fn optional_appearance(name: String) -> Option<TrailAppearanceId> {
    if name == "None" || name == "Inactive" {
        None
    } else {
        Some(TrailAppearanceId(name))
    }
}
fn radius(v: [u8; 2]) -> Pair<Radius> {
    axes(v.map(Radius))
}
fn offset([x, y]: [i64; 2]) -> Offset {
    Offset { x, y }
}
fn offsets(
    map: Option<EnumMap<FiringDirection, [i64; 2]>>,
    flat: Offset,
) -> EnumMap<FiringDirection, Offset> {
    let Some(m) = map else {
        return EnumMap::from_fn(|_| flat);
    };
    m.map(|_, v| offset(v))
}
fn cannon(r: &CannonRecord) -> Result<CannonInput, String> {
    let current = aim(r.aim.as_deref().unwrap_or("Right"))?;
    let previous_muzzle = aim(r.previous.as_deref().unwrap_or("Forbidden"))?;
    let flat = offset(r.offset.unwrap_or([0, 0]));
    let moving_flat = offset(r.moving_offset.unwrap_or([0, 0]));
    Ok(CannonInput {
        shoot: r.shoot.unwrap_or(ShootButton::Up),
        new_press: r.new_press.unwrap_or(ShootPress::None),
        previous_new_press: r.previous_new_press.unwrap_or(ShootPress::None),
        muzzle: Muzzle {
            aim: current,
            lift: r.lift.unwrap_or(0),
            stationary: offsets(r.offsets, flat),
            moving: offsets(r.moving_offsets, moving_flat),
        },
        previous_muzzle,
        pending_aim: r.pending,
        muzzle_motion: r.muzzle_motion.unwrap_or(MuzzleMotion::Stationary),
        centre: SamusCentre(axes(r.centre.unwrap_or([0, 0]))),
    })
}
fn inheritance(r: &InheritanceRecord) -> Inheritance {
    let [left, right, up, down] = r.whole.unwrap_or([0, 0, 0, 0]);
    let [lf, rf, uf, df] = r.fraction.unwrap_or([0, 0, 0, 0]);
    Inheritance {
        left: MovementDistance {
            whole: left,
            fraction: PixelFraction(lf),
        },
        right: MovementDistance {
            whole: right,
            fraction: PixelFraction(rf),
        },
        up: MovementDistance {
            whole: up,
            fraction: PixelFraction(uf),
        },
        down: MovementDistance {
            whole: down,
            fraction: PixelFraction(df),
        },
        camera_vertical_fraction: PixelFraction(r.camera_fraction.unwrap_or(0)),
    }
}
fn frame(r: &FrameRecord) -> Result<Frame, String> {
    Ok(Frame {
        hold: FrameHold::try_from(r.hold).map_err(|error| error.to_string())?,
        picture: PictureId(r.picture.clone()),
        radius: radius(r.radius),
        trail_appearance: optional_appearance(r.appearance.clone()),
    })
}
fn clip(r: &ClipRecord) -> Result<Clip, String> {
    let frames = r.frames.iter().map(frame).collect::<Result<Vec<_>, _>>()?;
    if frames.is_empty() {
        return Err("empty clip".into());
    }
    let ending = match r.ending.as_str() {
        "Remove" => ClipEnding::Remove,
        "RepeatFrom" => ClipEnding::RepeatFrom(
            ClipFrame::new(r.repeat.unwrap_or(0), frames.len().saturating_sub(1))
                .ok_or("invalid repeat")?,
        ),
        _ => return Err("unknown clip ending".into()),
    };
    Ok(Clip { frames, ending })
}
fn flying_clips(
    map: Option<&EnumMap<FiringDirection, String>>,
) -> EnumMap<FiringDirection, ClipId> {
    let Some(m) = map else {
        return EnumMap::from_fn(|_| ClipId("Power".into()));
    };
    m.clone().map(|_, c| ClipId(c))
}
fn content(r: &ContentRecord) -> Result<PowerBeam, String> {
    let damage = Damage::try_from(r.damage).map_err(|error| error.to_string())?;
    let flying_clips = flying_clips(r.heading_clips.as_ref());
    let clips = r
        .clips
        .iter()
        .map(|(id, c)| Ok((ClipId(id.clone()), clip(c)?)))
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let result = PowerBeam {
        damage,
        flying_clips,
        impact_clip: ClipId("Impact".into()),
        clips,
    };
    validate_content(&result)?;
    Ok(result)
}
fn validate_content(content: &PowerBeam) -> Result<(), String> {
    for id in content
        .flying_clips
        .values()
        .chain(std::iter::once(&content.impact_clip))
    {
        if !content.clips.contains_key(id) {
            return Err(format!("missing clip {}", id.0));
        }
    }
    for clip in content.clips.values() {
        if clip.frames.is_empty() {
            return Err("empty clip".into());
        }
        if let ClipEnding::RepeatFrom(index) = clip.ending
            && index.index() >= clip.frames.len()
        {
            return Err("invalid repeat".into());
        }
    }
    Ok(())
}
fn invented_content(r: Pair<Radius>) -> PowerBeam {
    let frame = Frame {
        hold: FrameHold::new(1).unwrap(),
        picture: PictureId("Spark".into()),
        radius: r,
        trail_appearance: None,
    };
    let clip = Clip {
        frames: Vec::from([frame]),
        ending: ClipEnding::Remove,
    };
    PowerBeam {
        damage: Damage::new(TEST_DAMAGE).unwrap(),
        flying_clips: EnumMap::from_fn(|_| ClipId("Power".into())),
        impact_clip: ClipId("Impact".into()),
        clips: [
            (ClipId("Power".into()), clip.clone()),
            (ClipId("Impact".into()), clip),
        ]
        .into_iter()
        .collect(),
    }
}
const MISSILE_DAMAGE: u16 = 37;
const MISSILE_ORIGIN: [i64; 2] = [-9, -3];
const SAMUS_X: u16 = 30;
const SAMUS_Y: u16 = 30;
const MISSILE_AT: [u32; 2] = [1_310_720, 1_769_472];
const MISSILE_SPEED: i16 = -256;
const MISSILE_TRAIL: u16 = 2;
const MISSILE_HOLD: u16 = 4;
const MISSILE_NEXT: usize = 1;
const MISSILE_AMMO: u16 = 3;
const DART_HOLD: u16 = 6;
const STAR_HOLD: u16 = 2;
const FADE_HOLD: u16 = 5;
const STAR_RADIUS: [u8; 2] = [6, 6];
const FADE_RADIUS: [u8; 2] = [7, 7];
const EXHAUST_OFFSET: [i64; 2] = [-2, 1];
const AIR1_HOLD: u16 = 3;
const AIR2_HOLD: u16 = 2;
const PLUME: &str = "Plume";
const BYTE: u32 = 8;
const BYTE_MASK: u16 = 255;
fn missile_frame(hold: u16, picture: &str, r: [u8; 2], appearance: Option<&str>) -> Frame {
    Frame {
        hold: FrameHold::new(hold).unwrap(),
        picture: PictureId(picture.into()),
        radius: radius(r),
        trail_appearance: appearance.map(|a| TrailAppearanceId(a.into())),
    }
}
fn exhaust_frame(hold: u16, picture: &str) -> ExhaustFrame {
    ExhaustFrame {
        hold: num::NonZeroU16::new(hold).expect("invented exhaust holds are positive"),
        picture: PictureId(picture.into()),
    }
}
fn missile_content() -> MissileContent {
    let flight = Clip {
        frames: Vec::from([missile_frame(DART_HOLD, "Dart", TEST_RADIUS, Some(PLUME))]),
        ending: ClipEnding::RepeatFrom(ClipFrame::at(0)),
    };
    let impact = Clip {
        frames: Vec::from([
            missile_frame(STAR_HOLD, "Star", STAR_RADIUS, None),
            missile_frame(FADE_HOLD, "Fade", FADE_RADIUS, None),
        ]),
        ending: ClipEnding::Remove,
    };
    MissileContent {
        damage: Damage::new(MISSILE_DAMAGE).unwrap(),
        flight_clip: ClipId("Flight".into()),
        impact_clip: ClipId("Burst".into()),
        clips: [
            (ClipId("Flight".into()), flight),
            (ClipId("Burst".into()), impact),
        ]
        .into_iter()
        .collect(),
        exhaust: std::iter::once((
            TrailAppearanceId(PLUME.into()),
            ExhaustAppearance {
                offset: offset(EXHAUST_OFFSET),
                frames: Vec::from([
                    exhaust_frame(AIR1_HOLD, "Air1"),
                    exhaust_frame(AIR2_HOLD, "Air2"),
                ]),
            },
        ))
        .collect(),
    }
}
fn arsenal(beam: PowerBeam) -> WeaponContent {
    WeaponContent {
        beam,
        missile: missile_content(),
    }
}
fn intro_shot(r: &IntroShotRecord) -> Result<(ShotSlot, ShotState), String> {
    let slot = slot(r.slot.ok_or("missing slot")?)?;
    let kind = match r.kind.as_deref().unwrap_or("Missile") {
        "Missile" => ShotKind::Missile(MissileLaunch::Launched),
        "Beam" => ShotKind::Beam,
        _ => return Err("unknown kind".into()),
    };
    let impact = match r.phase.as_deref().unwrap_or("Flying") {
        "Flying" => false,
        "Impact" => true,
        _ => return Err("unknown phase".into()),
    };
    let clip = match (kind, impact) {
        (ShotKind::Beam, false) => "Power",
        (ShotKind::Beam, true) => "Impact",
        (ShotKind::Missile(_), false) => "Flight",
        (ShotKind::Missile(_), true) => "Burst",
    };
    let [x, y] = MISSILE_AT;
    let body = ShotBody {
        kind,
        position: Pair {
            x: FixedPosition(r.x.unwrap_or(x)),
            y: FixedPosition(r.y.unwrap_or(y)),
        },
        heading: FiringDirection::Left,
        speed: Pair {
            x: BeamSpeed(r.speed.unwrap_or(MISSILE_SPEED)),
            y: BeamSpeed(0),
        },
        radius: radius(r.radius.unwrap_or(TEST_RADIUS)),
        damage: Damage::try_from(r.damage.unwrap_or(MISSILE_DAMAGE))
            .map_err(|error| error.to_string())?,
        trail: FrameWord(r.trail.unwrap_or(MISSILE_TRAIL)),
        clip: ClipId(clip.into()),
        next_frame: ClipFrame::at(r.next_frame.unwrap_or(MISSILE_NEXT)),
        remaining_hold: FrameWord(r.hold.unwrap_or(MISSILE_HOLD)),
        picture: Some(PictureId(r.picture.as_deref().unwrap_or("Dart").to_owned())),
        trail_appearance: Some(TrailAppearanceId(PLUME.into())),
    };
    let shot = if impact {
        ShotState::Impact { body }
    } else {
        ShotState::Flying {
            body,
            consumed: ShotConsumption::Available,
        }
    };
    Ok((slot, shot))
}
fn intro_shot_value(slot: ShotSlot, shot: &ShotState) -> Option<IntroShotRecord> {
    let b = shot.body()?;
    let kind = if b.kind == ShotKind::Beam {
        "Beam"
    } else {
        "Missile"
    };
    Some(IntroShotRecord {
        slot: Some(slot_number(slot)),
        kind: Some(kind.into()),
        phase: Some(phase(shot).into()),
        x: Some(b.position.x.0),
        y: Some(b.position.y.0),
        speed: Some(b.speed.x.0),
        trail: Some(b.trail.0),
        damage: Some(b.damage.get()),
        hold: Some(b.remaining_hold.0),
        next_frame: Some(b.next_frame.index()),
        radius: Some(pair(b.radius).map(|v| v.0)),
        picture: Some(name_or_none(b.picture.as_ref().map(|p| &p.0))),
    })
}
fn exhaust_clip_position(
    age: i64,
    frames: &[ExhaustFrame],
) -> Result<(Option<PictureId>, usize, u16), String> {
    if age < 0 {
        return Ok((None, 0, 1));
    }
    let mut start: i64 = 0;
    for (index, frame) in frames.iter().enumerate() {
        let end = start.wrapping_add(i64::from(frame.hold.get()));
        if age < end {
            let remaining = u16::try_from(end.wrapping_sub(age)).map_err(|e| e.to_string())?;
            return Ok((
                Some(frame.picture.clone()),
                index.wrapping_add(1),
                remaining,
            ));
        }
        start = end;
    }
    Err("age beyond exhaust clip".into())
}
fn exhaust_age(puff: &ExhaustPuff, frames: &[ExhaustFrame]) -> i64 {
    if puff.picture.is_none() {
        return -1;
    }
    let held = frames
        .iter()
        .take(puff.next_frame.index())
        .map(|f| i64::from(f.hold.get()))
        .fold(0_i64, i64::wrapping_add);
    held.wrapping_sub(i64::from(puff.remaining_hold.0))
}
fn plume_frames(missile: &MissileContent) -> &[ExhaustFrame] {
    &missile.exhaust[&TrailAppearanceId(PLUME.into())].frames
}
fn intro_puff(r: &PuffRecord, frames: &[ExhaustFrame]) -> Result<(usize, ExhaustSlot), String> {
    if r.slot >= EXHAUST_POSITIONS {
        return Err("invalid exhaust position".into());
    }
    let (picture, next, remaining) = exhaust_clip_position(r.age, frames)?;
    Ok((
        r.slot,
        ExhaustSlot::Puff(ExhaustPuff {
            position: Pair { x: r.x, y: r.y },
            appearance: TrailAppearanceId(PLUME.into()),
            picture,
            next_frame: ClipFrame::at(next),
            remaining_hold: FrameWord(remaining),
        }),
    ))
}
fn puffs_value(s: &State, frames: &[ExhaustFrame]) -> Vec<PuffRecord> {
    s.exhaust
        .iter()
        .enumerate()
        .filter_map(|(position, e)| match e {
            ExhaustSlot::Puff(p) => Some(PuffRecord {
                slot: position,
                x: p.position.x,
                y: p.position.y,
                age: exhaust_age(p, frames),
            }),
            ExhaustSlot::Free => None,
        })
        .collect()
}
fn intro_state(r: &IntroStateRecord, missile: &MissileContent) -> Result<State, String> {
    let mut s = empty_state();
    s.count = ShotCount(r.count.unwrap_or(0));
    s.cooldown = FrameWord(r.cooldown.unwrap_or(0));
    for v in r.shots.iter().flatten() {
        let (slot, shot) = intro_shot(v)?;
        s.slots[slot] = shot;
    }
    for v in r.puffs.iter().flatten() {
        let (position, puff) = intro_puff(v, plume_frames(missile))?;
        s.exhaust[position] = puff;
    }
    Ok(s)
}
fn intro_aim<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Option<MuzzleAim>, D::Error> {
    Option::<String>::deserialize(reader)?
        .as_deref()
        .map(aim)
        .transpose()
        .map_err(serde::de::Error::custom)
}

fn intro_input(r: &IntroInputRecord, mode: UpdateMode) -> UpdateInput {
    let drift = r.drift.unwrap_or(0).cast_unsigned();
    let flat = offset(MISSILE_ORIGIN);
    let aim = r.aim.unwrap_or(MuzzleAim::Aimed(FiringDirection::Left));
    let width = r.width_screens.unwrap_or(1);
    let cannon = CannonInput {
        shoot: r.shoot.unwrap_or(ShootButton::Up),
        new_press: r.new_press.unwrap_or(ShootPress::None),
        previous_new_press: r.previous_new_press.unwrap_or(ShootPress::None),
        muzzle: Muzzle {
            aim,
            lift: 0,
            stationary: EnumMap::from_fn(|_| flat),
            moving: EnumMap::from_fn(|_| flat),
        },
        previous_muzzle: MuzzleAim::Forbidden,
        muzzle_motion: MuzzleMotion::Stationary,
        pending_aim: None,
        centre: SamusCentre(Pair {
            x: r.x.unwrap_or(SAMUS_X),
            y: r.y.unwrap_or(SAMUS_Y),
        }),
    };
    let mut inheritance = Inheritance::stationary();
    inheritance.left.whole = drift.wrapping_shr(BYTE);
    inheritance.camera_vertical_fraction = PixelFraction((drift & BYTE_MASK).wrapping_shl(BYTE));
    UpdateInput {
        mode,
        clock: CannonClock::Running,
        cannon,
        inheritance,
        camera: ScreenOrigin(axes([0, 0])),
        room: RoomScreens(axes([width, width])),
    }
}
fn intro_update(r: &IntroUpdateBefore) -> Result<IntroUpdateAfter, String> {
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let mut s = intro_state(&r.state, &content.missile)?;
    let mode = match r.mode.as_deref().unwrap_or("CannonAndShots") {
        "CannonAndShots" => Some(UpdateMode::CannonAndShots),
        "ShotsOnly" => Some(UpdateMode::ShotsOnly),
        "Hold" => None,
        _ => return Err("unknown mode".into()),
    };
    let input = intro_input(&r.input, mode.unwrap_or(UpdateMode::ShotsOnly));
    let supply = intro_supply(r);
    let mut world = ScriptedWorld::new(Vec::new());
    world.point_response = r.point_response.unwrap_or(ContactResponse::Passes);
    let outcome = match mode {
        Some(_) => IntroFightTurn::new(&input, &content, Rules::REFERENCE, &mut world)
            .update(&mut s, supply)
            .unwrap(),
        None => IntroFightUpdate {
            events: Vec::new(),
            candidates: Vec::new(),
        },
    };
    let hit = match r.hit_slot {
        Some(index) => {
            if encounter_hit(&mut s, slot(index)?, &content.missile) {
                Some(index)
            } else {
                None
            }
        }
        None => None,
    };
    assert_eq!(s, roundtrip(&s)?, "complete State serde roundtrip");
    Ok(IntroUpdateAfter {
        hit,
        ..intro_outcome(&s, &outcome, &world, &content.missile).with_ammo(supply.ammo)
    })
}
fn intro_supply(r: &IntroUpdateBefore) -> MissileSupply {
    MissileSupply {
        release: r.release.unwrap_or(MissileRelease::Allowed),
        selection: r.selection.unwrap_or(MissileSelection::Selected),
        ammo: r.ammo.unwrap_or(MISSILE_AMMO),
    }
}
fn intro_outcome(
    s: &State,
    outcome: &IntroFightUpdate,
    world: &ScriptedWorld,
    missile: &MissileContent,
) -> IntroUpdateAfter {
    let events = &outcome.events;
    let debit = events.iter().filter(|e| **e == Event::MissileDebit).count();
    let protection = events
        .iter()
        .find_map(|e| {
            if let Event::Protection(n) = e {
                Some(n.0)
            } else {
                None
            }
        })
        .unwrap_or(0);
    let sounds = events
        .iter()
        .filter_map(|event| match event {
            Event::FireSound { slot, .. } => Some(format!("FireSound({slot:?})")),
            Event::ImpactSound { slot, .. } => Some(format!("ImpactSound({slot:?})")),
            Event::Protection(_)
            | Event::PendingAimConsumed
            | Event::Trail { .. }
            | Event::MissileDebit
            | Event::ClearSelection
            | Event::PuffRequest { .. } => None,
        })
        .collect::<Vec<_>>();
    let exhaust = events
        .iter()
        .filter_map(|e| {
            if let Event::PuffRequest { slot, centre, .. } = e {
                Some([
                    slot_number(*slot),
                    usize::from(centre.x),
                    usize::from(centre.y),
                ])
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let contacts = world
        .points
        .iter()
        .map(|(slot, c)| [slot_number(*slot), usize::from(c.x), usize::from(c.y)])
        .collect::<Vec<_>>();
    let candidates = outcome
        .candidates
        .iter()
        .map(|c| [slot_number(c.slot), usize::from(c.whole_x)])
        .collect::<Vec<_>>();
    let shots = s
        .slots
        .iter()
        .filter_map(|(slot, shot)| intro_shot_value(slot, shot))
        .collect::<Vec<_>>();
    IntroUpdateAfter {
        ammo: None,
        cooldown: Some(s.cooldown.0),
        count: Some(s.count.0),
        debit: Some(debit),
        protection: Some(protection),
        sounds: Some(sounds),
        contacts: Some(contacts),
        candidates: Some(candidates),
        shots: Some(shots),
        selection: Some(if events.contains(&Event::ClearSelection) {
            SelectionChange::Cleared
        } else {
            SelectionChange::Retained
        }),
        exhaust: Some(exhaust),
        puffs: Some(puffs_value(s, plume_frames(missile))),
        hit: None,
    }
}
impl IntroUpdateAfter {
    fn with_ammo(mut self, ammo: u16) -> Self {
        self.ammo = Some(usize::from(ammo).saturating_sub(self.debit.unwrap_or(0)));
        self
    }
}
fn intro_draw(r: &IntroDrawBefore) -> Result<IntroDrawAfter, String> {
    let missile = missile_content();
    let mut s = intro_state(&r.state, &missile)?;
    let view = ScreenOrigin(axes(r.view.unwrap_or([0, 0])));
    let mut drawn = Vec::new();
    for _ in 0..r.visits {
        drawn.extend(batch_rows(intro_pictures(&mut s, view, &missile)));
    }
    Ok(IntroDrawAfter {
        pictures: Some(drawn),
        puffs: Some(puffs_value(&s, plume_frames(&missile))),
    })
}
fn intro_presented(r: &IntroPresentationBefore) -> Result<IntroPresentationAfter, String> {
    let missile = missile_content();
    let mut s = intro_state(&r.state, &missile)?;
    let view = ScreenOrigin(axes(r.view.unwrap_or([0, 0])));
    let IntroPresentation { first, second } = intro_presentation(&mut s, view, &missile);
    Ok(IntroPresentationAfter {
        batches: Some([batch_rows(first), batch_rows(second)]),
        puffs: Some(puffs_value(&s, plume_frames(&missile))),
    })
}
fn batch_rows(p: IntroPictures) -> Vec<(String, u16, u16)> {
    let missiles = p.missiles.into_iter().map(|i| (i.picture, i.screen));
    let exhaust = p.exhaust.into_iter().map(|i| (i.picture, i.screen));
    missiles
        .chain(exhaust)
        .map(|(picture, screen)| (picture.0, screen.0.x, screen.0.y))
        .collect()
}
fn body(r: &BodyRecord) -> Result<ShotBody, String> {
    let mut body = ShotBody {
        kind: ShotKind::Beam,
        position: axes(r.position.unwrap_or(TEST_POSITION).map(FixedPosition)),
        heading: r.heading.unwrap_or(FiringDirection::Right),
        speed: axes(
            r.speed
                .unwrap_or([0, 0])
                .map(|v| BeamSpeed(v.cast_signed())),
        ),
        radius: radius(r.radius.unwrap_or(TEST_RADIUS)),
        damage: Damage::try_from(r.damage.unwrap_or(TEST_DAMAGE))
            .map_err(|error| error.to_string())?,
        trail: FrameWord(r.trail.unwrap_or(0)),
        clip: ClipId(r.clip.as_deref().unwrap_or("Power").to_owned()),
        next_frame: ClipFrame::at(r.next.unwrap_or(0)),
        remaining_hold: FrameWord(r.remaining.unwrap_or(1)),
        picture: optional_picture(r.picture.as_deref().unwrap_or("None").to_owned()),
        trail_appearance: optional_appearance(r.appearance.as_deref().unwrap_or("None").to_owned()),
    };
    if let Some(centre) = r.centre {
        body.position = axes(centre.map(|v| FixedPosition::from_parts(v, PixelFraction(0))));
    }
    Ok(body)
}
fn shot(r: &ShotRecord) -> Result<ShotState, String> {
    if r.phase == "Free" {
        let free_keys = BodyRecord {
            trail: r.body.trail,
            ..BodyRecord::default()
        };
        if r.consumed.is_some() || r.body != free_keys {
            return Err("a free slot holds only its trail and retained fraction".into());
        }
        return Ok(ShotState::Free {
            trail: FrameWord(r.body.trail.unwrap_or(0)),
            retained_fraction: axes(r.retained_fraction.unwrap_or([0, 0]).map(PixelFraction)),
        });
    }
    if r.retained_fraction.is_some() {
        return Err("only a free slot retains a fraction".into());
    }
    let body = body(&r.body)?;
    match r.phase.as_str() {
        "Flying" => Ok(ShotState::Flying {
            body,
            consumed: r.consumed.unwrap_or(ShotConsumption::Available),
        }),
        "Impact" if r.consumed.is_none() => Ok(ShotState::Impact { body }),
        _ => Err(format!("unknown phase {} or fields", r.phase)),
    }
}
fn state(r: &StateRecord) -> Result<State, String> {
    let mut s = empty_state();
    s.cooldown = FrameWord(r.cooldown);
    s.count = ShotCount(r.count);
    if r.slots.len() != TEST_SLOTS {
        return Err("expected five slots".into());
    }
    for (i, v) in r.slots.iter().enumerate() {
        s.slots[slot(i)?] = shot(v)?;
    }
    Ok(s)
}
fn empty_state() -> State {
    State::newly_created()
}
fn flying_alone(body: ShotBody) -> State {
    let mut s = empty_state();
    s.count = ShotCount(1);
    s.slots[ShotSlot::Slot0] = ShotState::Flying {
        body,
        consumed: ShotConsumption::Available,
    };
    s
}
fn creation(r: &CreatedBefore) -> Result<CreatedAfter, String> {
    let missile = missile_content();
    let mut replaced = state(&r.state)?;
    for v in &r.puffs {
        let (position, puff) = intro_puff(v, plume_frames(&missile))?;
        replaced.exhaust[position] = puff;
    }
    let made = State::newly_created();
    Ok(CreatedAfter {
        state: state_value(&made),
        puffs: puffs_value(&made, plume_frames(&missile)),
        events: Vec::new(),
    })
}
fn validate_state(s: &State, content: &PowerBeam) -> Result<(), String> {
    for shot in s.slots.values() {
        let Some(body) = shot.body() else {
            continue;
        };
        let clip = content.clips.get(&body.clip).ok_or("missing body clip")?;
        if body.next_frame.index() > clip.frames.len() {
            return Err("invalid restored next frame".into());
        }
    }
    Ok(())
}
fn slot_number(s: ShotSlot) -> usize {
    s.into_usize()
}
fn phase(s: &ShotState) -> &'static str {
    match s {
        ShotState::Free { .. } => "Free",
        ShotState::Flying { .. } => "Flying",
        ShotState::Impact { .. } => "Impact",
    }
}
fn body_value(b: &ShotBody) -> BodyRecord {
    BodyRecord {
        heading: Some(b.heading),
        position: Some(pair(b.position).map(|v| v.0)),
        speed: Some(pair(b.speed).map(|v| v.0.cast_unsigned())),
        radius: Some(pair(b.radius).map(|v| v.0)),
        damage: Some(b.damage.get()),
        trail: Some(b.trail.0),
        clip: Some(b.clip.0.clone()),
        remaining: Some(b.remaining_hold.0),
        next: Some(b.next_frame.index()),
        picture: Some(name_or_none(b.picture.as_ref().map(|v| &v.0))),
        appearance: Some(name_or_none(b.trail_appearance.as_ref().map(|v| &v.0))),
        centre: None,
    }
}
fn name_or_none(name: Option<&String>) -> String {
    let Some(name) = name else {
        return "None".to_owned();
    };
    name.clone()
}
fn body_after(b: &ShotBody, shot: &ShotState) -> BodyAfter {
    let r = body_value(b);
    BodyAfter {
        heading: r.heading,
        position: r.position,
        speed: r.speed,
        radius: r.radius,
        damage: r.damage,
        trail: r.trail,
        clip: r.clip,
        remaining: r.remaining,
        next: r.next,
        picture: r.picture,
        appearance: r.appearance,
        phase: Some(phase(shot).into()),
        ..BodyAfter::default()
    }
}
fn shot_value(s: &ShotState) -> ShotRecord {
    match s {
        ShotState::Free {
            trail,
            retained_fraction,
        } => ShotRecord {
            phase: phase(s).into(),
            consumed: None,
            retained_fraction: Some(pair(*retained_fraction).map(|v| v.0)),
            body: BodyRecord {
                trail: Some(trail.0),
                ..BodyRecord::default()
            },
        },
        ShotState::Flying { body, consumed } => ShotRecord {
            phase: phase(s).into(),
            consumed: Some(*consumed),
            retained_fraction: None,
            body: body_value(body),
        },
        ShotState::Impact { body } => ShotRecord {
            phase: phase(s).into(),
            consumed: None,
            retained_fraction: None,
            body: body_value(body),
        },
    }
}
fn state_value(s: &State) -> StateRecord {
    StateRecord {
        cooldown: s.cooldown.0,
        count: s.count.0,
        slots: s.slots.values().map(shot_value).collect(),
    }
}
fn event_value(e: &Event) -> EventRecord {
    match e {
        Event::FireSound { slot, offer } => {
            assert_eq!(*offer, EffectOffer::usual(CueId::Beam));
            EventRecord::FireSound {
                slot: slot_number(*slot),
            }
        }
        Event::Protection(n) => EventRecord::Protection { updates: n.0 },
        Event::PendingAimConsumed => EventRecord::PendingAimConsumed,
        Event::ImpactSound { slot, offer } => {
            assert_eq!(*offer, EffectOffer::usual(CueId::BeamImpact));
            EventRecord::ImpactSound {
                slot: slot_number(*slot),
            }
        }
        Event::Trail {
            slot,
            position,
            picture,
            appearance,
        } => EventRecord::Trail {
            slot: slot_number(*slot),
            position: pair(*position).map(|v| v.0),
            picture: name_or_none(picture.as_ref().map(|v| &v.0)),
            appearance: name_or_none(appearance.as_ref().map(|v| &v.0)),
        },
        Event::MissileDebit => EventRecord::MissileDebit,
        Event::ClearSelection => EventRecord::ClearSelection,
        Event::PuffRequest {
            slot,
            centre,
            appearance,
        } => EventRecord::PuffRequest {
            slot: slot_number(*slot),
            centre: pair(*centre),
            appearance: name_or_none(appearance.as_ref().map(|v| &v.0)),
        },
    }
}
#[derive(Clone)]
struct ScriptedWorld {
    responses: Vec<Vec<ContactResponse>>,
    visits: Vec<(Contact, Vec<u16>)>,
    point_response: ContactResponse,
    points: Vec<(ShotSlot, Pair<u16>)>,
}
impl ScriptedWorld {
    fn new(responses: Vec<Vec<ContactResponse>>) -> Self {
        Self {
            responses,
            visits: Vec::new(),
            point_response: ContactResponse::Passes,
            points: Vec::new(),
        }
    }
}
impl World for ScriptedWorld {
    type Refusal = std::convert::Infallible;

    fn contact_point(
        &mut self,
        slot: ShotSlot,
        centre: Pair<u16>,
    ) -> Result<ContactResponse, Self::Refusal> {
        self.points.push((slot, centre));
        Ok(self.point_response)
    }
    fn contact_cell(
        &mut self,
        contact: &Contact,
        cell: u16,
    ) -> Result<ContactResponse, Self::Refusal> {
        if cell == 0 {
            self.visits.push((*contact, Vec::new()));
        }
        let index = self.visits.len().saturating_sub(1);
        if let Some((_, visited)) = self.visits.last_mut() {
            visited.push(cell);
        }
        Ok(self
            .responses
            .get(index)
            .and_then(|r| r.get(usize::from(cell)))
            .copied()
            .unwrap_or(ContactResponse::Passes))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RefusingWorld {
    refuse_at: Option<usize>,
    answers: Vec<ContactResponse>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RefusedAt(usize);

impl RefusingWorld {
    fn answer(&mut self, response: ContactResponse) -> Result<ContactResponse, RefusedAt> {
        let index = self.answers.len();
        self.answers.push(response);
        let Some(refuse_at) = self.refuse_at else {
            return Ok(response);
        };
        assert!(index <= refuse_at, "query after refusal");
        if index == refuse_at {
            return Err(RefusedAt(index));
        }
        Ok(response)
    }
}

impl World for RefusingWorld {
    type Refusal = RefusedAt;

    fn contact_cell(&mut self, _: &Contact, _: u16) -> Result<ContactResponse, Self::Refusal> {
        self.answer(ContactResponse::Passes)
    }

    fn contact_point(
        &mut self,
        _: ShotSlot,
        _: Pair<u16>,
    ) -> Result<ContactResponse, Self::Refusal> {
        self.answer(ContactResponse::Blocks)
    }
}

#[test]
fn refused_beam_contact_leaves_the_whole_turn_available_for_retry() {
    let centre = [128, 128];
    let input = input(&InputRecord {
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            centre: Some(centre),
            pending: Some(FiringDirection::Right),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })
    .unwrap();
    let content = invented_content(radius(TEST_RADIUS));
    let mut before = empty_state();
    before.cooldown = FrameWord(1);
    let run = |state: &mut State, world: &mut RefusingWorld| {
        BeamTurn::new(&input, &content, Rules::REFERENCE, world).update(state)
    };
    let mut accepted_world = RefusingWorld::default();
    let mut accepted = before.clone();
    let events = run(&mut accepted, &mut accepted_world).unwrap();
    assert_eq!(accepted_world.answers, vec![ContactResponse::Passes; 4]);
    assert_eq!(accepted.count, ShotCount(1));
    assert_eq!(accepted.cooldown, FrameWord(HELD_SPACING));
    assert_eq!(
        events,
        [
            Event::FireSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::Beam),
            },
            Event::Protection(PROTECTION),
            Event::PendingAimConsumed
        ]
    );

    let contact = Contact {
        slot: ShotSlot::Slot0,
        heading: FiringDirection::Right,
        axis: Axis::Horizontal,
        centre: axes(centre),
        radius: radius(TEST_RADIUS),
        leading_boundary: 130,
        perpendicular_start: 126,
        cell_count: 2,
    };
    for ordinal in [0, 1] {
        let mut state = before.clone();
        let mut world = RefusingWorld {
            refuse_at: Some(usize::from(ordinal)),
            ..RefusingWorld::default()
        };
        let world_before = world.clone();
        assert_eq!(
            run(&mut state, &mut world),
            Err(ContactRefusal::Cell {
                contact,
                ordinal,
                reason: RefusedAt(usize::from(ordinal)),
            })
        );
        assert_eq!(state, before);
        assert_eq!(world, world_before);
        world.refuse_at = None;
        assert_eq!(run(&mut state, &mut world), Ok(events.clone()));
        assert_eq!(state, accepted);
        assert_eq!(world, accepted_world);
    }
}

#[test]
fn refused_intro_point_restores_the_complete_and_spaced_turns() {
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let input = intro_input(
        &IntroInputRecord {
            new_press: Some(ShootPress::New),
            ..IntroInputRecord::default()
        },
        UpdateMode::CannonAndShots,
    );
    let supply = MissileSupply {
        release: MissileRelease::Allowed,
        selection: MissileSelection::OneShot,
        ammo: 1,
    };
    let mut before = empty_state();
    before.cooldown = FrameWord(1);
    let run = |state: &mut State, world: &mut RefusingWorld, route: WeaponsRoute| {
        let turn = IntroFightTurn::new(&input, &content, Rules::REFERENCE, world);
        match route {
            WeaponsRoute::Complete => turn.update(state, supply),
            WeaponsRoute::Discovery { .. } => {
                space_discovery_release(state).continue_release(turn, state, supply)
            }
        }
    };
    let mut accepted_world = RefusingWorld::default();
    let mut accepted = before.clone();
    let update = run(&mut accepted, &mut accepted_world, WeaponsRoute::Complete).unwrap();
    assert_eq!(accepted_world.answers, [ContactResponse::Blocks]);
    assert_eq!(
        update.events,
        [
            Event::MissileDebit,
            Event::Protection(MISSILE_PROTECTION),
            Event::ClearSelection
        ]
    );
    assert_eq!(update.candidates, Vec::<MissileCandidate>::new());
    for route in [WeaponsRoute::Complete, DISCOVERY] {
        let mut state = before.clone();
        let mut world = RefusingWorld {
            refuse_at: Some(0),
            ..RefusingWorld::default()
        };
        let world_before = world.clone();
        assert_eq!(
            run(&mut state, &mut world, route),
            Err(ContactRefusal::Point {
                slot: ShotSlot::Slot0,
                centre: axes([20, 27]),
                reason: RefusedAt(0),
            })
        );
        assert_eq!(state, before);
        assert_eq!(world, world_before);
        world.refuse_at = None;
        assert_eq!(run(&mut state, &mut world, route), Ok(update.clone()));
        assert_eq!(state, accepted);
        assert_eq!(world, accepted_world);
    }
}

fn contact_value((c, visited): &(Contact, Vec<u16>)) -> ContactRecord {
    ContactRecord {
        slot: slot_number(c.slot),
        heading: c.heading,
        axis: format!("{:?}", c.axis),
        centre: pair(c.centre),
        radius: pair(c.radius).map(|v| v.0),
        leading: c.leading_boundary,
        start: c.perpendicular_start,
        count: c.cell_count,
        visited: visited.clone(),
    }
}
fn input(r: &InputRecord) -> Result<UpdateInput, String> {
    let mode = match r.mode.as_deref().unwrap_or("CannonAndShots") {
        "CannonAndShots" => UpdateMode::CannonAndShots,
        "ShotsOnly" => UpdateMode::ShotsOnly,
        _ => return Err("unknown mode".into()),
    };
    Ok(UpdateInput {
        mode,
        clock: r.clock.unwrap_or_default(),
        cannon: cannon(&r.cannon)?,
        inheritance: inheritance(&r.inheritance),
        camera: ScreenOrigin(axes(r.camera.unwrap_or([0, 0]))),
        room: RoomScreens(axes(r.room_screens.unwrap_or(TEST_ROOM))),
    })
}
fn complete(r: &UpdateBefore, rules: Rules) -> Result<UpdateAfter, String> {
    let mut s = state(&r.state)?;
    let i = input(&r.input)?;
    let c = content(&r.content)?;
    validate_state(&s, &c)?;
    let mut world = ScriptedWorld::new(r.world.clone().unwrap_or_default());
    let events = BeamTurn::new(&i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    for index in r.input.consumed_slots.iter().flatten() {
        s.consume(slot(*index)?);
    }
    assert_eq!(s, roundtrip(&s)?, "complete State serde roundtrip");
    Ok(UpdateAfter {
        state: state_value(&s),
        events: events.iter().map(event_value).collect(),
        contacts: world.visits.iter().map(contact_value).collect(),
    })
}
fn spawning(r: &SpawnBefore) -> Result<SpawnAfter, String> {
    let cinput = cannon(&r.cannon)?;
    let mut state = empty_state();
    state.cooldown = FrameWord(r.cooldown);
    state.count = ShotCount(r.count);
    let mut content = invented_content(radius(r.radius));
    content.damage = Damage::try_from(r.damage).map_err(|error| error.to_string())?;
    for (i, d) in r.damages.into_iter().enumerate() {
        if d != 0 {
            state.slots[slot(i)?] = ShotState::Flying {
                body: body(&BodyRecord {
                    damage: Some(d),
                    ..BodyRecord::default()
                })?,
                consumed: ShotConsumption::Available,
            };
        }
    }
    update_spacing(
        &mut state.cooldown,
        UpdateMode::CannonAndShots,
        CannonClock::Running,
    );
    let mut events = Vec::new();
    let spawned = prepare_shot(&mut state, &cinput, &content, &mut events);
    let out = SpawnAfter {
        launch: Some(CannonLaunch::NoShot),
        cooldown: Some(state.cooldown.0),
        count: Some(state.count.0),
        ..SpawnAfter::default()
    };
    let Some(s) = spawned else {
        assert!(events.is_empty(), "a refused beam spawn emits no events");
        return Ok(out);
    };
    let b = state.slots[s]
        .body()
        .ok_or("the spawned shot has no body")?;
    let protection = events
        .iter()
        .find_map(|e| {
            if let Event::Protection(n) = e {
                Some(n.0)
            } else {
                None
            }
        })
        .ok_or("missing protection request")?;
    Ok(SpawnAfter {
        launch: Some(CannonLaunch::Spawned(slot_number(s))),
        heading: Some(b.heading),
        centre: Some([b.position.x.integer(), b.position.y.integer()]),
        pending_aim: Some(if events.contains(&Event::PendingAimConsumed) {
            PendingAimUse::Consumed
        } else {
            PendingAimUse::Unused
        }),
        trail: Some(b.trail.0),
        damage: Some(b.damage.get()),
        remaining: Some(b.remaining_hold.0),
        next: Some(b.next_frame.index()),
        radius: Some(pair(b.radius).map(|v| v.0)),
        fire_sound: Some(
            if events.contains(&Event::FireSound {
                slot: s,
                offer: EffectOffer::usual(CueId::Beam),
            }) {
                ShotSound::Requested
            } else {
                ShotSound::Silent
            },
        ),
        invincibility: Some(protection),
        ..out
    })
}
fn origin(r: &CannonRecord) -> Result<OriginAfter, String> {
    let input = cannon(r)?;
    Ok(match cannon_origin(&input) {
        Some((h, c)) => OriginAfter {
            origin: Some(if input.pending_aim.is_some() {
                OriginSource::PendingAim
            } else {
                OriginSource::CurrentAim
            }),
            heading: Some(h),
            centre: Some(pair(c.0)),
        },
        None => OriginAfter {
            origin: Some(OriginSource::NoOrigin),
            ..OriginAfter::default()
        },
    })
}
fn drift(r: &DriftBefore) -> DriftAfter {
    let speed = inherited_motion(r.heading, inheritance(&r.inheritance));
    DriftAfter {
        speed: Some(pair(speed).map(|v| v.0.cast_unsigned())),
    }
}
fn flight(r: &BodyRecord, rules: Rules) -> Result<MotionAfter, String> {
    let mut b = body(r)?;
    accelerate(&mut b, rules);
    let aim = b.heading.axes();
    if aim.x != 0 {
        b.position.x.move_by(b.speed.x);
    }
    if aim.y != 0 {
        b.position.y.move_by(b.speed.y);
    }
    Ok(MotionAfter {
        position: Some(pair(b.position).map(|v| v.0)),
        speed: Some(pair(b.speed).map(|v| v.0.cast_unsigned())),
        contact_axes: None,
    })
}
fn probe(r: &ProbeBefore) -> Result<MotionAfter, String> {
    let response = r.response.unwrap_or(ContactResponse::Passes);
    let mut b = body(&r.body)?;
    b.radius = radius([0, 0]);
    let mut shot = ShotState::Flying {
        body: b,
        consumed: ShotConsumption::Available,
    };
    let input = input(&InputRecord::default())?;
    let mut world = ScriptedWorld::new(Vec::from([
        Vec::from_iter(std::iter::repeat_n(response, 16)),
        Vec::from_iter(std::iter::repeat_n(response, 16)),
    ]));
    let content = invented_content(radius([0, 0]));
    BeamTurn::new(&input, &content, Rules::REFERENCE, &mut world)
        .0
        .muzzle_contact(&mut shot, ShotSlot::Slot0);
    let b = shot.body().ok_or("probe lost body")?;
    Ok(MotionAfter {
        position: Some(pair(b.position).map(|v| v.0)),
        speed: Some(pair(b.speed).map(|v| v.0.cast_unsigned())),
        contact_axes: Some(
            world
                .visits
                .iter()
                .map(|(c, _)| format!("{:?}", c.axis))
                .collect(),
        ),
    })
}
fn contact(r: &ContactBefore) -> Result<ContactAfter, String> {
    let axis = match r.axis.as_str() {
        "Horizontal" => Axis::Horizontal,
        "Vertical" => Axis::Vertical,
        _ => return Err("unknown axis".into()),
    };
    let along = r.centre;
    let perpendicular = r.perpendicular;
    let rad = Radius(r.radius);
    let across = Radius(r.perpendicular_radius);
    let speed = BeamSpeed(r.speed.cast_signed());
    let screens = r.screens;
    let (centre, radius) = match axis {
        Axis::Horizontal => (
            Pair {
                x: along,
                y: perpendicular,
            },
            Pair { x: rad, y: across },
        ),
        Axis::Vertical => (
            Pair {
                x: perpendicular,
                y: along,
            },
            Pair { x: across, y: rad },
        ),
    };
    let edge = edge_geometry(centre, radius, speed, axis);
    let mut b = body(&BodyRecord::default())?;
    b.position = Pair {
        x: FixedPosition::from_parts(centre.x, PixelFraction(0)),
        y: FixedPosition::from_parts(centre.y, PixelFraction(0)),
    };
    b.radius = radius;
    b.speed = Pair { x: speed, y: speed };
    let mut world = ScriptedWorld::new(Vec::from([r.responses.clone().unwrap_or_default()]));
    let (response, visited) =
        match b.contact(ShotSlot::Slot0, axis, RoomScreens(axes([screens, screens]))) {
            Some(contact) => {
                let response = contact_response(&contact, &mut world).unwrap();
                let visited = match world.visits.first() {
                    Some((_, visits)) => visits.clone(),
                    None => Vec::new(),
                };
                (response, visited)
            }
            None => (ContactResponse::Passes, Vec::new()),
        };
    Ok(ContactAfter {
        leading: Some(edge.leading),
        start: Some(edge.start),
        span: Some(edge.span_minus_one),
        visited: Some(visited),
        response: Some(response),
    })
}
fn bursting(r: &BodyRecord) -> Result<BodyAfter, String> {
    let mut shot = ShotState::Flying {
        body: body(r)?,
        consumed: ShotConsumption::Available,
    };
    let mut events = Vec::new();
    burst(
        &mut shot,
        ShotSlot::Slot0,
        &ClipId("Impact".into()),
        &mut events,
    );
    Ok(BodyAfter {
        impact_sound: Some(
            if events.contains(&Event::ImpactSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::BeamImpact),
            }) {
                ShotSound::Requested
            } else {
                ShotSound::Silent
            },
        ),
        ..body_after(shot.body().ok_or("burst lost body")?, &shot)
    })
}
fn diagonal(r: &DiagonalBefore, rules: Rules) -> Result<BodyAfter, String> {
    let response = r.horizontal_response;
    let mut b = body(&r.body)?;
    accelerate(&mut b, rules);
    let mut shot = ShotState::Flying {
        body: b,
        consumed: ShotConsumption::Available,
    };
    let mut world = ScriptedWorld::new(Vec::from([
        Vec::from_iter(std::iter::repeat_n(response, 16)),
        Vec::from_iter(std::iter::repeat_n(ContactResponse::Passes, 16)),
    ]));
    let c = invented_content(radius(TEST_RADIUS));
    let input = input(&InputRecord {
        room_screens: Some(TEST_ROOM),
        ..InputRecord::default()
    })?;
    let mut turn = BeamTurn::new(&input, &c, rules, &mut world);
    turn.0.move_beam(&mut shot, ShotSlot::Slot0).unwrap();
    let events = turn.0.events;
    Ok(BodyAfter {
        impact_sound: Some(
            if events.contains(&Event::ImpactSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::BeamImpact),
            }) {
                ShotSound::Requested
            } else {
                ShotSound::Silent
            },
        ),
        vertical_probe: Some(
            if world.visits.iter().any(|(c, _)| c.axis == Axis::Vertical) {
                VerticalProbe::Visited
            } else {
                VerticalProbe::Skipped
            },
        ),
        ..body_after(shot.body().ok_or("diagonal lost body")?, &shot)
    })
}
fn trail(r: &BodyRecord, rules: Rules) -> Result<TrailAfter, String> {
    let mut b = body(r)?;
    let mut events = Vec::new();
    update_trail(&mut b, ShotSlot::Slot0, rules, &mut events);
    Ok(TrailAfter {
        trail: Some(b.trail.0),
        publication: Some(if events.is_empty() {
            TrailPublication::Waiting
        } else {
            TrailPublication::Emitted
        }),
    })
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Consume,
    Update,
}
fn ending(r: &EndBefore, operation: Ending) -> Result<EndAfter, String> {
    let flying = r.phase == "Flying";
    let mut s = empty_state();
    s.count = ShotCount(r.count.unwrap_or(1));
    s.slots[ShotSlot::Slot0] = shot(&ShotRecord {
        phase: r.phase.clone(),
        consumed: if flying {
            Some(r.consumed.unwrap_or(ShotConsumption::Available))
        } else {
            None
        },
        retained_fraction: None,
        body: BodyRecord {
            trail: Some(r.trail.unwrap_or(0)),
            ..BodyRecord::default()
        },
    })?;
    if operation == Ending::Consume {
        s.consume(ShotSlot::Slot0);
    } else {
        let input = input(&InputRecord {
            mode: Some("ShotsOnly".into()),
            ..InputRecord::default()
        })?;
        let _events = BeamTurn::new(
            &input,
            &invented_content(radius(TEST_RADIUS)),
            Rules::REFERENCE,
            &mut ScriptedWorld::new(Vec::new()),
        )
        .update(&mut s)
        .unwrap();
    }
    let current = &s.slots[ShotSlot::Slot0];
    let spent = matches!(
        current,
        ShotState::Flying {
            consumed: ShotConsumption::Consumed,
            ..
        }
    );
    let actual_trail = match current {
        ShotState::Free { trail, .. } => trail.0,
        ShotState::Flying { body, .. } | ShotState::Impact { body } => body.trail.0,
    };
    Ok(EndAfter {
        phase: Some(phase(current).into()),
        consumed: Some(if spent {
            ShotConsumption::Consumed
        } else {
            ShotConsumption::Available
        }),
        count: Some(s.count.0),
        trail: Some(actual_trail),
    })
}
fn animation(r: &ClipBefore) -> Result<BodyAfter, String> {
    let mut b = body(&r.body)?;
    let c = clip(&r.clip)?;
    if b.next_frame.index() > c.frames.len() {
        return Err("invalid next frame".into());
    }
    let mut content = invented_content(b.radius);
    content.clips.insert(b.clip.clone(), c);
    validate_content(&content)?;
    let removed = update_clip(&mut b, &content.clips);
    let shot = ShotState::Flying {
        body: b,
        consumed: ShotConsumption::Available,
    };
    let b = shot.body().ok_or("clip lost body")?;
    Ok(BodyAfter {
        phase: None,
        clip_step: Some(if removed {
            ClipStep::Remove
        } else {
            ClipStep::Continuing
        }),
        ..body_after(b, &shot)
    })
}
fn mode_observation(r: &SpacingBefore, rules: Rules) -> Result<ModeAfter, String> {
    let mut s = empty_state();
    s.cooldown = FrameWord(r.cooldown);
    s.count = ShotCount(1);
    s.slots[ShotSlot::Slot0] = ShotState::Flying {
        body: body(&BodyRecord {
            remaining: Some(2),
            trail: Some(2),
            speed: Some([1024, 0]),
            ..BodyRecord::default()
        })?,
        consumed: ShotConsumption::Available,
    };
    let before = s.slots[ShotSlot::Slot0].clone();
    let i = input(&InputRecord {
        mode: Some("ShotsOnly".into()),
        clock: Some(r.clock),
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })?;
    let mut world = ScriptedWorld::new(Vec::new());
    let events = BeamTurn::new(
        &i,
        &invented_content(radius(TEST_RADIUS)),
        rules,
        &mut world,
    )
    .update(&mut s)
    .unwrap();
    Ok(ModeAfter {
        cooldown: Some(s.cooldown.0),
        shot_step: Some(if s.slots[ShotSlot::Slot0] == before {
            ShotStep::Held
        } else {
            ShotStep::Advanced
        }),
        fire_sound: Some(
            if events.iter().any(|e| matches!(e, Event::FireSound { .. })) {
                ShotSound::Requested
            } else {
                ShotSound::Silent
            },
        ),
    })
}
fn spacing(r: &SpacingBefore, rules: Rules) -> Result<SpacingAfter, String> {
    let mut s = empty_state();
    s.cooldown = FrameWord(r.cooldown);
    let i = input(&InputRecord {
        clock: Some(r.clock),
        ..InputRecord::default()
    })?;
    let _events = BeamTurn::new(
        &i,
        &invented_content(radius(TEST_RADIUS)),
        rules,
        &mut ScriptedWorld::new(Vec::new()),
    )
    .update(&mut s)
    .unwrap();
    Ok(SpacingAfter {
        cooldown: Some(s.cooldown.0),
    })
}
fn view(r: &ViewBefore) -> ViewAfter {
    ViewAfter {
        lifetime_view: Some(
            if within_lifetime_view(axes(r.centre), ScreenOrigin(axes(r.camera))) {
                LifetimeView::Inside
            } else {
                LifetimeView::Outside
            },
        ),
    }
}
fn draw_view(r: &DrawBefore, s: &State) -> Result<DrawView, String> {
    let origin = ScreenOrigin(axes(r.view_origin));
    match r.view.as_deref().unwrap_or("Normal") {
        "Normal" => Ok(DrawView::Normal(origin)),
        "Rotating" => {
            let mut centres = EnumMap::from_fn(|_| ScreenCentre(axes([0, 0])));
            let mut seen = types::Set::<ShotSlot>::default();
            for (k, v) in r.screen_centres.iter().flatten() {
                let slot = slot(k.parse::<usize>().map_err(|e| e.to_string())?)?;
                centres[slot] = ScreenCentre(axes(*v));
                seen.insert(slot);
            }
            if s.slots
                .iter()
                .any(|(slot, shot)| shot.body().is_some() && !seen.contains(slot))
            {
                return Err("missing transformed centre".into());
            }
            Ok(DrawView::Rotating(centres))
        }
        _ => Err("unknown view".into()),
    }
}
fn draw(r: &DrawBefore) -> Result<DrawAfter, String> {
    let mut s = empty_state();
    for v in &r.slots {
        let b = body(&v.body)?;
        s.slots[slot(v.slot)?] = match v.phase.as_str() {
            "Free" => ShotState::Free {
                trail: FrameWord(0),
                retained_fraction: axes([PixelFraction(0), PixelFraction(0)]),
            },
            "Flying" => ShotState::Flying {
                body: b,
                consumed: v.consumed.unwrap_or(ShotConsumption::Available),
            },
            "Impact" => ShotState::Impact { body: b },
            _ => return Err("unknown phase".into()),
        };
    }
    let view = draw_view(r, &s)?;
    let pictures = pictures(&s, r.flicker, &view);
    let intent = |p: PictureIntent| IntentRecord {
        slot: slot_number(p.slot),
        picture: p.picture.0,
        screen: pair(p.screen.0),
    };
    Ok(DrawAfter {
        flying: pictures.flying.into_iter().map(intent).collect(),
        impact: pictures.impact.into_iter().map(intent).collect(),
    })
}
impl Operation {
    fn check(&self, rules: Rules) -> Result<Option<StateRecord>, String> {
        let id = "after";
        match self {
            Self::Spacing { before, after } => after.check(&spacing(before, rules)?, id),
            Self::Mode { before, after } => after.check(&mode_observation(before, rules)?, id),
            Self::Spawn { before, after } => after.check(&spawning(before)?, id),
            Self::Origin { before, after } => after.check(&origin(before)?, id),
            Self::Drift { before, after } => after.check(&drift(before), id),
            Self::Flight { before, after } => after.check(&flight(before, rules)?, id),
            Self::Probe { before, after } => after.check(&probe(before)?, id),
            Self::Burst { before, after } => after.check(&bursting(before)?, id),
            Self::Contact { before, after } => after.check(&contact(before)?, id),
            Self::Diagonal { before, after } => after.check(&diagonal(before, rules)?, id),
            Self::Trail { before, after } => after.check(&trail(before, rules)?, id),
            Self::View { before, after } => after.check(&view(before), id),
            Self::End { before, after } => after.check(&ending(before, Ending::Update)?, id),
            Self::Consume { before, after } => after.check(&ending(before, Ending::Consume)?, id),
            Self::Clip { before, after } => after.check(&animation(before)?, id),
            Self::Draw { before, after } => same(after, &draw(before)?, id),
            Self::CinematicMissileUpdate { before, after } => {
                after.check(&intro_update(before)?, id)
            }
            Self::CinematicMissileDraw { before, after } => after.check(&intro_draw(before)?, id),
            Self::CinematicMissilePresentation { before, after } => {
                after.check(&intro_presented(before)?, id)
            }
            Self::Created { before, after } => same(&**after, &creation(before)?, id),
            Self::Update { before, after } => {
                let actual = complete(before, rules)?;
                same(&**after, &actual, id)?;
                return Ok(Some(actual.state));
            }
        }?;
        Ok(None)
    }
}
#[test]
fn supplied_vectors() -> Result<(), String> {
    let suite: Suite =
        toml::from_str(&vector_file::read("weapons-projectiles")?).map_err(|e| e.to_string())?;
    assert_eq!(suite.vector.len(), SUPPLIED_CASES);
    let mut failures = Vec::new();
    let mut scenarios = BTreeMap::<String, (u16, StateRecord)>::new();
    for case in &suite.vector {
        if let Source::Recorded { row, cut } = Source::read(&case.source)?
            && !matches!(case.operation, Operation::Created { .. })
        {
            return Err(format!(
                "{}: recorded source {row}:{cut} outside the created vectors",
                case.id
            ));
        }
        let mut rules = Rules::REFERENCE;
        if let Some(Overrides {
            acceleration: Some(a),
            ..
        }) = &case.rules
        {
            rules.acceleration = BeamSpeed(*a);
        }
        if let Some(Overrides {
            trail_interval: Some(t),
            ..
        }) = &case.rules
        {
            rules.trail_interval = FrameWord(*t);
        }
        let linked_state = if let (Some(scenario), Some(step)) = (&case.scenario, case.step)
            && let Some((last_step, last_state)) = scenarios.get(scenario)
        {
            assert_eq!(step, last_step.wrapping_add(1));
            Some(last_state)
        } else {
            None
        };
        match (linked_state, &case.operation) {
            (Some(last_state), Operation::Update { before, .. }) => same(
                &before.state,
                last_state,
                &format!("{}: linked state", case.id),
            )?,
            (Some(_), _) => return Err(format!("{}: missing linked state", case.id)),
            (None, _) => {}
        }
        match (case.operation.check(rules), &case.scenario, case.step) {
            (Ok(Some(s)), Some(scenario), Some(step)) => {
                scenarios.insert(scenario.clone(), (step, s));
            }
            (Ok(_), _, _) => {}
            (Err(e), _, _) => {
                failures.push(format!("{}: {e}; entries {:?}", case.id, case.entries));
            }
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
#[test]
fn intro_fight_lock_shots_only_hit_and_hide() -> Result<(), String> {
    const LOCK_X: u16 = 20;
    const FLIGHT_X: [u16; 3] = [18, 17, 15];
    const PUFF_AT: [u16; 2] = [15, 28];
    const HIT_X: u16 = 12;
    const PUFF_POSITION: usize = 17;
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let supply = MissileSupply {
        release: MissileRelease::Allowed,
        selection: MissileSelection::Selected,
        ammo: MISSILE_AMMO,
    };
    let pressed = IntroInputRecord {
        new_press: Some(ShootPress::New),
        width_screens: Some(0),
        ..IntroInputRecord::default()
    };
    let lock = intro_input(&pressed, UpdateMode::CannonAndShots);
    let shots_only = intro_input(&pressed, UpdateMode::ShotsOnly);
    let mut world = ScriptedWorld::new(Vec::new());
    let mut s = empty_state();
    let mut turn = |s: &mut State, input: &UpdateInput| {
        IntroFightTurn::new(input, &content, Rules::REFERENCE, &mut world)
            .update(s, supply)
            .unwrap()
    };
    let view = ScreenOrigin(axes([0, 0]));
    let released = turn(&mut s, &lock);
    assert_eq!(
        released.events,
        vec![Event::MissileDebit, Event::Protection(MISSILE_PROTECTION)]
    );
    let flying = |slot, whole_x| MissileCandidate { slot, whole_x };
    assert_eq!(released.candidates, vec![flying(ShotSlot::Slot0, LOCK_X)]);
    assert_eq!(s.cooldown, FrameWord(MISSILE_SPACING));
    for expected_x in FLIGHT_X {
        let flown = turn(&mut s, &shots_only);
        assert_eq!(flown.candidates, vec![flying(ShotSlot::Slot0, expected_x)]);
    }
    assert_eq!(
        s.cooldown,
        FrameWord(MISSILE_SPACING),
        "ShotsOnly holds cooldown"
    );
    assert_eq!(s.count, ShotCount(1), "ShotsOnly never releases");
    for _ in 0..2 {
        let drawn = intro_pictures(&mut s, view, &content.missile);
        assert_eq!(drawn.missiles.len(), 1);
        let puff = drawn.exhaust.first().ok_or("missing exhaust picture")?;
        assert_eq!(
            (puff.position, &puff.picture.0, pair(puff.screen.0)),
            (PUFF_POSITION, &"Air1".to_owned(), PUFF_AT)
        );
    }
    let flown = turn(&mut s, &shots_only);
    assert_eq!(flown.candidates, vec![flying(ShotSlot::Slot0, HIT_X)]);
    assert!(encounter_hit(&mut s, ShotSlot::Slot0, &content.missile));
    assert!(!encounter_hit(&mut s, ShotSlot::Slot0, &content.missile));
    let ShotState::Impact { body } = &s.slots[ShotSlot::Slot0] else {
        return Err("the same missile becomes the impact".into());
    };
    assert_eq!(body.picture, Some(PictureId("Dart".into())));
    let mut exhaust_pictures = Vec::new();
    for _ in 0..2 {
        let drawn = intro_pictures(&mut s, view, &content.missile);
        assert!(drawn.missiles.is_empty(), "impacts are omitted");
        exhaust_pictures.extend(drawn.exhaust.into_iter().map(|e| e.picture.0));
    }
    assert_eq!(exhaust_pictures, ["Air1", "Air2"]);
    let burst = turn(&mut s, &shots_only);
    assert_eq!(burst.candidates, vec![]);
    let ShotState::Impact { body } = &s.slots[ShotSlot::Slot0] else {
        return Err("impact continues".into());
    };
    assert_eq!(body.picture, Some(PictureId("Star".into())));
    let hidden = s.clone();
    let ExhaustSlot::Puff(puff) = &hidden.exhaust[PUFF_POSITION] else {
        return Err("exhaust survives the hide".into());
    };
    assert_eq!(exhaust_age(puff, plume_frames(&content.missile)), 3);
    assert_eq!(hidden.count, ShotCount(1));
    Ok(())
}
#[test]
fn power_beam_and_cinematic_missile_offers_at_release_and_impact() {
    let input = intro_input(
        &IntroInputRecord {
            shoot: Some(ShootButton::Held),
            new_press: Some(ShootPress::New),
            ..IntroInputRecord::default()
        },
        UpdateMode::CannonAndShots,
    );
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let mut beam = empty_state();
    let mut beam_world = ScriptedWorld::new(vec![vec![ContactResponse::Blocks]]);
    let beam_events = BeamTurn::new(&input, &content.beam, Rules::REFERENCE, &mut beam_world)
        .update(&mut beam)
        .unwrap();
    assert!(matches!(
        beam.slots[ShotSlot::Slot0],
        ShotState::Impact { .. }
    ));
    assert_eq!(
        beam_events,
        [
            Event::FireSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::Beam),
            },
            Event::Protection(PROTECTION),
            Event::ImpactSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::BeamImpact),
            },
        ],
    );

    let mut missile = empty_state();
    let mut missile_world = ScriptedWorld::new(Vec::new());
    missile_world.point_response = ContactResponse::Blocks;
    let supply = MissileSupply {
        release: MissileRelease::Allowed,
        selection: MissileSelection::Selected,
        ammo: MISSILE_AMMO,
    };
    let result = IntroFightTurn::new(&input, &content, Rules::REFERENCE, &mut missile_world)
        .update(&mut missile, supply)
        .unwrap();
    assert!(matches!(
        missile.slots[ShotSlot::Slot0],
        ShotState::Impact { .. }
    ));
    assert_eq!(
        result.events,
        [Event::MissileDebit, Event::Protection(MISSILE_PROTECTION)]
    );
}

#[test]
fn fresh_muzzle_impact_outside_view() -> Result<(), String> {
    const FAR_CAMERA: [u16; 2] = [500, 500];
    const TEST_CENTRE: [u16; 2] = [100, 200];
    let input = input(&InputRecord {
        camera: Some(FAR_CAMERA),
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            centre: Some(TEST_CENTRE),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })?;
    let content = invented_content(radius(TEST_RADIUS));
    let mut state = empty_state();
    let mut world = ScriptedWorld::new(Vec::from([Vec::from([ContactResponse::Blocks])]));
    let events = BeamTurn::new(&input, &content, Rules::REFERENCE, &mut world)
        .update(&mut state)
        .unwrap();
    let mut expected = empty_state();
    expected.cooldown = FrameWord(HELD_SPACING);
    expected.slots[ShotSlot::Slot0] = ShotState::Free {
        trail: FrameWord(INITIAL_TRAIL),
        retained_fraction: axes([PixelFraction(0), PixelFraction(0)]),
    };
    assert_eq!(state, expected);
    assert_eq!(
        events,
        vec![
            Event::FireSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::Beam),
            },
            Event::Protection(PROTECTION),
            Event::ImpactSound {
                slot: ShotSlot::Slot0,
                offer: EffectOffer::usual(CueId::BeamImpact),
            }
        ]
    );
    let contact = Contact {
        slot: ShotSlot::Slot0,
        heading: FiringDirection::Right,
        axis: Axis::Horizontal,
        centre: axes(TEST_CENTRE),
        radius: radius(TEST_RADIUS),
        leading_boundary: 102,
        perpendicular_start: 198,
        cell_count: 1,
    };
    assert_eq!(world.visits, vec![(contact, vec![0])]);
    Ok(())
}
#[test]
fn unusual_restored_state_and_content() -> Result<(), String> {
    const RESTORED_COUNT: u16 = 32773;
    const REMOVAL_COUNT: u16 = 32768;
    const CLAMP_BOUNDARY: u16 = 32767;
    const WIDE_OFFSET: [i64; 2] = [65543, -65531];
    const WIDE_LIFT: u64 = 65539;
    const EXPECTED_ORIGIN: [u16; 2] = [107, 202];
    const SAMUS_CENTRE: [u16; 2] = [100, 200];
    let cannon = cannon(&CannonRecord {
        centre: Some(SAMUS_CENTRE),
        offset: Some(WIDE_OFFSET),
        lift: Some(WIDE_LIFT),
        shoot: Some(ShootButton::Held),
        ..CannonRecord::default()
    })?;
    assert_eq!(
        cannon_origin(&cannon).map(|(_, centre)| pair(centre.0)),
        Some(EXPECTED_ORIGIN)
    );
    let mut state = empty_state();
    state.count = ShotCount(RESTORED_COUNT);
    let mut content = invented_content(radius(TEST_RADIUS));
    content.damage = Damage::new(0).unwrap();
    content
        .clips
        .get_mut(&ClipId("Power".into()))
        .ok_or("missing invented clip")?
        .frames[0]
        .hold = FrameHold::new(0).unwrap();
    let mut events = Vec::new();
    let first = prepare_shot(&mut state, &cannon, &content, &mut events);
    assert_eq!(first, Some(ShotSlot::Slot0));
    state.cooldown = FrameWord(0);
    let second = prepare_shot(&mut state, &cannon, &content, &mut events);
    assert_eq!(second, first);
    assert_eq!(
        state.count.0,
        RESTORED_COUNT.wrapping_add(1).wrapping_add(1)
    );
    if let Some(body) = state.slots[ShotSlot::Slot0].body_mut() {
        assert!(!update_clip(body, &content.clips));
        assert_eq!(body.remaining_hold, FrameWord(0));
        assert!(!update_clip(body, &content.clips));
        assert_eq!(body.remaining_hold, FrameWord(u16::MAX));
    }
    assert_eq!(state, roundtrip(&state)?);
    state.count = ShotCount(REMOVAL_COUNT);
    remove_shot(&mut state.slots[ShotSlot::Slot0], &mut state.count);
    assert_eq!(state.count, ShotCount(CLAMP_BOUNDARY));
    assert!(toml::from_str::<InputRecord>("unknown_input = true").is_err());
    assert!(toml::from_str::<ViewAfter>("unknown_output = true").is_err());
    let seen = ViewAfter {
        lifetime_view: Some(LifetimeView::Inside),
    };
    assert!(seen.check(&ViewAfter::default(), "strict").is_err());
    let partial = SpacingAfter { cooldown: Some(1) };
    assert!(partial.check(&partial, "partial").is_ok());
    assert!(
        partial
            .check(&SpacingAfter { cooldown: Some(2) }, "partial")
            .is_err()
    );
    let made = creation(&CreatedBefore {
        state: state_value(&empty_state()),
        puffs: Vec::new(),
    })?;
    let with_event = CreatedAfter {
        events: Vec::from([EventRecord::MissileDebit]),
        ..made.clone()
    };
    assert!(same(&made, &with_event, "complete").is_err());
    assert!(
        clip(&ClipRecord {
            frames: vec![],
            ending: "Remove".into(),
            repeat: None,
        })
        .is_err()
    );
    validate_content(&invented_content(radius(TEST_RADIUS)))?;
    Ok(())
}

#[test]
fn ordinary_late_consumption_and_drawing() -> Result<(), String> {
    let initial = body(&BodyRecord {
        trail: Some(1),
        remaining: Some(2),
        next: Some(1),
        picture: Some("Spark".into()),
        appearance: Some("Dots".into()),
        ..BodyRecord::default()
    })?;
    let mut s = flying_alone(initial.clone());
    let i = input(&InputRecord {
        mode: Some("ShotsOnly".into()),
        room_screens: Some([0, 0]),
        ..InputRecord::default()
    })?;
    let c = invented_content(radius(TEST_RADIUS));
    let rules = Rules {
        acceleration: BeamSpeed(0),
        trail_interval: Rules::REFERENCE.trail_interval,
    };
    let mut world = ScriptedWorld::new(Vec::new());
    let mut expected = s.clone();
    let events = BeamTurn::new(&i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    let mut expected_body = initial.clone();
    expected_body.trail = FrameWord(INITIAL_TRAIL);
    expected_body.remaining_hold = FrameWord(1);
    expected.slots[ShotSlot::Slot0] = ShotState::Flying {
        body: expected_body.clone(),
        consumed: ShotConsumption::Available,
    };
    assert_eq!(s, expected);
    assert_eq!(
        events,
        vec![Event::Trail {
            slot: ShotSlot::Slot0,
            position: initial.position,
            picture: initial.picture,
            appearance: initial.trail_appearance
        }]
    );
    assert_eq!(world.visits, vec![]);
    s.consume(ShotSlot::Slot0);
    expected.slots[ShotSlot::Slot0] = ShotState::Flying {
        body: expected_body,
        consumed: ShotConsumption::Consumed,
    };
    assert_eq!(s, expected);
    assert_eq!(
        pictures(&s, FlickerPhase::Odd, &DrawView::Normal(i.camera)),
        PictureIntents {
            flying: vec![PictureIntent {
                slot: ShotSlot::Slot0,
                picture: PictureId("Spark".into()),
                screen: ScreenCentre(axes([100, 200]))
            }],
            impact: vec![],
        }
    );
    let events = BeamTurn::new(&i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    expected.count = ShotCount(0);
    expected.slots[ShotSlot::Slot0] = ShotState::Free {
        trail: FrameWord(INITIAL_TRAIL),
        retained_fraction: axes([PixelFraction(0), PixelFraction(0)]),
    };
    assert_eq!(s, expected);
    assert_eq!(events, vec![]);
    assert_eq!(world.visits, vec![]);
    assert_eq!(
        pictures(&s, FlickerPhase::Odd, &DrawView::Normal(i.camera)),
        PictureIntents {
            flying: vec![],
            impact: vec![]
        }
    );
    Ok(())
}

#[test]
fn ordinary_failed_preparation_and_existing_impact() -> Result<(), String> {
    const RESTORED_COOLDOWN: u16 = 257;
    let i = input(&InputRecord {
        camera: Some([500, 500]),
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            aim: Some("Forbidden".into()),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })?;
    let mut s = empty_state();
    s.cooldown = FrameWord(RESTORED_COOLDOWN);
    s.count = ShotCount(1);
    let initial = body(&BodyRecord {
        clip: Some("Impact".into()),
        remaining: Some(2),
        next: Some(1),
        picture: Some("Old".into()),
        appearance: Some("Dots".into()),
        trail: Some(1),
        ..BodyRecord::default()
    })?;
    s.slots[ShotSlot::Slot0] = ShotState::Impact {
        body: initial.clone(),
    };
    let mut expected = s.clone();
    expected.cooldown = FrameWord(1);
    let mut retained = initial;
    retained.remaining_hold = FrameWord(1);
    expected.slots[ShotSlot::Slot0] = ShotState::Impact { body: retained };
    let mut world = ScriptedWorld::new(Vec::new());
    let events = BeamTurn::new(
        &i,
        &invented_content(radius(TEST_RADIUS)),
        Rules::REFERENCE,
        &mut world,
    )
    .update(&mut s)
    .unwrap();
    assert_eq!(s, expected);
    assert_eq!(events, vec![]);
    assert_eq!(world.visits, vec![]);
    Ok(())
}

#[test]
fn ordinary_countdown_boundaries_and_modes() -> Result<(), String> {
    const SIGNED_NONPOSITIVE: u16 = 32768;
    for (mode, clock) in [
        (UpdateMode::CannonAndShots, CannonClock::Running),
        (UpdateMode::CannonAndShots, CannonClock::Stopped),
        (UpdateMode::ShotsOnly, CannonClock::Running),
        (UpdateMode::ShotsOnly, CannonClock::Stopped),
    ] {
        let body = body(&BodyRecord {
            remaining: Some(0),
            next: Some(1),
            trail: Some(0),
            picture: Some("Spark".into()),
            appearance: Some("Dots".into()),
            ..BodyRecord::default()
        })?;
        let mut s = empty_state();
        s.cooldown = FrameWord(SIGNED_NONPOSITIVE);
        s.count = ShotCount(1);
        s.slots[ShotSlot::Slot0] = ShotState::Flying {
            body,
            consumed: ShotConsumption::Available,
        };
        let mut i = input(&InputRecord {
            room_screens: Some([0, 0]),
            ..InputRecord::default()
        })?;
        i.mode = mode;
        i.clock = clock;
        let mut expected = s.clone();
        let active = mode == UpdateMode::ShotsOnly || clock.running();
        let spaced_cooldown = FrameWord(if clock.running() { 0 } else { FROZEN_HOLD });
        if mode == UpdateMode::CannonAndShots {
            expected.cooldown = spaced_cooldown;
        }
        if active && let Some(b) = expected.slots[ShotSlot::Slot0].body_mut() {
            b.trail = FrameWord(u16::MAX);
            b.remaining_hold = FrameWord(u16::MAX);
        }
        let mut world = ScriptedWorld::new(Vec::new());
        let events = BeamTurn::new(
            &i,
            &invented_content(radius(TEST_RADIUS)),
            Rules {
                acceleration: BeamSpeed(0),
                trail_interval: FrameWord(0),
            },
            &mut world,
        )
        .update(&mut s)
        .unwrap();
        assert_eq!(s, expected, "{mode:?} clock {clock:?}");
        assert_eq!(events, vec![]);
        assert_eq!(world.visits, vec![]);
    }
    Ok(())
}

#[test]
fn ordinary_zero_content_hold_and_trail_interval() -> Result<(), String> {
    let initial = body(&BodyRecord {
        trail: Some(1),
        picture: Some("Old".into()),
        appearance: Some("Dots".into()),
        ..BodyRecord::default()
    })?;
    let mut s = flying_alone(initial.clone());
    let mut c = invented_content(radius(TEST_RADIUS));
    c.clips
        .get_mut(&initial.clip)
        .ok_or("missing invented clip")?
        .frames[0]
        .hold = FrameHold::new(0).unwrap();
    let i = input(&InputRecord {
        mode: Some("ShotsOnly".into()),
        clock: Some(CannonClock::Stopped),
        room_screens: Some([0, 0]),
        ..InputRecord::default()
    })?;
    let rules = Rules {
        acceleration: BeamSpeed(0),
        trail_interval: FrameWord(0),
    };
    let mut expected = s.clone();
    let b = expected.slots[ShotSlot::Slot0]
        .body_mut()
        .ok_or("missing expected body")?;
    b.trail = FrameWord(0);
    b.remaining_hold = FrameWord(0);
    b.next_frame = ClipFrame::at(1);
    b.picture = Some(PictureId("Spark".into()));
    let mut world = ScriptedWorld::new(Vec::new());
    let events = BeamTurn::new(&i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    assert_eq!(s, expected);
    assert_eq!(
        events,
        vec![Event::Trail {
            slot: ShotSlot::Slot0,
            position: initial.position,
            picture: initial.picture,
            appearance: initial.trail_appearance
        }]
    );
    assert_eq!(world.visits, vec![]);
    let b = expected.slots[ShotSlot::Slot0]
        .body_mut()
        .ok_or("missing expected body")?;
    b.trail = FrameWord(u16::MAX);
    b.remaining_hold = FrameWord(u16::MAX);
    let events = BeamTurn::new(&i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    assert_eq!(s, expected);
    assert_eq!(events, vec![]);
    assert_eq!(world.visits, vec![]);
    Ok(())
}

#[test]
fn missile_speed_and_position_wrap_together() -> Result<(), String> {
    let mut shot = body(&BodyRecord::default())?;
    shot.kind = ShotKind::Missile(MissileLaunch::Launched);
    shot.position.x = FixedPosition(0xffff_ff00);
    shot.speed.x = BeamSpeed(i16::MIN);
    missile_travel(&mut shot, Inheritance::stationary());
    assert_eq!(shot.speed.x, BeamSpeed(32_688));
    assert_eq!(shot.position.x, FixedPosition(8_367_872));
    Ok(())
}

#[test]
fn restored_zero_exhaust_hold_wraps() -> Result<(), String> {
    let mut state = empty_state();
    let mut puff = ExhaustPuff {
        position: Pair { x: 0, y: 0 },
        appearance: TrailAppearanceId(PLUME.into()),
        picture: Some(PictureId("Air1".into())),
        next_frame: ClipFrame::at(1),
        remaining_hold: FrameWord(0),
    };
    state.exhaust[0] = ExhaustSlot::Puff(puff.clone());
    let mut state = roundtrip(&state)?;
    let pictures = intro_pictures(
        &mut state,
        ScreenOrigin(Pair { x: 0, y: 0 }),
        &missile_content(),
    );
    assert_eq!(
        pictures.exhaust,
        vec![ExhaustIntent {
            position: 0,
            picture: PictureId("Air1".into()),
            screen: ScreenCentre(puff.position),
        }]
    );
    puff.remaining_hold = FrameWord(u16::MAX);
    assert_eq!(state.exhaust[0], ExhaustSlot::Puff(puff));
    Ok(())
}

#[test]
fn beam_only_update_holds_a_missile() -> Result<(), String> {
    let mut s = empty_state();
    s.count = ShotCount(2);
    let (missile_slot, missile) = intro_shot(&IntroShotRecord {
        slot: Some(1),
        ..IntroShotRecord::default()
    })?;
    s.slots[missile_slot] = missile.clone();
    s.slots[ShotSlot::Slot0] = ShotState::Flying {
        body: body(&BodyRecord {
            remaining: Some(2),
            trail: Some(2),
            ..BodyRecord::default()
        })?,
        consumed: ShotConsumption::Available,
    };
    let beam_before = s.slots[ShotSlot::Slot0].clone();
    let i = input(&InputRecord {
        mode: Some("ShotsOnly".into()),
        room_screens: Some([0, 0]),
        ..InputRecord::default()
    })?;
    let mut world = ScriptedWorld::new(Vec::new());
    let events = BeamTurn::new(
        &i,
        &invented_content(radius(TEST_RADIUS)),
        Rules::REFERENCE,
        &mut world,
    )
    .update(&mut s)
    .unwrap();
    assert_eq!(s.slots[missile_slot], missile);
    assert_ne!(
        s.slots[ShotSlot::Slot0],
        beam_before,
        "the beam still flies"
    );
    assert_eq!(s.count, ShotCount(2));
    assert_eq!(events, vec![]);
    assert_eq!(world.points, vec![]);
    Ok(())
}

fn suite_case(id: &str) -> Result<Operation, String> {
    let suite: Suite =
        toml::from_str(&vector_file::read("weapons-projectiles")?).map_err(|e| e.to_string())?;
    suite
        .vector
        .into_iter()
        .find(|case| case.id == id)
        .map(|case| case.operation)
        .ok_or_else(|| format!("{id}: no such vector"))
}
fn cinematic_vector(id: &str) -> Result<(IntroUpdateBefore, IntroUpdateAfter), String> {
    if let Operation::CinematicMissileUpdate { before, after } = suite_case(id)? {
        Ok((*before, *after))
    } else {
        Err(format!("{id}: not a cinematic missile update"))
    }
}
fn spacing_vector(id: &str) -> Result<(SpacingBefore, SpacingAfter), String> {
    if let Operation::Spacing { before, after } = suite_case(id)? {
        Ok((before, after))
    } else {
        Err(format!("{id}: not a spacing vector"))
    }
}
#[derive(Clone, Copy, Debug)]
enum WeaponsRoute {
    Complete,
    Discovery { spacings: usize },
}
const DISCOVERY: WeaponsRoute = WeaponsRoute::Discovery { spacings: 1 };
struct RouteOutcome {
    state: State,
    update: IntroFightUpdate,
    contacts: Vec<(ShotSlot, Pair<u16>)>,
    observed: IntroUpdateAfter,
    cooldown_after_spacing: Option<FrameWord>,
}
fn cinematic_turn(
    r: &IntroUpdateBefore,
    route: WeaponsRoute,
    supply: MissileSupply,
) -> Result<RouteOutcome, String> {
    assert!(
        r.mode.is_none() && r.hit_slot.is_none(),
        "a time-running cannon-and-shots turn"
    );
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let mut state = intro_state(&r.state, &content.missile)?;
    let input = intro_input(&r.input, UpdateMode::CannonAndShots);
    let mut world = ScriptedWorld::new(Vec::new());
    world.point_response = r.point_response.unwrap_or(ContactResponse::Passes);
    let mut cooldown_after_spacing = None;
    let update = match route {
        WeaponsRoute::Complete => {
            IntroFightTurn::new(&input, &content, Rules::REFERENCE, &mut world)
                .update(&mut state, supply)
                .unwrap()
        }
        WeaponsRoute::Discovery { spacings } => {
            let mut turn = SpacedWeaponsTurn {
                prior_cooldown: state.cooldown,
            };
            for _ in 0..spacings {
                turn = space_discovery_release(&mut state);
            }
            cooldown_after_spacing = Some(state.cooldown);
            turn.continue_release(
                IntroFightTurn::new(&input, &content, Rules::REFERENCE, &mut world),
                &mut state,
                supply,
            )
            .unwrap()
        }
    };
    assert_eq!(state, roundtrip(&state)?, "complete State serde roundtrip");
    let observed = intro_outcome(&state, &update, &world, &content.missile).with_ammo(supply.ammo);
    Ok(RouteOutcome {
        state,
        update,
        contacts: world.points,
        observed,
        cooldown_after_spacing,
    })
}
fn assert_same_turn(complete: &RouteOutcome, discovery: &RouteOutcome, case: &str) {
    assert_eq!(complete.state, discovery.state, "{case}: full State");
    assert_eq!(
        complete.update.events, discovery.update.events,
        "{case}: events"
    );
    assert_eq!(
        complete.update.candidates, discovery.update.candidates,
        "{case}: candidates"
    );
    assert_eq!(complete.contacts, discovery.contacts, "{case}: contacts");
}
fn both_routes(
    r: &IntroUpdateBefore,
    after: &IntroUpdateAfter,
    case: &str,
) -> Result<(RouteOutcome, RouteOutcome), String> {
    let supply = intro_supply(r);
    let complete = cinematic_turn(r, WeaponsRoute::Complete, supply)?;
    let discovery = cinematic_turn(r, DISCOVERY, supply)?;
    after.check(&complete.observed, &format!("{case} complete"))?;
    after.check(&discovery.observed, &format!("{case} discovery"))?;
    assert_same_turn(&complete, &discovery, case);
    Ok((complete, discovery))
}
fn idle_cannon(cooldown: u16) -> IntroUpdateBefore {
    IntroUpdateBefore {
        mode: None,
        release: None,
        selection: None,
        ammo: None,
        point_response: None,
        hit_slot: None,
        state: IntroStateRecord {
            cooldown: Some(cooldown),
            ..IntroStateRecord::default()
        },
        input: IntroInputRecord::default(),
    }
}

#[test]
fn discovery_release_spaces_once_like_the_complete_turn() -> Result<(), String> {
    let (spacing_before, spacing_after) = spacing_vector("W-cool-positive")?;
    assert_eq!(spacing_before.clock, CannonClock::Running);
    spacing_after.check(
        &spacing(&spacing_before, Rules::REFERENCE)?,
        "ordinary update",
    )?;
    let cooled = spacing_after.cooldown.ok_or("W-cool-positive: cooldown")?;
    let idle = idle_cannon(spacing_before.cooldown);
    let idle_after = IntroUpdateAfter {
        cooldown: Some(cooled),
        ..IntroUpdateAfter::default()
    };
    let (cooling, cooling_after) = cinematic_vector("W-missile-cooling")?;
    assert_eq!(cooling.state.cooldown, Some(spacing_before.cooldown));
    for (case, r, after) in [
        ("W-cool-positive", &idle, &idle_after),
        ("W-missile-cooling", &cooling, &cooling_after),
    ] {
        let (complete, discovery) = both_routes(r, after, case)?;
        assert_eq!(
            complete.state.cooldown,
            FrameWord(cooled),
            "{case} complete"
        );
        assert_eq!(
            discovery.cooldown_after_spacing,
            Some(FrameWord(cooled)),
            "{case}: 2 → 1 before the continuation"
        );
        assert_eq!(
            discovery.state.cooldown,
            FrameWord(cooled),
            "{case}: 1 after the continuation"
        );
        let supply = intro_supply(r);
        let skipped = cinematic_turn(r, WeaponsRoute::Discovery { spacings: 0 }, supply)?;
        let twice = cinematic_turn(r, WeaponsRoute::Discovery { spacings: 2 }, supply)?;
        assert_eq!(
            skipped.cooldown_after_spacing,
            Some(FrameWord(2)),
            "{case} skipped"
        );
        assert_eq!(
            twice.cooldown_after_spacing,
            Some(FrameWord(0)),
            "{case} twice"
        );
        assert_eq!(
            skipped.state.cooldown,
            FrameWord(2),
            "{case}: skipping leaves 2"
        );
    }
    let twice = cinematic_turn(
        &idle,
        WeaponsRoute::Discovery { spacings: 2 },
        intro_supply(&idle),
    )?;
    assert_eq!(twice.state.cooldown, FrameWord(0), "spacing twice leaves 0");
    Ok(())
}

#[test]
fn discovery_release_fires_like_the_complete_turn() -> Result<(), String> {
    for case in ["W-missile-press", "W-missile-unselected"] {
        let (r, after) = cinematic_vector(case)?;
        both_routes(&r, &after, case)?;
    }
    Ok(())
}

#[test]
fn discovery_release_fires_with_the_selection_item_controls_leave() -> Result<(), String> {
    for case in ["W-missile-unselected", "W-missile-press"] {
        let (r, _) = cinematic_vector(case)?;
        let at_spacing = intro_supply(&r);
        let left_by_controls = MissileSupply {
            selection: if at_spacing.selection == MissileSelection::Unselected {
                MissileSelection::Selected
            } else {
                MissileSelection::Unselected
            },
            ..at_spacing
        };
        let changed = cinematic_turn(&r, DISCOVERY, left_by_controls)?;
        let kept = cinematic_turn(&r, DISCOVERY, at_spacing)?;
        let complete = cinematic_turn(&r, WeaponsRoute::Complete, left_by_controls)?;
        assert_same_turn(&complete, &changed, case);
        assert_eq!(
            complete.observed, changed.observed,
            "{case}: firing outcome"
        );
        assert_ne!(
            changed.observed, kept.observed,
            "{case}: the new selection decides the shot"
        );
        assert_eq!(
            changed.observed.debit,
            Some(usize::from(
                left_by_controls.selection != MissileSelection::Unselected
            )),
            "{case}: debit follows the new selection"
        );
    }
    Ok(())
}

#[test]
fn discovery_release_moves_shots_like_the_complete_turn() -> Result<(), String> {
    let case = "W-missile-candidate-order";
    let (r, after) = cinematic_vector(case)?;
    assert_eq!(
        r.state.shots.as_ref().map(Vec::len),
        Some(2),
        "two existing shots"
    );
    let (complete, discovery) = both_routes(&r, &after, case)?;
    let expected = Vec::from([
        (ShotSlot::Slot4, axes([33, 27])),
        (ShotSlot::Slot0, axes([18, 27])),
    ]);
    assert_eq!(complete.contacts, expected, "complete contact sequence");
    assert_eq!(discovery.contacts, expected, "discovery contact sequence");
    Ok(())
}

#[test]
fn damage_and_holds_accept_zero_and_the_signed_nonnegative_limit() {
    for value in [0, 32767] {
        assert_eq!(Damage::try_from(value).unwrap().get(), value);
        assert_eq!(FrameHold::try_from(value).unwrap().get(), value);
    }
    assert!(Damage::try_from(32768).is_err());
    assert!(FrameHold::try_from(32768).is_err());
}
