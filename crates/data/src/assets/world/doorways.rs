use crate::assets::registry::define_registry;
use crate::id::DoorwayId;

define_registry! {
    DOORWAYS: DoorwayId {
        MORPH_BALL_TO_GREEN_HILL = 0 => "Morph Ball Room to Green Hill Zone",
        MORPH_BALL_TO_CONSTRUCTION = 1 => "Morph Ball Room to Construction Zone",
        MORPH_BALL_TO_ELEVATOR = 2 => "Morph Ball Room to Blue Brinstar Elevator Room",
        ELEVATOR_TO_FALLING_TILE = 3 => "Ceres Elevator Room to Falling Tile Room",
        FALLING_TILE_TO_ELEVATOR = 4 => "Falling Tile Room to Ceres Elevator Room",
        FALLING_TILE_TO_MAGNET_STAIRS = 5 => "Falling Tile Room to Magnet Stairs Room",
        MAGNET_STAIRS_TO_FALLING_TILE = 6 => "Magnet Stairs Room to Falling Tile Room",
        MAGNET_STAIRS_TO_DEAD_SCIENTIST = 7 => "Magnet Stairs Room to Dead Scientist Room",
        DEAD_SCIENTIST_TO_MAGNET_STAIRS = 8 => "Dead Scientist Room to Magnet Stairs Room",
        DEAD_SCIENTIST_TO_ESCAPE_58 = 9 => "Dead Scientist Room to 58 Escape Room",
        ESCAPE_58_TO_DEAD_SCIENTIST = 10 => "58 Escape Room to Dead Scientist Room",
        ESCAPE_58_TO_RIDLEY = 11 => "58 Escape Room to Ceres Ridley's Room",
        RIDLEY_TO_ESCAPE_58 = 12 => "Ceres Ridley's Room to 58 Escape Room",
    }
}

#[must_use]
pub fn name(id: DoorwayId) -> Option<&'static str> {
    DOORWAYS.name(id.0)
}
