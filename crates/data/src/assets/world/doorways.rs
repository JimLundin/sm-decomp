//! The doorway registry: our id and name for each doorway a loaded room's door leads through
//! (docs/architecture/assets.md §1 point 1).
//!
//! A doorway is one way into a room: leaving a room through a door is arriving through the
//! door's doorway (D15). The ids are ours: the importer (`import::world`) maps the original's
//! places to them, and the registry holds no ROM bytes. They are dense (D15): a doorway's id is
//! its place in [`DOORWAYS`]. The names say which door of which room leads through it, as labels
//! for reading only.

use crate::assets::registry::define_registry;
use crate::id::DoorwayId;

define_registry! {
    /// Stable doorway names in key order.
    DOORWAYS: DoorwayId {
        /// The Morph Ball Room's door to Green Hill Zone.
        MORPH_BALL_TO_GREEN_HILL = 0 => "Morph Ball Room to Green Hill Zone",
        /// The Morph Ball Room's door to Construction Zone.
        MORPH_BALL_TO_CONSTRUCTION = 1 => "Morph Ball Room to Construction Zone",
        /// The Morph Ball Room's door to the Blue Brinstar Elevator Room.
        MORPH_BALL_TO_ELEVATOR = 2 => "Morph Ball Room to Blue Brinstar Elevator Room",
        /// Ceres Elevator Room's door to Falling Tile Room.
        ELEVATOR_TO_FALLING_TILE = 3 => "Ceres Elevator Room to Falling Tile Room",
        /// Falling Tile Room's door to Ceres Elevator Room.
        FALLING_TILE_TO_ELEVATOR = 4 => "Falling Tile Room to Ceres Elevator Room",
        /// Falling Tile Room's door to Magnet Stairs Room.
        FALLING_TILE_TO_MAGNET_STAIRS = 5 => "Falling Tile Room to Magnet Stairs Room",
        /// Magnet Stairs Room's door to Falling Tile Room.
        MAGNET_STAIRS_TO_FALLING_TILE = 6 => "Magnet Stairs Room to Falling Tile Room",
        /// Magnet Stairs Room's door to Dead Scientist Room.
        MAGNET_STAIRS_TO_DEAD_SCIENTIST = 7 => "Magnet Stairs Room to Dead Scientist Room",
        /// Dead Scientist Room's door to Magnet Stairs Room.
        DEAD_SCIENTIST_TO_MAGNET_STAIRS = 8 => "Dead Scientist Room to Magnet Stairs Room",
        /// Dead Scientist Room's door to 58 Escape Room.
        DEAD_SCIENTIST_TO_ESCAPE_58 = 9 => "Dead Scientist Room to 58 Escape Room",
        /// 58 Escape Room's door to Dead Scientist Room.
        ESCAPE_58_TO_DEAD_SCIENTIST = 10 => "58 Escape Room to Dead Scientist Room",
        /// 58 Escape Room's door to Ceres Ridley's Room.
        ESCAPE_58_TO_RIDLEY = 11 => "58 Escape Room to Ceres Ridley's Room",
        /// Ceres Ridley's Room's door to 58 Escape Room.
        RIDLEY_TO_ESCAPE_58 = 12 => "Ceres Ridley's Room to 58 Escape Room",
    }
}

/// The name of doorway `id`, if it is registered.
#[must_use]
pub fn name(id: DoorwayId) -> Option<&'static str> {
    DOORWAYS.name(id.0)
}
