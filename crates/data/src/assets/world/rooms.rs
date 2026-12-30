use crate::assets::registry::{Names, Registered, Registry};
use rooms::loader::RoomId;

pub const MORPH_BALL_ROOM: RoomId = RoomId(0);
pub const CERES_ELEVATOR_ROOM: RoomId = RoomId(1);
pub const FALLING_TILE_ROOM: RoomId = RoomId(2);
pub const MAGNET_STAIRS_ROOM: RoomId = RoomId(3);
pub const DEAD_SCIENTIST_ROOM: RoomId = RoomId(4);
pub const ESCAPE_ROOM_58: RoomId = RoomId(5);
pub const CERES_RIDLEY_ROOM: RoomId = RoomId(6);
pub const GREEN_HILL_ZONE: RoomId = RoomId(7);
pub const CONSTRUCTION_ZONE: RoomId = RoomId(8);
pub const BLUE_BRINSTAR_ELEVATOR: RoomId = RoomId(9);

pub const ROOMS: Registry<RoomId> = {
    let registry = Registry::new(&[
        Registered {
            key: MORPH_BALL_ROOM,
            name: "Morph Ball Room",
        },
        Registered {
            key: CERES_ELEVATOR_ROOM,
            name: "Ceres Elevator Room",
        },
        Registered {
            key: FALLING_TILE_ROOM,
            name: "Falling Tile Room",
        },
        Registered {
            key: MAGNET_STAIRS_ROOM,
            name: "Magnet Stairs Room",
        },
        Registered {
            key: DEAD_SCIENTIST_ROOM,
            name: "Dead Scientist Room",
        },
        Registered {
            key: ESCAPE_ROOM_58,
            name: "58 Escape Room",
        },
        Registered {
            key: CERES_RIDLEY_ROOM,
            name: "Ceres Ridley's Room",
        },
        Registered {
            key: GREEN_HILL_ZONE,
            name: "Green Hill Zone",
        },
        Registered {
            key: CONSTRUCTION_ZONE,
            name: "Construction Zone",
        },
        Registered {
            key: BLUE_BRINSTAR_ELEVATOR,
            name: "Blue Brinstar Elevator Room",
        },
    ]);
    assert!(
        matches!(registry.names(), Names::Unique),
        "duplicate registry name"
    );
    registry
};

pub const LOADED: [RoomId; 7] = [
    MORPH_BALL_ROOM,
    CERES_ELEVATOR_ROOM,
    FALLING_TILE_ROOM,
    MAGNET_STAIRS_ROOM,
    DEAD_SCIENTIST_ROOM,
    ESCAPE_ROOM_58,
    CERES_RIDLEY_ROOM,
];
