//! The room registry: our id and name for each room (docs/architecture/assets.md §1 point 1).
//!
//! The ids are ours: the importer (`import::world`) maps the original's places to them, and the
//! registry holds no ROM bytes. They are dense (D15): a room's id is its place in [`ROOMS`]. The
//! registry may name rooms the engine doesn't load yet, such as the rooms a loaded room's doors
//! lead to; a world holds the rooms it was imported with. The names are sm-json-data's, as labels for reading only.

use crate::assets::registry::define_registry;
use crate::id::RoomId;

define_registry! {
    /// Stable room names in key order.
    ROOMS: RoomId {
        /// The Morph Ball Room, in Brinstar.
        MORPH_BALL_ROOM = 0 => "Morph Ball Room",
        /// Ceres's first room, where the elevator comes down.
        CERES_ELEVATOR_ROOM = 1 => "Ceres Elevator Room",
        /// Ceres's second room.
        FALLING_TILE_ROOM = 2 => "Falling Tile Room",
        /// Ceres's third room.
        MAGNET_STAIRS_ROOM = 3 => "Magnet Stairs Room",
        /// Ceres's fourth room.
        DEAD_SCIENTIST_ROOM = 4 => "Dead Scientist Room",
        /// Ceres's fifth room.
        ESCAPE_ROOM_58 = 5 => "58 Escape Room",
        /// Ceres's last room, where Ridley holds the baby.
        CERES_RIDLEY_ROOM = 6 => "Ceres Ridley's Room",
        /// A Brinstar room a door of the Morph Ball Room leads to.
        GREEN_HILL_ZONE = 7 => "Green Hill Zone",
        /// The other Brinstar room a door of the Morph Ball Room leads to.
        CONSTRUCTION_ZONE = 8 => "Construction Zone",
        /// The Crateria room a door of the Morph Ball Room leads to.
        BLUE_BRINSTAR_ELEVATOR_ROOM = 9 => "Blue Brinstar Elevator Room",
    }
}

/// The name of room `id`, if it is registered.
#[must_use]
pub fn name(id: RoomId) -> Option<&'static str> {
    ROOMS.name(id.0)
}
