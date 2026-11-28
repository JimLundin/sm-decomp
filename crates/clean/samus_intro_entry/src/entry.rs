//! Spec: `SamusEntersTheIntro`. The file readies her supplies, controls and settings while the
//! opening still hides her, and the intro's lend creates her as a fresh actor.

use core::num::Wrapping;

use enum_map::EnumMap;
use types::intro_entry::{
    Appearance, ClipProgress, ControlMapChoice, DashMode, EnergyLoss, EquipmentChange, Footing,
    GetawayShove, Health, History, HorizontalSpeed, IntroEntryState, IntroFile, IntroSamus,
    JumpButton, LowEnergyWarning, Movement, MovementMemory, PadFollowing, PoseChoices, Presence,
    Push, SHOT_SLOTS, Seating, ShotSlot, SlotUse, Weapons,
};
use types::save_files::{ControlBindings, SelectedWeapon, Supply};
use types::{
    Action, Aim, Body, Bounces, Facing, Gun, Legs, Pair, Pose, Position, PushFrames, Radius, Side,
    VerticalSpeed, ZERO,
};

/// The pose she is created in: standing still on the ground, facing the screen.
const FACING_SCREEN: Pose = Pose {
    body: Body::Upright,
    action: Action::Still,
    facing: Facing::Screen,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

/// The point (0, 0) px, with zero fractions.
const ORIGIN: Position = Pair { x: ZERO, y: ZERO };

/// No radius: her cached radii start at zero.
const NO_RADIUS: Radius = Pair {
    x: Wrapping(0),
    y: Wrapping(0),
};

/// Spec: samus-appearance's initialization. Two eligible control frames left before the
/// cannon follows selection.
const CANNON_WAIT_AT_START: u16 = 2;

/// An empty shot slot with zero retained fractions.
const EMPTY_SLOT: ShotSlot = ShotSlot {
    shot: SlotUse::Empty,
    retained: Pair { x: 0, y: 0 },
};

/// The file arrives: her energy, supplies, control map and settings become the file's, and
/// Samus doesn't exist yet.
pub const fn readied_from(file: IntroFile) -> IntroEntryState {
    IntroEntryState {
        supplies: file.supplies,
        controls: file.controls,
        settings: file.settings,
        samus: Presence::Awaited(file.energy),
    }
}

/// A lend that finds her not yet created creates her, keeping the control map in use as the
/// player's. This is the only way she is created; once she exists nothing here changes her.
pub fn create_for(state: &mut IntroEntryState, change: EquipmentChange) {
    if let (ControlMapChoice::Default, Presence::Awaited(energy)) = (change.map, state.samus) {
        state.samus = Presence::Created(fresh(energy, state.controls));
    }
}

/// Her fresh actor: still on the ground at the origin, facing the screen, with nothing under
/// way, the file's energy and no item selected.
fn fresh(energy: Supply, players_controls: ControlBindings) -> IntroSamus {
    IntroSamus {
        movement: fresh_movement(),
        history: History {
            previous_centre: ORIGIN,
            prior_pose: FACING_SCREEN,
            older_pose: FACING_SCREEN,
            radius: NO_RADIUS,
        },
        appearance: Appearance {
            clip: ClipProgress {
                step: 0,
                hold_frames: 0,
            },
            cannon_wait: CANNON_WAIT_AT_START,
        },
        health: fresh_health(energy),
        weapons: Weapons {
            selection: SelectedWeapon::Nothing,
            slots: [EMPTY_SLOT; SHOT_SLOTS],
            shots_counted: 0,
            cooldown_frames: 0,
        },
        players_controls,
    }
}

/// Still at the origin, facing the screen: no speed, pointing right; she follows the pad and
/// remembers no push, shove or jump, only the pose she starts in.
fn fresh_movement() -> Movement {
    Movement {
        centre: ORIGIN,
        pose: FACING_SCREEN,
        horizontal_speed: HorizontalSpeed {
            size: ZERO,
            side: Side::Right,
        },
        dash: ZERO,
        vertical_speed: VerticalSpeed(ZERO),
        footing: Footing::Ground,
        bounces: Bounces::None,
        dash_mode: DashMode::Off,
        memory: MovementMemory {
            pad: PadFollowing::Follows,
            seating: Seating::Unseated,
            jump_held_frames: 0,
            push: Push {
                left: PushFrames::NONE,
                side: Side::Left,
            },
            getaway: GetawayShove::None,
            pose_choices: PoseChoices {
                latest: FACING_SCREEN,
                before: None,
            },
            travels: EnumMap::default(),
            last_jump_button: JumpButton::Up,
        },
    }
}

/// The file's whole energy with no fraction, the same energy before this frame, and no loss,
/// warning, protection or knockback.
const fn fresh_health(energy: Supply) -> Health {
    Health {
        energy,
        energy_fraction: 0,
        previous_energy: energy.current,
        pending_loss: EnergyLoss {
            whole: 0,
            fraction: 0,
        },
        warning: LowEnergyWarning::Silent,
        protection_frames: 0,
        knockback_frames: 0,
    }
}
