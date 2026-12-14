#![cfg(not(doctest))]
#![expect(
    clippy::similar_names,
    reason = "Shot state and its stable slot are distinct spec concepts consistently named shot and slot"
)]
mod domain;
pub use domain::*;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub const fn centre(&self) -> Axes<u16> {
        Axes {
            x: self.position.x.integer(),
            y: self.position.y.integer(),
        }
    }
}
pub fn update_spacing(cooldown: &mut FrameWord, mode: UpdateMode, time_stopped: bool) {
    if mode == UpdateMode::ShotsOnly {
        return;
    }
    cooldown.0 = if time_stopped {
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
    let offset = if input.moving_muzzle {
        input.muzzle.moving[heading]
    } else {
        input.muzzle.stationary[heading]
    };
    Some((
        heading,
        SamusCentre(Axes {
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
pub fn inherited_motion(heading: Heading, movement: Inheritance) -> Axes<BeamSpeed> {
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
    Axes {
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
    let slot = reserve_shot(state, input.shoot)?;
    let Some((heading, centre)) = cannon_origin(input) else {
        state.count.0 = state.count.0.wrapping_sub(1);
        return None;
    };
    let body = prepared_body(&state.slots[slot], heading, centre, content);
    state.slots[slot] = ShotState::Flying {
        body,
        consumed: false,
    };
    state.cooldown = FrameWord(if input.new_press || input.previous_new_press {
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
        ShotState::Flying { body, .. } | ShotState::Impact { body } => Axes {
            x: body.position.x.fraction(),
            y: body.position.y.fraction(),
        },
    };
    let clip = content.flying_clips[heading].clone();
    ShotBody {
        kind: ShotKind::Beam,
        position: Axes {
            x: FixedPosition::from_parts(centre.0.x, fractions.x),
            y: FixedPosition::from_parts(centre.0.y, fractions.y),
        },
        heading,
        speed: Axes {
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
fn first_radius(clips: &ClipLibrary, clip: &ClipId) -> Axes<Radius> {
    clips.get(clip).and_then(|clip| clip.frames.first()).map_or(
        Axes {
            x: Radius(0),
            y: Radius(0),
        },
        |frame| frame.radius,
    )
}
fn reserve_shot(state: &mut State, shoot: bool) -> Option<ShotSlot> {
    if !shoot || !cannon_available(state) {
        return None;
    }
    state.count.0 = state.count.0.wrapping_add(1);
    state.cooldown = FrameWord(1);
    Some(first_zero_damage_slot(state).unwrap_or(ShotSlot::Slot4))
}
const fn cannon_available(state: &State) -> bool {
    state.count.0.wrapping_sub(SLOT_COUNT).cast_signed() < 0 && state.cooldown.0 & LOW_BYTE == 0
}
fn first_zero_damage_slot(state: &State) -> Option<ShotSlot> {
    state
        .slots
        .iter()
        .find(|(_, shot)| shot.body().is_none_or(|body| body.damage.value() == 0))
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
    pub requested: bool,
}
#[must_use]
pub fn edge_geometry(
    centre: Axes<u16>,
    radius: Axes<Radius>,
    speed: BeamSpeed,
    axis: Axis,
    screens: u16,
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
    let requested = span_minus_one < MAX_SPAN
        && leading
            .wrapping_shr(BYTE_BITS)
            .wrapping_sub(screens)
            .cast_signed()
            < 0;
    EdgeGeometry {
        leading,
        start,
        span_minus_one,
        requested,
    }
}
pub fn contact_edge(
    body: &ShotBody,
    slot: ShotSlot,
    axis: Axis,
    room: RoomScreens,
    world: &mut impl World,
) -> bool {
    let centre = Axes {
        x: body.position.x.integer(),
        y: body.position.y.integer(),
    };
    let (speed, screens) = match axis {
        Axis::Horizontal => (body.speed.x, room.0.x),
        Axis::Vertical => (body.speed.y, room.0.y),
    };
    let edge = edge_geometry(centre, body.radius, speed, axis, screens);
    if !edge.requested {
        return false;
    }
    let contact = Contact {
        slot,
        heading: body.heading,
        axis,
        centre,
        radius: body.radius,
        leading_boundary: edge.leading,
        perpendicular_start: edge.start,
        cell_count: edge.span_minus_one.wrapping_add(1),
    };
    let mut blocked = true;
    for cell in 0..contact.cell_count {
        let response = world.contact_cell(&contact, cell);
        blocked &= response == ContactResponse::Blocks;
    }
    blocked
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
fn motion_axis(
    shot: &mut ShotState,
    slot: ShotSlot,
    axis: Axis,
    content: &PowerBeam,
    room: RoomScreens,
    world: &mut impl World,
    events: &mut Vec<Event>,
) {
    let ShotState::Flying { body, .. } = shot else {
        return;
    };
    let aims = body.heading.axes();
    match axis {
        Axis::Horizontal if aims.x != 0 => body.position.x.move_by(body.speed.x),
        Axis::Vertical if aims.y != 0 => body.position.y.move_by(body.speed.y),
        Axis::Horizontal | Axis::Vertical => return,
    }
    if contact_edge(body, slot, axis, room, world) {
        burst(shot, slot, &content.impact_clip, events);
    }
}
pub fn muzzle_contact(
    shot: &mut ShotState,
    slot: ShotSlot,
    input: &UpdateInput,
    content: &PowerBeam,
    world: &mut impl World,
    events: &mut Vec<Event>,
) {
    if let ShotState::Flying { body, .. } = shot {
        body.speed = Axes {
            x: BeamSpeed(if body.heading == Heading::Left { -1 } else { 0 }),
            y: BeamSpeed(0),
        };
    }
    motion_axis(
        shot,
        slot,
        Axis::Horizontal,
        content,
        input.room,
        world,
        events,
    );
    motion_axis(
        shot,
        slot,
        Axis::Vertical,
        content,
        input.room,
        world,
        events,
    );
    if let ShotState::Flying { body, .. } = shot {
        body.position.x = FixedPosition::from_parts(body.position.x.integer(), PixelFraction(0));
        body.position.y = FixedPosition::from_parts(body.position.y.integer(), PixelFraction(0));
        body.speed = inherited_motion(body.heading, input.inheritance);
    }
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
pub fn within_lifetime_view(centre: Axes<u16>, camera: ScreenOrigin) -> bool {
    let x = centre.x.wrapping_sub(camera.0.x).cast_signed();
    let y = centre.y.wrapping_sub(camera.0.y).cast_signed();
    (VIEW_LOW..VIEW_HIGH).contains(&x) && (VIEW_LOW..VIEW_HIGH).contains(&y)
}
#[must_use]
pub fn inside_view(centre: Axes<u16>, camera: ScreenOrigin) -> bool {
    within_lifetime_view(centre, camera)
}
pub fn remove_shot(shot: &mut ShotState, count: &mut ShotCount) {
    let Some(body) = shot.body() else {
        return;
    };
    *shot = ShotState::Free {
        trail: body.trail,
        retained_fraction: Axes {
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
        update_spacing(
            &mut state.cooldown,
            self.input.mode,
            self.input.time_stopped,
        );
        let running = !self.input.time_stopped;
        match self.input.mode {
            UpdateMode::CannonAndShots if running => self.fire_and_move(state, fire),
            UpdateMode::CannonAndShots => {}
            UpdateMode::ShotsOnly => self.update_slots(state),
        }
        self.events
    }
    /// The time-running cannon-and-shots step after spacing: firing reads the cooldown spacing
    /// has already advanced, then every shot moves. The complete turn and the Discovery
    /// continuation both run it.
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
        let State {
            cooldown,
            count,
            slots,
            exhaust,
        } = state;
        let shot = &mut slots[slot];
        let Some(clips) = shot.body().and_then(|body| self.clips(body.kind)) else {
            return;
        };
        if matches!(shot, ShotState::Flying { consumed: true, .. }) {
            remove_shot(shot, count);
            return;
        }
        if let ShotState::Flying { body, .. } = shot {
            match body.kind {
                ShotKind::Beam => self.fly_beam(shot, slot),
                ShotKind::Missile(_) => self.fly_missile(shot, slot, cooldown, exhaust),
            }
            if remove_outside_lifetime_view(shot, count, self.input.camera) {
                return;
            }
        }
        if shot.body_mut().is_some_and(|body| update_clip(body, clips)) {
            remove_shot(shot, count);
        }
    }
    fn fly_beam(&mut self, shot: &mut ShotState, slot: ShotSlot) {
        let Self {
            input,
            beam,
            rules,
            world,
            events,
            ..
        } = self;
        if let ShotState::Flying { body, .. } = shot {
            update_trail(body, slot, *rules, events);
            accelerate(body, *rules);
        }
        for axis in [Axis::Horizontal, Axis::Vertical] {
            motion_axis(shot, slot, axis, beam, input.room, *world, events);
        }
    }
    fn fly_missile(
        &mut self,
        shot: &mut ShotState,
        slot: ShotSlot,
        cooldown: &mut FrameWord,
        exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    ) {
        let (ShotState::Flying { body, .. }, Some(missile)) = (&mut *shot, self.missile) else {
            return;
        };
        missile_exhaust(body, slot, exhaust, missile, &mut self.events);
        missile_travel(body, self.input.inheritance);
        let centre = body.centre();
        if width_admits_contact(centre.x, self.input.room.0.x)
            && self.world.contact_point(slot, centre) == ContactResponse::Blocks
        {
            missile_burst(shot, cooldown, &missile.impact_clip);
        }
    }
    fn launch_beam(&mut self, state: &mut State) {
        let Self {
            input,
            beam,
            world,
            events,
            ..
        } = self;
        let Some(slot) = prepare_shot(state, &input.cannon, beam, events) else {
            return;
        };
        muzzle_contact(&mut state.slots[slot], slot, input, beam, *world, events);
        if matches!(state.slots[slot], ShotState::Impact { .. }) {
            remove_outside_lifetime_view(&mut state.slots[slot], &mut state.count, input.camera);
        }
    }
    fn release_missile(
        &mut self,
        state: &mut State,
        supply: MissileSupply,
        missile: &MissileContent,
    ) {
        let cannon = &self.input.cannon;
        let fresh = cannon.new_press || cannon.previous_new_press;
        if !(supply.eligible && supply.selected && fresh && cannon_available(state)) {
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
            consumed: false,
        };
        state.count.0 = state.count.0.wrapping_add(1);
        state.cooldown = FrameWord(MISSILE_SPACING);
        self.events.push(Event::MissileDebit);
        self.events
            .push(Event::Protection(FrameWord(MISSILE_PROTECTION)));
        if cannon.pending_aim.is_some() {
            self.events.push(Event::PendingAimConsumed);
        }
        if supply.ammo == 1 || supply.cancel_after_shot {
            self.events.push(Event::ClearSelection);
        }
    }
}
fn missile_body(heading: Heading, origin: SamusCentre, missile: &MissileContent) -> ShotBody {
    ShotBody {
        kind: ShotKind::Missile(MissileLaunch::Pending),
        position: Axes {
            x: FixedPosition::from_parts(origin.0.x, PixelFraction(0)),
            y: FixedPosition::from_parts(origin.0.y, PixelFraction(0)),
        },
        heading,
        speed: Axes {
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
pub fn missile_exhaust(
    body: &mut ShotBody,
    slot: ShotSlot,
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    missile: &MissileContent,
    events: &mut Vec<Event>,
) {
    body.trail.0 = body.trail.0.wrapping_sub(1);
    if body.trail.0 != 0 {
        return;
    }
    body.trail = FrameWord(EXHAUST_INTERVAL);
    let centre = body.centre();
    events.push(Event::PuffRequest {
        slot,
        centre,
        appearance: body.trail_appearance.clone(),
    });
    if let Some(appearance) = &body.trail_appearance {
        place_puff(exhaust, centre, appearance, missile);
    }
}
fn place_puff(
    exhaust: &mut [ExhaustSlot; EXHAUST_POSITIONS],
    centre: Axes<u16>,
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
        position: Axes {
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
    let outside = shot.body().is_some_and(|body| {
        !within_lifetime_view(
            Axes {
                x: body.position.x.integer(),
                y: body.position.y.integer(),
            },
            camera,
        )
    });
    if outside {
        remove_shot(shot, count);
    }
    outside
}
#[must_use]
pub fn update(
    state: &mut State,
    input: &UpdateInput,
    beam: &PowerBeam,
    rules: Rules,
    world: &mut impl World,
) -> Vec<Event> {
    let pass = UpdatePass {
        input,
        beam,
        missile: None,
        rules,
        world,
        events: Vec::new(),
    };
    pass.run(state, UpdatePass::launch_beam)
}
#[must_use]
pub fn update_intro_fight(
    state: &mut State,
    input: &UpdateInput,
    supply: MissileSupply,
    content: &WeaponContent,
    rules: Rules,
    world: &mut impl World,
) -> IntroFightUpdate {
    let pass = intro_fight_pass(input, content, rules, world);
    let events = pass.run(state, |pass, state| {
        pass.release_missile(state, supply, &content.missile);
    });
    IntroFightUpdate {
        events,
        candidates: missile_candidates(state),
    }
}
const fn intro_fight_pass<'a, W: World>(
    input: &'a UpdateInput,
    content: &'a WeaponContent,
    rules: Rules,
    world: &'a mut W,
) -> UpdatePass<'a, W> {
    UpdatePass {
        input,
        beam: &content.beam,
        missile: Some(&content.missile),
        rules,
        world,
        events: Vec::new(),
    }
}
/// The Discovery release's cinematic weapons turn (`ShotSpacing`), spaced and waiting for the
/// HUD's item controls.
///
/// It is the caller's schedule, not part of [`State`]. Only [`space_discovery_release`] makes
/// one and [`SpacedWeaponsTurn::continue_release`] spends it, so the turn advances the
/// cooldown once.
#[derive(Debug)]
#[must_use = "the Discovery release continues its weapons turn with this"]
pub struct SpacedWeaponsTurn {
    spaced: (),
}
/// Start the Discovery release's weapons turn, with time running and cannon and shots active:
/// advance the cooldown (`ShotSpacing`) before the HUD runs its item controls.
pub fn space_discovery_release(state: &mut State) -> SpacedWeaponsTurn {
    update_spacing(&mut state.cooldown, UpdateMode::CannonAndShots, false);
    SpacedWeaponsTurn { spaced: () }
}
impl SpacedWeaponsTurn {
    /// Finish the Discovery release's weapons turn after the HUD's item controls.
    ///
    /// `supply` is the selection those controls leave. Firing reads the cooldown already
    /// advanced, and firing and shot motion follow the same rules as [`update_intro_fight`]'s
    /// time-running cannon-and-shots turn. The turn's mode and time are fixed, so `input.mode`
    /// and `input.time_stopped` are not read.
    #[must_use]
    pub fn continue_release(
        self,
        state: &mut State,
        input: &UpdateInput,
        supply: MissileSupply,
        content: &WeaponContent,
        rules: Rules,
        world: &mut impl World,
    ) -> IntroFightUpdate {
        let Self { spaced: () } = self;
        let mut pass = intro_fight_pass(input, content, rules, world);
        pass.fire_and_move(state, |pass, state| {
            pass.release_missile(state, supply, &content.missile);
        });
        IntroFightUpdate {
            events: pass.events,
            candidates: missile_candidates(state),
        }
    }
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
    (screen.0.y < SCREEN_HEIGHT).then_some(PictureIntent {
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
    (screen.0.x < VISIBLE_SCREEN_END && screen.0.y < VISIBLE_SCREEN_END).then_some(ExhaustIntent {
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
const fn screen_centre(centre: Axes<u16>, view: ScreenOrigin) -> ScreenCentre {
    ScreenCentre(Axes {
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
        if let Some((intent, impact)) = picture_for(&state.slots[slot], slot, phase, view) {
            if impact {
                intents.impact.push(intent);
            } else {
                intents.flying.push(intent);
            }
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
