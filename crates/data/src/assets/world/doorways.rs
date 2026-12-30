use crate::assets::registry::{Names, Registered, Registry};
use types::DoorwayId;

pub mod morph_ball {
    use types::DoorwayId;

    pub const TO_GREEN_HILL: DoorwayId = DoorwayId(0);
    pub const TO_CONSTRUCTION: DoorwayId = DoorwayId(1);
    pub const TO_ELEVATOR: DoorwayId = DoorwayId(2);
}

pub mod elevator {
    use types::DoorwayId;

    pub const TO_FALLING_TILE: DoorwayId = DoorwayId(3);
}

pub mod falling_tile {
    use types::DoorwayId;

    pub const TO_ELEVATOR: DoorwayId = DoorwayId(4);
    pub const TO_MAGNET_STAIRS: DoorwayId = DoorwayId(5);
}

pub mod magnet_stairs {
    use types::DoorwayId;

    pub const TO_FALLING_TILE: DoorwayId = DoorwayId(6);
    pub const TO_DEAD_SCIENTIST: DoorwayId = DoorwayId(7);
}

pub mod dead_scientist {
    use types::DoorwayId;

    pub const TO_MAGNET_STAIRS: DoorwayId = DoorwayId(8);
    pub const TO_ESCAPE_58: DoorwayId = DoorwayId(9);
}

pub mod escape_58 {
    use types::DoorwayId;

    pub const TO_DEAD_SCIENTIST: DoorwayId = DoorwayId(10);
    pub const TO_RIDLEY: DoorwayId = DoorwayId(11);
}

pub mod ridley {
    use types::DoorwayId;

    pub const TO_ESCAPE_58: DoorwayId = DoorwayId(12);
}

pub const DOORWAYS: Registry<DoorwayId> = {
    let registry = Registry::new(&[
        Registered {
            key: morph_ball::TO_GREEN_HILL,
            name: "Morph Ball Room to Green Hill Zone",
        },
        Registered {
            key: morph_ball::TO_CONSTRUCTION,
            name: "Morph Ball Room to Construction Zone",
        },
        Registered {
            key: morph_ball::TO_ELEVATOR,
            name: "Morph Ball Room to Blue Brinstar Elevator Room",
        },
        Registered {
            key: elevator::TO_FALLING_TILE,
            name: "Ceres Elevator Room to Falling Tile Room",
        },
        Registered {
            key: falling_tile::TO_ELEVATOR,
            name: "Falling Tile Room to Ceres Elevator Room",
        },
        Registered {
            key: falling_tile::TO_MAGNET_STAIRS,
            name: "Falling Tile Room to Magnet Stairs Room",
        },
        Registered {
            key: magnet_stairs::TO_FALLING_TILE,
            name: "Magnet Stairs Room to Falling Tile Room",
        },
        Registered {
            key: magnet_stairs::TO_DEAD_SCIENTIST,
            name: "Magnet Stairs Room to Dead Scientist Room",
        },
        Registered {
            key: dead_scientist::TO_MAGNET_STAIRS,
            name: "Dead Scientist Room to Magnet Stairs Room",
        },
        Registered {
            key: dead_scientist::TO_ESCAPE_58,
            name: "Dead Scientist Room to 58 Escape Room",
        },
        Registered {
            key: escape_58::TO_DEAD_SCIENTIST,
            name: "58 Escape Room to Dead Scientist Room",
        },
        Registered {
            key: escape_58::TO_RIDLEY,
            name: "58 Escape Room to Ceres Ridley's Room",
        },
        Registered {
            key: ridley::TO_ESCAPE_58,
            name: "Ceres Ridley's Room to 58 Escape Room",
        },
    ]);
    assert!(
        matches!(registry.names(), Names::Unique),
        "duplicate registry name"
    );
    registry
};
