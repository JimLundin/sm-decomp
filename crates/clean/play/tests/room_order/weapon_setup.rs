use play::WeaponInput;
use projectiles::{
    BeamSpeed, ClipFrame, ClipId, Damage, FixedPosition, Inheritance, MovementDistance, Muzzle,
    MuzzleAim, MuzzleMotion, Offset, PictureId, PixelFraction, RoomScreens, SamusCentre,
    ScreenOrigin, ShootButton, ShootPress, ShotBody, ShotConsumption, ShotCooldown, ShotCount,
    ShotKind, ShotSlot, ShotState, TrailAppearanceId, WrappingTimer,
};
use serde::Deserialize;
use types::{Pair, weapons::FiringDirection};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ShotSetup {
    cooldown: ShotCooldown,
    count: ShotCount,
    slots: [SlotSetup; 5],
}

#[derive(Deserialize)]
#[serde(tag = "phase", deny_unknown_fields)]
enum SlotSetup {
    Flying {
        consumed: ShotConsumption,
        body: FlyingSetup,
    },
    Free {
        retained_fraction: [u16; 2],
        body: FreeSetup,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FreeSetup {
    trail: WrappingTimer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlyingSetup {
    heading: FiringDirection,
    position: [u32; 2],
    speed: [i16; 2],
    radius: [u8; 2],
    damage: Damage,
    trail: WrappingTimer,
    clip: ClipId,
    remaining: WrappingTimer,
    next: ClipFrame,
    picture: PictureId,
    appearance: TrailAppearanceId,
}

pub(super) fn axes<T>([x, y]: [T; 2]) -> Pair<T> {
    Pair { x, y }
}

impl FlyingSetup {
    fn body(&self) -> ShotBody {
        ShotBody {
            kind: ShotKind::Beam,
            position: axes(self.position.map(FixedPosition)),
            heading: self.heading,
            speed: axes(self.speed.map(BeamSpeed)),
            radius: axes(self.radius.map(projectiles::Radius)),
            damage: self.damage,
            trail: self.trail,
            clip: self.clip,
            next_frame: self.next,
            remaining_hold: self.remaining,
            picture: Some(self.picture),
            trail_appearance: Some(self.appearance),
        }
    }
}

impl SlotSetup {
    fn shot(&self) -> ShotState {
        match self {
            Self::Flying { consumed, body } => ShotState::Flying {
                consumed: *consumed,
                body: body.body(),
            },
            Self::Free {
                retained_fraction,
                body,
            } => ShotState::Free {
                trail: body.trail,
                retained_fraction: axes(retained_fraction.map(PixelFraction)),
            },
        }
    }
}

impl ShotSetup {
    pub(super) fn state(&self) -> projectiles::State {
        let mut state = projectiles::State::newly_created();
        state.restore_cooldown(self.cooldown);
        let [zero, one, two, three, four] = &self.slots;
        state.hold_shot(ShotSlot::Slot0, zero.shot(), self.count);
        state.hold_shot(ShotSlot::Slot1, one.shot(), self.count);
        state.hold_shot(ShotSlot::Slot2, two.shot(), self.count);
        state.hold_shot(ShotSlot::Slot3, three.shot(), self.count);
        state.hold_shot(ShotSlot::Slot4, four.shot(), self.count);
        state
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateSetup {
    camera: [u16; 2],
    room_screens: [u16; 2],
    cannon: CannonSetup,
    inheritance: InheritanceSetup,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InheritanceSetup {
    whole: Option<[u16; 4]>,
    fraction: Option<[u16; 4]>,
    camera_fraction: Option<u16>,
}

impl InheritanceSetup {
    fn input(&self) -> Inheritance {
        let [left, right, up, down] = self.whole.unwrap_or_default();
        let [left_fraction, right_fraction, up_fraction, down_fraction] =
            self.fraction.unwrap_or_default();
        let distance = |whole, fraction| MovementDistance {
            whole,
            fraction: PixelFraction(fraction),
        };
        Inheritance {
            left: distance(left, left_fraction),
            right: distance(right, right_fraction),
            up: distance(up, up_fraction),
            down: distance(down, down_fraction),
            camera_vertical_fraction: PixelFraction(self.camera_fraction.unwrap_or_default()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CannonSetup {
    shoot: ShootButton,
    new_press: ShootPress,
    aim: MuzzleAim,
    centre: [u16; 2],
    offset: [i64; 2],
    moving_offset: [i64; 2],
    lift: u64,
}

impl UpdateSetup {
    pub(super) fn input(&self) -> WeaponInput {
        let cannon = &self.cannon;
        let [still_x, still_y] = cannon.offset;
        let [moving_x, moving_y] = cannon.moving_offset;
        WeaponInput {
            camera: ScreenOrigin(axes(self.camera)),
            room: RoomScreens(axes(self.room_screens)),
            inheritance: self.inheritance.input(),
            shoot: cannon.shoot,
            new_press: cannon.new_press,
            previous_new_press: ShootPress::None,
            muzzle: Muzzle {
                aim: cannon.aim,
                stationary: enum_map::EnumMap::from_fn(|_| Offset {
                    x: still_x,
                    y: still_y,
                }),
                moving: enum_map::EnumMap::from_fn(|_| Offset {
                    x: moving_x,
                    y: moving_y,
                }),
                lift: cannon.lift,
            },
            previous_muzzle: MuzzleAim::Forbidden,
            muzzle_motion: MuzzleMotion::Stationary,
            centre: SamusCentre(axes(cannon.centre)),
        }
    }
}
