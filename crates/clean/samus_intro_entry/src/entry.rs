//! Spec: `SamusEntersTheIntro`. The file readies her supplies, controls and settings while the
//! opening still hides her, and the intro's lend creates her.

use core::num::Wrapping;

use types::intro_entry::{
    ControlMapChoice, Creation, EquipmentChange, IntroEntryState, IntroFile, Presence,
};
use types::save_files::SelectedWeapon;
use types::{Action, Aim, Body, Facing, Gun, Legs, Pair, Pose, Position, Radius, ZERO};

/// The pose she is created in: standing still, facing the screen.
const FACING_SCREEN: Pose = Pose {
    body: Body::Upright,
    action: Action::Still,
    facing: Facing::Screen,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

/// Where she is made: (0, 0) px, with zero fractions.
const ORIGIN: Position = Pair { x: ZERO, y: ZERO };

/// Her cached radii at her creation: zero.
const NO_RADIUS: Radius = Pair {
    x: Wrapping(0),
    y: Wrapping(0),
};

/// The file arrives: her supplies, control map and settings become the file's, and she waits
/// with the file's whole energy.
pub const fn readied_from(file: IntroFile) -> IntroEntryState {
    IntroEntryState {
        supplies: file.supplies,
        settings: file.settings,
        controls: file.controls,
        samus: Presence::Waiting {
            energy: file.energy,
        },
    }
}

/// A lend that finds her waiting creates her: the control map in use is kept as the player's,
/// and her creation is reported with the energy she waited with. This is the only way she is
/// created; any other change creates nothing.
pub const fn create_for(state: &mut IntroEntryState, change: EquipmentChange) -> Option<Creation> {
    let (ControlMapChoice::Default, Presence::Waiting { energy }) = (change.map, state.samus)
    else {
        return None;
    };
    state.samus = Presence::Created {
        players_map: state.controls,
    };
    Some(Creation {
        centre: ORIGIN,
        pose: FACING_SCREEN,
        energy,
        selection: SelectedWeapon::Nothing,
        radius: NO_RADIUS,
    })
}
