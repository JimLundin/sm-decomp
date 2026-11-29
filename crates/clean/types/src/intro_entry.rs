//! Samus at the start of the intro (samus-intro-entry): the file the intro begins with, the
//! equipment the intro lends and takes back, whether she exists, and her creation.
//!
//! A caller carries the State from one frame to the next, saves and restores it at any cut, and
//! may set each part at any value the spec allows. Her motion, appearance, health and shot
//! slots are their owners' States, which each makes from her creation.

use core::num::Wrapping;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use crate::options::Settings;
use crate::save_files::{Ammunition, ControlBindings, SelectedWeapon, Supply};
use crate::{Facing, Pair, Position, Radius, ZERO};

/// Her supplies, in whole units: her energy capacity, and a count and a capacity of each
/// ammunition and of reserve energy. Her energy itself is held only while she waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplies {
    /// Her energy capacity, in whole energy.
    pub energy_capacity: u16,
    /// Missiles, super missiles and power bombs.
    pub ammunition: EnumMap<Ammunition, Supply>,
    /// Reserve energy and its capacity.
    pub reserves: Supply,
}

/// The file the intro begins with, as file select makes it and options hand it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroFile {
    /// Her whole energy.
    pub energy: u16,
    /// Her supplies, her energy capacity among them.
    pub supplies: Supplies,
    /// Her control map.
    pub controls: ControlBindings,
    /// The settings the player chose, moonwalk among them.
    pub settings: Settings,
}

/// Which control map an equipment change puts in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMapChoice {
    /// The intro's default control map: the change is the lend.
    Default,
    /// The player's own map: the change is the return.
    PlayersOwn,
}

/// The equipment change the intro sends as it begins (the lend) and as it ends (the return).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentChange {
    /// Her missile count and capacity, in whole missiles.
    pub missiles: Supply,
    /// The control map it puts in use.
    pub map: ControlMapChoice,
}

/// One of the domain's two inputs; each arrives at most once a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroInput {
    /// The file the intro begins with.
    File(IntroFile),
    /// The lend or the return.
    Change(EquipmentChange),
}

/// Whether Samus exists yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presence {
    /// Not yet created, holding the file's whole energy for her creation.
    Waiting {
        /// The file's whole energy.
        energy: u16,
    },
    /// Created by the lend. Her energy is samus-health's from then on.
    Created {
        /// The player's control map: the map in use when the first lend arrived, kept for the
        /// return.
        players_map: ControlBindings,
    },
}

/// The domain's complete State.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroEntryState {
    /// Her supplies.
    pub supplies: Supplies,
    /// Her settings.
    pub settings: Settings,
    /// The control map in use; the weapons read its Shoot button.
    pub controls: ControlBindings,
    /// Whether Samus exists, with the file's energy while she waits and the player's kept map
    /// once she does.
    pub samus: Presence,
}

/// Her creation, reported on the frame the lend creates her and on no other. Movement,
/// appearance, health and weapons each make their own State for her from it.
///
/// Her energy is the one field that differs from one creation to the next, so it is the one
/// the creation carries. Where she is made, the way she faces, her selected item and her cached
/// radii are the same at every creation: each is decided once below, and a reader reads it from
/// the creation (`Creation::CENTRE` and the rest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creation {
    /// Her whole energy, the file's.
    pub energy: u16,
}

impl Creation {
    /// Spec: `SamusEntersTheIntro`. Where she is made, her centre: (0, 0) px with zero
    /// fractions, at every creation.
    pub const CENTRE: Position = Pair { x: ZERO, y: ZERO };

    /// Spec: `SamusEntersTheIntro`. The way she faces as she is made: the screen, at every
    /// creation. She is only ever made standing still, so how she stands is the way she faces.
    pub const FACING: Facing = Facing::Screen;

    /// Spec: `SamusEntersTheIntro`. Her selected item as she is made: none, at every creation.
    pub const SELECTION: SelectedWeapon = SelectedWeapon::Nothing;

    /// Spec: `SamusEntersTheIntro`. Her cached body radii as she is made, half-width and
    /// half-height in whole pixels: both zero, at every creation.
    pub const RADIUS: Radius = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
}
