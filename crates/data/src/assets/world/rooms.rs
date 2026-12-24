use crate::assets::registry::define_registry;
use rooms::loader::RoomId;

define_registry! {
    ROOMS: RoomId {
        MORPH_BALL_ROOM = 0 => "Morph Ball Room",
        CERES_ELEVATOR_ROOM = 1 => "Ceres Elevator Room",
        FALLING_TILE_ROOM = 2 => "Falling Tile Room",
        MAGNET_STAIRS_ROOM = 3 => "Magnet Stairs Room",
        DEAD_SCIENTIST_ROOM = 4 => "Dead Scientist Room",
        ESCAPE_ROOM_58 = 5 => "58 Escape Room",
        CERES_RIDLEY_ROOM = 6 => "Ceres Ridley's Room",
        GREEN_HILL_ZONE = 7 => "Green Hill Zone",
        CONSTRUCTION_ZONE = 8 => "Construction Zone",
        BLUE_BRINSTAR_ELEVATOR_ROOM = 9 => "Blue Brinstar Elevator Room",
    }
}

pub const LOADED: [RoomId; 7] = [
    MORPH_BALL_ROOM,
    CERES_ELEVATOR_ROOM,
    FALLING_TILE_ROOM,
    MAGNET_STAIRS_ROOM,
    DEAD_SCIENTIST_ROOM,
    ESCAPE_ROOM_58,
    CERES_RIDLEY_ROOM,
];

#[must_use]
pub fn name(id: RoomId) -> Option<&'static str> {
    ROOMS.name_of(id)
}
