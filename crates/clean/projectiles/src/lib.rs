#![cfg(not(doctest))]
mod domain;
use collision::ProtectionFrames;
pub use domain::{
    Axis, BeamSpeed, CannonClock, CannonInput, Clip, ClipEnding, ClipFrame, ClipId, ClipLibrary,
    Contact, ContactRefusal, ContactResponse, Damage, DrawView, EXHAUST_POSITIONS, Event,
    ExhaustAppearance, ExhaustFrame, ExhaustIntent, ExhaustPuff, ExhaustSlot, FixedPosition,
    FlickerPhase, Frame, FrameHold, INTRO_PRESENTATIONS, Inheritance, IntroFightUpdate,
    IntroPictures, IntroPresentation, MissileCandidate, MissileContent, MissileLaunch,
    MissileRelease, MissileSelection, MissileSupply, MovementDistance, Muzzle, MuzzleAim,
    MuzzleMotion, Offset, PictureId, PictureIntent, PictureIntents, PixelFraction, PowerBeam,
    PowerClipId, PowerTrailId, Radius, RoomScreens, SamusCentre, ScreenCentre, ScreenOrigin,
    ShootButton, ShootPress, ShotBody, ShotConsumption, ShotCooldown, ShotCount, ShotKind,
    ShotSlot, ShotState, State, TrailAppearanceId, UpdateInput, WeaponContent, World,
    WrappingTimer,
};
use sound::{CueId, EffectOffer};
use types::Pair;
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
        Self((u32::from(integer) << PIXEL_BITS) | u32::from(fraction.0))
    }
    pub fn move_by(&mut self, speed: BeamSpeed) {
        let distance = i32::from(speed.0) << BYTE_BITS;
        self.0 = self.0.wrapping_add_signed(distance);
    }
    fn shift_integer(&mut self, amount: i16) {
        self.0 = self.0.wrapping_add_signed(i32::from(amount) << PIXEL_BITS);
    }
}
impl BeamSpeed {
    const fn accelerated(self, acceleration: Self, axis: i16) -> Self {
        Self(self.0.wrapping_add(acceleration.0.wrapping_mul(axis)))
    }

    const fn with_inheritance(self, motion: u16) -> Self {
        Self(self.0.wrapping_add(motion.cast_signed()))
    }

    const fn with_upward_inheritance(self, movement: Inheritance) -> Self {
        if movement.up.low_pixels() == 0 {
            return self;
        }
        let motion = movement.up.inherited_word(movement.right.fraction);
        self.with_inheritance((motion >> UP_SHIFT) | UP_EXTENSION)
    }
}
impl MovementDistance {
    const fn low_pixels(self) -> u8 {
        let [low, _] = self.whole.to_le_bytes();
        low
    }

    const fn inherited_word(self, fraction: PixelFraction) -> u16 {
        let [_, high_fraction] = fraction.0.to_le_bytes();
        u16::from_le_bytes([high_fraction, self.low_pixels()])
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
        (UpdateMode::CannonAndShots, CannonClock::Running) => cooldown.run_down_cooldown(),
        (UpdateMode::CannonAndShots, CannonClock::Stopped) => *cooldown = ShotCooldown(FROZEN_HOLD),
    }
}
#[must_use]
pub fn cannon_origin(input: &CannonInput) -> Option<(FiringDirection, SamusCentre)> {
    let heading = match (input.pending_aim, input.muzzle.aim, input.previous_muzzle) {
        (Some(heading), _, _)
        | (None, MuzzleAim::Aimed(heading), _)
        | (None, MuzzleAim::PreviousAim, MuzzleAim::Aimed(heading)) => heading,
        (None, MuzzleAim::Forbidden | MuzzleAim::PreviousAim, _) => return None,
    };
    let offset = if input.muzzle_motion == MuzzleMotion::Moving {
        input.muzzle.moving[heading]
    } else {
        input.muzzle.stationary[heading]
    };
    Some((heading, input.centre.cannon_at(offset, input.muzzle.lift)))
}
impl SamusCentre {
    const fn cannon_at(self, offset: Offset, lift: u64) -> Self {
        let mut centre = offset.applied_to(self.0);
        centre.y = centre.y.wrapping_sub(pixel_word(lift.to_le_bytes()));
        Self(centre)
    }
}
impl Offset {
    const fn applied_to(self, centre: Pair<u16>) -> Pair<u16> {
        Pair {
            x: centre.x.wrapping_add(pixel_word(self.x.to_le_bytes())),
            y: centre.y.wrapping_add(pixel_word(self.y.to_le_bytes())),
        }
    }
}
const fn pixel_word([low, high, ..]: [u8; 8]) -> u16 {
    u16::from_le_bytes([low, high])
}
#[must_use]
pub fn inherited_motion(heading: FiringDirection, movement: Inheritance) -> Pair<BeamSpeed> {
    let axes = heading.axes();
    let (forward, backward) = if axes.x != 0 && axes.y != 0 {
        (BeamSpeed(DIAGONAL_BASE), BeamSpeed(-DIAGONAL_BASE))
    } else {
        (BeamSpeed(CARDINAL_BASE), BeamSpeed(-CARDINAL_BASE))
    };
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
pub fn prepare_shot(
    state: &mut State,
    input: &CannonInput,
    content: &PowerBeam,
    events: &mut Vec<Event>,
) -> Option<ShotSlot> {
    if !input.is_firing() || !cannon_available(state) {
        return None;
    }
    let slot = reserve_shot(state);
    let Some((heading, centre)) = cannon_origin(input) else {
        state.count.cancel_reservation();
        return None;
    };
    let body = prepared_body(&state.slots[slot], heading, centre, content);
    state.slots[slot] = ShotState::Flying {
        body,
        consumed: ShotConsumption::Available,
    };
    state.cooldown = ShotCooldown(if input.has_new_press() {
        PRESSED_SPACING
    } else {
        HELD_SPACING
    });
    events.push(Event::FireSound {
        slot,
        offer: EffectOffer::usual(CueId::Beam),
    });
    events.push(Event::Protection(PROTECTION));
    if input.pending_aim.is_some() {
        events.push(Event::PendingAimConsumed);
    }
    Some(slot)
}
fn prepared_body(
    old: &ShotState,
    heading: FiringDirection,
    centre: SamusCentre,
    content: &PowerBeam,
) -> ShotBody {
    let fractions = match old {
        ShotState::Free {
            retained_fraction, ..
        } => *retained_fraction,
        ShotState::Flying { body, .. } | ShotState::Impact { body } => Pair {
            x: body.position.x.fraction(),
            y: body.position.y.fraction(),
        },
    };
    let clip = content.flying_clips[heading];
    ShotBody {
        kind: ShotKind::Beam,
        position: Pair {
            x: FixedPosition::from_parts(centre.0.x, fractions.x),
            y: FixedPosition::from_parts(centre.0.y, fractions.y),
        },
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
fn reserve_shot(state: &mut State) -> ShotSlot {
    state.count.record_shot();
    state.cooldown = ShotCooldown(1);
    first_zero_damage_slot(state).unwrap_or(ShotSlot::Slot4)
}
const fn cannon_available(state: &State) -> bool {
    state.count.below_limit(SLOT_COUNT) && state.cooldown.cooldown_ready()
}
fn first_zero_damage_slot(state: &State) -> Option<ShotSlot> {
    state
        .slots
        .iter()
        .find(|(_, shot)| !matches!(shot.body(), Some(body) if body.damage.get() != 0))
        .map(|(slot, _)| slot)
}
pub const fn accelerate(body: &mut ShotBody, rules: Rules) {
    let axes = body.heading.axes();
    body.speed.x = body.speed.x.accelerated(rules.acceleration, axes.x);
    body.speed.y = body.speed.y.accelerated(rules.acceleration, axes.y);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeGeometry {
    pub leading: u16,
    pub start: u16,
    pub span_minus_one: u16,
}
impl EdgeGeometry {
    fn from_motion(centre: Pair<u16>, radius: Pair<Radius>, speed: BeamSpeed, axis: Axis) -> Self {
        let (along, perpendicular, r, across) = match axis {
            Axis::Horizontal => (centre.x, centre.y, radius.x, radius.y),
            Axis::Vertical => (centre.y, centre.x, radius.y, radius.x),
        };
        let leading = if speed.0.is_negative() {
            along.wrapping_sub(u16::from(r.0))
        } else {
            r.far_edge(along)
        };
        let start = perpendicular.wrapping_sub(u16::from(across.0));
        let span_minus_one = across
            .far_edge(perpendicular)
            .wrapping_sub(start & CELL_MASK)
            >> CELL_BITS;
        Self {
            leading,
            start,
            span_minus_one,
        }
    }

    #[must_use]
    pub const fn requested(self, screens: u16) -> bool {
        self.span_minus_one < MAX_SPAN && within_room_screens(self.leading, screens)
    }
}
impl Radius {
    fn far_edge(self, centre: u16) -> u16 {
        centre.wrapping_add_signed(i16::from(self.0).saturating_sub(1))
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
impl ShotBody {
    fn contact(&self, slot: ShotSlot, axis: Axis, room: RoomScreens) -> Option<Contact> {
        let centre = self.centre();
        let (speed, screens) = match axis {
            Axis::Horizontal => (self.speed.x, room.0.x),
            Axis::Vertical => (self.speed.y, room.0.y),
        };
        let edge = edge_geometry(centre, self.radius, speed, axis);
        if !edge.requested(screens) {
            return None;
        }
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
    }
}
type ContactResult<T, W> = Result<T, ContactRefusal<<W as World>::Refusal>>;

fn contact_response<W: World>(
    contact: &Contact,
    world: &mut W,
) -> ContactResult<ContactResponse, W> {
    let mut response = ContactResponse::Blocks;
    for ordinal in 0..contact.cell_count {
        let cell = world
            .contact_cell(contact, ordinal)
            .map_err(|reason| ContactRefusal::Cell {
                contact: *contact,
                ordinal,
                reason,
            })?;
        if cell == ContactResponse::Passes {
            response = ContactResponse::Passes;
        }
    }
    Ok(response)
}
pub fn burst(
    projectile: &mut ShotState,
    slot: ShotSlot,
    impact_clip: ClipId,
    events: &mut Vec<Event>,
) {
    let ShotState::Flying { body, .. } = projectile else {
        return;
    };
    let axes = body.heading.axes();
    body.position.x.shift_integer(body.radius.x.along(axes.x));
    body.position.y.shift_integer(body.radius.y.along(axes.y));
    body.damage = IMPACT_DAMAGE;
    body.clip = impact_clip;
    body.next_frame = ClipFrame::at(0);
    body.remaining_hold = WrappingTimer(1);
    *projectile = ShotState::Impact { body: body.clone() };
    events.push(Event::ImpactSound {
        slot,
        offer: EffectOffer::usual(CueId::BeamImpact),
    });
}
pub fn update_trail(body: &mut ShotBody, slot: ShotSlot, rules: Rules, events: &mut Vec<Event>) {
    if !body.trail.tick_to_zero() {
        return;
    }
    body.trail = rules.trail_interval;
    events.push(Event::Trail {
        slot,
        position: body.position,
        picture: body.picture,
        appearance: body.trail_appearance,
    });
}
#[must_use]
pub fn within_lifetime_view(centre: Pair<u16>, camera: ScreenOrigin) -> bool {
    camera.relative_centre(centre).within_lifetime_view()
}
#[must_use]
pub fn inside_view(centre: Pair<u16>, camera: ScreenOrigin) -> bool {
    within_lifetime_view(centre, camera)
}
pub fn remove_shot(shot: &mut ShotState, count: &mut ShotCount) {
    let Some(body) = shot.body() else {
        return;
    };
    *shot = ShotState::Free {
        trail: body.trail,
        retained_fraction: Pair {
            x: PixelFraction(0),
            y: PixelFraction(0),
        },
    };
    count.end_shot();
}
#[must_use]
pub fn update_clip(body: &mut ShotBody, clips: &ClipLibrary) -> bool {
    if !body.remaining_hold.tick_to_zero() {
        return false;
    }
    let Some(clip) = clips.get(&body.clip) else {
        return false;
    };
    let index = if body.next_frame.index() < clip.frames.len() {
        body.next_frame
    } else {
        match clip.ending {
            ClipEnding::Remove => return true,
            ClipEnding::RepeatFrom(frame) => frame,
        }
    };
    let Some(frame) = clip.frames.get(index.index()) else {
        return false;
    };
    body.picture = Some(frame.picture);
    body.radius = frame.radius;
    if let Some(appearance) = frame.trail_appearance {
        body.trail_appearance = Some(appearance);
    }
    body.remaining_hold = WrappingTimer(frame.hold.get());
    body.next_frame = index.following();
    false
}
struct UpdatePass<'a, W> {
    input: &'a UpdateInput,
    beam: &'a PowerBeam,
    missile: Option<&'a MissileContent>,
    rules: Rules,
    world: &'a mut W,
    events: Vec<Event>,
}

#[derive(Clone, Copy)]
enum Release<'a> {
    Beam,
    Missile(&'a MissileContent, MissileSupply),
}

impl<'a, W: World> UpdatePass<'a, W> {
    fn transact(
        self,
        state: &mut State,
        update: impl FnOnce(&mut UpdatePass<'_, W>, &mut State) -> ContactResult<(), W>,
    ) -> ContactResult<Vec<Event>, W> {
        let mut next = state.clone();
        let mut world = self.world.clone();
        let mut pass = UpdatePass {
            world: &mut world,
            ..self
        };
        update(&mut pass, &mut next)?;
        let events = pass.events;
        *state = next;
        *self.world = world;
        Ok(events)
    }

    fn run(self, state: &mut State, release: Release<'_>) -> ContactResult<Vec<Event>, W> {
        self.transact(state, |pass, current_state| {
            let input = pass.input;
            update_spacing(&mut current_state.cooldown, input.mode, input.clock);
            match input.mode {
                UpdateMode::CannonAndShots if !input.clock.running() => Ok(()),
                UpdateMode::CannonAndShots => pass.fire_and_move(current_state, release),
                UpdateMode::ShotsOnly => pass.update_slots(current_state),
            }
        })
    }

    fn fire_and_move(&mut self, state: &mut State, release: Release<'_>) -> ContactResult<(), W> {
        match release {
            Release::Beam => self.launch_beam(state)?,
            Release::Missile(missile, supply) => self.release_missile(state, supply, missile),
        }
        self.update_slots(state)
    }
    fn clips(&self, kind: ShotKind) -> Option<&'a ClipLibrary> {
        match kind {
            ShotKind::Beam => Some(&self.beam.clips),
            ShotKind::Missile(_) => self.missile.map(|missile| &missile.clips),
        }
    }
    fn update_slots(&mut self, state: &mut State) -> ContactResult<(), W> {
        for slot in ShotSlot::DESCENDING {
            self.update_slot(state, slot)?;
        }
        Ok(())
    }
    fn update_slot(&mut self, state: &mut State, slot: ShotSlot) -> ContactResult<(), W> {
        let Some(kind) = state.slots[slot].body().map(|body| body.kind) else {
            return Ok(());
        };
        let Some(clips) = self.clips(kind) else {
            return Ok(());
        };
        let removed = match &state.slots[slot] {
            ShotState::Flying {
                consumed: ShotConsumption::Consumed,
                ..
            } => {
                remove_shot(&mut state.slots[slot], &mut state.count);
                true
            }
            ShotState::Flying { .. } => {
                match kind {
                    ShotKind::Beam => self.fly_beam(&mut state.slots[slot], slot)?,
                    ShotKind::Missile(_) => self.fly_missile(state, slot)?,
                }
                remove_outside_lifetime_view(
                    &mut state.slots[slot],
                    &mut state.count,
                    self.input.camera,
                )
            }
            ShotState::Free { .. } | ShotState::Impact { .. } => false,
        };
        if removed {
            return Ok(());
        }
        let projectile = &mut state.slots[slot];
        if let Some(body) = projectile.body_mut()
            && update_clip(body, clips)
        {
            remove_shot(projectile, &mut state.count);
        }
        Ok(())
    }
    fn fly_beam(&mut self, projectile: &mut ShotState, slot: ShotSlot) -> ContactResult<(), W> {
        if let ShotState::Flying { body, .. } = projectile {
            update_trail(body, slot, self.rules, &mut self.events);
            accelerate(body, self.rules);
        }
        self.move_beam(projectile, slot)
    }
    fn move_beam(&mut self, projectile: &mut ShotState, slot: ShotSlot) -> ContactResult<(), W> {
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
    ) -> ContactResult<(), W> {
        let ShotState::Flying { body, .. } = projectile else {
            return Ok(());
        };
        let aims = body.heading.axes();
        match axis {
            Axis::Horizontal if aims.x != 0 => body.position.x.move_by(body.speed.x),
            Axis::Vertical if aims.y != 0 => body.position.y.move_by(body.speed.y),
            Axis::Horizontal | Axis::Vertical => return Ok(()),
        }
        if let Some(contact) = body.contact(slot, axis, self.input.room)
            && contact_response(&contact, self.world)? == ContactResponse::Blocks
        {
            burst(projectile, slot, self.beam.impact_clip, &mut self.events);
        }
        Ok(())
    }
    fn muzzle_contact(
        &mut self,
        projectile: &mut ShotState,
        slot: ShotSlot,
    ) -> ContactResult<(), W> {
        let ShotState::Flying { body, .. } = projectile else {
            return Ok(());
        };
        body.speed = Pair {
            x: BeamSpeed(if body.heading == FiringDirection::Left {
                -1
            } else {
                0
            }),
            y: BeamSpeed(0),
        };
        self.move_beam(projectile, slot)?;
        if let ShotState::Flying { body: flying, .. } = projectile {
            flying.position.x =
                FixedPosition::from_parts(flying.position.x.integer(), PixelFraction(0));
            flying.position.y =
                FixedPosition::from_parts(flying.position.y.integer(), PixelFraction(0));
            flying.speed = inherited_motion(flying.heading, self.input.inheritance);
        }
        Ok(())
    }
    fn fly_missile(&mut self, state: &mut State, slot: ShotSlot) -> ContactResult<(), W> {
        let projectile = &mut state.slots[slot];
        let (ShotState::Flying { body, .. }, Some(missile)) = (&mut *projectile, self.missile)
        else {
            return Ok(());
        };
        self.events
            .extend(missile_exhaust(body, slot, &mut state.exhaust, missile));
        missile_travel(body, self.input.inheritance);
        let centre = body.centre();
        if !within_room_screens(centre.x, self.input.room.0.x) {
            return Ok(());
        }
        let response =
            self.world
                .contact_point(slot, centre)
                .map_err(|reason| ContactRefusal::Point {
                    slot,
                    centre,
                    reason,
                })?;
        if response == ContactResponse::Blocks {
            let _ = missile_burst(projectile, &mut state.cooldown, missile.impact_clip);
        }
        Ok(())
    }
    fn launch_beam(&mut self, state: &mut State) -> ContactResult<(), W> {
        let Some(slot) = prepare_shot(state, &self.input.cannon, self.beam, &mut self.events)
        else {
            return Ok(());
        };
        self.muzzle_contact(&mut state.slots[slot], slot)?;
        if matches!(state.slots[slot], ShotState::Impact { .. }) {
            let _ = remove_outside_lifetime_view(
                &mut state.slots[slot],
                &mut state.count,
                self.input.camera,
            );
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
        let fresh = cannon.has_new_press();
        if !(supply.release == MissileRelease::Allowed
            && supply.selection != MissileSelection::Unselected
            && fresh
            && cannon_available(state))
        {
            return;
        }
        state.cooldown = ShotCooldown(1);
        let Some(slot) = first_zero_damage_slot(state) else {
            return;
        };
        if supply.ammo == 0 {
            return;
        }
        let Some((heading, origin)) = cannon_origin(cannon) else {
            return;
        };
        state.slots[slot] = ShotState::Flying {
            body: missile_body(heading, origin, missile),
            consumed: ShotConsumption::Available,
        };
        state.count.record_shot();
        state.cooldown = ShotCooldown(MISSILE_SPACING);
        self.events.push(Event::MissileDebit);
        self.events.push(Event::Protection(MISSILE_PROTECTION));
        if cannon.pending_aim.is_some() {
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
        position: Pair {
            x: FixedPosition::from_parts(origin.0.x, PixelFraction(0)),
            y: FixedPosition::from_parts(origin.0.y, PixelFraction(0)),
        },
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
    body.speed.x = if body.kind == ShotKind::Missile(MissileLaunch::Pending) {
        body.kind = ShotKind::Missile(MissileLaunch::Launched);
        body.speed.y = BeamSpeed(0);
        BeamSpeed(-MISSILE_LAUNCH_BASE).with_inheritance(
            movement
                .left
                .inherited_word(movement.camera_vertical_fraction),
        )
    } else {
        body.speed.x.accelerated(BeamSpeed(LEFT_SPEED_GAIN), -1)
    };
    body.position.x.move_by(body.speed.x);
}
const fn within_room_screens(pixel: u16, screens: u16) -> bool {
    types::below(pixel >> BYTE_BITS, screens)
}
pub fn missile_burst(
    shot: &mut ShotState,
    cooldown: &mut ShotCooldown,
    impact_clip: ClipId,
) -> bool {
    let ShotState::Flying { body, .. } = shot else {
        return false;
    };
    if body.kind == ShotKind::Beam {
        return false;
    }
    body.damage = IMPACT_DAMAGE;
    body.clip = impact_clip;
    body.next_frame = ClipFrame::at(0);
    body.remaining_hold = WrappingTimer(1);
    *shot = ShotState::Impact { body: body.clone() };
    cooldown.cap_after_missile_burst();
    true
}
pub fn encounter_hit(state: &mut State, slot: ShotSlot, missile: &MissileContent) -> bool {
    missile_burst(
        &mut state.slots[slot],
        &mut state.cooldown,
        missile.impact_clip,
    )
}
fn missile_exhaust(
    body: &mut ShotBody,
    slot: ShotSlot,
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    missile: &MissileContent,
) -> Option<Event> {
    if !body.trail.tick_to_zero() {
        return None;
    }
    body.trail = WrappingTimer(EXHAUST_INTERVAL);
    let centre = body.centre();
    if let Some(appearance) = body.trail_appearance {
        place_puff(exhaust, centre, appearance, missile);
    }
    Some(Event::PuffRequest {
        slot,
        centre,
        appearance: body.trail_appearance,
    })
}
fn place_puff(
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    centre: Pair<u16>,
    appearance: TrailAppearanceId,
    missile: &MissileContent,
) {
    let Some(offset) = missile.exhaust.get(&appearance).map(|puff| puff.offset) else {
        return;
    };
    let Some(free) = exhaust
        .iter_mut()
        .rev()
        .find(|position| matches!(position, ExhaustSlot::Free))
    else {
        return;
    };
    *free = ExhaustSlot::Puff(ExhaustPuff {
        position: offset.applied_to(centre),
        appearance,
        picture: None,
        next_frame: ClipFrame::at(0),
        remaining_hold: WrappingTimer(1),
    });
}
fn missile_candidates(state: &State) -> Vec<MissileCandidate> {
    ShotSlot::DESCENDING
        .into_iter()
        .filter_map(|slot| match &state.slots[slot] {
            ShotState::Flying { body, .. } if body.kind != ShotKind::Beam => {
                Some(MissileCandidate {
                    slot,
                    whole_x: body.position.x.integer(),
                })
            }
            ShotState::Free { .. } | ShotState::Flying { .. } | ShotState::Impact { .. } => None,
        })
        .collect()
}
fn remove_outside_lifetime_view(
    shot: &mut ShotState,
    count: &mut ShotCount,
    camera: ScreenOrigin,
) -> bool {
    let Some(body) = shot.body() else {
        return false;
    };
    let outside = !within_lifetime_view(body.centre(), camera);
    if outside {
        remove_shot(shot, count);
    }
    outside
}
#[must_use]
pub struct BeamTurn<'a, W>(UpdatePass<'a, W>);
impl<'a, W: World> BeamTurn<'a, W> {
    pub const fn new(
        input: &'a UpdateInput,
        beam: &'a PowerBeam,
        rules: Rules,
        world: &'a mut W,
    ) -> Self {
        Self(UpdatePass {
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
impl<'a, W: World> IntroFightTurn<'a, W> {
    pub const fn new(
        input: &'a UpdateInput,
        content: &'a WeaponContent,
        rules: Rules,
        world: &'a mut W,
    ) -> Self {
        Self {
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
        UpdateMode::CannonAndShots,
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
            transaction.fire_and_move(current_state, Release::Missile(missile, supply))
        });
        let events = result.inspect_err(|_| state.cooldown = self.prior_cooldown)?;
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
        return None;
    }
    let picture = body.picture?;
    let screen = view.relative_centre(body.centre());
    if screen.0.y >= SCREEN_HEIGHT {
        return None;
    }
    Some(PictureIntent {
        slot,
        picture,
        screen,
    })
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
    if age_puff(puff, missile) {
        *exhaust = ExhaustSlot::Free;
        return None;
    }
    let picture = puff.picture?;
    let screen = view.relative_centre(puff.position);
    if screen.0.x >= SCREEN_WIDTH || screen.0.y >= SCREEN_HEIGHT {
        return None;
    }
    Some(ExhaustIntent {
        position,
        picture,
        screen,
    })
}
fn age_puff(puff: &mut ExhaustPuff, missile: &MissileContent) -> bool {
    if !puff.remaining_hold.tick_to_zero() {
        return false;
    }
    let Some(frame) = missile
        .exhaust
        .get(&puff.appearance)
        .and_then(|appearance| appearance.frames.get(puff.next_frame.index()))
    else {
        return true;
    };
    puff.picture = Some(frame.picture);
    puff.remaining_hold = WrappingTimer(frame.hold.get());
    puff.next_frame = puff.next_frame.following();
    false
}
impl ScreenOrigin {
    const fn relative_centre(self, centre: Pair<u16>) -> ScreenCentre {
        ScreenCentre(Pair {
            x: centre.x.wrapping_sub(self.0.x),
            y: centre.y.wrapping_sub(self.0.y),
        })
    }
}
impl ScreenCentre {
    fn within_lifetime_view(self) -> bool {
        let view = VIEW_LOW..VIEW_HIGH;
        view.contains(&self.0.x.cast_signed()) && view.contains(&self.0.y.cast_signed())
    }

    fn within_impact_width(self) -> bool {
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
        let projectile = &state.slots[slot];
        let Some(intent) = picture_for(projectile, slot, phase, view) else {
            continue;
        };
        match projectile {
            ShotState::Free { .. } => {}
            ShotState::Flying { .. } => intents.flying.push(intent),
            ShotState::Impact { .. } => intents.impact.push(intent),
        }
    }
    intents
}
fn picture_for(
    projectile: &ShotState,
    slot: ShotSlot,
    phase: FlickerPhase,
    view: &DrawView,
) -> Option<PictureIntent> {
    let body = projectile.body()?;
    let picture = body.picture?;
    let impact = matches!(projectile, ShotState::Impact { .. });
    if !impact && slot.even() != (phase == FlickerPhase::Odd) {
        return None;
    }
    let screen = match view {
        DrawView::Normal(origin) => origin.relative_centre(body.centre()),
        DrawView::Rotating(centres) => centres[slot],
    };
    if screen.0.y >= SCREEN_HEIGHT {
        return None;
    }
    if impact && matches!(view, DrawView::Normal(_)) && !screen.within_impact_width() {
        return None;
    }
    Some(PictureIntent {
        slot,
        picture,
        screen,
    })
}

#[cfg(test)]
mod tests;
