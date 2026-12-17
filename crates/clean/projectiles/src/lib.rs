#![cfg(not(doctest))]
#![expect(
    clippy::similar_names,
    reason = "Shot state and its stable slot are distinct spec concepts consistently named shot and slot"
)]
mod domain;
pub use domain::{
    Axis, BeamSpeed, CannonClock, CannonInput, Clip, ClipEnding, ClipFrame, ClipId, ClipLibrary,
    Contact, ContactResponse, Damage, DrawView, EXHAUST_POSITIONS, Event, ExhaustAppearance,
    ExhaustFrame, ExhaustIntent, ExhaustPuff, ExhaustSlot, FixedPosition, FlickerPhase, Frame,
    FrameHold, FrameWord, Heading, Inheritance, IntroFightUpdate, IntroPictures, IntroPresentation,
    MissileCandidate, MissileContent, MissileLaunch, MissileRelease, MissileSelection,
    MissileSupply, MovementDistance, Muzzle, MuzzleAim, MuzzleMotion, Offset, PictureId,
    PictureIntent, PictureIntents, PixelFraction, PowerBeam, Radius, RoomScreens, SamusCentre,
    ScreenCentre, ScreenOrigin, ShootButton, ShootPress, ShotBody, ShotConsumption, ShotCount,
    ShotKind, ShotSlot, ShotState, State, TrailAppearanceId, UpdateInput, WeaponContent, World,
};
use types::Pair;
use types::weapons::UpdateMode;

const BYTE_BITS: u32 = 8;
const PIXEL_BITS: u32 = 16;
const SPEED_TO_POSITION: i32 = 256;
const LOW_BYTE: u16 = 255;
const CELL_MASK: u16 = 65520;
const CELL_BITS: u32 = 4;
const MAX_SPAN: u16 = 16;
const SLOT_COUNT: u16 = 5;
const FROZEN_HOLD: u16 = 32;
const PRESSED_SPACING: u16 = 15;
const HELD_SPACING: u16 = 25;
const INITIAL_TRAIL: u16 = 4;
const PROTECTION: u16 = 10;
const CARDINAL_BASE: u16 = 1024;
const DIAGONAL_BASE: u16 = 683;
const UP_SHIFT: u32 = 2;
const UP_EXTENSION: u16 = 49152;
const IMPACT_DAMAGE: Damage = Damage(8);
const VIEW_LOW: i16 = -64;
const VIEW_HIGH: i16 = 320;
const SCREEN_HEIGHT: u16 = 256;
const IMPACT_LOW: i16 = -48;
const IMPACT_HIGH: i16 = 304;
const MISSILE_SPACING: u16 = 10;
const MISSILE_PROTECTION: u16 = 20;
const MISSILE_LAUNCH_BASE: u16 = 256;
const LEFT_SPEED_GAIN: i16 = 80;
const BURST_COOLDOWN_CAP: u16 = 20;
const EXHAUST_INTERVAL: u16 = 4;
const VISIBLE_SCREEN_END: u16 = 256;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub acceleration: BeamSpeed,
    pub trail_interval: FrameWord,
}
impl Rules {
    pub const REFERENCE: Self = Self {
        acceleration: BeamSpeed(16),
        trail_interval: FrameWord(4),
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
        Self(u32::from(integer).wrapping_shl(PIXEL_BITS) | u32::from(fraction.0))
    }
    pub fn move_by(&mut self, speed: BeamSpeed) {
        let distance = i32::from(speed.0)
            .wrapping_mul(SPEED_TO_POSITION)
            .cast_unsigned();
        self.0 = self.0.wrapping_add(distance);
    }
    fn shift_integer(&mut self, amount: i16) {
        *self = Self::from_parts(self.integer().wrapping_add_signed(amount), self.fraction());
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
pub fn update_spacing(cooldown: &mut FrameWord, mode: UpdateMode, clock: CannonClock) {
    if mode == UpdateMode::ShotsOnly {
        return;
    }
    cooldown.0 = if !clock.running() {
        FROZEN_HOLD
    } else if cooldown.0.cast_signed() > 0 {
        cooldown.0.wrapping_sub(1)
    } else {
        0
    };
}
#[must_use]
pub fn cannon_origin(input: &CannonInput) -> Option<(Heading, SamusCentre)> {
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
    Some((
        heading,
        SamusCentre(Pair {
            x: input
                .centre
                .0
                .x
                .wrapping_add(offset_word(offset.x.cast_unsigned())),
            y: input
                .centre
                .0
                .y
                .wrapping_add(offset_word(offset.y.cast_unsigned()))
                .wrapping_sub(offset_word(input.muzzle.lift)),
        }),
    ))
}
const fn offset_word(value: u64) -> u16 {
    let [_, _, _, _, _, _, high, low] = value.to_be_bytes();
    u16::from_be_bytes([high, low])
}
#[must_use]
pub fn inherited_motion(heading: Heading, movement: Inheritance) -> Pair<BeamSpeed> {
    let axes = heading.axes();
    let base = if axes.x != 0 && axes.y != 0 {
        DIAGONAL_BASE
    } else {
        CARDINAL_BASE
    };
    let x = match axes.x.cmp(&0) {
        std::cmp::Ordering::Greater => base
            .wrapping_add(low_whole(movement.right))
            .wrapping_add(high_fraction(movement.left.fraction)),
        std::cmp::Ordering::Less => base
            .wrapping_neg()
            .wrapping_add(low_whole(movement.left))
            .wrapping_add(high_fraction(movement.camera_vertical_fraction)),
        std::cmp::Ordering::Equal => 0,
    };
    let y = inherited_vertical(axes.y, base, movement);
    Pair {
        x: BeamSpeed(x.cast_signed()),
        y: BeamSpeed(y.cast_signed()),
    }
}
const fn low_whole(distance: MovementDistance) -> u16 {
    (distance.whole & LOW_BYTE).wrapping_shl(BYTE_BITS)
}
const fn high_fraction(fraction: PixelFraction) -> u16 {
    fraction.0.wrapping_shr(BYTE_BITS)
}
const fn inherited_vertical(axis: i16, base: u16, movement: Inheritance) -> u16 {
    if axis > 0 {
        return base
            .wrapping_add(low_whole(movement.down))
            .wrapping_add(high_fraction(movement.up.fraction));
    }
    if axis == 0 {
        return 0;
    }
    if movement.up.whole & LOW_BYTE == 0 {
        return base.wrapping_neg();
    }
    let inherited = low_whole(movement.up)
        .wrapping_add(high_fraction(movement.right.fraction))
        .wrapping_shr(UP_SHIFT)
        | UP_EXTENSION;
    base.wrapping_neg().wrapping_add(inherited)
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
        state.count.0 = state.count.0.wrapping_sub(1);
        return None;
    };
    let body = prepared_body(&state.slots[slot], heading, centre, content);
    state.slots[slot] = ShotState::Flying {
        body,
        consumed: ShotConsumption::Available,
    };
    state.cooldown = FrameWord(if input.has_new_press() {
        PRESSED_SPACING
    } else {
        HELD_SPACING
    });
    events.push(Event::FireSound(slot));
    events.push(Event::Protection(FrameWord(PROTECTION)));
    if input.pending_aim.is_some() {
        events.push(Event::PendingAimConsumed);
    }
    Some(slot)
}
fn prepared_body(
    old: &ShotState,
    heading: Heading,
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
    let clip = content.flying_clips[heading].clone();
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
        radius: first_radius(&content.clips, &clip),
        damage: content.damage,
        trail: FrameWord(INITIAL_TRAIL),
        clip,
        next_frame: ClipFrame::at(0),
        remaining_hold: FrameWord(1),
        picture: old.body().and_then(|body| body.picture.clone()),
        trail_appearance: old.body().and_then(|body| body.trail_appearance.clone()),
    }
}
fn first_radius(clips: &ClipLibrary, clip: &ClipId) -> Pair<Radius> {
    let Some(frame) = clips.get(clip).and_then(|clip| clip.frames.first()) else {
        return Pair {
            x: Radius(0),
            y: Radius(0),
        };
    };
    frame.radius
}
fn reserve_shot(state: &mut State) -> ShotSlot {
    state.count.0 = state.count.0.wrapping_add(1);
    state.cooldown = FrameWord(1);
    first_zero_damage_slot(state).unwrap_or(ShotSlot::Slot4)
}
const fn cannon_available(state: &State) -> bool {
    state.count.0.wrapping_sub(SLOT_COUNT).cast_signed() < 0 && state.cooldown.0 & LOW_BYTE == 0
}
fn first_zero_damage_slot(state: &State) -> Option<ShotSlot> {
    state
        .slots
        .iter()
        .find(|(_, shot)| !matches!(shot.body(), Some(body) if body.damage.value() != 0))
        .map(|(slot, _)| slot)
}
pub const fn accelerate(body: &mut ShotBody, rules: Rules) {
    let axes = body.heading.axes();
    body.speed.x.0 = body
        .speed
        .x
        .0
        .wrapping_add(rules.acceleration.0.wrapping_mul(axes.x));
    body.speed.y.0 = body
        .speed
        .y
        .0
        .wrapping_add(rules.acceleration.0.wrapping_mul(axes.y));
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeGeometry {
    pub leading: u16,
    pub start: u16,
    pub span_minus_one: u16,
}
impl EdgeGeometry {
    #[must_use]
    pub const fn requested(self, screens: u16) -> bool {
        self.span_minus_one < MAX_SPAN
            && self
                .leading
                .wrapping_shr(BYTE_BITS)
                .wrapping_sub(screens)
                .cast_signed()
                < 0
    }
}
#[must_use]
pub fn edge_geometry(
    centre: Pair<u16>,
    radius: Pair<Radius>,
    speed: BeamSpeed,
    axis: Axis,
) -> EdgeGeometry {
    let (along, perpendicular, r, across) = match axis {
        Axis::Horizontal => (centre.x, centre.y, radius.x, radius.y),
        Axis::Vertical => (centre.y, centre.x, radius.y, radius.x),
    };
    let leading = if speed.0 < 0 {
        along.wrapping_sub(u16::from(r.0))
    } else {
        along.wrapping_add(u16::from(r.0)).wrapping_sub(1)
    };
    let start = perpendicular.wrapping_sub(u16::from(across.0));
    let span_minus_one = perpendicular
        .wrapping_add(u16::from(across.0))
        .wrapping_sub(1)
        .wrapping_sub(start & CELL_MASK)
        .wrapping_shr(CELL_BITS);
    EdgeGeometry {
        leading,
        start,
        span_minus_one,
    }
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
            cell_count: edge.span_minus_one.wrapping_add(1),
        })
    }
}
impl Contact {
    fn blocked(&self, world: &mut impl World) -> bool {
        let mut blocked = true;
        for cell in 0..self.cell_count {
            let response = world.contact_cell(self, cell);
            blocked &= response == ContactResponse::Blocks;
        }
        blocked
    }
}
pub fn burst(shot: &mut ShotState, slot: ShotSlot, impact_clip: &ClipId, events: &mut Vec<Event>) {
    let ShotState::Flying { body, .. } = shot else {
        return;
    };
    let axes = body.heading.axes();
    body.position
        .x
        .shift_integer(i16::from(body.radius.x.0).wrapping_mul(axes.x));
    body.position
        .y
        .shift_integer(i16::from(body.radius.y.0).wrapping_mul(axes.y));
    body.damage = IMPACT_DAMAGE;
    body.clip = impact_clip.clone();
    body.next_frame = ClipFrame::at(0);
    body.remaining_hold = FrameWord(1);
    *shot = ShotState::Impact { body: body.clone() };
    events.push(Event::ImpactSound(slot));
}
pub fn update_trail(body: &mut ShotBody, slot: ShotSlot, rules: Rules, events: &mut Vec<Event>) {
    body.trail.0 = body.trail.0.wrapping_sub(1);
    if body.trail.0 != 0 {
        return;
    }
    body.trail = rules.trail_interval;
    events.push(Event::Trail {
        slot,
        position: body.position,
        picture: body.picture.clone(),
        appearance: body.trail_appearance.clone(),
    });
}
#[must_use]
pub fn within_lifetime_view(centre: Pair<u16>, camera: ScreenOrigin) -> bool {
    let x = centre.x.wrapping_sub(camera.0.x).cast_signed();
    let y = centre.y.wrapping_sub(camera.0.y).cast_signed();
    (VIEW_LOW..VIEW_HIGH).contains(&x) && (VIEW_LOW..VIEW_HIGH).contains(&y)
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
    let decremented = count.0.wrapping_sub(1);
    count.0 = if decremented.cast_signed() < 0 {
        0
    } else {
        decremented
    };
}
#[must_use]
pub fn update_clip(body: &mut ShotBody, clips: &ClipLibrary) -> bool {
    body.remaining_hold.0 = body.remaining_hold.0.wrapping_sub(1);
    if body.remaining_hold.0 != 0 {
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
    body.picture = Some(frame.picture.clone());
    body.radius = frame.radius;
    if let Some(appearance) = &frame.trail_appearance {
        body.trail_appearance = Some(appearance.clone());
    }
    body.remaining_hold = FrameWord(frame.hold.value());
    body.next_frame = ClipFrame::at(index.index().wrapping_add(1));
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
impl<'a, W: World> UpdatePass<'a, W> {
    fn run(mut self, state: &mut State, fire: impl FnOnce(&mut Self, &mut State)) -> Vec<Event> {
        update_spacing(&mut state.cooldown, self.input.mode, self.input.clock);
        let running = self.input.clock.running();
        match self.input.mode {
            UpdateMode::CannonAndShots if running => self.fire_and_move(state, fire),
            UpdateMode::CannonAndShots => {}
            UpdateMode::ShotsOnly => self.update_slots(state),
        }
        self.events
    }
    fn fire_and_move(&mut self, state: &mut State, fire: impl FnOnce(&mut Self, &mut State)) {
        fire(self, state);
        self.update_slots(state);
    }
    fn clips(&self, kind: ShotKind) -> Option<&'a ClipLibrary> {
        match kind {
            ShotKind::Beam => Some(&self.beam.clips),
            ShotKind::Missile(_) => self.missile.map(|missile| &missile.clips),
        }
    }
    fn update_slots(&mut self, state: &mut State) {
        for slot in ShotSlot::DESCENDING {
            self.update_slot(state, slot);
        }
    }
    fn update_slot(&mut self, state: &mut State, slot: ShotSlot) {
        let Some(kind) = state.slots[slot].body().map(|body| body.kind) else {
            return;
        };
        let Some(clips) = self.clips(kind) else {
            return;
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
                    ShotKind::Beam => self.fly_beam(&mut state.slots[slot], slot),
                    ShotKind::Missile(_) => self.fly_missile(state, slot),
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
            return;
        }
        let shot = &mut state.slots[slot];
        if let Some(body) = shot.body_mut()
            && update_clip(body, clips)
        {
            remove_shot(shot, &mut state.count);
        }
    }
    fn fly_beam(&mut self, shot: &mut ShotState, slot: ShotSlot) {
        if let ShotState::Flying { body, .. } = shot {
            update_trail(body, slot, self.rules, &mut self.events);
            accelerate(body, self.rules);
        }
        self.move_beam(shot, slot);
    }
    fn move_beam(&mut self, shot: &mut ShotState, slot: ShotSlot) {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            self.move_axis(shot, slot, axis);
        }
    }
    fn move_axis(&mut self, shot: &mut ShotState, slot: ShotSlot, axis: Axis) {
        let ShotState::Flying { body, .. } = shot else {
            return;
        };
        let aims = body.heading.axes();
        match axis {
            Axis::Horizontal if aims.x != 0 => body.position.x.move_by(body.speed.x),
            Axis::Vertical if aims.y != 0 => body.position.y.move_by(body.speed.y),
            Axis::Horizontal | Axis::Vertical => return,
        }
        if let Some(contact) = body.contact(slot, axis, self.input.room)
            && contact.blocked(self.world)
        {
            burst(shot, slot, &self.beam.impact_clip, &mut self.events);
        }
    }
    fn muzzle_contact(&mut self, shot: &mut ShotState, slot: ShotSlot) {
        let ShotState::Flying { body, .. } = shot else {
            return;
        };
        body.speed = Pair {
            x: BeamSpeed(if body.heading == Heading::Left { -1 } else { 0 }),
            y: BeamSpeed(0),
        };
        self.move_beam(shot, slot);
        if let ShotState::Flying { body, .. } = shot {
            body.position.x =
                FixedPosition::from_parts(body.position.x.integer(), PixelFraction(0));
            body.position.y =
                FixedPosition::from_parts(body.position.y.integer(), PixelFraction(0));
            body.speed = inherited_motion(body.heading, self.input.inheritance);
        }
    }
    fn fly_missile(&mut self, state: &mut State, slot: ShotSlot) {
        let shot = &mut state.slots[slot];
        let (ShotState::Flying { body, .. }, Some(missile)) = (&mut *shot, self.missile) else {
            return;
        };
        self.events
            .extend(missile_exhaust(body, slot, &mut state.exhaust, missile));
        missile_travel(body, self.input.inheritance);
        let centre = body.centre();
        if width_admits_contact(centre.x, self.input.room.0.x)
            && self.world.contact_point(slot, centre) == ContactResponse::Blocks
        {
            missile_burst(shot, &mut state.cooldown, &missile.impact_clip);
        }
    }
    fn launch_beam(&mut self, state: &mut State) {
        let Some(slot) = prepare_shot(state, &self.input.cannon, self.beam, &mut self.events)
        else {
            return;
        };
        self.muzzle_contact(&mut state.slots[slot], slot);
        if matches!(state.slots[slot], ShotState::Impact { .. }) {
            remove_outside_lifetime_view(
                &mut state.slots[slot],
                &mut state.count,
                self.input.camera,
            );
        }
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
        state.cooldown = FrameWord(1);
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
        state.count.0 = state.count.0.wrapping_add(1);
        state.cooldown = FrameWord(MISSILE_SPACING);
        self.events.push(Event::MissileDebit);
        self.events
            .push(Event::Protection(FrameWord(MISSILE_PROTECTION)));
        if cannon.pending_aim.is_some() {
            self.events.push(Event::PendingAimConsumed);
        }
        if supply.ammo == 1 || supply.selection == MissileSelection::OneShot {
            self.events.push(Event::ClearSelection);
        }
    }
}
fn missile_body(heading: Heading, origin: SamusCentre, missile: &MissileContent) -> ShotBody {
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
        radius: first_radius(&missile.clips, &missile.flight_clip),
        damage: missile.damage,
        trail: FrameWord(INITIAL_TRAIL),
        clip: missile.flight_clip.clone(),
        next_frame: ClipFrame::at(0),
        remaining_hold: FrameWord(1),
        picture: None,
        trail_appearance: None,
    }
}
pub fn missile_travel(body: &mut ShotBody, movement: Inheritance) {
    body.speed.x = if body.kind == ShotKind::Missile(MissileLaunch::Pending) {
        body.kind = ShotKind::Missile(MissileLaunch::Launched);
        body.speed.y = BeamSpeed(0);
        let launch = low_whole(movement.left)
            .wrapping_add(high_fraction(movement.camera_vertical_fraction))
            .wrapping_sub(MISSILE_LAUNCH_BASE);
        BeamSpeed(launch.cast_signed())
    } else {
        BeamSpeed(body.speed.x.0.wrapping_sub(LEFT_SPEED_GAIN))
    };
    body.position.x.move_by(body.speed.x);
}
const fn width_admits_contact(whole_x: u16, width_screens: u16) -> bool {
    whole_x
        .wrapping_shr(BYTE_BITS)
        .wrapping_sub(width_screens)
        .cast_signed()
        < 0
}
pub fn missile_burst(shot: &mut ShotState, cooldown: &mut FrameWord, impact_clip: &ClipId) -> bool {
    let ShotState::Flying { body, .. } = shot else {
        return false;
    };
    if body.kind == ShotKind::Beam {
        return false;
    }
    body.damage = IMPACT_DAMAGE;
    body.clip = impact_clip.clone();
    body.next_frame = ClipFrame::at(0);
    body.remaining_hold = FrameWord(1);
    *shot = ShotState::Impact { body: body.clone() };
    if cooldown
        .0
        .wrapping_sub(BURST_COOLDOWN_CAP)
        .wrapping_sub(1)
        .cast_signed()
        >= 0
    {
        *cooldown = FrameWord(BURST_COOLDOWN_CAP);
    }
    true
}
pub fn encounter_hit(state: &mut State, slot: ShotSlot, missile: &MissileContent) -> bool {
    missile_burst(
        &mut state.slots[slot],
        &mut state.cooldown,
        &missile.impact_clip,
    )
}
fn missile_exhaust(
    body: &mut ShotBody,
    slot: ShotSlot,
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    missile: &MissileContent,
) -> Option<Event> {
    body.trail.0 = body.trail.0.wrapping_sub(1);
    if body.trail.0 != 0 {
        return None;
    }
    body.trail = FrameWord(EXHAUST_INTERVAL);
    let centre = body.centre();
    if let Some(appearance) = &body.trail_appearance {
        place_puff(exhaust, centre, appearance, missile);
    }
    Some(Event::PuffRequest {
        slot,
        centre,
        appearance: body.trail_appearance.clone(),
    })
}
fn place_puff(
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    centre: Pair<u16>,
    appearance: &TrailAppearanceId,
    missile: &MissileContent,
) {
    let Some(offset) = missile.exhaust.get(appearance).map(|puff| puff.offset) else {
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
        position: Pair {
            x: centre.x.wrapping_add(offset_word(offset.x.cast_unsigned())),
            y: centre.y.wrapping_add(offset_word(offset.y.cast_unsigned())),
        },
        appearance: appearance.clone(),
        picture: None,
        next_frame: ClipFrame::at(0),
        remaining_hold: FrameWord(1),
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
    pub fn update(self, state: &mut State) -> Vec<Event> {
        self.0.run(state, UpdatePass::launch_beam)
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

    pub fn update(self, state: &mut State, supply: MissileSupply) -> IntroFightUpdate {
        let Self { pass, missile } = self;
        let events = pass.run(state, |pass, state| {
            pass.release_missile(state, supply, missile);
        });
        IntroFightUpdate {
            events,
            candidates: missile_candidates(state),
        }
    }
}

#[derive(Debug)]
#[must_use = "the Discovery release continues its weapons turn with this"]
pub struct SpacedWeaponsTurn {
    spaced: (),
}
pub fn space_discovery_release(state: &mut State) -> SpacedWeaponsTurn {
    update_spacing(
        &mut state.cooldown,
        UpdateMode::CannonAndShots,
        CannonClock::Running,
    );
    SpacedWeaponsTurn { spaced: () }
}
impl SpacedWeaponsTurn {
    #[must_use]
    pub fn continue_release(
        self,
        turn: IntroFightTurn<'_, impl World>,
        state: &mut State,
        supply: MissileSupply,
    ) -> IntroFightUpdate {
        let Self { spaced: () } = self;
        let IntroFightTurn { mut pass, missile } = turn;
        pass.fire_and_move(state, |pass, state| {
            pass.release_missile(state, supply, missile);
        });
        IntroFightUpdate {
            events: pass.events,
            candidates: missile_candidates(state),
        }
    }
}
/// Presents her missiles and exhaust for one visible intro weapon presentation. The two
/// visits run in order, so the second begins with the exhaust the first aged.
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
    shot: &ShotState,
    slot: ShotSlot,
    view: ScreenOrigin,
) -> Option<PictureIntent> {
    let ShotState::Flying { body, .. } = shot else {
        return None;
    };
    if body.kind == ShotKind::Beam {
        return None;
    }
    let picture = body.picture.clone()?;
    let screen = screen_centre(body.centre(), view);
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
    let picture = puff.picture.clone()?;
    let screen = screen_centre(puff.position, view);
    if screen.0.x >= VISIBLE_SCREEN_END || screen.0.y >= VISIBLE_SCREEN_END {
        return None;
    }
    Some(ExhaustIntent {
        position,
        picture,
        screen,
    })
}
fn age_puff(puff: &mut ExhaustPuff, missile: &MissileContent) -> bool {
    puff.remaining_hold.0 = puff.remaining_hold.0.wrapping_sub(1);
    if puff.remaining_hold.0 != 0 {
        return false;
    }
    let Some(frame) = missile
        .exhaust
        .get(&puff.appearance)
        .and_then(|appearance| appearance.frames.get(puff.next_frame.index()))
    else {
        return true;
    };
    puff.picture = Some(frame.picture.clone());
    puff.remaining_hold = FrameWord(frame.hold.get());
    puff.next_frame = ClipFrame::at(puff.next_frame.index().wrapping_add(1));
    false
}
const fn screen_centre(centre: Pair<u16>, view: ScreenOrigin) -> ScreenCentre {
    ScreenCentre(Pair {
        x: centre.x.wrapping_sub(view.0.x),
        y: centre.y.wrapping_sub(view.0.y),
    })
}
#[must_use]
pub fn pictures(state: &State, phase: FlickerPhase, view: &DrawView) -> PictureIntents {
    let mut intents = PictureIntents {
        flying: Vec::new(),
        impact: Vec::new(),
    };
    for slot in ShotSlot::DESCENDING {
        let Some((intent, impact)) = picture_for(&state.slots[slot], slot, phase, view) else {
            continue;
        };
        if impact {
            intents.impact.push(intent);
        } else {
            intents.flying.push(intent);
        }
    }
    intents
}
fn picture_for(
    shot: &ShotState,
    slot: ShotSlot,
    phase: FlickerPhase,
    view: &DrawView,
) -> Option<(PictureIntent, bool)> {
    let body = shot.body()?;
    let picture = body.picture.as_ref()?;
    let impact = matches!(shot, ShotState::Impact { .. });
    if !impact && slot.even() != (phase == FlickerPhase::Odd) {
        return None;
    }
    let screen = match view {
        DrawView::Normal(origin) => screen_centre(body.centre(), *origin),
        DrawView::Rotating(centres) => centres[slot],
    };
    if screen.0.y >= SCREEN_HEIGHT {
        return None;
    }
    if impact
        && matches!(view, DrawView::Normal(_))
        && !(IMPACT_LOW..IMPACT_HIGH).contains(&screen.0.x.cast_signed())
    {
        return None;
    }
    Some((
        PictureIntent {
            slot,
            picture: picture.clone(),
            screen,
        },
        impact,
    ))
}

#[cfg(test)]
mod tests;
