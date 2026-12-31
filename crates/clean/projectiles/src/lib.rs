#![cfg(not(doctest))]
mod domain;
mod ordinary_power;
use collision::ProtectionFrames;
use domain::Countdown;
pub use domain::{
    Axis, BeamSpeed, CannonClock, CannonInput, Clip, ClipEnding, ClipFrame, ClipId, ClipLibrary,
    Contact, ContactRefusal, ContactResponse, Damage, DrawView, EXHAUST_POSITIONS,
    EncounterContact, Event, ExhaustAppearance, ExhaustFrame, ExhaustIntent, ExhaustPuff,
    ExhaustSlot, FixedPosition, FlickerPhase, Frame, FrameHold, INTRO_PRESENTATIONS, Inheritance,
    IntroFightUpdate, IntroPictures, IntroPresentation, MissileCandidate, MissileContent,
    MissileLaunch, MissileRelease, MissileSelection, MissileSupply, MovementDistance, Muzzle,
    MuzzleAim, MuzzleMotion, Offset, PictureId, PictureIntent, PictureIntents, PixelFraction,
    PowerBeam, PowerClipId, PowerTrailId, Radius, RoomScreens, SamusCentre, ScreenCentre,
    ScreenOrigin, ShootButton, ShootPress, ShotBody, ShotConsumption, ShotCooldown, ShotCount,
    ShotKind, ShotSlot, ShotState, State, TrailAppearanceId, UpdateInput, WeaponContent, World,
    WrappingTimer,
};
pub use ordinary_power::{EquipmentActivity, PowerAdmission, PowerPose, PowerRefusal};
use sound::{CueId, EffectOffer};
use types::Pair;
use types::bounded::{add_words, subtract_words};
use types::weapons::{FiringDirection, UpdateMode};

const BYTE_BITS: u32 = 8;
const PIXEL_BITS: u32 = 16;
const CELL_MASK: u16 = 65520;
const CELL_BITS: u32 = 4;
const MAX_SPAN: u16 = 16;
const SLOT_COUNT: u16 = 5;
const FROZEN_HOLD: u16 = 32;
const PRESSED_SPACING: u16 = 15;
const HELD_SPACING: u16 = 25;
const INITIAL_TRAIL: u16 = 4;
const PROTECTION: ProtectionFrames = ProtectionFrames(10);
const CARDINAL_BASE: i16 = 1024;
const DIAGONAL_BASE: i16 = 683;
const UP_SHIFT: u32 = 2;
const UP_EXTENSION: u16 = 49152;
const IMPACT_POINTS: u16 = 8;
const IMPACT_DAMAGE: Damage = Damage::new(IMPACT_POINTS).unwrap();
const VIEW_LOW: i16 = -64;
const VIEW_HIGH: i16 = 320;
const SCREEN_WIDTH: u16 = 256;
const SCREEN_HEIGHT: u16 = 256;
const IMPACT_LOW: i16 = -48;
const IMPACT_HIGH: i16 = 304;
const MISSILE_SPACING: u16 = 10;
const MISSILE_PROTECTION: ProtectionFrames = ProtectionFrames(20);
const MISSILE_LAUNCH_BASE: i16 = 256;
const LEFT_SPEED_GAIN: i16 = 80;
const EXHAUST_INTERVAL: u16 = 4;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub acceleration: BeamSpeed,
    pub trail_interval: WrappingTimer,
}
impl Rules {
    pub const REFERENCE: Self = Self {
        acceleration: BeamSpeed(16),
        trail_interval: WrappingTimer(4),
    };
}
impl FixedPosition {
    #[must_use]
    pub const fn integer(self) -> u16 {
        let [a, b, _, _] = self.0.to_be_bytes();
        u16::from_be_bytes([a, b])
    }
    #[must_use]
    pub const fn fraction(self) -> PixelFraction {
        let [_, _, a, b] = self.0.to_be_bytes();
        PixelFraction(u16::from_be_bytes([a, b]))
    }
    #[must_use]
    pub fn from_parts(integer: u16, fraction: PixelFraction) -> Self {
        Self(position_word(integer, fraction))
    }
    pub fn move_by(&mut self, speed: BeamSpeed) {
        let BeamSpeed(signed_step) = speed;
        let [high_step, fraction_step] = signed_step.to_be_bytes();
        let PixelFraction(old_fraction) = self.fraction();
        let fraction = add_words(old_fraction, u16::from_be_bytes([fraction_step, 0]));
        let whole_step = i16::from(i8::from_be_bytes([high_step]))
            .strict_add(fraction.carry.bit().cast_signed());
        let integer = add_words(self.integer(), whole_step.cast_unsigned());
        self.0 = position_word(integer.value.get(), PixelFraction(fraction.value.get()));
    }
    fn without_fraction(self) -> Self {
        Self::from_parts(self.integer(), PixelFraction(0))
    }
    fn shift_integer(&mut self, amount: i16) {
        let integer = add_words(self.integer(), amount.cast_unsigned())
            .value
            .get();
        self.0 = position_word(integer, self.fraction());
    }
}
fn position_word(integer: u16, PixelFraction(fraction): PixelFraction) -> u32 {
    (u32::from(integer) << PIXEL_BITS) | u32::from(fraction)
}
impl PixelFraction {
    const fn high_byte(self) -> u8 {
        let [_, high] = self.0.to_le_bytes();
        high
    }
}
impl BeamSpeed {
    const fn is_negative(self) -> bool {
        self.0.is_negative()
    }

    const fn accelerated(self, Self(acceleration): Self, axis: i16) -> Self {
        Self(self.0.wrapping_add(acceleration.wrapping_mul(axis)))
    }

    const fn with_inheritance(self, motion: u16) -> Self {
        Self(
            add_words(self.0.cast_unsigned(), motion)
                .value
                .get()
                .cast_signed(),
        )
    }

    const fn with_upward_inheritance(self, movement: Inheritance) -> Self {
        if movement.up.low_pixels() == 0 {
            self
        } else {
            let motion = movement.up.inherited_word(movement.right.fraction);
            self.with_inheritance((motion >> UP_SHIFT) | UP_EXTENSION)
        }
    }
}
impl MovementDistance {
    const fn low_pixels(self) -> u8 {
        let [low, _] = self.whole.to_le_bytes();
        low
    }

    const fn inherited_word(self, fraction: PixelFraction) -> u16 {
        u16::from_le_bytes([fraction.high_byte(), self.low_pixels()])
    }
}
impl ShotBody {
    #[must_use]
    pub const fn centre(&self) -> Pair<u16> {
        Pair {
            x: self.position.x.integer(),
            y: self.position.y.integer(),
        }
    }
}
pub fn update_spacing(cooldown: &mut ShotCooldown, mode: UpdateMode, clock: CannonClock) {
    match (mode, clock) {
        (UpdateMode::ShotsOnly, _) => (),
        (UpdateMode::WithCannon, CannonClock::Running) => cooldown.run_down_cooldown(),
        (UpdateMode::WithCannon, CannonClock::Stopped) => cooldown.hold(FROZEN_HOLD),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShotOrigin {
    heading: FiringDirection,
    centre: SamusCentre,
}
#[must_use]
fn cannon_origin(input: &CannonInput) -> Option<ShotOrigin> {
    let heading = match (input.pending_aim, input.muzzle.aim, input.previous_muzzle) {
        (Some(heading), _, _)
        | (None, MuzzleAim::Aimed(heading), _)
        | (None, MuzzleAim::PreviousAim, MuzzleAim::Aimed(heading)) => Some(heading),
        (None, MuzzleAim::Forbidden | MuzzleAim::PreviousAim, _) => None,
    }?;
    let offset = if input.muzzle_motion == MuzzleMotion::Moving {
        input.muzzle.moving[heading]
    } else {
        input.muzzle.stationary[heading]
    };
    Some(ShotOrigin {
        heading,
        centre: input.centre.cannon_at(offset, input.muzzle.lift),
    })
}
impl SamusCentre {
    const fn cannon_at(self, offset: Offset, lift: u64) -> Self {
        let centre = offset.applied_to(self.0);
        Self(Pair {
            x: centre.x,
            y: subtract_words(centre.y, pixel_word(lift.to_le_bytes())),
        })
    }

    fn with_fractions(self, fraction: Pair<PixelFraction>) -> Pair<FixedPosition> {
        Pair {
            x: FixedPosition::from_parts(self.0.x, fraction.x),
            y: FixedPosition::from_parts(self.0.y, fraction.y),
        }
    }
}
impl Offset {
    const fn applied_to(self, centre: Pair<u16>) -> Pair<u16> {
        Pair {
            x: add_words(centre.x, pixel_word(self.x.to_le_bytes()))
                .value
                .get(),
            y: add_words(centre.y, pixel_word(self.y.to_le_bytes()))
                .value
                .get(),
        }
    }
}
const fn pixel_word([low, high, ..]: [u8; 8]) -> u16 {
    u16::from_le_bytes([low, high])
}
#[must_use]
fn inherited_motion(heading: FiringDirection, movement: Inheritance) -> Pair<BeamSpeed> {
    let axes = heading.axes();
    let base = if axes.x != 0 && axes.y != 0 {
        DIAGONAL_BASE
    } else {
        CARDINAL_BASE
    };
    let forward = BeamSpeed(base);
    let backward = BeamSpeed(base.strict_neg());
    let x = match axes.x.cmp(&0) {
        std::cmp::Ordering::Greater => {
            forward.with_inheritance(movement.right.inherited_word(movement.left.fraction))
        }
        std::cmp::Ordering::Less => backward.with_inheritance(
            movement
                .left
                .inherited_word(movement.camera_vertical_fraction),
        ),
        std::cmp::Ordering::Equal => BeamSpeed(0),
    };
    let y = match axes.y.cmp(&0) {
        std::cmp::Ordering::Greater => {
            forward.with_inheritance(movement.down.inherited_word(movement.up.fraction))
        }
        std::cmp::Ordering::Less => backward.with_upward_inheritance(movement),
        std::cmp::Ordering::Equal => BeamSpeed(0),
    };
    Pair { x, y }
}
#[derive(Debug, PartialEq, Eq)]
pub struct PreparedShot {
    pub slot: ShotSlot,
    pub events: Vec<Event>,
}

pub fn prepare_shot(
    state: &mut State,
    input: &CannonInput,
    content: &PowerBeam,
) -> Option<PreparedShot> {
    let admission = state.beam_admission(input, content);
    let slot = state.admit(admission)?;
    let fired = [
        Event::FireSound {
            slot,
            offer: EffectOffer::usual(CueId::Beam),
        },
        Event::Protection(PROTECTION),
    ];
    let aimed = input.pending_aim.map(|_| Event::PendingAimConsumed);
    Some(PreparedShot {
        slot,
        events: fired.into_iter().chain(aimed).collect(),
    })
}
fn prepared_body(
    old: &ShotState,
    heading: FiringDirection,
    centre: SamusCentre,
    content: &PowerBeam,
) -> ShotBody {
    let fractions = match old {
        &ShotState::Free {
            retained_fraction, ..
        } => retained_fraction,
        ShotState::Flying { body, .. } | ShotState::Impact { body } => Pair {
            x: body.position.x.fraction(),
            y: body.position.y.fraction(),
        },
    };
    let clip = content.flying_clips[heading];
    ShotBody {
        kind: ShotKind::Beam,
        position: centre.with_fractions(fractions),
        heading,
        speed: Pair {
            x: BeamSpeed(0),
            y: BeamSpeed(0),
        },
        radius: first_radius(&content.clips, clip),
        damage: content.damage,
        trail: WrappingTimer(INITIAL_TRAIL),
        clip,
        next_frame: ClipFrame::at(0),
        remaining_hold: WrappingTimer(1),
        picture: old.body().and_then(|body| body.picture),
        trail_appearance: old.body().and_then(|body| body.trail_appearance),
    }
}
fn first_radius(clips: &ClipLibrary, clip: ClipId) -> Pair<Radius> {
    let Some(frame) = clips
        .get(&clip)
        .and_then(|animation| animation.frames.first())
    else {
        return Pair {
            x: Radius(0),
            y: Radius(0),
        };
    };
    frame.radius
}
enum ShotAdmission {
    Ineligible,
    Attempted,
    Fired {
        slot: ShotSlot,
        body: ShotBody,
        cooldown: ShotCooldown,
    },
}

impl State {
    pub const fn restore_cooldown(&mut self, cooldown: ShotCooldown) {
        self.cooldown = cooldown;
    }

    fn beam_admission(&self, input: &CannonInput, content: &PowerBeam) -> ShotAdmission {
        if input.is_firing() && self.can_reserve_shot() {
            self.beam_shot(input, content)
        } else {
            ShotAdmission::Ineligible
        }
    }

    fn beam_shot(&self, input: &CannonInput, content: &PowerBeam) -> ShotAdmission {
        let slot = self.first_replaceable_slot().unwrap_or(ShotSlot::Slot4);
        match cannon_origin(input) {
            Some(ShotOrigin { heading, centre }) => ShotAdmission::Fired {
                slot,
                body: prepared_body(&self.slots[slot], heading, centre, content),
                cooldown: ShotCooldown(if input.has_new_press() {
                    PRESSED_SPACING
                } else {
                    HELD_SPACING
                }),
            },
            None => ShotAdmission::Attempted,
        }
    }

    fn missile_admission(
        &self,
        cannon: &CannonInput,
        supply: MissileSupply,
        missile: &MissileContent,
    ) -> ShotAdmission {
        if supply.release == MissileRelease::Allowed
            && supply.selection != MissileSelection::Unselected
            && cannon.has_new_press()
            && self.can_reserve_shot()
        {
            self.missile_shot(cannon, supply, missile)
        } else {
            ShotAdmission::Ineligible
        }
    }

    fn missile_shot(
        &self,
        cannon: &CannonInput,
        supply: MissileSupply,
        missile: &MissileContent,
    ) -> ShotAdmission {
        let Some(slot) = self.first_replaceable_slot().filter(|_| supply.ammo != 0) else {
            return ShotAdmission::Attempted;
        };
        match cannon_origin(cannon) {
            Some(ShotOrigin {
                heading,
                centre: origin,
            }) => ShotAdmission::Fired {
                slot,
                body: missile_body(heading, origin, missile),
                cooldown: ShotCooldown(MISSILE_SPACING),
            },
            None => ShotAdmission::Attempted,
        }
    }

    fn admit(&mut self, admission: ShotAdmission) -> Option<ShotSlot> {
        match admission {
            ShotAdmission::Ineligible => None,
            ShotAdmission::Attempted => {
                self.cooldown = ShotCooldown(1);
                None
            }
            ShotAdmission::Fired {
                slot,
                body,
                cooldown,
            } => {
                self.slots[slot] = ShotState::Flying {
                    body,
                    consumed: ShotConsumption::Available,
                };
                self.count.record_shot();
                self.cooldown = cooldown;
                Some(slot)
            }
        }
    }

    const fn can_reserve_shot(&self) -> bool {
        self.count.is_below_limit(SLOT_COUNT) && self.cooldown.is_ready()
    }

    fn first_replaceable_slot(&self) -> Option<ShotSlot> {
        self.slots
            .iter()
            .find(|(_, shot)| !matches!(shot.body(), Some(body) if body.damage.get() != 0))
            .map(|(slot, _)| slot)
    }
}
pub const fn accelerate(body: &mut ShotBody, rules: Rules) {
    body.accelerate(rules.acceleration);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeGeometry {
    pub leading: u16,
    pub start: u16,
    pub span_minus_one: u16,
}
impl EdgeGeometry {
    fn from_motion(centre: Pair<u16>, radius: Pair<Radius>, speed: BeamSpeed, axis: Axis) -> Self {
        let along = axis.component(centre);
        let perpendicular = axis.perpendicular();
        let cross_centre = perpendicular.component(centre);
        let radius_along = axis.component(radius);
        let radius_across = perpendicular.component(radius);
        let leading = if speed.is_negative() {
            radius_along.near_edge(along)
        } else {
            radius_along.far_edge(along)
        };
        let start = radius_across.near_edge(cross_centre);
        let span_minus_one =
            subtract_words(radius_across.far_edge(cross_centre), start & CELL_MASK) >> CELL_BITS;
        Self {
            leading,
            start,
            span_minus_one,
        }
    }

    #[must_use]
    pub const fn is_requested(self, screens: u16) -> bool {
        self.span_minus_one < MAX_SPAN && is_room_pixel(self.leading, screens)
    }
}
impl Axis {
    fn component<T>(self, pair: Pair<T>) -> T {
        match self {
            Self::Horizontal => pair.x,
            Self::Vertical => pair.y,
        }
    }

    const fn perpendicular(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }
}
impl Radius {
    pub(crate) fn pixels(self) -> types::Px {
        core::num::Wrapping(u16::from(self.0))
    }

    fn near_edge(self, centre: u16) -> u16 {
        subtract_words(centre, u16::from(self.0))
    }

    fn far_edge(self, centre: u16) -> u16 {
        let exclusive = add_words(centre, u16::from(self.0)).value.get();
        subtract_words(exclusive, 1)
    }

    fn along(self, axis: i16) -> i16 {
        i16::from(self.0).saturating_mul(axis)
    }
}
#[must_use]
pub fn edge_geometry(
    centre: Pair<u16>,
    radius: Pair<Radius>,
    speed: BeamSpeed,
    axis: Axis,
) -> EdgeGeometry {
    EdgeGeometry::from_motion(centre, radius, speed, axis)
}
impl RoomScreens {
    fn along(self, axis: Axis) -> u16 {
        axis.component(self.0)
    }
}

impl ShotBody {
    fn step_axis(&mut self, slot: ShotSlot, axis: Axis, room: RoomScreens) -> Option<Contact> {
        if axis.component(self.heading.axes()) == 0 {
            None
        } else {
            match axis {
                Axis::Horizontal => self.position.x.move_by(self.speed.x),
                Axis::Vertical => self.position.y.move_by(self.speed.y),
            }
            self.contact(slot, axis, room)
        }
    }

    fn contact(&self, slot: ShotSlot, axis: Axis, room: RoomScreens) -> Option<Contact> {
        let centre = self.centre();
        let edge = edge_geometry(centre, self.radius, axis.component(self.speed), axis);
        if edge.is_requested(room.along(axis)) {
            Some(Contact {
                slot,
                heading: self.heading,
                axis,
                centre,
                radius: self.radius,
                leading_boundary: edge.leading,
                perpendicular_start: edge.start,
                cell_count: edge.span_minus_one.saturating_add(1),
            })
        } else {
            None
        }
    }
}

fn contact_response<W: World>(
    &contact: &Contact,
    world: &mut W,
) -> Result<ContactResponse, ContactRefusal<W::Refusal>> {
    let scan_cell = |response, ordinal| {
        world
            .contact_cell(&contact, ordinal)
            .map(|cell| match cell {
                ContactResponse::Passes => ContactResponse::Passes,
                ContactResponse::Blocks => response,
            })
            .map_err(|reason| ContactRefusal::Cell {
                contact,
                ordinal,
                reason,
            })
    };
    (0..contact.cell_count).try_fold(ContactResponse::Blocks, scan_cell)
}
impl ShotState {
    pub fn burst(&mut self, slot: ShotSlot, impact_clip: ClipId) -> Option<Event> {
        let Self::Flying { body, .. } = self else {
            return None;
        };
        body.shift_to_impact();
        body.start_impact(impact_clip);
        *self = Self::Impact { body: body.clone() };
        Some(Event::ImpactSound {
            slot,
            offer: EffectOffer::usual(CueId::BeamImpact),
        })
    }

    pub fn remove(&mut self, count: &mut ShotCount) {
        if let Some(body) = self.body() {
            *self = Self::Free {
                trail: body.trail,
                retained_fraction: Pair {
                    x: PixelFraction(0),
                    y: PixelFraction(0),
                },
            };
            count.end_shot();
        }
    }

    pub fn missile_burst(
        &mut self,
        cooldown: &mut ShotCooldown,
        impact_clip: ClipId,
    ) -> Result<(), BurstRefusal> {
        let Self::Flying { body, .. } = self else {
            return Err(BurstRefusal::NotFlying);
        };
        if body.kind == ShotKind::Beam {
            Err(BurstRefusal::Beam)
        } else {
            body.start_impact(impact_clip);
            *self = Self::Impact { body: body.clone() };
            cooldown.cap_burst_cooldown();
            Ok(())
        }
    }
}
pub const fn update_trail(body: &mut ShotBody, slot: ShotSlot, rules: Rules) -> Option<Event> {
    body.beam_trail(slot, rules.trail_interval)
}
#[must_use]
pub fn is_lifetime_visible(centre: Pair<u16>, camera: ScreenOrigin) -> bool {
    camera.relative_centre(centre).is_in_view()
}
#[must_use]
pub fn is_inside_view(centre: Pair<u16>, camera: ScreenOrigin) -> bool {
    is_lifetime_visible(centre, camera)
}
#[derive(Debug, PartialEq, Eq)]
enum ClipProgress {
    Continue,
    Remove,
}

impl ShotBody {
    const fn accelerate(&mut self, acceleration: BeamSpeed) {
        let axes = self.heading.axes();
        self.speed = Pair {
            x: self.speed.x.accelerated(acceleration, axes.x),
            y: self.speed.y.accelerated(acceleration, axes.y),
        };
    }

    fn shift_to_impact(&mut self) {
        let axes = self.heading.axes();
        self.position.x.shift_integer(self.radius.x.along(axes.x));
        self.position.y.shift_integer(self.radius.y.along(axes.y));
    }

    const fn start_impact(&mut self, clip: ClipId) {
        self.damage = IMPACT_DAMAGE;
        self.clip = clip;
        self.next_frame = ClipFrame::at(0);
        self.remaining_hold = WrappingTimer(1);
    }

    const fn beam_trail(&mut self, slot: ShotSlot, interval: WrappingTimer) -> Option<Event> {
        if matches!(self.trail.tick(), Countdown::Elapsed) {
            self.trail = interval;
            Some(Event::Trail {
                slot,
                position: self.position,
                picture: self.picture,
                appearance: self.trail_appearance,
            })
        } else {
            None
        }
    }

    fn advance_clip(&mut self, clips: &ClipLibrary) -> ClipProgress {
        if matches!(self.remaining_hold.tick(), Countdown::Elapsed) {
            self.next_clip_frame(clips)
        } else {
            ClipProgress::Continue
        }
    }

    fn next_clip_frame(&mut self, clips: &ClipLibrary) -> ClipProgress {
        let Some(clip) = clips.get(&self.clip) else {
            return ClipProgress::Continue;
        };
        let next = if self.next_frame.index() < clip.frames.len() {
            Some(self.next_frame)
        } else {
            match clip.ending {
                ClipEnding::Remove => None,
                ClipEnding::RepeatFrom(frame) => Some(frame),
            }
        };
        let Some(index) = next else {
            return ClipProgress::Remove;
        };
        let Some(frame) = clip.frames.get(index.index()) else {
            return ClipProgress::Continue;
        };
        self.picture = Some(frame.picture);
        self.radius = frame.radius;
        if let Some(appearance) = frame.trail_appearance {
            self.trail_appearance = Some(appearance);
        }
        self.remaining_hold = WrappingTimer(frame.hold.get());
        self.next_frame = index.following();
        ClipProgress::Continue
    }

    fn aim_muzzle_probe(&mut self) {
        self.speed = Pair {
            x: BeamSpeed(if self.heading == FiringDirection::Left {
                -1
            } else {
                0
            }),
            y: BeamSpeed(0),
        };
    }

    fn start_beam_flight(&mut self, velocity: Pair<BeamSpeed>) {
        self.position = Pair {
            x: self.position.x.without_fraction(),
            y: self.position.y.without_fraction(),
        };
        self.speed = velocity;
    }

    fn travel_missile(&mut self, movement: Inheritance) {
        self.speed = if self.kind == ShotKind::Missile(MissileLaunch::Pending) {
            self.kind = ShotKind::Missile(MissileLaunch::Launched);
            Pair {
                x: BeamSpeed(-MISSILE_LAUNCH_BASE).with_inheritance(
                    movement
                        .left
                        .inherited_word(movement.camera_vertical_fraction),
                ),
                y: BeamSpeed(0),
            }
        } else {
            Pair {
                x: self.speed.x.accelerated(BeamSpeed(LEFT_SPEED_GAIN), -1),
                y: self.speed.y,
            }
        };
        self.position.x.move_by(self.speed.x);
    }

    fn missile_exhaust(
        &mut self,
        slot: ShotSlot,
        exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
        missile: &MissileContent,
    ) -> Option<Event> {
        if matches!(self.trail.tick(), Countdown::Elapsed) {
            Some(self.puff_request(slot, exhaust, missile))
        } else {
            None
        }
    }

    fn puff_request(
        &mut self,
        slot: ShotSlot,
        exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
        missile: &MissileContent,
    ) -> Event {
        self.trail = WrappingTimer(EXHAUST_INTERVAL);
        let centre = self.centre();
        if let Some(appearance) = self.trail_appearance {
            place_puff(exhaust, centre, appearance, missile);
        }
        Event::PuffRequest {
            slot,
            centre,
            appearance: self.trail_appearance,
        }
    }
}
struct UpdatePass<'a, W> {
    input: UpdateInput,
    beam: &'a PowerBeam,
    missile: Option<&'a MissileContent>,
    rules: Rules,
    world: &'a mut W,
    events: Vec<Event>,
}

#[derive(Clone, Copy)]
enum Release<'a> {
    Beam,
    Suppressed,
    Missile(&'a MissileContent, MissileSupply),
}

impl PowerAdmission {
    fn release<R>(
        self,
        pending: Option<FiringDirection>,
    ) -> Result<Release<'static>, PowerRefusal<R>> {
        if self.selection != hud::Selection::None
            || !self.active_beams.is_empty()
            || self.charge != 0
            || self.hyper == EquipmentActivity::Active
            || self.grapple == EquipmentActivity::Active
        {
            return Err(PowerRefusal::UnsupportedPower);
        }
        match self.pose {
            PowerPose::Standing
            | PowerPose::Running
            | PowerPose::StraightJump
            | PowerPose::Crouch
            | PowerPose::Fall
            | PowerPose::Moonwalk
            | PowerPose::WallStop => Ok(Release::Beam),
            PowerPose::GroundTurn | PowerPose::JumpTurn | PowerPose::FallTurn => match pending {
                Some(_) => Ok(Release::Beam),
                None => Ok(Release::Suppressed),
            },
            PowerPose::SpinJump => Ok(Release::Suppressed),
            PowerPose::Unsupported => Err(PowerRefusal::UnsupportedPower),
        }
    }
}

fn shot_clips<'content>(
    kind: ShotKind,
    beam: &'content PowerBeam,
    missile: Option<&'content MissileContent>,
) -> Option<&'content ClipLibrary> {
    match kind {
        ShotKind::Beam => Some(&beam.clips),
        ShotKind::Missile(_) => missile.map(|content| &content.clips),
    }
}

impl<W: World> UpdatePass<'_, W> {
    fn transact(
        self,
        state: &mut State,
        update: impl FnOnce(
            &mut UpdatePass<'_, W>,
            &mut State,
        ) -> Result<(), ContactRefusal<W::Refusal>>,
    ) -> Result<Vec<Event>, ContactRefusal<W::Refusal>> {
        let mut next = state.clone();
        let mut world = self.world.clone();
        let mut pass = UpdatePass {
            world: &mut world,
            ..self
        };
        update(&mut pass, &mut next)?;
        let events = pass.events;
        state.commit(next);
        self.world.commit(world);
        Ok(events)
    }

    fn run(
        self,
        state: &mut State,
        release: Release<'_>,
    ) -> Result<Vec<Event>, ContactRefusal<W::Refusal>> {
        self.transact(state, |pass, next| pass.tick(next, release))
    }

    fn tick(
        &mut self,
        state: &mut State,
        release: Release<'_>,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        let UpdateInput { mode, clock, .. } = self.input;
        update_spacing(&mut state.cooldown, mode, clock);
        match (mode, clock) {
            (UpdateMode::ShotsOnly, _) => self.update_slots(state),
            (UpdateMode::WithCannon, CannonClock::Running) => self.launch_update(state, release),
            (UpdateMode::WithCannon, CannonClock::Stopped) => Ok(()),
        }
    }

    fn launch_update(
        &mut self,
        state: &mut State,
        release: Release<'_>,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        match release {
            Release::Beam => self.launch_beam(state)?,
            Release::Suppressed => (),
            Release::Missile(missile, supply) => self.release_missile(state, supply, missile),
        }
        self.update_slots(state)
    }
    fn update_slots(&mut self, state: &mut State) -> Result<(), ContactRefusal<W::Refusal>> {
        for slot in ShotSlot::DESCENDING {
            self.update_slot(state, slot)?;
        }
        Ok(())
    }
    fn update_slot(
        &mut self,
        state: &mut State,
        slot: ShotSlot,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        let Some(kind) = state.slots[slot].body().map(|body| body.kind) else {
            return Ok(());
        };
        let Some(clips) = shot_clips(kind, self.beam, self.missile) else {
            return Ok(());
        };
        let removal = match &state.slots[slot] {
            ShotState::Flying {
                consumed: ShotConsumption::Consumed,
                ..
            } => {
                state.slots[slot].remove(&mut state.count);
                ShotRemoval::Removed
            }
            ShotState::Flying { .. } => {
                match kind {
                    ShotKind::Beam => self.fly_beam(&mut state.slots[slot], slot)?,
                    ShotKind::Missile(_) => self.fly_missile(state, slot)?,
                }
                expire_outside_view(&mut state.slots[slot], &mut state.count, self.input.camera)
            }
            ShotState::Free { .. } | ShotState::Impact { .. } => ShotRemoval::Unchanged,
        };
        let projectile = &mut state.slots[slot];
        let clip = match removal {
            ShotRemoval::Removed => None,
            ShotRemoval::Unchanged => projectile.body_mut().map(|body| body.advance_clip(clips)),
        };
        if clip == Some(ClipProgress::Remove) {
            projectile.remove(&mut state.count);
        }
        Ok(())
    }
    fn fly_beam(
        &mut self,
        projectile: &mut ShotState,
        slot: ShotSlot,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        if let ShotState::Flying { body, .. } = projectile {
            self.events.extend(update_trail(body, slot, self.rules));
            accelerate(body, self.rules);
        }
        self.move_beam(projectile, slot)
    }
    fn move_beam(
        &mut self,
        projectile: &mut ShotState,
        slot: ShotSlot,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            self.move_axis(projectile, slot, axis)?;
        }
        Ok(())
    }
    fn move_axis(
        &mut self,
        projectile: &mut ShotState,
        slot: ShotSlot,
        axis: Axis,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        let ShotState::Flying { body, .. } = projectile else {
            return Ok(());
        };
        let response = match body.step_axis(slot, axis, self.input.room) {
            Some(contact) => Some(contact_response(&contact, self.world)?),
            None => None,
        };
        if response == Some(ContactResponse::Blocks) {
            self.events
                .extend(projectile.burst(slot, self.beam.impact_clip));
        }
        Ok(())
    }
    fn muzzle_contact(
        &mut self,
        projectile: &mut ShotState,
        slot: ShotSlot,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        let ShotState::Flying { body, .. } = projectile else {
            return Ok(());
        };
        let centre = body.centre();
        let velocity = inherited_motion(body.heading, self.input.inheritance);
        self.world
            .check_launch(centre, velocity)
            .map_err(|reason| ContactRefusal::Launch {
                slot,
                centre,
                reason,
            })?;
        body.aim_muzzle_probe();
        self.move_beam(projectile, slot)?;
        if let ShotState::Flying { body: flying, .. } = projectile {
            flying.start_beam_flight(velocity);
        }
        Ok(())
    }
    fn fly_missile(
        &mut self,
        state: &mut State,
        slot: ShotSlot,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        let Some(missile) = self.missile else {
            return Ok(());
        };
        let ShotState::Flying { body, .. } = &mut state.slots[slot] else {
            return Ok(());
        };
        self.events
            .extend(body.missile_exhaust(slot, &mut state.exhaust, missile));
        missile_travel(body, self.input.inheritance);
        let centre = body.centre();
        if is_room_pixel(centre.x, self.input.room.along(Axis::Horizontal))
            && self
                .world
                .contact_point(slot, centre)
                .map_err(|reason| ContactRefusal::Point {
                    slot,
                    centre,
                    reason,
                })?
                == ContactResponse::Blocks
        {
            match state.slots[slot].missile_burst(&mut state.cooldown, missile.impact_clip) {
                Ok(()) | Err(BurstRefusal::NotFlying | BurstRefusal::Beam) => (),
            }
        }
        Ok(())
    }
    fn launch_beam(&mut self, state: &mut State) -> Result<(), ContactRefusal<W::Refusal>> {
        let Some(PreparedShot { slot, events }) =
            prepare_shot(state, &self.input.cannon, self.beam)
        else {
            return Ok(());
        };
        self.events.extend(events);
        self.muzzle_contact(&mut state.slots[slot], slot)?;
        if matches!(state.slots[slot], ShotState::Impact { .. }) {
            let _ =
                expire_outside_view(&mut state.slots[slot], &mut state.count, self.input.camera);
        }
        Ok(())
    }
    fn release_missile(
        &mut self,
        state: &mut State,
        supply: MissileSupply,
        missile: &MissileContent,
    ) {
        let cannon = &self.input.cannon;
        let admission = state.missile_admission(cannon, supply, missile);
        if state.admit(admission).is_some() {
            self.record_missile_release(supply);
        }
    }
    fn record_missile_release(&mut self, supply: MissileSupply) {
        self.events.push(Event::MissileDebit);
        self.events.push(Event::Protection(MISSILE_PROTECTION));
        if self.input.cannon.pending_aim.is_some() {
            self.events.push(Event::PendingAimConsumed);
        }
        if supply.ammo == 1 || supply.selection == MissileSelection::OneShot {
            self.events.push(Event::ClearSelection);
        }
    }
}
fn missile_body(
    heading: FiringDirection,
    origin: SamusCentre,
    missile: &MissileContent,
) -> ShotBody {
    ShotBody {
        kind: ShotKind::Missile(MissileLaunch::Pending),
        position: origin.with_fractions(Pair {
            x: PixelFraction(0),
            y: PixelFraction(0),
        }),
        heading,
        speed: Pair {
            x: BeamSpeed(0),
            y: BeamSpeed(0),
        },
        radius: first_radius(&missile.clips, missile.flight_clip),
        damage: missile.damage,
        trail: WrappingTimer(INITIAL_TRAIL),
        clip: missile.flight_clip,
        next_frame: ClipFrame::at(0),
        remaining_hold: WrappingTimer(1),
        picture: None,
        trail_appearance: None,
    }
}
pub fn missile_travel(body: &mut ShotBody, movement: Inheritance) {
    body.travel_missile(movement);
}
const fn is_room_pixel(pixel: u16, screens: u16) -> bool {
    types::is_below(pixel >> BYTE_BITS, screens)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstRefusal {
    NotFlying,
    Beam,
}
pub fn encounter_hit(
    state: &mut State,
    slot: ShotSlot,
    missile: &MissileContent,
) -> Result<(), BurstRefusal> {
    state.slots[slot].missile_burst(&mut state.cooldown, missile.impact_clip)
}
fn place_puff(
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    centre: Pair<u16>,
    appearance: TrailAppearanceId,
    missile: &MissileContent,
) {
    let authored = missile.exhaust.get(&appearance).map(|puff| puff.offset);
    let vacant = exhaust
        .iter_mut()
        .rev()
        .find(|position| matches!(position, ExhaustSlot::Free));
    if let (Some(offset), Some(free)) = (authored, vacant) {
        free.hold(ExhaustPuff {
            position: offset.applied_to(centre),
            appearance,
            picture: None,
            next_frame: ClipFrame::at(0),
            remaining_hold: WrappingTimer(1),
        });
    }
}
fn missile_candidates(state: &State) -> Vec<MissileCandidate> {
    ShotSlot::DESCENDING
        .into_iter()
        .filter_map(|slot| missile_candidate(slot, &state.slots[slot]))
        .collect()
}
const fn missile_candidate(slot: ShotSlot, projectile: &ShotState) -> Option<MissileCandidate> {
    match projectile {
        ShotState::Flying { body, .. } => match body.kind {
            ShotKind::Beam => None,
            ShotKind::Missile(_) => Some(MissileCandidate {
                slot,
                whole_x: body.position.x.integer(),
            }),
        },
        ShotState::Free { .. } | ShotState::Impact { .. } => None,
    }
}
enum ShotRemoval {
    Unchanged,
    Removed,
}

fn expire_outside_view(
    shot: &mut ShotState,
    count: &mut ShotCount,
    camera: ScreenOrigin,
) -> ShotRemoval {
    let Some(body) = shot.body() else {
        return ShotRemoval::Unchanged;
    };
    if is_lifetime_visible(body.centre(), camera) {
        ShotRemoval::Unchanged
    } else {
        shot.remove(count);
        ShotRemoval::Removed
    }
}
#[must_use]
pub struct BeamTurn<'a, W>(UpdatePass<'a, W>);

#[must_use]
pub struct OrdinaryPowerTurn<'world, 'state, W> {
    turn: BeamTurn<'world, W>,
    state: &'state mut State,
    cooldown: ShotCooldown,
}

impl<'world, W: World> BeamTurn<'world, W> {
    pub fn space_ordinary_power(
        self,
        state: &mut State,
    ) -> Result<OrdinaryPowerTurn<'world, '_, W>, PowerRefusal<W::Refusal>> {
        let UpdateInput { mode, clock, .. } = self.0.input;
        if mode != UpdateMode::WithCannon || clock != CannonClock::Running {
            return Err(PowerRefusal::UnsupportedVisit);
        }
        let mut cooldown = state.cooldown;
        update_spacing(&mut cooldown, mode, clock);
        Ok(OrdinaryPowerTurn {
            turn: self,
            state,
            cooldown,
        })
    }
}

impl<W: World> OrdinaryPowerTurn<'_, '_, W> {
    #[must_use]
    pub const fn cooldown(&self) -> ShotCooldown {
        self.cooldown
    }

    pub fn continue_power(
        self,
        admission: PowerAdmission,
    ) -> Result<Vec<Event>, PowerRefusal<W::Refusal>> {
        let Self {
            turn: BeamTurn(pass),
            state,
            cooldown,
        } = self;
        let release = admission.release(pass.input.cannon.pending_aim)?;
        pass.transact(state, |transaction, next| {
            transaction.continue_spaced(next, cooldown, release)
        })
        .map_err(PowerRefusal::World)
    }
}
impl State {
    const fn apply_spacing(&mut self, cooldown: ShotCooldown) {
        self.cooldown = cooldown;
    }
}
impl<W: World> UpdatePass<'_, W> {
    fn continue_spaced(
        &mut self,
        state: &mut State,
        cooldown: ShotCooldown,
        release: Release<'_>,
    ) -> Result<(), ContactRefusal<W::Refusal>> {
        state.apply_spacing(cooldown);
        self.launch_update(state, release)
    }
}
impl<W: World> BeamTurn<'_, W> {
    pub const fn new<'a>(
        input: UpdateInput,
        beam: &'a PowerBeam,
        rules: Rules,
        world: &'a mut W,
    ) -> BeamTurn<'a, W> {
        BeamTurn(UpdatePass {
            input,
            beam,
            missile: None,
            rules,
            world,
            events: Vec::new(),
        })
    }
    pub fn update(self, state: &mut State) -> Result<Vec<Event>, ContactRefusal<W::Refusal>> {
        self.0.run(state, Release::Beam)
    }
}

#[must_use]
pub struct IntroFightTurn<'a, W> {
    pass: UpdatePass<'a, W>,
    missile: &'a MissileContent,
}
impl<W: World> IntroFightTurn<'_, W> {
    pub const fn new<'a>(
        input: UpdateInput,
        content: &'a WeaponContent,
        rules: Rules,
        world: &'a mut W,
    ) -> IntroFightTurn<'a, W> {
        IntroFightTurn {
            pass: UpdatePass {
                input,
                beam: &content.beam,
                missile: Some(&content.missile),
                rules,
                world,
                events: Vec::new(),
            },
            missile: &content.missile,
        }
    }

    pub fn update(
        self,
        state: &mut State,
        supply: MissileSupply,
    ) -> Result<IntroFightUpdate, ContactRefusal<W::Refusal>> {
        let Self { pass, missile } = self;
        let events = pass.run(state, Release::Missile(missile, supply))?;
        Ok(IntroFightUpdate {
            events,
            candidates: missile_candidates(state),
        })
    }
}

#[derive(Debug)]
#[must_use = "the Discovery release continues its weapons turn with this"]
pub struct SpacedWeaponsTurn {
    prior_cooldown: ShotCooldown,
}
pub fn space_discovery_release(state: &mut State) -> SpacedWeaponsTurn {
    let prior_cooldown = state.cooldown;
    update_spacing(
        &mut state.cooldown,
        UpdateMode::WithCannon,
        CannonClock::Running,
    );
    SpacedWeaponsTurn { prior_cooldown }
}
impl SpacedWeaponsTurn {
    pub fn continue_release<W: World>(
        self,
        turn: IntroFightTurn<'_, W>,
        state: &mut State,
        supply: MissileSupply,
    ) -> Result<IntroFightUpdate, ContactRefusal<W::Refusal>> {
        let IntroFightTurn { pass, missile } = turn;
        let result = pass.transact(state, |transaction, current_state| {
            transaction.launch_update(current_state, Release::Missile(missile, supply))
        });
        let events = result.inspect_err(|_| state.restore_cooldown(self.prior_cooldown))?;
        Ok(IntroFightUpdate {
            events,
            candidates: missile_candidates(state),
        })
    }
}
pub fn intro_presentation(
    state: &mut State,
    view: ScreenOrigin,
    missile: &MissileContent,
) -> IntroPresentation {
    let first = intro_pictures(state, view, missile);
    let second = intro_pictures(state, view, missile);
    IntroPresentation { first, second }
}
pub fn intro_pictures(
    state: &mut State,
    view: ScreenOrigin,
    missile: &MissileContent,
) -> IntroPictures {
    let missiles = ShotSlot::DESCENDING
        .into_iter()
        .filter_map(|slot| flying_missile_picture(&state.slots[slot], slot, view))
        .collect();
    let exhaust = state
        .exhaust
        .iter_mut()
        .enumerate()
        .rev()
        .filter_map(|(position, puff)| visit_puff(puff, position, view, missile))
        .collect();
    IntroPictures { missiles, exhaust }
}
fn flying_missile_picture(
    projectile: &ShotState,
    slot: ShotSlot,
    view: ScreenOrigin,
) -> Option<PictureIntent> {
    let ShotState::Flying { body, .. } = projectile else {
        return None;
    };
    if body.kind == ShotKind::Beam {
        None
    } else {
        picture_at(body, slot, &DrawView::Normal(view))
    }
}

impl ExhaustSlot {
    const fn clear(&mut self) {
        *self = Self::Free;
    }
}
fn visit_puff(
    exhaust: &mut ExhaustSlot,
    position: usize,
    view: ScreenOrigin,
    missile: &MissileContent,
) -> Option<ExhaustIntent> {
    let ExhaustSlot::Puff(puff) = exhaust else {
        return None;
    };
    if matches!(puff.advance_clip(missile), ClipProgress::Remove) {
        exhaust.clear();
        None
    } else {
        puff_intent(puff, position, view)
    }
}
fn puff_intent(puff: &ExhaustPuff, position: usize, view: ScreenOrigin) -> Option<ExhaustIntent> {
    let picture = puff.picture?;
    let screen = view.relative_centre(puff.position);
    if screen.is_within_screen() {
        Some(ExhaustIntent {
            position,
            picture,
            screen,
        })
    } else {
        None
    }
}
impl ExhaustPuff {
    fn advance_clip(&mut self, missile: &MissileContent) -> ClipProgress {
        if matches!(self.remaining_hold.tick(), Countdown::Elapsed) {
            self.show_next_frame(missile)
        } else {
            ClipProgress::Continue
        }
    }

    fn show_next_frame(&mut self, missile: &MissileContent) -> ClipProgress {
        let Some(frame) = missile
            .exhaust
            .get(&self.appearance)
            .and_then(|appearance| appearance.frames.get(self.next_frame.index()))
        else {
            return ClipProgress::Remove;
        };
        self.picture = Some(frame.picture);
        self.remaining_hold = WrappingTimer(frame.hold.get());
        self.next_frame = self.next_frame.following();
        ClipProgress::Continue
    }
}
impl ScreenOrigin {
    const fn relative_centre(self, centre: Pair<u16>) -> ScreenCentre {
        ScreenCentre(Pair {
            x: subtract_words(centre.x, self.0.x),
            y: subtract_words(centre.y, self.0.y),
        })
    }
}
impl ScreenCentre {
    const fn is_within_height(self) -> bool {
        self.0.y < SCREEN_HEIGHT
    }

    const fn is_within_screen(self) -> bool {
        self.0.x < SCREEN_WIDTH && self.is_within_height()
    }

    fn is_in_view(self) -> bool {
        let view = VIEW_LOW..VIEW_HIGH;
        view.contains(&self.0.x.cast_signed()) && view.contains(&self.0.y.cast_signed())
    }

    fn is_within_impact(self) -> bool {
        (IMPACT_LOW..IMPACT_HIGH).contains(&self.0.x.cast_signed())
    }
}
#[must_use]
pub fn pictures(state: &State, phase: FlickerPhase, view: &DrawView) -> PictureIntents {
    let mut intents = PictureIntents {
        flying: Vec::new(),
        impact: Vec::new(),
    };
    for slot in ShotSlot::DESCENDING {
        match picture_for(&state.slots[slot], slot, phase, view) {
            Some(ShotPicture::Flying(intent)) => intents.flying.push(intent),
            Some(ShotPicture::Impact(intent)) => intents.impact.push(intent),
            None => {}
        }
    }
    intents
}

enum ShotPicture {
    Flying(PictureIntent),
    Impact(PictureIntent),
}

fn picture_for(
    projectile: &ShotState,
    slot: ShotSlot,
    phase: FlickerPhase,
    view: &DrawView,
) -> Option<ShotPicture> {
    match projectile {
        ShotState::Flying { body, .. } => {
            if slot.is_even() == (phase == FlickerPhase::Odd) {
                picture_at(body, slot, view).map(ShotPicture::Flying)
            } else {
                None
            }
        }
        ShotState::Impact { body } => {
            let picture = picture_at(body, slot, view);
            let visible = match view {
                DrawView::Normal(_) => picture.filter(|placed| placed.screen.is_within_impact()),
                DrawView::Rotating(_) => picture,
            };
            visible.map(ShotPicture::Impact)
        }
        ShotState::Free { .. } => None,
    }
}
fn picture_at(body: &ShotBody, slot: ShotSlot, view: &DrawView) -> Option<PictureIntent> {
    let picture = body.picture?;
    let screen = match view {
        DrawView::Normal(origin) => origin.relative_centre(body.centre()),
        DrawView::Rotating(centres) => centres[slot],
    };
    if screen.is_within_height() {
        Some(PictureIntent {
            slot,
            picture,
            screen,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
