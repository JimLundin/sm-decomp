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
