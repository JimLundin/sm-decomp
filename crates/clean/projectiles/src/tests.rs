use super::{
    Axis, BeamSpeed, BeamTurn, CannonClock, CannonInput, Clip, ClipEnding, ClipFrame, ClipId,
    ClipLibrary, ClipProgress, Contact, ContactRefusal, ContactResponse, CueId, Damage, DrawView,
    EXHAUST_POSITIONS, EffectOffer, Event, ExhaustAppearance, ExhaustFrame, ExhaustIntent,
    ExhaustPuff, ExhaustSlot, FROZEN_HOLD, FiringDirection, FixedPosition, FlickerPhase, Frame,
    FrameHold, HELD_SPACING, INITIAL_TRAIL, Inheritance, IntroFightTurn, IntroFightUpdate,
    IntroPictures, IntroPresentation, MISSILE_PROTECTION, MISSILE_SPACING, MissileCandidate,
    MissileContent, MissileLaunch, MissileRelease, MissileSelection, MissileSupply,
    MovementDistance, Muzzle, MuzzleAim, MuzzleMotion, Offset, PROTECTION, Pair, PictureId,
    PictureIntent, PictureIntents, PixelFraction, PowerBeam, PowerClipId, PowerTrailId,
    PreparedShot, Radius, RoomScreens, Rules, SamusCentre, ScreenCentre, ScreenOrigin, ShootButton,
    ShootPress, ShotBody, ShotConsumption, ShotCooldown, ShotCount, ShotKind, ShotOrigin, ShotSlot,
    ShotState, SpacedWeaponsTurn, State, TrailAppearanceId, UpdateInput, UpdateMode, WeaponContent,
    World, WrappingTimer, accelerate, cannon_origin, contact_response, edge_geometry,
    encounter_hit, inherited_motion, intro_pictures, intro_presentation, is_lifetime_visible,
    missile_travel, pictures, prepare_shot, space_discovery_release, update_spacing, update_trail,
};
use collision::ProtectionFrames;
use core::num;
use enum_map::{Enum, EnumMap};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
const TEST_RADIUS: [u8; 2] = [3, 2];
const TEST_POSITION: [u32; 2] = [6_553_600, 13_107_200];
const TEST_DAMAGE: u16 = 12;
const TEST_ROOM: [u16; 2] = [4, 4];
const SUPPLIED_CASES: usize = 140;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    ordinary_power_launch: ordinary_power_exchange::Exchange,
    vector: Vec<Case>,
}
mod ordinary_power_exchange;

fn read_suite() -> Result<Suite, String> {
    let suite: Suite =
        toml::from_str(&vector_file::read("weapons-projectiles")?).map_err(|e| e.to_string())?;
    assert_eq!(suite.vector.len(), SUPPLIED_CASES);
    suite.ordinary_power_launch.validate();
    Ok(suite)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<Overrides>,
    scenario: Option<String>,
    step: Option<u16>,
    operation: Operation,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overrides {
    acceleration: Option<i16>,
    trail_interval: Option<u16>,
}
impl Overrides {
    fn rules(&self) -> Rules {
        Rules {
            acceleration: match self.acceleration {
                Some(acceleration) => BeamSpeed(acceleration),
                None => Rules::REFERENCE.acceleration,
            },
            trail_interval: match self.trail_interval {
                Some(interval) => WrappingTimer(interval),
                None => Rules::REFERENCE.trail_interval,
            },
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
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
            Ok(Self::Constructed)
        } else {
            Self::read_recorded(text)
        }
    }
    fn read_recorded(text: &str) -> Result<Self, String> {
        let (row, cut) = text
            .rsplit_once(':')
            .filter(|(row, _)| !row.is_empty())
            .ok_or_else(|| format!("unknown source {text}"))?;
        let frame_number = cut.parse().map_err(|e| format!("source {text}: cut {e}"))?;
        Ok(Self::Recorded {
            row: row.to_owned(),
            cut: frame_number,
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
                same(self, actual, path)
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
    Axis,
    ShotPhase,
    ShotKind,
    SoundRequest,
    FiringDirection,
    ShotConsumption,
    PuffRecord,
    ClipId,
    PictureId,
    TrailAppearanceId,
    PictureRow
);
macro_rules! items {
    ($($t:ty),* $(,)?) => {$(
        impl Expect for $t {
            fn check(&self, actual: &Self, path: &str) -> Result<(), String> {
                if self.len() == actual.len() {
                    Ok(())
                } else {
                    Err(format!(
                        "{path} expected {} items actual {}",
                        self.len(),
                        actual.len()
                    ))
                }?;
                for (i, (e, a)) in self.iter().zip(actual).enumerate() {
                    e.check(a, &format!("{path}[{i}]"))?;
                }
                Ok(())
            }
        }
    )*};
}
items!(
    [u8; 2],
    [u16; 2],
    [u32; 2],
    [usize; 2],
    [usize; 3],
    [Vec<PictureRow>; 2],
    Vec<u16>,
    Vec<Axis>,
    Vec<SoundRequest>,
    Vec<[usize; 2]>,
    Vec<[usize; 3]>,
    Vec<IntroShotRecord>,
    Vec<PuffRecord>,
    Vec<PictureRow>,
);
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
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum ShotPhase {
    Free,
    Flying,
    Impact,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum SoundRequest {
    Fire(ShotSlot),
    Impact(ShotSlot),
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
    contact_axes: Vec<Axis>,
});
observation!(BodyAfter {
    heading: FiringDirection,
    position: [u32; 2],
    speed: [u16; 2],
    radius: [u8; 2],
    damage: u16,
    trail: u16,
    clip: ClipId,
    remaining: u16,
    next: usize,
    picture: PictureId,
    appearance: TrailAppearanceId,
    phase: ShotPhase,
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
    phase: ShotPhase,
    consumed: ShotConsumption,
    count: u16,
    trail: u16,
});
observation!(IntroShotRecord {
    slot: usize,
    kind: ShotKind,
    phase: ShotPhase,
    x: u32,
    y: u32,
    speed: i16,
    trail: u16,
    damage: u16,
    hold: u16,
    next_frame: usize,
    radius: [u8; 2],
    picture: PictureId,
});
observation!(IntroUpdateAfter {
    ammo: usize,
    cooldown: u16,
    count: u16,
    debit: usize,
    protection: u16,
    sounds: Vec<SoundRequest>,
    contacts: Vec<[usize; 3]>,
    candidates: Vec<[usize; 2]>,
    shots: Vec<IntroShotRecord>,
    selection: SelectionChange,
    exhaust: Vec<[usize; 3]>,
    puffs: Vec<PuffRecord>,
    hit: usize,
});
observation!(IntroDrawAfter {
    pictures: Vec<PictureRow>,
    puffs: Vec<PuffRecord>,
});
observation!(IntroPresentationAfter {
    batches: [Vec<PictureRow>; 2],
    puffs: Vec<PuffRecord>,
});
#[derive(Deserialize)]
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
    clip: Option<ClipId>,
    remaining: Option<u16>,
    next: Option<usize>,
    picture: Option<PictureId>,
    appearance: Option<TrailAppearanceId>,
    centre: Option<[u16; 2]>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct CannonRecord {
    aim: Option<MuzzleAim>,
    previous: Option<MuzzleAim>,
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
    mode: Option<UpdateMode>,
    clock: Option<CannonClock>,
    camera: Option<[u16; 2]>,
    room_screens: Option<[u16; 2]>,
    cannon: CannonRecord,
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
    cannon: CannonRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DriftBefore {
    heading: FiringDirection,
    inheritance: InheritanceRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeBefore {
    response: Option<ContactResponse>,
    body: BodyRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactBefore {
    axis: Axis,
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
    phase: ShotPhase,
    consumed: Option<ShotConsumption>,
    count: Option<u16>,
    trail: Option<u16>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameRecord {
    hold: FrameHold,
    picture: PictureId,
    radius: [u8; 2],
    appearance: Option<TrailAppearanceId>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipRecord {
    frames: Vec<FrameRecord>,
    ending: ClipEnding,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipBefore {
    body: BodyRecord,
    clip: ClipRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedClip {
    id: ClipId,
    clip: ClipRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentRecord {
    damage: u16,
    heading_clips: Option<EnumMap<FiringDirection, ClipId>>,
    clips: Vec<NamedClip>,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct ShotRecord {
    phase: ShotPhase,
    consumed: Option<ShotConsumption>,
    retained_fraction: Option<[u16; 2]>,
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
        picture: Option<PictureId>,
        appearance: Option<TrailAppearanceId>,
    },
    MissileDebit,
    ClearSelection,
    PuffRequest {
        slot: usize,
        centre: [u16; 2],
        appearance: Option<TrailAppearanceId>,
    },
}
#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct ContactRecord {
    slot: usize,
    heading: FiringDirection,
    axis: Axis,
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
    phase: ShotPhase,
    consumed: Option<ShotConsumption>,
    body: BodyRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawBefore {
    flicker: FlickerPhase,
    view: Drawing,
    slots: Vec<DrawSlot>,
}
#[derive(Deserialize)]
enum Drawing {
    Normal([u16; 2]),
    Rotating(HashMap<ShotSlot, [u16; 2]>),
}
#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct IntentRecord {
    slot: usize,
    picture: PictureId,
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
    aim: Option<MuzzleAim>,
    width_screens: Option<u16>,
    shoot: Option<ShootButton>,
    new_press: Option<ShootPress>,
    previous_new_press: Option<ShootPress>,
    x: Option<u16>,
    y: Option<u16>,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum CinematicMode {
    Update(UpdateMode),
    Hold,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntroUpdateBefore {
    mode: Option<CinematicMode>,
    release: Option<MissileRelease>,
    selection: Option<MissileSelection>,
    ammo: Option<u16>,
    point_response: Option<ContactResponse>,
    hit_slot: Option<usize>,
    state: IntroStateRecord,
    input: IntroInputRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntroDrawBefore {
    view: Option<[u16; 2]>,
    visits: usize,
    state: IntroStateRecord,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntroPresentationBefore {
    view: Option<[u16; 2]>,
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
        return EnumMap::from_array(std::array::repeat(flat));
    };
    m.map(|_, v| offset(v))
}
const AIMED_RIGHT: MuzzleAim = MuzzleAim::Aimed(FiringDirection::Right);
const AIMED_LEFT: MuzzleAim = MuzzleAim::Aimed(FiringDirection::Left);
const LAUNCHED_MISSILE: ShotKind = ShotKind::Missile(MissileLaunch::Launched);
const FULL_UPDATE: CinematicMode = CinematicMode::Update(UpdateMode::WithCannon);
fn cannon(r: &CannonRecord) -> CannonInput {
    let current = r.aim.unwrap_or(AIMED_RIGHT);
    let previous_muzzle = r.previous.unwrap_or(MuzzleAim::Forbidden);
    let flat = offset(r.offset.unwrap_or_default());
    let moving_flat = offset(r.moving_offset.unwrap_or_default());
    CannonInput {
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
        centre: SamusCentre(axes(r.centre.unwrap_or_default())),
    }
}
fn inheritance(r: &InheritanceRecord) -> Inheritance {
    let [left, right, up, down] = r.whole.unwrap_or_default();
    let [lf, rf, uf, df] = r.fraction.unwrap_or_default();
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
fn frame(r: &FrameRecord) -> Frame {
    Frame {
        hold: r.hold,
        picture: r.picture,
        radius: radius(r.radius),
        trail_appearance: r.appearance,
    }
}
fn clip(r: &ClipRecord) -> Result<Clip, String> {
    match r.frames.as_slice() {
        [] => Err("empty clip".into()),
        frames => {
            if r.ending.can_fit(frames.len()) {
                Ok(Clip {
                    frames: frames.iter().map(frame).collect(),
                    ending: r.ending,
                })
            } else {
                Err("invalid repeat".into())
            }
        }
    }
}
const POWER: ClipId = ClipId::PowerBeam(PowerClipId::Flight(FiringDirection::Right));
const IMPACT: ClipId = ClipId::PowerBeam(PowerClipId::Impact);

fn power_clips() -> EnumMap<FiringDirection, ClipId> {
    EnumMap::from_array(std::array::repeat(POWER))
}

fn content(r: &ContentRecord) -> Result<PowerBeam, String> {
    let damage = Damage::try_from(r.damage).map_err(|error| error.to_string())?;
    let clips = r.clips.iter().try_fold(ClipLibrary::new(), with_clip)?;
    let result = PowerBeam {
        damage,
        flying_clips: match r.heading_clips {
            Some(headings) => headings,
            None => power_clips(),
        },
        impact_clip: IMPACT,
        clips,
    };
    validate_content(&result)?;
    Ok(result)
}
fn with_clip(mut clips: ClipLibrary, row: &NamedClip) -> Result<ClipLibrary, String> {
    match clips.insert(row.id, clip(&row.clip)?) {
        Some(_) => Err(format!("duplicate clip {:?}", row.id)),
        None => Ok(clips),
    }
}
fn validate_content(content: &PowerBeam) -> Result<(), String> {
    for id in content
        .flying_clips
        .values()
        .chain(std::iter::once(&content.impact_clip))
    {
        let Some(_) = content.clips.get(id) else {
            return Err(format!("missing clip {id:?}"));
        };
    }
    for clip in content.clips.values() {
        check_clip(clip)?;
    }
    Ok(())
}
fn check_clip(clip: &Clip) -> Result<(), String> {
    if clip.frames.is_empty() {
        Err("empty clip".into())
    } else {
        check_repeat(clip)
    }
}
fn check_repeat(clip: &Clip) -> Result<(), String> {
    if clip.ending.can_fit(clip.frames.len()) {
        Ok(())
    } else {
        Err("invalid repeat".into())
    }
}
const INVENTED_FRAME_HOLD: FrameHold = FrameHold::new(1).unwrap();

fn invented_content(radius: Pair<Radius>) -> PowerBeam {
    beam_with_hold(radius, INVENTED_FRAME_HOLD)
}

fn beam_with_hold(radius: Pair<Radius>, flight_hold: FrameHold) -> PowerBeam {
    let impact = invented_power_clip(radius, INVENTED_FRAME_HOLD);
    PowerBeam {
        damage: Damage::new(TEST_DAMAGE).unwrap(),
        flying_clips: power_clips(),
        impact_clip: IMPACT,
        clips: [
            InventedClip {
                id: POWER,
                clip: invented_power_clip(radius, flight_hold),
            },
            InventedClip {
                id: IMPACT,
                clip: impact,
            },
        ]
        .into_iter()
        .try_fold(ClipLibrary::new(), with_invented_clip)
        .expect("expected distinct invented clip ids"),
    }
}

struct InventedClip {
    id: ClipId,
    clip: Clip,
}

fn with_invented_clip(mut clips: ClipLibrary, invented: InventedClip) -> Option<ClipLibrary> {
    match clips.insert(invented.id, invented.clip) {
        Some(_) => None,
        None => Some(clips),
    }
}

fn invented_power_clip(radius: Pair<Radius>, hold: FrameHold) -> Clip {
    Clip {
        frames: Vec::from([Frame {
            hold,
            picture: SPARK,
            radius,
            trail_appearance: None,
        }]),
        ending: ClipEnding::Remove,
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
const PLUME: TrailAppearanceId = TrailAppearanceId::CinematicMissileExhaust;
const DOTS: TrailAppearanceId = TrailAppearanceId::PowerBeam(PowerTrailId(0));
const SPARK: PictureId = PictureId(1);
const OLD: PictureId = PictureId(4);
const DART: PictureId = PictureId(9);
const STAR: PictureId = PictureId(10);
const FADE: PictureId = PictureId(11);
const AIR1: PictureId = PictureId(12);
const AIR2: PictureId = PictureId(13);
const BYTE: u32 = 8;
const BYTE_MASK: u16 = 255;
fn missile_frame(
    hold: u16,
    picture: PictureId,
    r: [u8; 2],
    appearance: Option<TrailAppearanceId>,
) -> Frame {
    Frame {
        hold: FrameHold::new(hold).unwrap(),
        picture,
        radius: radius(r),
        trail_appearance: appearance,
    }
}
fn exhaust_frame(hold: u16, picture: PictureId) -> ExhaustFrame {
    ExhaustFrame {
        hold: num::NonZeroU16::new(hold).expect("invented exhaust holds are positive"),
        picture,
    }
}
fn missile_content() -> MissileContent {
    let flight = Clip {
        frames: Vec::from([missile_frame(DART_HOLD, DART, TEST_RADIUS, Some(PLUME))]),
        ending: ClipEnding::RepeatFrom(ClipFrame::at(0)),
    };
    let impact = Clip {
        frames: Vec::from([
            missile_frame(STAR_HOLD, STAR, STAR_RADIUS, None),
            missile_frame(FADE_HOLD, FADE, FADE_RADIUS, None),
        ]),
        ending: ClipEnding::Remove,
    };
    MissileContent {
        damage: Damage::new(MISSILE_DAMAGE).unwrap(),
        flight_clip: ClipId::CinematicMissileFlight,
        impact_clip: ClipId::CinematicMissileImpact,
        clips: BTreeMap::from([
            (ClipId::CinematicMissileFlight, flight),
            (ClipId::CinematicMissileImpact, impact),
        ]),
        exhaust: BTreeMap::from([(
            PLUME,
            ExhaustAppearance {
                offset: offset(EXHAUST_OFFSET),
                frames: Vec::from([
                    exhaust_frame(AIR1_HOLD, AIR1),
                    exhaust_frame(AIR2_HOLD, AIR2),
                ]),
            },
        )]),
    }
}
fn arsenal(beam: PowerBeam) -> WeaponContent {
    WeaponContent {
        beam,
        missile: missile_content(),
    }
}
struct IntroShot {
    slot: ShotSlot,
    shot: ShotState,
}

fn intro_shot(r: &IntroShotRecord) -> Result<IntroShot, String> {
    let slot = slot(r.slot.ok_or("missing slot")?)?;
    let kind = r.kind.unwrap_or(LAUNCHED_MISSILE);
    let phase = r.phase.unwrap_or(ShotPhase::Flying);
    let clip = intro_clip(kind, phase)?;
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
        trail: WrappingTimer(r.trail.unwrap_or(MISSILE_TRAIL)),
        clip,
        next_frame: ClipFrame::at(r.next_frame.unwrap_or(MISSILE_NEXT)),
        remaining_hold: WrappingTimer(r.hold.unwrap_or(MISSILE_HOLD)),
        picture: Some(r.picture.unwrap_or(DART)),
        trail_appearance: Some(PLUME),
    };
    Ok(IntroShot {
        slot,
        shot: intro_projectile(phase, body),
    })
}
fn intro_clip(kind: ShotKind, phase: ShotPhase) -> Result<ClipId, String> {
    match (kind, phase) {
        (ShotKind::Beam, ShotPhase::Flying) => Ok(POWER),
        (ShotKind::Beam, ShotPhase::Impact) => Ok(IMPACT),
        (ShotKind::Missile(_), ShotPhase::Flying) => Ok(ClipId::CinematicMissileFlight),
        (ShotKind::Missile(_), ShotPhase::Impact) => Ok(ClipId::CinematicMissileImpact),
        (_, ShotPhase::Free) => Err("use an empty slot list for a free intro shot".to_owned()),
    }
}
fn intro_projectile(phase: ShotPhase, body: ShotBody) -> ShotState {
    if phase == ShotPhase::Impact {
        ShotState::Impact { body }
    } else {
        ShotState::Flying {
            body,
            consumed: ShotConsumption::Available,
        }
    }
}
fn intro_shot_value(slot: ShotSlot, projectile: &ShotState) -> Option<IntroShotRecord> {
    let b = projectile.body()?;
    let Pair {
        x: FixedPosition(x),
        y: FixedPosition(y),
    } = b.position;
    let BeamSpeed(speed) = b.speed.x;
    Some(IntroShotRecord {
        slot: Some(slot_number(slot)),
        kind: Some(b.kind),
        phase: Some(phase(projectile)),
        x: Some(x),
        y: Some(y),
        speed: Some(speed),
        trail: Some(b.trail.counter_word()),
        damage: Some(b.damage.get()),
        hold: Some(b.remaining_hold.counter_word()),
        next_frame: Some(b.next_frame.index()),
        radius: Some(pair(b.radius).map(|Radius(radius)| radius)),
        picture: b.picture,
    })
}
struct ExhaustClipPosition {
    picture: Option<PictureId>,
    next_frame: ClipFrame,
    remaining_hold: WrappingTimer,
}

fn exhaust_clip_position(age: i64, frames: &[ExhaustFrame]) -> Result<ExhaustClipPosition, String> {
    if age < 0 {
        Ok(ExhaustClipPosition {
            picture: None,
            next_frame: ClipFrame::at(0),
            remaining_hold: WrappingTimer(1),
        })
    } else {
        held_clip_position(age, frames)
    }
}
struct HeldFrame {
    picture: PictureId,
    next_frame: ClipFrame,
    end: i64,
}
fn with_held_frame(held: Vec<HeldFrame>, frame: &ExhaustFrame) -> Vec<HeldFrame> {
    let start = match held.last() {
        Some(previous) => previous.end,
        None => 0,
    };
    let next = HeldFrame {
        picture: frame.picture,
        next_frame: ClipFrame::at(held.len().wrapping_add(1)),
        end: start.wrapping_add(i64::from(frame.hold.get())),
    };
    held.into_iter().chain([next]).collect()
}
fn held_clip_position(age: i64, frames: &[ExhaustFrame]) -> Result<ExhaustClipPosition, String> {
    let held = frames
        .iter()
        .fold(Vec::new(), with_held_frame)
        .into_iter()
        .find(|frame| age < frame.end)
        .ok_or_else(|| String::from("age beyond exhaust clip"))?;
    let remaining = u16::try_from(held.end.wrapping_sub(age)).map_err(|e| e.to_string())?;
    Ok(ExhaustClipPosition {
        picture: Some(held.picture),
        next_frame: held.next_frame,
        remaining_hold: WrappingTimer(remaining),
    })
}
fn exhaust_age(puff: &ExhaustPuff, frames: &[ExhaustFrame]) -> i64 {
    match puff.picture {
        None => -1,
        Some(_) => frames
            .iter()
            .take(puff.next_frame.index())
            .map(|f| i64::from(f.hold.get()))
            .fold(0_i64, i64::wrapping_add)
            .wrapping_sub(i64::from(puff.remaining_hold.counter_word())),
    }
}

fn plume_frames(missile: &MissileContent) -> &[ExhaustFrame] {
    &missile
        .exhaust
        .get(&PLUME)
        .expect("the plume exhaust")
        .frames
}
struct IntroPuff {
    index: usize,
    puff: ExhaustPuff,
}

fn intro_puff(r: &PuffRecord, frames: &[ExhaustFrame]) -> Result<IntroPuff, String> {
    if r.slot >= EXHAUST_POSITIONS {
        Err("invalid exhaust position".into())
    } else {
        exhaust_puff(r, frames)
    }
}
fn exhaust_puff(r: &PuffRecord, frames: &[ExhaustFrame]) -> Result<IntroPuff, String> {
    let ExhaustClipPosition {
        picture,
        next_frame,
        remaining_hold,
    } = exhaust_clip_position(r.age, frames)?;
    Ok(IntroPuff {
        index: r.slot,
        puff: ExhaustPuff {
            position: Pair { x: r.x, y: r.y },
            appearance: PLUME,
            picture,
            next_frame,
            remaining_hold,
        },
    })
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
    let empty = empty_state();
    let slots = r
        .shots
        .iter()
        .flatten()
        .try_fold(empty.slots, with_intro_shot)?;
    let mut s = State {
        count: ShotCount(r.count.unwrap_or(0)),
        cooldown: ShotCooldown(r.cooldown.unwrap_or(0)),
        slots,
        exhaust: empty.exhaust,
    };
    restore_puffs(
        &mut s.exhaust,
        r.puffs.as_deref().unwrap_or_default(),
        missile,
    )?;
    Ok(s)
}
fn with_slot(
    slots: EnumMap<ShotSlot, ShotState>,
    at: ShotSlot,
    shot: &ShotState,
) -> EnumMap<ShotSlot, ShotState> {
    slots.map(|key, held| if key == at { shot.clone() } else { held })
}
fn with_intro_shot(
    slots: EnumMap<ShotSlot, ShotState>,
    record: &IntroShotRecord,
) -> Result<EnumMap<ShotSlot, ShotState>, String> {
    let IntroShot { slot, shot } = intro_shot(record)?;
    Ok(with_slot(slots, slot, &shot))
}
fn restore_puffs(
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    records: &[PuffRecord],
    missile: &MissileContent,
) -> Result<(), String> {
    for record in records {
        let IntroPuff { index, puff } = intro_puff(record, plume_frames(missile))?;
        exhaust
            .get_mut(index)
            .expect("an exhaust slot")
            .clone_from(&ExhaustSlot::Puff(puff));
    }
    Ok(())
}
fn intro_input(r: &IntroInputRecord, mode: UpdateMode) -> UpdateInput {
    let drift = r.drift.unwrap_or(0).cast_unsigned();
    let flat = offset(MISSILE_ORIGIN);
    let aim = r.aim.unwrap_or(AIMED_LEFT);
    let width = r.width_screens.unwrap_or(1);
    let cannon = CannonInput {
        shoot: r.shoot.unwrap_or(ShootButton::Up),
        new_press: r.new_press.unwrap_or(ShootPress::None),
        previous_new_press: r.previous_new_press.unwrap_or(ShootPress::None),
        muzzle: Muzzle {
            aim,
            lift: 0,
            stationary: EnumMap::from_array(std::array::repeat(flat)),
            moving: EnumMap::from_array(std::array::repeat(flat)),
        },
        previous_muzzle: MuzzleAim::Forbidden,
        muzzle_motion: MuzzleMotion::Stationary,
        pending_aim: None,
        centre: SamusCentre(Pair {
            x: r.x.unwrap_or(SAMUS_X),
            y: r.y.unwrap_or(SAMUS_Y),
        }),
    };
    let inheritance = Inheritance {
        left: MovementDistance {
            whole: drift.wrapping_shr(BYTE),
            fraction: PixelFraction(0),
        },
        camera_vertical_fraction: PixelFraction((drift & BYTE_MASK).wrapping_shl(BYTE)),
        ..Inheritance::stationary()
    };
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
    let mode = match r.mode.unwrap_or(FULL_UPDATE) {
        CinematicMode::Update(mode) => Some(mode),
        CinematicMode::Hold => None,
    };
    let input = intro_input(&r.input, mode.unwrap_or(UpdateMode::ShotsOnly));
    let supply = intro_supply(r);
    let mut world = ScriptedWorld {
        point_response: r.point_response.unwrap_or(ContactResponse::Passes),
        ..ScriptedWorld::default()
    };
    let outcome = match mode {
        Some(_) => IntroFightTurn::new(input, &content, Rules::REFERENCE, &mut world)
            .update(&mut s, supply)
            .unwrap(),
        None => IntroFightUpdate {
            events: Vec::new(),
            candidates: Vec::new(),
        },
    };
    let hit = match r.hit_slot {
        Some(index) => encounter_hit(&mut s, slot(index)?, &content.missile)
            .ok()
            .and(Some(index)),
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
struct IntroEvents {
    debit: usize,
    protection: u16,
    sounds: Vec<SoundRequest>,
    selection: SelectionChange,
    exhaust: Vec<[usize; 3]>,
}

fn point_row(slot: ShotSlot, centre: Pair<u16>) -> [usize; 3] {
    [
        slot_number(slot),
        usize::from(centre.x),
        usize::from(centre.y),
    ]
}

fn intro_sound(event: &Event) -> Option<SoundRequest> {
    match event {
        &Event::FireSound { slot, .. } => Some(SoundRequest::Fire(slot)),
        &Event::ImpactSound { slot, .. } => Some(SoundRequest::Impact(slot)),
        Event::Protection(_)
        | Event::PendingAimConsumed
        | Event::Trail { .. }
        | Event::MissileDebit
        | Event::ClearSelection
        | Event::PuffRequest { .. } => None,
    }
}

fn exhaust_point(event: &Event) -> Option<[usize; 3]> {
    match event {
        &Event::PuffRequest { slot, centre, .. } => Some(point_row(slot, centre)),
        Event::FireSound { .. }
        | Event::ImpactSound { .. }
        | Event::Protection(_)
        | Event::PendingAimConsumed
        | Event::Trail { .. }
        | Event::MissileDebit
        | Event::ClearSelection => None,
    }
}

fn intro_protection(event: &Event) -> Option<u16> {
    match event {
        &Event::Protection(ProtectionFrames(n)) => Some(n),
        Event::FireSound { .. }
        | Event::ImpactSound { .. }
        | Event::PendingAimConsumed
        | Event::Trail { .. }
        | Event::MissileDebit
        | Event::ClearSelection
        | Event::PuffRequest { .. } => None,
    }
}

fn intro_events(events: &[Event]) -> IntroEvents {
    IntroEvents {
        debit: events
            .iter()
            .filter(|event| matches!(event, Event::MissileDebit))
            .count(),
        protection: events.iter().find_map(intro_protection).unwrap_or(0),
        sounds: events.iter().filter_map(intro_sound).collect(),
        selection: if events
            .iter()
            .any(|event| matches!(event, Event::ClearSelection))
        {
            SelectionChange::Cleared
        } else {
            SelectionChange::Retained
        },
        exhaust: events.iter().filter_map(exhaust_point).collect(),
    }
}

fn intro_outcome(
    s: &State,
    outcome: &IntroFightUpdate,
    world: &ScriptedWorld,
    missile: &MissileContent,
) -> IntroUpdateAfter {
    let IntroEvents {
        debit,
        protection,
        sounds,
        selection,
        exhaust,
    } = intro_events(&outcome.events);
    let contacts = world_contacts(world);
    let candidates = candidate_rows(&outcome.candidates);
    let shots = s
        .slots
        .iter()
        .filter_map(|(slot, shot)| intro_shot_value(slot, shot))
        .collect();
    IntroUpdateAfter {
        ammo: None,
        cooldown: Some(s.cooldown.frames()),
        count: Some(s.count.active_shots()),
        debit: Some(debit),
        protection: Some(protection),
        sounds: Some(sounds),
        contacts: Some(contacts),
        candidates: Some(candidates),
        shots: Some(shots),
        selection: Some(selection),
        exhaust: Some(exhaust),
        puffs: Some(puffs_value(s, plume_frames(missile))),
        hit: None,
    }
}
fn world_contacts(world: &ScriptedWorld) -> Vec<[usize; 3]> {
    world
        .points
        .iter()
        .map(|point| point_row(point.slot, point.centre))
        .collect()
}
fn candidate_rows(candidates: &[MissileCandidate]) -> Vec<[usize; 2]> {
    candidates
        .iter()
        .map(|c| [slot_number(c.slot), usize::from(c.whole_x)])
        .collect()
}
impl IntroUpdateAfter {
    fn with_ammo(self, ammo: u16) -> Self {
        Self {
            ammo: Some(usize::from(ammo).saturating_sub(self.debit.unwrap_or(0))),
            ..self
        }
    }
}
fn screen_origin(origin: Option<[u16; 2]>) -> ScreenOrigin {
    ScreenOrigin(axes(origin.unwrap_or_default()))
}

fn intro_draw(r: &IntroDrawBefore) -> Result<IntroDrawAfter, String> {
    let missile = missile_content();
    let mut s = intro_state(&r.state, &missile)?;
    let view = screen_origin(r.view);
    let drawn = (0..r.visits)
        .flat_map(|_| batch_rows(&intro_pictures(&mut s, view, &missile)))
        .collect();
    Ok(IntroDrawAfter {
        pictures: Some(drawn),
        puffs: Some(puffs_value(&s, plume_frames(&missile))),
    })
}
fn intro_presented(r: &IntroPresentationBefore) -> Result<IntroPresentationAfter, String> {
    let missile = missile_content();
    let mut s = intro_state(&r.state, &missile)?;
    let view = screen_origin(r.view);
    let IntroPresentation { first, second } = intro_presentation(&mut s, view, &missile);
    Ok(IntroPresentationAfter {
        batches: Some([batch_rows(&first), batch_rows(&second)]),
        puffs: Some(puffs_value(&s, plume_frames(&missile))),
    })
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
struct PictureRow {
    picture: PictureId,
    x: u16,
    y: u16,
}
fn picture_row(picture: PictureId, ScreenCentre(Pair { x, y }): ScreenCentre) -> PictureRow {
    PictureRow { picture, x, y }
}
fn missile_row(intent: &PictureIntent) -> PictureRow {
    picture_row(intent.picture, intent.screen)
}
fn exhaust_row(intent: &ExhaustIntent) -> PictureRow {
    picture_row(intent.picture, intent.screen)
}
fn batch_rows(p: &IntroPictures) -> Vec<PictureRow> {
    p.missiles
        .iter()
        .map(missile_row)
        .chain(p.exhaust.iter().map(exhaust_row))
        .collect()
}

fn body(r: &BodyRecord) -> Result<ShotBody, String> {
    let position = match r.centre {
        Some(centre) => axes(centre.map(|v| FixedPosition::from_parts(v, PixelFraction(0)))),
        None => axes(r.position.unwrap_or(TEST_POSITION).map(FixedPosition)),
    };
    Ok(ShotBody {
        kind: ShotKind::Beam,
        position,
        heading: r.heading.unwrap_or(FiringDirection::Right),
        speed: axes(
            r.speed
                .unwrap_or_default()
                .map(|v| BeamSpeed(v.cast_signed())),
        ),
        radius: radius(r.radius.unwrap_or(TEST_RADIUS)),
        damage: Damage::try_from(r.damage.unwrap_or(TEST_DAMAGE))
            .map_err(|error| error.to_string())?,
        trail: WrappingTimer(r.trail.unwrap_or(0)),
        clip: r.clip.unwrap_or(POWER),
        next_frame: ClipFrame::at(r.next.unwrap_or(0)),
        remaining_hold: WrappingTimer(r.remaining.unwrap_or(1)),
        picture: r.picture,
        trail_appearance: r.appearance,
    })
}
impl ShotRecord {
    fn active_body(&self) -> Result<ShotBody, String> {
        match self.retained_fraction {
            Some(_) => Err("only a free slot retains a fraction".into()),
            None => body(&self.body),
        }
    }
}

fn shot(r: &ShotRecord) -> Result<ShotState, String> {
    match r.phase {
        ShotPhase::Free => {
            let free_keys = BodyRecord {
                trail: r.body.trail,
                ..BodyRecord::default()
            };
            if r.consumed.is_some() || r.body != free_keys {
                Err("a free slot holds only its trail and retained fraction".into())
            } else {
                Ok(ShotState::Free {
                    trail: WrappingTimer(r.body.trail.unwrap_or(0)),
                    retained_fraction: axes(
                        r.retained_fraction.unwrap_or_default().map(PixelFraction),
                    ),
                })
            }
        }
        ShotPhase::Flying => {
            let body = r.active_body()?;
            Ok(ShotState::Flying {
                body,
                consumed: r.consumed.unwrap_or(ShotConsumption::Available),
            })
        }
        ShotPhase::Impact => {
            let body = r.active_body()?;
            match r.consumed {
                Some(_) => Err("invalid fields for shot phase".into()),
                None => Ok(ShotState::Impact { body }),
            }
        }
    }
}
fn state(r: &StateRecord) -> Result<State, String> {
    let initial = State {
        cooldown: ShotCooldown(r.cooldown),
        count: ShotCount(r.count),
        ..empty_state()
    };
    let slots = match r.slots.as_slice() {
        [slot0, slot1, slot2, slot3, slot4] => Ok(EnumMap::from_array([
            shot(slot0)?,
            shot(slot1)?,
            shot(slot2)?,
            shot(slot3)?,
            shot(slot4)?,
        ])),
        _ => Err(String::from("expected five slots")),
    }?;
    Ok(State { slots, ..initial })
}
fn empty_state() -> State {
    State::newly_created()
}
fn slot_zero_state(cooldown: ShotCooldown, count: ShotCount, shot: ShotState) -> State {
    let State { slots, exhaust, .. } = empty_state();
    let [_, slot1, slot2, slot3, slot4] = slots.into_array();
    State {
        cooldown,
        count,
        slots: EnumMap::from_array([shot, slot1, slot2, slot3, slot4]),
        exhaust,
    }
}

fn flying_alone(body: ShotBody) -> State {
    slot_zero_state(
        ShotCooldown(0),
        ShotCount(1),
        ShotState::Flying {
            body,
            consumed: ShotConsumption::Available,
        },
    )
}
fn creation(r: &CreatedBefore) -> Result<CreatedAfter, String> {
    let missile = missile_content();
    let mut replaced = state(&r.state)?;
    restore_puffs(&mut replaced.exhaust, &r.puffs, &missile)?;
    let made = State::newly_created();
    Ok(CreatedAfter {
        state: state_value(&made),
        puffs: puffs_value(&made, plume_frames(&missile)),
        events: Vec::new(),
    })
}
fn validate_state(s: &State, content: &PowerBeam) -> Result<(), String> {
    for body in s.slots.values().filter_map(ShotState::body) {
        let clip = content.clips.get(&body.clip).ok_or("missing body clip")?;
        check_restored_frame(body, clip)?;
    }
    Ok(())
}
fn check_restored_frame(body: &ShotBody, clip: &Clip) -> Result<(), String> {
    if body.next_frame.index() > clip.frames.len() {
        Err("invalid restored next frame".into())
    } else {
        Ok(())
    }
}
fn slot_number(s: ShotSlot) -> usize {
    s.into_usize()
}
fn phase(s: &ShotState) -> ShotPhase {
    match s {
        ShotState::Free { .. } => ShotPhase::Free,
        ShotState::Flying { .. } => ShotPhase::Flying,
        ShotState::Impact { .. } => ShotPhase::Impact,
    }
}
fn body_value(b: &ShotBody) -> BodyRecord {
    BodyRecord {
        heading: Some(b.heading),
        position: Some(pair(b.position).map(|FixedPosition(word)| word)),
        speed: Some(pair(b.speed).map(|BeamSpeed(speed)| speed.cast_unsigned())),
        radius: Some(pair(b.radius).map(|Radius(radius)| radius)),
        damage: Some(b.damage.get()),
        trail: Some(b.trail.counter_word()),
        clip: Some(b.clip),
        remaining: Some(b.remaining_hold.counter_word()),
        next: Some(b.next_frame.index()),
        picture: b.picture,
        appearance: b.trail_appearance,
        centre: None,
    }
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
        phase: Some(phase(shot)),
        ..BodyAfter::default()
    }
}
fn shot_value(s: &ShotState) -> ShotRecord {
    match s {
        &ShotState::Free {
            trail,
            retained_fraction,
        } => ShotRecord {
            phase: phase(s),
            consumed: None,
            retained_fraction: Some(
                pair(retained_fraction).map(|PixelFraction(fraction)| fraction),
            ),
            body: BodyRecord {
                trail: Some(trail.counter_word()),
                ..BodyRecord::default()
            },
        },
        ShotState::Flying { body, consumed } => ShotRecord {
            phase: phase(s),
            consumed: Some(*consumed),
            retained_fraction: None,
            body: body_value(body),
        },
        ShotState::Impact { body } => ShotRecord {
            phase: phase(s),
            consumed: None,
            retained_fraction: None,
            body: body_value(body),
        },
    }
}
fn state_value(s: &State) -> StateRecord {
    StateRecord {
        cooldown: s.cooldown.frames(),
        count: s.count.active_shots(),
        slots: s.slots.values().map(shot_value).collect(),
    }
}
fn event_value(e: &Event) -> EventRecord {
    match e {
        &Event::FireSound { slot, offer } => {
            assert_eq!(offer, EffectOffer::usual(CueId::Beam));
            EventRecord::FireSound {
                slot: slot_number(slot),
            }
        }
        &Event::Protection(ProtectionFrames(updates)) => EventRecord::Protection { updates },
        Event::PendingAimConsumed => EventRecord::PendingAimConsumed,
        &Event::ImpactSound { slot, offer } => {
            assert_eq!(offer, EffectOffer::usual(CueId::BeamImpact));
            EventRecord::ImpactSound {
                slot: slot_number(slot),
            }
        }
        &Event::Trail {
            slot,
            position,
            picture,
            appearance,
        } => EventRecord::Trail {
            slot: slot_number(slot),
            position: pair(position).map(|FixedPosition(word)| word),
            picture,
            appearance,
        },
        Event::MissileDebit => EventRecord::MissileDebit,
        Event::ClearSelection => EventRecord::ClearSelection,
        &Event::PuffRequest {
            slot,
            centre,
            appearance,
        } => EventRecord::PuffRequest {
            slot: slot_number(slot),
            centre: pair(centre),
            appearance,
        },
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct ContactVisit {
    contact: Contact,
    cells: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PointContact {
    slot: ShotSlot,
    centre: Pair<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ScriptedWorld {
    responses: Vec<Vec<ContactResponse>>,
    visits: Vec<ContactVisit>,
    point_response: ContactResponse,
    points: Vec<PointContact>,
}
impl Default for ScriptedWorld {
    fn default() -> Self {
        Self {
            responses: Vec::new(),
            visits: Vec::new(),
            point_response: ContactResponse::Passes,
            points: Vec::new(),
        }
    }
}
impl ScriptedWorld {
    fn cells(responses: Vec<Vec<ContactResponse>>) -> Self {
        Self {
            responses,
            ..Self::default()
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
        self.points.push(PointContact { slot, centre });
        Ok(self.point_response)
    }
    fn contact_cell(
        &mut self,
        observed_contact: &Contact,
        cell: u16,
    ) -> Result<ContactResponse, Self::Refusal> {
        if cell == 0 {
            let &contact = observed_contact;
            self.visits.push(ContactVisit {
                contact,
                cells: Vec::new(),
            });
        }
        let index = self.visits.len().saturating_sub(1);
        if let Some(visit) = self.visits.last_mut() {
            visit.cells.push(cell);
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
    fn permitting_retry(self) -> Self {
        Self {
            refuse_at: None,
            answers: self.answers,
        }
    }

    fn answer(&mut self, response: ContactResponse) -> Result<ContactResponse, RefusedAt> {
        let index = self.answers.len();
        self.answers.push(response);
        let Some(refuse_at) = self.refuse_at else {
            return Ok(response);
        };
        assert_ne!(
            index.cmp(&refuse_at),
            core::cmp::Ordering::Greater,
            "query after refusal"
        );
        if index == refuse_at {
            Err(RefusedAt(index))
        } else {
            Ok(response)
        }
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

const REFUSAL_CENTRE: [u16; 2] = [128, 128];

fn refusing_turn(
    state: &mut State,
    world: &mut RefusingWorld,
) -> Result<Vec<Event>, ContactRefusal<RefusedAt>> {
    let input = held_right_input(REFUSAL_CENTRE);
    let content = invented_content(radius(TEST_RADIUS));
    BeamTurn::new(input, &content, Rules::REFERENCE, world).update(state)
}

fn held_beam_events() -> [Event; 3] {
    [
        Event::FireSound {
            slot: ShotSlot::Slot0,
            offer: EffectOffer::usual(CueId::Beam),
        },
        Event::Protection(PROTECTION),
        Event::PendingAimConsumed,
    ]
}

fn held_right_input(centre: [u16; 2]) -> UpdateInput {
    input(&InputRecord {
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            centre: Some(centre),
            pending: Some(FiringDirection::Right),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })
}

fn first_right_contact(centre: [u16; 2]) -> Contact {
    Contact {
        slot: ShotSlot::Slot0,
        heading: FiringDirection::Right,
        axis: Axis::Horizontal,
        centre: axes(centre),
        radius: radius(TEST_RADIUS),
        leading_boundary: 130,
        perpendicular_start: 126,
        cell_count: 2,
    }
}

#[test]
fn refused_beam_contact_leaves_the_whole_turn_available_for_retry() {
    let before = State {
        cooldown: ShotCooldown(1),
        ..empty_state()
    };
    let run = refusing_turn;
    let mut accepted_world = RefusingWorld::default();
    let mut accepted = before.clone();
    let events = run(&mut accepted, &mut accepted_world).unwrap();
    assert_eq!(accepted_world.answers, [ContactResponse::Passes; 4]);
    assert_eq!(accepted.count, ShotCount(1));
    assert_eq!(accepted.cooldown, ShotCooldown(HELD_SPACING));
    assert_eq!(events, held_beam_events());

    let contact = first_right_contact(REFUSAL_CENTRE);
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
        let mut retry_world = world.permitting_retry();
        assert_eq!(run(&mut state, &mut retry_world), Ok(events.clone()));
        assert_eq!(state, accepted);
        assert_eq!(retry_world, accepted_world);
    }
}

fn first_point_refused() -> ContactRefusal<RefusedAt> {
    ContactRefusal::Point {
        slot: ShotSlot::Slot0,
        centre: axes([20, 27]),
        reason: RefusedAt(0),
    }
}
fn new_press_input() -> UpdateInput {
    intro_input(
        &IntroInputRecord {
            new_press: Some(ShootPress::New),
            ..IntroInputRecord::default()
        },
        UpdateMode::WithCannon,
    )
}
fn spaced_by_one() -> State {
    State {
        cooldown: ShotCooldown(1),
        ..empty_state()
    }
}
fn check_released(update: &IntroFightUpdate) {
    assert_eq!(
        update.events,
        [
            Event::MissileDebit,
            Event::Protection(MISSILE_PROTECTION),
            Event::ClearSelection
        ]
    );
    assert_eq!(update.candidates, Vec::<MissileCandidate>::new());
}
#[test]
fn refused_intro_point_restores_the_complete_and_spaced_turns() {
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let input = new_press_input();
    let supply = ONE_SHOT_SUPPLY;
    let before = spaced_by_one();
    let run = |state: &mut State, world: &mut RefusingWorld, route: WeaponsRoute| {
        let turn = IntroFightTurn::new(input.clone(), &content, Rules::REFERENCE, world);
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
    check_released(&update);
    for route in [WeaponsRoute::Complete, DISCOVERY] {
        let mut state = before.clone();
        let mut world = RefusingWorld {
            refuse_at: Some(0),
            ..RefusingWorld::default()
        };
        let world_before = world.clone();
        assert_eq!(
            run(&mut state, &mut world, route),
            Err(first_point_refused())
        );
        assert_eq!(state, before);
        assert_eq!(world, world_before);
        let mut retry_world = world.permitting_retry();
        assert_eq!(run(&mut state, &mut retry_world, route), Ok(update.clone()));
        assert_eq!(state, accepted);
        assert_eq!(retry_world, accepted_world);
    }
}

fn contact_value(visit: &ContactVisit) -> ContactRecord {
    let c = &visit.contact;
    ContactRecord {
        slot: slot_number(c.slot),
        heading: c.heading,
        axis: c.axis,
        centre: pair(c.centre),
        radius: pair(c.radius).map(|Radius(v)| v),
        leading: c.leading_boundary,
        start: c.perpendicular_start,
        count: c.cell_count,
        visited: visit.cells.clone(),
    }
}
fn input(r: &InputRecord) -> UpdateInput {
    UpdateInput {
        mode: r.mode.unwrap_or(UpdateMode::WithCannon),
        clock: r.clock.unwrap_or(CannonClock::Running),
        cannon: cannon(&r.cannon),
        inheritance: inheritance(&r.inheritance),
        camera: screen_origin(r.camera),
        room: RoomScreens(axes(r.room_screens.unwrap_or(TEST_ROOM))),
    }
}
fn complete(r: &UpdateBefore, rules: Rules) -> Result<UpdateAfter, String> {
    let mut s = state(&r.state)?;
    let i = input(&r.input);
    let c = content(&r.content)?;
    validate_state(&s, &c)?;
    let mut world = ScriptedWorld::cells(r.world.clone().unwrap_or_default());
    let events = BeamTurn::new(i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    for &index in r.input.consumed_slots.iter().flatten() {
        s.consume(slot(index)?);
    }
    assert_eq!(s, roundtrip(&s)?, "complete State serde roundtrip");
    Ok(UpdateAfter {
        state: state_value(&s),
        events: events.iter().map(event_value).collect(),
        contacts: world.visits.iter().map(contact_value).collect(),
    })
}
fn spawn_content(r: &SpawnBefore) -> Result<PowerBeam, String> {
    let template = invented_content(radius(r.radius));
    Ok(PowerBeam {
        damage: Damage::try_from(r.damage).map_err(|error| error.to_string())?,
        ..template
    })
}
fn seeded_state(r: &SpawnBefore) -> Result<State, String> {
    let initial = State {
        cooldown: ShotCooldown(r.cooldown),
        count: ShotCount(r.count),
        ..empty_state()
    };
    let slots = initial
        .slots
        .try_map(|key, empty| seeded_shot(slot_damage(key, r.damages), empty))?;
    Ok(State { slots, ..initial })
}
fn spawning(r: &SpawnBefore) -> Result<SpawnAfter, String> {
    let cinput = cannon(&r.cannon);
    let content = spawn_content(r)?;
    let mut state = seeded_state(r)?;
    update_spacing(
        &mut state.cooldown,
        UpdateMode::WithCannon,
        CannonClock::Running,
    );
    let spawned = prepare_shot(&mut state, &cinput, &content);
    let out = SpawnAfter {
        launch: Some(CannonLaunch::NoShot),
        cooldown: Some(state.cooldown.frames()),
        count: Some(state.count.active_shots()),
        ..SpawnAfter::default()
    };
    match spawned {
        None => Ok(out),
        Some(PreparedShot { slot, events }) => {
            let b = state.slots[slot]
                .body()
                .ok_or("the spawned shot has no body")?;
            spawned_after(slot, b, &events, &out)
        }
    }
}
fn slot_damage(key: ShotSlot, damages: [u16; 5]) -> u16 {
    let [first, second, third, fourth, fifth] = damages;
    match key {
        ShotSlot::Slot0 => first,
        ShotSlot::Slot1 => second,
        ShotSlot::Slot2 => third,
        ShotSlot::Slot3 => fourth,
        ShotSlot::Slot4 => fifth,
    }
}
fn seeded_shot(damage: u16, empty: ShotState) -> Result<ShotState, String> {
    match damage {
        0 => Ok(empty),
        value => Ok(ShotState::Flying {
            body: body(&BodyRecord {
                damage: Some(value),
                ..BodyRecord::default()
            })?,
            consumed: ShotConsumption::Available,
        }),
    }
}
fn spawned_after(
    s: ShotSlot,
    b: &ShotBody,
    events: &[Event],
    out: &SpawnAfter,
) -> Result<SpawnAfter, String> {
    let protection = events
        .iter()
        .find_map(intro_protection)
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
        trail: Some(b.trail.counter_word()),
        damage: Some(b.damage.get()),
        remaining: Some(b.remaining_hold.counter_word()),
        next: Some(b.next_frame.index()),
        radius: Some(pair(b.radius).map(|Radius(radius)| radius)),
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
        cooldown: out.cooldown,
        count: out.count,
    })
}
fn origin(r: &CannonRecord) -> OriginAfter {
    let input = cannon(r);
    match cannon_origin(&input) {
        Some(ShotOrigin {
            heading: h,
            centre: SamusCentre(c),
        }) => OriginAfter {
            origin: Some(match input.pending_aim {
                Some(_) => OriginSource::PendingAim,
                None => OriginSource::CurrentAim,
            }),
            heading: Some(h),
            centre: Some(pair(c)),
        },
        None => OriginAfter {
            origin: Some(OriginSource::NoOrigin),
            ..OriginAfter::default()
        },
    }
}
fn drift(r: &DriftBefore) -> DriftAfter {
    let speed = inherited_motion(r.heading, inheritance(&r.inheritance));
    DriftAfter {
        speed: Some(pair(speed).map(|BeamSpeed(signed)| signed.cast_unsigned())),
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
        position: Some(pair(b.position).map(|FixedPosition(word)| word)),
        speed: Some(pair(b.speed).map(|BeamSpeed(speed)| speed.cast_unsigned())),
        contact_axes: None,
    })
}
fn probe(r: &ProbeBefore) -> Result<MotionAfter, String> {
    let response = r.response.unwrap_or(ContactResponse::Passes);
    let body = body(&r.body)?;
    let mut shot = ShotState::Flying {
        body: ShotBody {
            radius: radius([0, 0]),
            ..body
        },
        consumed: ShotConsumption::Available,
    };
    let input = input(&InputRecord::default());
    let mut world = ScriptedWorld::cells(Vec::from([
        Vec::from_iter(std::iter::repeat_n(response, 16)),
        Vec::from_iter(std::iter::repeat_n(response, 16)),
    ]));
    let content = invented_content(radius([0, 0]));
    let BeamTurn(mut pass) = BeamTurn::new(input, &content, Rules::REFERENCE, &mut world);
    pass.muzzle_contact(&mut shot, ShotSlot::Slot0);
    let probe_body = shot.body().ok_or("probe lost body")?;
    Ok(MotionAfter {
        position: Some(pair(probe_body.position).map(|FixedPosition(word)| word)),
        speed: Some(pair(probe_body.speed).map(|BeamSpeed(speed)| speed.cast_unsigned())),
        contact_axes: Some(
            world
                .visits
                .iter()
                .map(|visit| visit.contact.axis)
                .collect(),
        ),
    })
}
struct ContactShape {
    centre: Pair<u16>,
    radius: Pair<Radius>,
}

impl ContactBefore {
    fn shape(&self) -> ContactShape {
        let along = self.centre;
        let perpendicular = self.perpendicular;
        let radius = Radius(self.radius);
        let cross_radius = Radius(self.perpendicular_radius);
        match self.axis {
            Axis::Horizontal => ContactShape {
                centre: Pair {
                    x: along,
                    y: perpendicular,
                },
                radius: Pair {
                    x: radius,
                    y: cross_radius,
                },
            },
            Axis::Vertical => ContactShape {
                centre: Pair {
                    x: perpendicular,
                    y: along,
                },
                radius: Pair {
                    x: cross_radius,
                    y: radius,
                },
            },
        }
    }
}

fn contact(r: &ContactBefore) -> Result<ContactAfter, String> {
    let axis = r.axis;
    let speed = BeamSpeed(r.speed.cast_signed());
    let screens = r.screens;
    let ContactShape { centre, radius } = r.shape();
    let edge = edge_geometry(centre, radius, speed, axis);
    let body = body(&BodyRecord::default())?;
    let b = ShotBody {
        position: Pair {
            x: FixedPosition::from_parts(centre.x, PixelFraction(0)),
            y: FixedPosition::from_parts(centre.y, PixelFraction(0)),
        },
        radius,
        speed: Pair { x: speed, y: speed },
        ..body
    };
    let mut world = ScriptedWorld::cells(Vec::from([r.responses.clone().unwrap_or_default()]));
    let response = match b.contact(ShotSlot::Slot0, axis, RoomScreens(axes([screens, screens]))) {
        Some(contact) => contact_response(&contact, &mut world).unwrap(),
        None => ContactResponse::Passes,
    };
    let visited = match world.visits.into_iter().next() {
        Some(visit) => visit.cells,
        None => Vec::new(),
    };
    Ok(ContactAfter {
        leading: Some(edge.leading),
        start: Some(edge.start),
        span: Some(edge.span_minus_one),
        visited: Some(visited),
        response: Some(response),
    })
}
fn impact_sound(events: &[Event]) -> ShotSound {
    if events.contains(&Event::ImpactSound {
        slot: ShotSlot::Slot0,
        offer: EffectOffer::usual(CueId::BeamImpact),
    }) {
        ShotSound::Requested
    } else {
        ShotSound::Silent
    }
}

fn bursting(r: &BodyRecord) -> Result<BodyAfter, String> {
    let mut shot = ShotState::Flying {
        body: body(r)?,
        consumed: ShotConsumption::Available,
    };
    let events = shot.burst(ShotSlot::Slot0, IMPACT);
    Ok(BodyAfter {
        impact_sound: Some(impact_sound(events.as_slice())),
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
    let mut world = ScriptedWorld::cells(Vec::from([
        Vec::from_iter(std::iter::repeat_n(response, 16)),
        Vec::from_iter(std::iter::repeat_n(ContactResponse::Passes, 16)),
    ]));
    let c = invented_content(radius(TEST_RADIUS));
    let input = input(&InputRecord {
        room_screens: Some(TEST_ROOM),
        ..InputRecord::default()
    });
    let BeamTurn(mut pass) = BeamTurn::new(input, &c, rules, &mut world);
    pass.move_beam(&mut shot, ShotSlot::Slot0).unwrap();
    let events = pass.events;
    Ok(BodyAfter {
        impact_sound: Some(impact_sound(&events)),
        vertical_probe: Some(
            if world
                .visits
                .iter()
                .any(|visit| visit.contact.axis == Axis::Vertical)
            {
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
    let event = update_trail(&mut b, ShotSlot::Slot0, rules);
    Ok(TrailAfter {
        trail: Some(b.trail.counter_word()),
        publication: Some(match event {
            None => TrailPublication::Waiting,
            Some(_) => TrailPublication::Emitted,
        }),
    })
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Consume,
    Update,
}
fn end_initial(r: &EndBefore) -> Result<ShotState, String> {
    shot(&ShotRecord {
        phase: r.phase,
        consumed: if r.phase == ShotPhase::Flying {
            Some(r.consumed.unwrap_or(ShotConsumption::Available))
        } else {
            None
        },
        retained_fraction: None,
        body: BodyRecord {
            trail: Some(r.trail.unwrap_or(0)),
            ..BodyRecord::default()
        },
    })
}
const fn trail_word(current: &ShotState) -> u16 {
    match current {
        ShotState::Free { trail, .. } => trail.counter_word(),
        ShotState::Flying { body, .. } | ShotState::Impact { body } => body.trail.counter_word(),
    }
}
fn ending(r: &EndBefore, operation: Ending) -> Result<EndAfter, String> {
    let initial = end_initial(r)?;
    let mut s = slot_zero_state(ShotCooldown(0), ShotCount(r.count.unwrap_or(1)), initial);
    if operation == Ending::Consume {
        s.consume(ShotSlot::Slot0);
    } else {
        let input = input(&InputRecord {
            mode: Some(UpdateMode::ShotsOnly),
            ..InputRecord::default()
        });
        let _events = BeamTurn::new(
            input,
            &invented_content(radius(TEST_RADIUS)),
            Rules::REFERENCE,
            &mut ScriptedWorld::default(),
        )
        .update(&mut s)
        .unwrap();
    }
    let current = &s.slots[ShotSlot::Slot0];
    let actual_trail = trail_word(current);
    Ok(EndAfter {
        phase: Some(phase(current)),
        consumed: Some(shot_consumption(current)),
        count: Some(s.count.active_shots()),
        trail: Some(actual_trail),
    })
}
fn shot_consumption(shot: &ShotState) -> ShotConsumption {
    match shot {
        &ShotState::Flying { consumed, .. } => consumed,
        ShotState::Free { .. } | ShotState::Impact { .. } => ShotConsumption::Available,
    }
}
fn animation(r: &ClipBefore) -> Result<BodyAfter, String> {
    let b = body(&r.body)?;
    let c = clip(&r.clip)?;
    if b.next_frame.index() > c.frames.len() {
        Err("invalid next frame".into())
    } else {
        animated(b, c)
    }
}
fn animated(mut b: ShotBody, c: Clip) -> Result<BodyAfter, String> {
    let mut content = invented_content(b.radius);

    let _ = content.clips.insert(b.clip, c);
    validate_content(&content)?;
    let progress = b.advance_clip(&content.clips);
    let shot = ShotState::Flying {
        body: b,
        consumed: ShotConsumption::Available,
    };
    let clip_body = shot.body().ok_or("clip lost body")?;
    Ok(BodyAfter {
        phase: None,
        clip_step: Some(match progress {
            ClipProgress::Remove => ClipStep::Remove,
            ClipProgress::Continue => ClipStep::Continuing,
        }),
        ..body_after(clip_body, &shot)
    })
}
fn spaced_flight() -> Result<ShotState, String> {
    Ok(ShotState::Flying {
        body: body(&BodyRecord {
            remaining: Some(2),
            trail: Some(2),
            speed: Some([1024, 0]),
            ..BodyRecord::default()
        })?,
        consumed: ShotConsumption::Available,
    })
}
fn mode_observation(r: &SpacingBefore, rules: Rules) -> Result<ModeAfter, String> {
    let initial = spaced_flight()?;
    let mut s = slot_zero_state(ShotCooldown(r.cooldown), ShotCount(1), initial.clone());
    let before = initial;
    let i = input(&InputRecord {
        mode: Some(UpdateMode::ShotsOnly),
        clock: Some(r.clock),
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    });
    let mut world = ScriptedWorld::default();
    let events = BeamTurn::new(i, &invented_content(radius(TEST_RADIUS)), rules, &mut world)
        .update(&mut s)
        .unwrap();
    Ok(ModeAfter {
        cooldown: Some(s.cooldown.frames()),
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
fn spacing(r: &SpacingBefore, rules: Rules) -> SpacingAfter {
    let mut s = State {
        cooldown: ShotCooldown(r.cooldown),
        ..empty_state()
    };
    let i = input(&InputRecord {
        clock: Some(r.clock),
        ..InputRecord::default()
    });
    let _events = BeamTurn::new(
        i,
        &invented_content(radius(TEST_RADIUS)),
        rules,
        &mut ScriptedWorld::default(),
    )
    .update(&mut s)
    .unwrap();
    SpacingAfter {
        cooldown: Some(s.cooldown.frames()),
    }
}
fn view(r: &ViewBefore) -> ViewAfter {
    ViewAfter {
        lifetime_view: Some(
            if is_lifetime_visible(axes(r.centre), ScreenOrigin(axes(r.camera))) {
                LifetimeView::Inside
            } else {
                LifetimeView::Outside
            },
        ),
    }
}
fn draw_view(r: &DrawBefore, s: &State) -> Result<DrawView, String> {
    match &r.view {
        &Drawing::Normal(origin) => Ok(DrawView::Normal(ScreenOrigin(axes(origin)))),
        Drawing::Rotating(transformed) => {
            if s.slots
                .iter()
                .any(|(slot, shot)| shot.body().is_some() && !transformed.contains_key(&slot))
            {
                Err("missing transformed centre".to_owned())
            } else {
                Ok(())
            }?;
            let centres = EnumMap::from_fn(|slot| match transformed.get(&slot) {
                Some(&centre) => ScreenCentre(axes(centre)),
                None => ScreenCentre(Pair { x: 0, y: 0 }),
            });
            Ok(DrawView::Rotating(centres))
        }
    }
}
fn with_drawn_slot(
    slots: EnumMap<ShotSlot, ShotState>,
    v: &DrawSlot,
) -> Result<EnumMap<ShotSlot, ShotState>, String> {
    let b = body(&v.body)?;
    let shot = match v.phase {
        ShotPhase::Free => ShotState::Free {
            trail: WrappingTimer(0),
            retained_fraction: axes([PixelFraction(0), PixelFraction(0)]),
        },
        ShotPhase::Flying => ShotState::Flying {
            body: b,
            consumed: v.consumed.unwrap_or(ShotConsumption::Available),
        },
        ShotPhase::Impact => ShotState::Impact { body: b },
    };
    let at = slot(v.slot)?;
    Ok(with_slot(slots, at, &shot))
}
fn draw(r: &DrawBefore) -> Result<DrawAfter, String> {
    let empty = empty_state();
    let s = State {
        slots: r.slots.iter().try_fold(empty.slots, with_drawn_slot)?,
        ..empty
    };
    let view = draw_view(r, &s)?;
    let pictures = pictures(&s, r.flicker, &view);
    let intent = |PictureIntent {
                      slot,
                      picture,
                      screen: ScreenCentre(screen),
                  }| IntentRecord {
        slot: slot_number(slot),
        picture,
        screen: pair(screen),
    };
    Ok(DrawAfter {
        flying: pictures.flying.into_iter().map(intent).collect(),
        impact: pictures.impact.into_iter().map(intent).collect(),
    })
}
impl Operation {
    fn check(&self, rules: Rules) -> Result<Option<StateRecord>, String> {
        match self {
            Self::Update { before, after } => {
                let actual = complete(before, rules)?;
                same(after.as_ref(), &actual, "after")?;
                Ok(Some(actual.state))
            }
            other @ (Self::Spacing { .. }
            | Self::Mode { .. }
            | Self::Spawn { .. }
            | Self::Origin { .. }
            | Self::Drift { .. }
            | Self::Flight { .. }
            | Self::Probe { .. }
            | Self::Burst { .. }
            | Self::Contact { .. }
            | Self::Diagonal { .. }
            | Self::Trail { .. }
            | Self::View { .. }
            | Self::End { .. }
            | Self::Consume { .. }
            | Self::Clip { .. }
            | Self::Draw { .. }
            | Self::CinematicMissileUpdate { .. }
            | Self::CinematicMissileDraw { .. }
            | Self::CinematicMissilePresentation { .. }
            | Self::Created { .. }) => other.check_unchained(rules).map(|()| None),
        }
    }

    fn check_unchained(&self, rules: Rules) -> Result<(), String> {
        let id = "after";
        match self {
            Self::Spacing { before, after } => after.check(&spacing(before, rules), id),
            Self::Mode { before, after } => after.check(&mode_observation(before, rules)?, id),
            Self::Spawn { before, after } => after.check(&spawning(before)?, id),
            Self::Origin { before, after } => after.check(&origin(before), id),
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
            Self::Created { before, after } => same(after.as_ref(), &creation(before)?, id),
            Self::Update { .. } => Ok(()),
        }
    }
}

struct ScenarioCheckpoint {
    step: u16,
    state: StateRecord,
}

impl Case {
    fn check_source(&self) -> Result<(), String> {
        match (Source::read(&self.source)?, &self.operation) {
            (Source::Recorded { .. }, Operation::Created { .. }) | (Source::Constructed, _) => {
                Ok(())
            }
            (Source::Recorded { row, cut }, _) => Err(format!(
                "{}: recorded source {row}:{cut} outside the created vectors",
                self.id
            )),
        }
    }

    fn check_predecessor(&self, state: &StateRecord) -> Result<(), String> {
        let Operation::Update { before, .. } = &self.operation else {
            return Err(format!("{}: missing linked state", self.id));
        };
        same(&before.state, state, &format!("{}: linked state", self.id))
    }
}

#[derive(Default)]
struct SuiteProgress {
    failures: Vec<String>,
    scenarios: BTreeMap<String, ScenarioCheckpoint>,
}

impl Case {
    fn rules(&self) -> Rules {
        match &self.rules {
            Some(overrides) => overrides.rules(),
            None => Rules::REFERENCE,
        }
    }

    fn check_scenario(
        &self,
        scenarios: &BTreeMap<String, ScenarioCheckpoint>,
    ) -> Result<(), String> {
        match self.step {
            Some(step) => self.check_step(step, scenarios),
            None => Ok(()),
        }
    }

    fn check_step(
        &self,
        step: u16,
        scenarios: &BTreeMap<String, ScenarioCheckpoint>,
    ) -> Result<(), String> {
        match self
            .scenario
            .as_ref()
            .and_then(|scenario| scenarios.get(scenario))
        {
            Some(last) => {
                assert_eq!(step, last.step.wrapping_add(1));
                self.check_predecessor(&last.state)
            }
            None => Ok(()),
        }
    }
}

fn with_case(mut progress: SuiteProgress, case: &Case) -> Result<SuiteProgress, String> {
    case.check_source()?;
    let rules = case.rules();
    case.check_scenario(&progress.scenarios)?;
    match (case.operation.check(rules), &case.scenario, case.step) {
        (Ok(Some(state)), Some(scenario), Some(step)) => {
            let _ = progress
                .scenarios
                .insert(scenario.clone(), ScenarioCheckpoint { step, state });
        }
        (Ok(_), _, _) => {}
        (Err(e), _, _) => {
            progress
                .failures
                .push(format!("{}: {e}; entries {:?}", case.id, case.entries));
        }
    }
    Ok(progress)
}

#[test]
fn supplied_vectors() -> Result<(), String> {
    let suite = read_suite()?;
    let SuiteProgress { failures, .. } = suite
        .vector
        .iter()
        .try_fold(SuiteProgress::default(), with_case)?;
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
const ONE_SHOT_SUPPLY: MissileSupply = MissileSupply {
    release: MissileRelease::Allowed,
    selection: MissileSelection::OneShot,
    ammo: 1,
};
const RELEASED_MISSILE_SUPPLY: MissileSupply = MissileSupply {
    release: MissileRelease::Allowed,
    selection: MissileSelection::Selected,
    ammo: MISSILE_AMMO,
};

#[test]
fn intro_fight_lock_shots_only_hit_and_hide() -> Result<(), String> {
    let mut fight = LockFight {
        content: arsenal(invented_content(radius(TEST_RADIUS))),
        world: ScriptedWorld::default(),
        state: empty_state(),
    };
    lock_flight(&mut fight)?;
    lock_impact(&mut fight)
}
const LOCK_PUFF_POSITION: usize = 17;
struct LockFight {
    content: WeaponContent,
    world: ScriptedWorld,
    state: State,
}
impl LockFight {
    fn turn(&mut self, mode: UpdateMode) -> IntroFightUpdate {
        let input = pressed_input(mode);
        IntroFightTurn::new(input, &self.content, Rules::REFERENCE, &mut self.world)
            .update(&mut self.state, RELEASED_MISSILE_SUPPLY)
            .unwrap()
    }
}
fn slot0_candidate(whole_x: u16) -> MissileCandidate {
    MissileCandidate {
        slot: ShotSlot::Slot0,
        whole_x,
    }
}
fn lock_flight(fight: &mut LockFight) -> Result<(), String> {
    const LOCK_X: u16 = 20;
    const FLIGHT_X: [u16; 3] = [18, 17, 15];
    const PUFF_AT: [u16; 2] = [15, 28];
    let released = fight.turn(UpdateMode::WithCannon);
    assert_eq!(
        released.events,
        [Event::MissileDebit, Event::Protection(MISSILE_PROTECTION)]
    );
    assert_eq!(released.candidates, [slot0_candidate(LOCK_X)]);
    assert_eq!(fight.state.cooldown, ShotCooldown(MISSILE_SPACING));
    for expected_x in FLIGHT_X {
        let flown = fight.turn(UpdateMode::ShotsOnly);
        assert_eq!(flown.candidates, [slot0_candidate(expected_x)]);
    }
    assert_eq!(
        fight.state.cooldown,
        ShotCooldown(MISSILE_SPACING),
        "ShotsOnly holds cooldown"
    );
    assert_eq!(fight.state.count, ShotCount(1), "ShotsOnly never releases");
    let view = ScreenOrigin(axes([0, 0]));
    for _ in 0..2 {
        let puff = flying_missile_puff(&mut fight.state, view, &fight.content.missile)?;
        assert_eq!(
            (puff.position, puff.picture, pair(puff.screen.0)),
            (LOCK_PUFF_POSITION, AIR1, PUFF_AT)
        );
    }
    Ok(())
}
fn lock_impact(fight: &mut LockFight) -> Result<(), String> {
    const HIT_X: u16 = 12;
    let flown = fight.turn(UpdateMode::ShotsOnly);
    assert_eq!(flown.candidates, [slot0_candidate(HIT_X)]);
    let missile = &fight.content.missile;
    let s = &mut fight.state;
    let hit = |state: &mut State| {
        Some(ShotSlot::Slot0).filter(|&slot| encounter_hit(state, slot, missile).is_ok())
    };
    assert_eq!(hit(s), Some(ShotSlot::Slot0));
    assert_eq!(hit(s), None);
    let ShotState::Impact { body } = &s.slots[ShotSlot::Slot0] else {
        return Err("the same missile becomes the impact".into());
    };
    assert_eq!(body.picture, Some(DART));
    let view = ScreenOrigin(axes([0, 0]));
    let exhaust_pictures: Vec<PictureId> = (0..2)
        .flat_map(|_| impact_exhaust_pictures(s, view, missile))
        .collect();
    assert_eq!(exhaust_pictures, [AIR1, AIR2]);
    let burst = fight.turn(UpdateMode::ShotsOnly);
    assert_eq!(burst.candidates, []);
    let ShotState::Impact { body: impact_body } = &fight.state.slots[ShotSlot::Slot0] else {
        return Err("impact continues".into());
    };
    assert_eq!(impact_body.picture, Some(STAR));
    let hidden = fight.state.clone();
    let ExhaustSlot::Puff(puff) = &hidden.exhaust[LOCK_PUFF_POSITION] else {
        return Err("exhaust survives the hide".into());
    };
    assert_eq!(exhaust_age(puff, plume_frames(&fight.content.missile)), 3);
    assert_eq!(hidden.count, ShotCount(1));
    Ok(())
}
fn pressed_input(mode: UpdateMode) -> UpdateInput {
    let pressed = IntroInputRecord {
        new_press: Some(ShootPress::New),
        width_screens: Some(0),
        ..IntroInputRecord::default()
    };
    intro_input(&pressed, mode)
}
fn flying_missile_puff(
    s: &mut State,
    view: ScreenOrigin,
    missile: &MissileContent,
) -> Result<ExhaustIntent, String> {
    let drawn = intro_pictures(s, view, missile);
    assert_eq!(drawn.missiles.len(), 1);
    drawn
        .exhaust
        .into_iter()
        .next()
        .ok_or_else(|| "missing exhaust picture".to_owned())
}
fn impact_exhaust_pictures(
    s: &mut State,
    view: ScreenOrigin,
    missile: &MissileContent,
) -> Vec<PictureId> {
    let drawn = intro_pictures(s, view, missile);
    assert_eq!(drawn.missiles.len(), 0, "impacts are omitted");
    drawn.exhaust.into_iter().map(|e| e.picture).collect()
}
#[test]
fn power_beam_and_cinematic_missile_offers_at_release_and_impact() {
    let input = intro_input(
        &IntroInputRecord {
            shoot: Some(ShootButton::Held),
            new_press: Some(ShootPress::New),
            ..IntroInputRecord::default()
        },
        UpdateMode::WithCannon,
    );
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    check_beam_offers(&input, &content);
    check_missile_offers(&input, &content);
}

fn check_beam_offers(input: &UpdateInput, content: &WeaponContent) {
    let mut beam = empty_state();
    let mut beam_world = ScriptedWorld::cells(Vec::from([Vec::from([ContactResponse::Blocks])]));
    let beam_events = BeamTurn::new(
        input.clone(),
        &content.beam,
        Rules::REFERENCE,
        &mut beam_world,
    )
    .update(&mut beam)
    .unwrap();
    assert_eq!(phase(&beam.slots[ShotSlot::Slot0]), ShotPhase::Impact);
    assert_eq!(beam_events, blocked_beam_events());
}

fn check_missile_offers(input: &UpdateInput, content: &WeaponContent) {
    let mut missile = empty_state();
    let mut missile_world = ScriptedWorld {
        point_response: ContactResponse::Blocks,
        ..ScriptedWorld::default()
    };
    let result = IntroFightTurn::new(input.clone(), content, Rules::REFERENCE, &mut missile_world)
        .update(&mut missile, RELEASED_MISSILE_SUPPLY)
        .unwrap();
    assert_eq!(phase(&missile.slots[ShotSlot::Slot0]), ShotPhase::Impact);
    assert_eq!(
        result.events,
        [Event::MissileDebit, Event::Protection(MISSILE_PROTECTION)]
    );
}

fn blocked_beam_events() -> [Event; 3] {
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
    ]
}
fn far_contact(centre: [u16; 2]) -> Contact {
    Contact {
        slot: ShotSlot::Slot0,
        heading: FiringDirection::Right,
        axis: Axis::Horizontal,
        centre: axes(centre),
        radius: radius(TEST_RADIUS),
        leading_boundary: 102,
        perpendicular_start: 198,
        cell_count: 1,
    }
}
#[test]
fn fresh_muzzle_impact_outside_view() {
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
    });
    let content = invented_content(radius(TEST_RADIUS));
    let mut state = empty_state();
    let mut world = ScriptedWorld::cells(Vec::from([Vec::from([ContactResponse::Blocks])]));
    let events = BeamTurn::new(input, &content, Rules::REFERENCE, &mut world)
        .update(&mut state)
        .unwrap();
    let expected = slot_zero_state(
        ShotCooldown(HELD_SPACING),
        ShotCount(0),
        ShotState::Free {
            trail: WrappingTimer(INITIAL_TRAIL),
            retained_fraction: axes([PixelFraction(0), PixelFraction(0)]),
        },
    );
    assert_eq!(state, expected);
    assert_eq!(events, blocked_beam_events());
    let contact = far_contact(TEST_CENTRE);
    assert_eq!(
        world.visits,
        [ContactVisit {
            contact,
            cells: Vec::from([0]),
        }]
    );
}
#[test]
fn unusual_restored_state_and_content() -> Result<(), String> {
    restored_count_wraps()?;
    record_parse_refusals()?;
    observation_refusals()?;
    validate_content(&invented_content(radius(TEST_RADIUS)))?;
    Ok(())
}

fn wide_cannon() -> CannonInput {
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
    });
    assert_eq!(
        cannon_origin(&cannon).map(|origin| pair(origin.centre.0)),
        Some(EXPECTED_ORIGIN)
    );
    cannon
}

fn restored_count_wraps() -> Result<(), String> {
    const RESTORED_COUNT: u16 = 32773;
    let cannon = wide_cannon();
    let mut state = State {
        count: ShotCount(RESTORED_COUNT),
        ..empty_state()
    };
    let content = PowerBeam {
        damage: Damage::new(0).unwrap(),
        ..beam_with_hold(radius(TEST_RADIUS), FrameHold::new(0).unwrap())
    };
    let first = prepare_shot(&mut state, &cannon, &content).map(|shot| shot.slot);
    assert_eq!(first, Some(ShotSlot::Slot0));
    let mut spaced = State {
        cooldown: ShotCooldown(0),
        ..state
    };
    let second = prepare_shot(&mut spaced, &cannon, &content).map(|shot| shot.slot);
    assert_eq!(second, first);
    assert_eq!(
        spaced.count.0,
        RESTORED_COUNT.wrapping_add(1).wrapping_add(1)
    );
    if let Some(body) = spaced.slots[ShotSlot::Slot0].body_mut() {
        assert_eq!(body.advance_clip(&content.clips), ClipProgress::Continue);
        assert_eq!(body.remaining_hold, WrappingTimer(0));
        assert_eq!(body.advance_clip(&content.clips), ClipProgress::Continue);
        assert_eq!(body.remaining_hold, WrappingTimer(u16::MAX));
    }
    assert_eq!(spaced, roundtrip(&spaced)?);
    removal_clamps(spaced);
    Ok(())
}

fn removal_clamps(spaced: State) {
    const REMOVAL_COUNT: u16 = 32768;
    const CLAMP_BOUNDARY: u16 = 32767;
    let mut removing = State {
        count: ShotCount(REMOVAL_COUNT),
        ..spaced
    };
    removing.slots[ShotSlot::Slot0].remove(&mut removing.count);
    assert_eq!(removing.count, ShotCount(CLAMP_BOUNDARY));
}

fn observation_refusals() -> Result<(), String> {
    let seen = ViewAfter {
        lifetime_view: Some(LifetimeView::Inside),
    };
    assert_eq!(seen.check(&ViewAfter::default(), "strict").ok(), None);
    let partial = SpacingAfter { cooldown: Some(1) };
    assert_eq!(partial.check(&partial, "partial").err(), None);
    assert_eq!(
        partial
            .check(&SpacingAfter { cooldown: Some(2) }, "partial")
            .ok(),
        None
    );
    let made = creation(&CreatedBefore {
        state: state_value(&empty_state()),
        puffs: Vec::new(),
    })?;
    let with_event = CreatedAfter {
        events: Vec::from([EventRecord::MissileDebit]),
        ..made.clone()
    };
    assert_eq!(same(&made, &with_event, "complete").ok(), None);
    assert_eq!(
        clip(&ClipRecord {
            frames: Vec::new(),
            ending: ClipEnding::Remove,
        })
        .ok(),
        None
    );
    Ok(())
}

fn record_parse_refusals() -> Result<(), String> {
    assert_ne!(
        toml::from_str::<InputRecord>("unknown_input = true").err(),
        None
    );
    assert_ne!(
        toml::from_str::<ViewAfter>("unknown_output = true").err(),
        None
    );
    let negative_clip = toml::from_str::<BodyRecord>("clip = \"Unknown\"");
    assert_eq!(negative_clip.ok().map(|record| record.clip), None);
    assert_ne!(
        toml::from_str::<BodyRecord>("clip = { PowerBeam = { Flight = \"Unknown\" } }").err(),
        None
    );
    let negative_picture = toml::from_str::<BodyRecord>("picture = 65536");
    assert_eq!(negative_picture.ok().map(|record| record.picture), None);
    assert_ne!(
        toml::from_str::<BodyRecord>("appearance = { PowerBeam = 65536 }").err(),
        None
    );
    let unknown_appearance = toml::from_str::<BodyRecord>("appearance = \"Unknown\"");
    assert_eq!(
        unknown_appearance.ok().map(|record| record.appearance),
        None
    );
    let limits =
        toml::from_str::<BodyRecord>("picture = 65535\nappearance = { PowerBeam = 65535 }")
            .map_err(|error| error.to_string())?;
    assert_eq!(limits.picture, Some(PictureId(u16::MAX)));
    assert_eq!(
        limits.appearance,
        Some(TrailAppearanceId::PowerBeam(PowerTrailId(u16::MAX)))
    );
    Ok(())
}

#[test]
fn authored_intro_records_refuse_unknown_cases() {
    assert_eq!(
        toml::from_str::<IntroShotRecord>(r#"phase = "Unknown""#)
            .ok()
            .map(|record| record.phase),
        None
    );
    assert_eq!(
        toml::from_str::<IntroShotRecord>(r#"kind = "Missile""#)
            .ok()
            .map(|record| record.kind),
        None
    );
    assert_eq!(
        toml::from_str::<IntroShotRecord>(r#"kind = { Missile = "Unknown" }"#)
            .ok()
            .map(|record| record.kind),
        None
    );
    assert_ne!(
        toml::from_str::<IntroUpdateBefore>(r#"mode = { Update = "Hold" }"#).err(),
        None,
        "unexpected update case"
    );
}

#[test]
fn authored_turn_records_refuse_unknown_cases() {
    assert_eq!(
        toml::from_str::<InputRecord>(r#"mode = "Hold""#)
            .ok()
            .map(|record| record.mode),
        None
    );
    assert_eq!(
        toml::from_str::<CannonRecord>(r#"aim = { Aimed = "Unknown" }"#)
            .ok()
            .map(|record| record.aim),
        None
    );
    assert_eq!(
        toml::from_str::<MotionAfter>(r#"contact_axes = ["Unknown"]"#)
            .ok()
            .map(|record| record.contact_axes),
        None
    );
    assert_eq!(
        toml::from_str::<IntroUpdateAfter>(r#"sounds = [{ Fire = "Slot5" }]"#)
            .ok()
            .map(|record| record.sounds),
        None
    );
    assert_ne!(
        toml::from_str::<DrawBefore>(
            r#"
            flicker = "Even"
            slots = []
            view = { Rotating = { Slot5 = [0, 0] } }
            "#,
        )
        .err(),
        None,
        "unknown view slot"
    );
}

#[test]
fn ordinary_late_consumption_and_drawing() -> Result<(), String> {
    let initial = body(&BodyRecord {
        trail: Some(1),
        remaining: Some(2),
        next: Some(1),
        picture: Some(SPARK),
        appearance: Some(DOTS),
        ..BodyRecord::default()
    })?;
    let mut s = flying_alone(initial.clone());
    let mut world = ScriptedWorld::default();
    let events = unaccelerated_turn(&mut s, &mut world);
    let trail = trail_of(&initial);
    let expected_body = ShotBody {
        trail: WrappingTimer(INITIAL_TRAIL),
        remaining_hold: WrappingTimer(1),
        ..initial
    };
    assert_eq!(s, flying_alone(expected_body.clone()));
    assert_eq!(events, [trail]);
    assert_eq!(world.visits, []);
    s.consume(ShotSlot::Slot0);
    assert_eq!(s, consumed_alone(expected_body));
    assert_eq!(quiet_room_pictures(&s), spark_at_centre());
    let initial_events = unaccelerated_turn(&mut s, &mut world);
    assert_eq!(s, removed_slot_zero());
    assert_eq!(initial_events, []);
    assert_eq!(world.visits, []);
    assert_eq!(
        quiet_room_pictures(&s),
        PictureIntents {
            flying: Vec::new(),
            impact: Vec::new()
        }
    );
    Ok(())
}

fn quiet_room_input() -> UpdateInput {
    input(&InputRecord {
        mode: Some(UpdateMode::ShotsOnly),
        room_screens: Some([0, 0]),
        ..InputRecord::default()
    })
}

fn unaccelerated_turn(s: &mut State, world: &mut ScriptedWorld) -> Vec<Event> {
    let i = quiet_room_input();
    let c = invented_content(radius(TEST_RADIUS));
    let rules = Rules {
        acceleration: BeamSpeed(0),
        trail_interval: Rules::REFERENCE.trail_interval,
    };
    BeamTurn::new(i, &c, rules, world).update(s).unwrap()
}

fn quiet_room_pictures(s: &State) -> PictureIntents {
    pictures(
        s,
        FlickerPhase::Odd,
        &DrawView::Normal(quiet_room_input().camera),
    )
}

fn spark_at_centre() -> PictureIntents {
    PictureIntents {
        flying: Vec::from([PictureIntent {
            slot: ShotSlot::Slot0,
            picture: SPARK,
            screen: ScreenCentre(axes([100, 200])),
        }]),
        impact: Vec::new(),
    }
}

fn consumed_alone(body: ShotBody) -> State {
    slot_zero_state(
        ShotCooldown(0),
        ShotCount(1),
        ShotState::Flying {
            body,
            consumed: ShotConsumption::Consumed,
        },
    )
}

fn removed_slot_zero() -> State {
    slot_zero_state(
        ShotCooldown(0),
        ShotCount(0),
        ShotState::Free {
            trail: WrappingTimer(INITIAL_TRAIL),
            retained_fraction: axes([PixelFraction(0), PixelFraction(0)]),
        },
    )
}

fn forbidden_aim_input() -> UpdateInput {
    input(&InputRecord {
        camera: Some([500, 500]),
        cannon: CannonRecord {
            shoot: Some(ShootButton::Held),
            aim: Some(MuzzleAim::Forbidden),
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })
}
fn old_impact_body() -> Result<ShotBody, String> {
    body(&BodyRecord {
        clip: Some(IMPACT),
        remaining: Some(2),
        next: Some(1),
        picture: Some(OLD),
        appearance: Some(DOTS),
        trail: Some(1),
        ..BodyRecord::default()
    })
}
#[test]
fn ordinary_failed_preparation_and_existing_impact() -> Result<(), String> {
    const RESTORED_COOLDOWN: u16 = 257;
    let i = forbidden_aim_input();
    let initial = old_impact_body()?;
    let mut s = slot_zero_state(
        ShotCooldown(RESTORED_COOLDOWN),
        ShotCount(1),
        ShotState::Impact {
            body: initial.clone(),
        },
    );
    let retained = ShotBody {
        remaining_hold: WrappingTimer(1),
        ..initial
    };
    let expected = slot_zero_state(
        ShotCooldown(1),
        ShotCount(1),
        ShotState::Impact { body: retained },
    );
    let mut world = ScriptedWorld::default();
    let events = BeamTurn::new(
        i,
        &invented_content(radius(TEST_RADIUS)),
        Rules::REFERENCE,
        &mut world,
    )
    .update(&mut s)
    .unwrap();
    assert_eq!(s, expected);
    assert_eq!(events, []);
    assert_eq!(world.visits, []);
    Ok(())
}

#[test]
fn cooldown_readiness_uses_the_low_byte_after_signed_run_down() {
    let mut cooldown = ShotCooldown(u16::from(u8::MAX) + 2);
    update_spacing(&mut cooldown, UpdateMode::WithCannon, CannonClock::Running);
    assert_eq!(cooldown, ShotCooldown(u16::from(u8::MAX) + 1));
    assert_eq!(
        Some(cooldown).filter(|kept| kept.is_ready()),
        Some(cooldown)
    );
    update_spacing(&mut cooldown, UpdateMode::WithCannon, CannonClock::Running);
    assert_eq!(cooldown, ShotCooldown(u16::from(u8::MAX)));
    assert_eq!(Some(cooldown).filter(|kept| kept.is_ready()), None);
    let mut wrapped = ShotCooldown(u16::MAX);
    update_spacing(&mut wrapped, UpdateMode::WithCannon, CannonClock::Running);
    assert_eq!(wrapped, ShotCooldown(0));
    assert_eq!(Some(wrapped).filter(|kept| kept.is_ready()), Some(wrapped));
}

#[test]
fn ordinary_countdown_boundaries_and_modes() -> Result<(), String> {
    for case in &COUNTDOWN_CASES {
        countdown_turn(case)?;
    }
    Ok(())
}

const SIGNED_NONPOSITIVE: u16 = 32768;
struct CountdownCase {
    mode: UpdateMode,
    clock: CannonClock,
    expected_cooldown: ShotCooldown,
    expected_timer: WrappingTimer,
}
const COUNTDOWN_CASES: [CountdownCase; 4] = [
    CountdownCase {
        mode: UpdateMode::WithCannon,
        clock: CannonClock::Running,
        expected_cooldown: ShotCooldown(0),
        expected_timer: WrappingTimer(u16::MAX),
    },
    CountdownCase {
        mode: UpdateMode::WithCannon,
        clock: CannonClock::Stopped,
        expected_cooldown: ShotCooldown(FROZEN_HOLD),
        expected_timer: WrappingTimer(0),
    },
    CountdownCase {
        mode: UpdateMode::ShotsOnly,
        clock: CannonClock::Running,
        expected_cooldown: ShotCooldown(SIGNED_NONPOSITIVE),
        expected_timer: WrappingTimer(u16::MAX),
    },
    CountdownCase {
        mode: UpdateMode::ShotsOnly,
        clock: CannonClock::Stopped,
        expected_cooldown: ShotCooldown(SIGNED_NONPOSITIVE),
        expected_timer: WrappingTimer(u16::MAX),
    },
];

fn countdown_body() -> Result<ShotBody, String> {
    body(&BodyRecord {
        remaining: Some(0),
        next: Some(1),
        trail: Some(0),
        picture: Some(SPARK),
        appearance: Some(DOTS),
        ..BodyRecord::default()
    })
}

fn clocked_input(mode: UpdateMode, clock: CannonClock) -> UpdateInput {
    UpdateInput {
        mode,
        clock,
        ..input(&InputRecord {
            room_screens: Some([0, 0]),
            ..InputRecord::default()
        })
    }
}

fn countdown_turn(case: &CountdownCase) -> Result<(), String> {
    let &CountdownCase {
        mode,
        clock,
        expected_cooldown,
        expected_timer,
    } = case;
    let body = countdown_body()?;
    let mut s = slot_zero_state(
        ShotCooldown(SIGNED_NONPOSITIVE),
        ShotCount(1),
        ShotState::Flying {
            body: body.clone(),
            consumed: ShotConsumption::Available,
        },
    );
    let i = clocked_input(mode, clock);
    let expected = slot_zero_state(
        expected_cooldown,
        ShotCount(1),
        ShotState::Flying {
            body: ShotBody {
                trail: expected_timer,
                remaining_hold: expected_timer,
                ..body
            },
            consumed: ShotConsumption::Available,
        },
    );
    let mut world = ScriptedWorld::default();
    let content = invented_content(radius(TEST_RADIUS));
    let events = BeamTurn::new(i, &content, STILL_RULES, &mut world)
        .update(&mut s)
        .unwrap();
    assert_eq!(s, expected, "{mode:?} clock {clock:?}");
    assert_eq!(events, []);
    assert_eq!(world.visits, []);
    Ok(())
}

const STILL_RULES: Rules = Rules {
    acceleration: BeamSpeed(0),
    trail_interval: WrappingTimer(0),
};
fn stopped_shots_input() -> UpdateInput {
    input(&InputRecord {
        mode: Some(UpdateMode::ShotsOnly),
        clock: Some(CannonClock::Stopped),
        room_screens: Some([0, 0]),
        ..InputRecord::default()
    })
}
const fn trail_of(body: &ShotBody) -> Event {
    Event::Trail {
        slot: ShotSlot::Slot0,
        position: body.position,
        picture: body.picture,
        appearance: body.trail_appearance,
    }
}
#[test]
fn ordinary_zero_content_hold_and_trail_interval() -> Result<(), String> {
    let initial = body(&BodyRecord {
        trail: Some(1),
        picture: Some(OLD),
        appearance: Some(DOTS),
        ..BodyRecord::default()
    })?;
    let mut s = flying_alone(initial.clone());
    let c = beam_with_hold(radius(TEST_RADIUS), FrameHold::new(0).unwrap());
    let i = stopped_shots_input();
    let rules = STILL_RULES;
    let expected_body = ShotBody {
        trail: WrappingTimer(0),
        remaining_hold: WrappingTimer(0),
        next_frame: ClipFrame::at(1),
        picture: Some(SPARK),
        ..initial
    };
    let after_zero_hold = flying_alone(expected_body.clone());
    let mut world = ScriptedWorld::default();
    let events = BeamTurn::new(i.clone(), &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    assert_eq!(s, after_zero_hold);
    assert_eq!(events, [trail_of(&initial)]);
    assert_eq!(world.visits, []);
    let after_wrap = flying_alone(ShotBody {
        trail: WrappingTimer(u16::MAX),
        remaining_hold: WrappingTimer(u16::MAX),
        ..expected_body
    });
    let next_events = BeamTurn::new(i, &c, rules, &mut world)
        .update(&mut s)
        .unwrap();
    assert_eq!(s, after_wrap);
    assert_eq!(next_events, []);
    assert_eq!(world.visits, []);
    Ok(())
}

#[test]
fn missile_speed_and_position_wrap_together() -> Result<(), String> {
    let base = body(&BodyRecord::default())?;
    let mut shot = ShotBody {
        kind: ShotKind::Missile(MissileLaunch::Launched),
        position: Pair {
            x: FixedPosition(0xffff_ff00),
            y: base.position.y,
        },
        speed: Pair {
            x: BeamSpeed(i16::MIN),
            y: base.speed.y,
        },
        ..base
    };
    missile_travel(&mut shot, Inheritance::stationary());
    assert_eq!(shot.speed.x, BeamSpeed(32_688));
    assert_eq!(shot.position.x, FixedPosition(8_367_872));
    Ok(())
}

#[test]
fn restored_zero_exhaust_hold_wraps() -> Result<(), String> {
    let empty = empty_state();
    let initial_puff = ExhaustPuff {
        position: Pair { x: 0, y: 0 },
        appearance: PLUME,
        picture: Some(AIR1),
        next_frame: ClipFrame::at(1),
        remaining_hold: WrappingTimer(0),
    };
    let mut exhaust = empty.exhaust;
    exhaust[0] = ExhaustSlot::Puff(initial_puff.clone());
    let state = State { exhaust, ..empty };
    let mut restored = roundtrip(&state)?;
    let pictures = intro_pictures(
        &mut restored,
        ScreenOrigin(Pair { x: 0, y: 0 }),
        &missile_content(),
    );
    let puff = ExhaustPuff {
        remaining_hold: WrappingTimer(u16::MAX),
        ..initial_puff
    };
    assert_eq!(
        pictures.exhaust,
        [ExhaustIntent {
            position: 0,
            picture: AIR1,
            screen: ScreenCentre(puff.position),
        }]
    );
    assert_eq!(restored.exhaust[0], ExhaustSlot::Puff(puff));
    Ok(())
}

fn beam_beside(missile_slot: ShotSlot, missile: &ShotState) -> Result<State, String> {
    let State {
        slots,
        exhaust,
        cooldown,
        ..
    } = empty_state();
    let beam = ShotState::Flying {
        body: body(&BodyRecord {
            remaining: Some(2),
            trail: Some(2),
            ..BodyRecord::default()
        })?,
        consumed: ShotConsumption::Available,
    };
    Ok(State {
        count: ShotCount(2),
        slots: with_slot(
            with_slot(slots, missile_slot, missile),
            ShotSlot::Slot0,
            &beam,
        ),
        exhaust,
        cooldown,
    })
}
#[test]
fn beam_only_update_holds_a_missile() -> Result<(), String> {
    let IntroShot {
        slot: missile_slot,
        shot: missile,
    } = intro_shot(&IntroShotRecord {
        slot: Some(1),
        ..IntroShotRecord::default()
    })?;
    let mut s = beam_beside(missile_slot, &missile)?;
    let beam_before = s.slots[ShotSlot::Slot0].clone();
    let i = input(&InputRecord {
        mode: Some(UpdateMode::ShotsOnly),
        room_screens: Some([0, 0]),
        ..InputRecord::default()
    });
    let mut world = ScriptedWorld::default();
    let events = BeamTurn::new(
        i,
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
    assert_eq!(events, []);
    assert_eq!(world.points, []);
    Ok(())
}

fn suite_case(id: &str) -> Result<Case, String> {
    let suite = read_suite()?;
    suite
        .vector
        .into_iter()
        .find(|case| case.id == id)
        .ok_or_else(|| format!("{id}: no such vector"))
}
struct CinematicVector {
    id: String,
    before: IntroUpdateBefore,
    after: IntroUpdateAfter,
}

fn cinematic_vector(requested: &str) -> Result<CinematicVector, String> {
    let Case { id, operation, .. } = suite_case(requested)?;
    let Operation::CinematicMissileUpdate { before, after } = operation else {
        return Err(format!("{id}: not a cinematic missile update"));
    };
    Ok(CinematicVector {
        id,
        before: *before,
        after: *after,
    })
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
    contacts: Vec<PointContact>,
    observed: IntroUpdateAfter,
    cooldown_after_spacing: Option<ShotCooldown>,
}
fn discovery_spacing(state: &mut State, spacings: usize) -> SpacedWeaponsTurn {
    let mut spaced = SpacedWeaponsTurn {
        prior_cooldown: state.cooldown,
    };
    for _ in 0..spacings {
        spaced = space_discovery_release(state);
    }
    spaced
}

fn cinematic_turn(
    r: &IntroUpdateBefore,
    route: WeaponsRoute,
    supply: MissileSupply,
) -> Result<RouteOutcome, String> {
    assert_eq!(r.mode, None, "a time-running cannon-and-shots turn");
    assert_eq!(r.hit_slot, None, "a time-running cannon-and-shots turn");

    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let mut state = intro_state(&r.state, &content.missile)?;
    let input = intro_input(&r.input, UpdateMode::WithCannon);
    let mut world = ScriptedWorld {
        point_response: r.point_response.unwrap_or(ContactResponse::Passes),
        ..ScriptedWorld::default()
    };
    let spaced = match route {
        WeaponsRoute::Complete => None,
        WeaponsRoute::Discovery { spacings } => Some(discovery_spacing(&mut state, spacings)),
    };
    let cooldown_after_spacing = spaced.as_ref().map(|_| state.cooldown);
    let turn = IntroFightTurn::new(input, &content, Rules::REFERENCE, &mut world);
    let update = match spaced {
        None => turn.update(&mut state, supply),
        Some(prepared) => prepared.continue_release(turn, &mut state, supply),
    }
    .unwrap();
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
struct ComparedRoutes {
    complete: RouteOutcome,
    discovery: RouteOutcome,
}

impl CinematicVector {
    fn compare_routes(&self) -> Result<ComparedRoutes, String> {
        let id = self.id.as_str();
        let supply = intro_supply(&self.before);
        let complete = cinematic_turn(&self.before, WeaponsRoute::Complete, supply)?;
        let discovery = cinematic_turn(&self.before, DISCOVERY, supply)?;
        self.after
            .check(&complete.observed, &format!("{id} complete"))?;
        self.after
            .check(&discovery.observed, &format!("{id} discovery"))?;
        assert_same_turn(&complete, &discovery, id);
        Ok(ComparedRoutes {
            complete,
            discovery,
        })
    }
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

fn idle_spacing_vector() -> Result<CinematicVector, String> {
    let Case {
        id: spacing_id,
        operation,
        ..
    } = suite_case("W-cool-positive")?;
    let Operation::Spacing {
        before: spacing_before,
        after: spacing_after,
    } = operation
    else {
        return Err(format!("{spacing_id}: not a spacing vector"));
    };
    assert_eq!(spacing_before.clock, CannonClock::Running);
    spacing_after.check(
        &spacing(&spacing_before, Rules::REFERENCE),
        "ordinary update",
    )?;
    let cooled = spacing_after.cooldown.ok_or("W-cool-positive: cooldown")?;
    Ok(CinematicVector {
        id: spacing_id,
        before: idle_cannon(spacing_before.cooldown),
        after: IntroUpdateAfter {
            cooldown: Some(cooled),
            ..IntroUpdateAfter::default()
        },
    })
}

fn assert_spaced_routes(vector: &CinematicVector, cooled: u16) -> Result<(), String> {
    let case = vector.id.as_str();
    let ComparedRoutes {
        complete,
        discovery,
    } = vector.compare_routes()?;
    assert_eq!(
        complete.state.cooldown,
        ShotCooldown(cooled),
        "{case} complete"
    );
    assert_eq!(
        discovery.cooldown_after_spacing,
        Some(ShotCooldown(cooled)),
        "{case}: 2 → 1 before the continuation"
    );
    assert_eq!(
        discovery.state.cooldown,
        ShotCooldown(cooled),
        "{case}: 1 after the continuation"
    );
    assert_unusual_spacings(&vector.before, case)
}

fn assert_unusual_spacings(r: &IntroUpdateBefore, case: &str) -> Result<(), String> {
    let supply = intro_supply(r);
    let skipped = cinematic_turn(r, WeaponsRoute::Discovery { spacings: 0 }, supply)?;
    let twice = cinematic_turn(r, WeaponsRoute::Discovery { spacings: 2 }, supply)?;
    assert_eq!(
        skipped.cooldown_after_spacing,
        Some(ShotCooldown(2)),
        "{case} skipped"
    );
    assert_eq!(
        twice.cooldown_after_spacing,
        Some(ShotCooldown(0)),
        "{case} twice"
    );
    assert_eq!(
        skipped.state.cooldown,
        ShotCooldown(2),
        "{case}: skipping leaves 2"
    );
    Ok(())
}

#[test]
fn discovery_release_spaces_once_like_the_complete_turn() -> Result<(), String> {
    let idle = idle_spacing_vector()?;
    let cooled = idle.after.cooldown.ok_or("W-cool-positive: cooldown")?;
    let cooling = cinematic_vector("W-missile-cooling")?;
    assert_eq!(cooling.before.state.cooldown, idle.before.state.cooldown);
    for vector in [&idle, &cooling] {
        assert_spaced_routes(vector, cooled)?;
    }
    let twice = cinematic_turn(
        &idle.before,
        WeaponsRoute::Discovery { spacings: 2 },
        intro_supply(&idle.before),
    )?;
    assert_eq!(
        twice.state.cooldown,
        ShotCooldown(0),
        "spacing twice leaves 0"
    );
    Ok(())
}

#[test]
fn discovery_release_fires_like_the_complete_turn() -> Result<(), String> {
    for case in ["W-missile-press", "W-missile-unselected"] {
        let _ = cinematic_vector(case)?.compare_routes()?;
    }
    Ok(())
}

#[test]
fn discovery_release_fires_with_the_selection_item_controls_leave() -> Result<(), String> {
    for case in ["W-missile-unselected", "W-missile-press"] {
        let CinematicVector { before: r, .. } = cinematic_vector(case)?;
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
    let vector = cinematic_vector("W-missile-candidate-order")?;
    assert_eq!(
        vector.before.state.shots.as_ref().map(Vec::len),
        Some(2),
        "two existing shots"
    );
    let ComparedRoutes {
        complete,
        discovery,
    } = vector.compare_routes()?;
    let expected = Vec::from([
        PointContact {
            slot: ShotSlot::Slot4,
            centre: axes([33, 27]),
        },
        PointContact {
            slot: ShotSlot::Slot0,
            centre: axes([18, 27]),
        },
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
    let expected = types::bounded::RangeError {
        number: 32768,
        min: 0,
        max: 32767,
    };
    assert_eq!(
        Damage::try_from(32768).as_ref().err(),
        Some(&expected),
        "Damage refusal did not report the expected range"
    );
    assert_eq!(
        FrameHold::try_from(32768).as_ref().err(),
        Some(&expected),
        "FrameHold refusal did not report the expected range"
    );
}

#[test]
fn discovery_spacing_rolls_back_to_the_final_advance() {
    let content = arsenal(invented_content(radius(TEST_RADIUS)));
    let input = new_press_input();
    let supply = ONE_SHOT_SUPPLY;
    let before = spaced_by_one();
    let mut state = before.clone();
    let prepared = discovery_spacing(&mut state, 2);
    assert_eq!(prepared.prior_cooldown, ShotCooldown(0));
    let expected = State {
        cooldown: ShotCooldown(0),
        ..before
    };
    let mut world = RefusingWorld {
        refuse_at: Some(0),
        ..RefusingWorld::default()
    };
    let world_before = world.clone();
    let turn = IntroFightTurn::new(input, &content, Rules::REFERENCE, &mut world);
    assert_eq!(
        prepared.continue_release(turn, &mut state, supply),
        Err(first_point_refused())
    );
    assert_eq!(state, expected);
    assert_eq!(world, world_before);
}

fn ordinary_power() -> crate::PowerAdmission {
    crate::PowerAdmission {
        selection: hud::Selection::None,
        pose: crate::PowerPose::Standing,
        active_beams: types::Set::default(),
        charge: 0,
        hyper: crate::EquipmentActivity::Inactive,
        grapple: crate::EquipmentActivity::Inactive,
    }
}

#[test]
fn ordinary_power_shooting_poses() {
    use crate::PowerPose::{Crouch, Fall, Moonwalk, Running, Standing, StraightJump, WallStop};
    for pose in [
        Standing,
        Running,
        StraightJump,
        Crouch,
        Fall,
        Moonwalk,
        WallStop,
    ] {
        check_pose(pose, None, ShootButton::Held);
        check_pose(pose, Some(FiringDirection::Right), ShootButton::Held);
    }
}

#[test]
fn ordinary_power_turns_require_pending_aim() {
    use crate::PowerPose::{FallTurn, GroundTurn, JumpTurn, SpinJump};
    for pose in [GroundTurn, JumpTurn, FallTurn] {
        check_pose(pose, None, ShootButton::Up);
        check_pose(pose, Some(FiringDirection::Right), ShootButton::Held);
    }
    check_pose(SpinJump, None, ShootButton::Up);
    check_pose(SpinJump, Some(FiringDirection::Right), ShootButton::Up);
}

fn pose_input(pending: Option<FiringDirection>, shoot: ShootButton) -> UpdateInput {
    input(&InputRecord {
        cannon: CannonRecord {
            aim: Some(MuzzleAim::Aimed(FiringDirection::Right)),
            shoot: Some(shoot),
            centre: Some(REFUSAL_CENTRE),
            pending,
            ..CannonRecord::default()
        },
        ..InputRecord::default()
    })
}

fn check_pose(pose: crate::PowerPose, pending: Option<FiringDirection>, forwarded: ShootButton) {
    let beam = invented_content(radius(TEST_RADIUS));
    let mut state = State {
        cooldown: ShotCooldown(1),
        ..empty_state()
    };
    let mut expected = state.clone();
    let mut world = ScriptedWorld::default();
    let mut control = world.clone();
    let reference = pose_input(pending, forwarded);
    let effects = BeamTurn::new(reference, &beam, Rules::REFERENCE, &mut control)
        .update(&mut expected)
        .unwrap();
    let held = pose_input(pending, ShootButton::Held);
    let turn = BeamTurn::new(held, &beam, Rules::REFERENCE, &mut world)
        .space_ordinary_power(&mut state)
        .unwrap();
    assert_eq!(turn.cooldown(), ShotCooldown(0));
    let admission = crate::PowerAdmission {
        pose,
        ..ordinary_power()
    };
    let events = turn.continue_power(admission).unwrap();
    let fires = forwarded == ShootButton::Held;
    assert_eq!(state.count.active_shots(), u16::from(fires));
    assert_eq!(
        events.contains(&Event::PendingAimConsumed),
        fires && pending.is_some()
    );
    assert_eq!(state, expected);
    assert_eq!(world, control);
    assert_eq!(events, effects);
}

#[test]
fn ordinary_power_refuses_stopped_clock() {
    check_visit_refusal(UpdateInput {
        clock: CannonClock::Stopped,
        ..held_right_input(REFUSAL_CENTRE)
    });
}

#[test]
fn ordinary_power_refuses_shots_only() {
    check_visit_refusal(UpdateInput {
        mode: UpdateMode::ShotsOnly,
        ..held_right_input(REFUSAL_CENTRE)
    });
}

fn check_visit_refusal(input: UpdateInput) {
    let beam = invented_content(radius(TEST_RADIUS));
    let entering = State {
        cooldown: ShotCooldown(1),
        ..empty_state()
    };
    let mut state = entering.clone();
    let mut world = ScriptedWorld::default();
    let before = world.clone();
    let turn = BeamTurn::new(input, &beam, Rules::REFERENCE, &mut world);
    assert_eq!(
        turn.space_ordinary_power(&mut state).err(),
        Some(crate::PowerRefusal::UnsupportedVisit)
    );
    assert_eq!(state, entering);
    assert_eq!(world, before);
}

fn refused_admissions() -> [crate::PowerAdmission; 5] {
    use crate::{EquipmentActivity, PowerAdmission, PowerPose};
    use types::Beam;
    use types::supplies::{Ammo, Selectable};
    [
        PowerAdmission {
            selection: hud::Selection::Item(Selectable::Ammo(Ammo::Missiles)),
            ..ordinary_power()
        },
        PowerAdmission {
            active_beams: std::iter::once(Beam::Ice).collect(),
            ..ordinary_power()
        },
        PowerAdmission {
            charge: 1,
            ..ordinary_power()
        },
        PowerAdmission {
            hyper: EquipmentActivity::Active,
            ..ordinary_power()
        },
        PowerAdmission {
            pose: PowerPose::Unsupported,
            ..ordinary_power()
        },
    ]
}

#[test]
fn ordinary_power_refuses_competing_equipment_and_unsupported_pose() {
    use crate::PowerRefusal;
    let beam = invented_content(radius(TEST_RADIUS));
    let entering = State {
        cooldown: ShotCooldown(1),
        ..empty_state()
    };
    for admission in refused_admissions() {
        let mut state = entering.clone();
        let mut world = ScriptedWorld::default();
        let input = held_right_input(REFUSAL_CENTRE);
        let turn = BeamTurn::new(input, &beam, Rules::REFERENCE, &mut world)
            .space_ordinary_power(&mut state)
            .unwrap();
        assert_eq!(turn.cooldown(), ShotCooldown(0));
        assert_eq!(
            turn.continue_power(admission),
            Err(PowerRefusal::UnsupportedPower)
        );
        assert_eq!(state, entering);
        assert_eq!(world, ScriptedWorld::default());
    }
}
