use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    language: String,
    moonwalk: bool,
    weapon_reset: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Amount {
    held: u16,
    capacity: u16,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Controls {
    shoot: String,
    jump: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Directions {
    left: String,
    right: String,
    down: String,
    up: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Ammunition {
    missiles: u16,
    super_missiles: u16,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    settings: Settings,
    energy: Amount,
    reserves: Amount,
    owned: String,
    equipped: String,
    controls: Controls,
    directions: Directions,
    ammunition: Ammunition,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    restart: String,
    profile: String,
    progress: String,
    maps: String,
    retained: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Entry {
    Light {
        light: String,
        level: u8,
    },
    Options {
        settings: Settings,
        retained_file: String,
    },
    Intro {
        settings: Settings,
        profile: Profile,
    },
    Flight {
        finished_frames: u32,
        random: u16,
    },
    Room {
        loaded_room: String,
    },
    Blackout {
        timer_hundredths: u16,
        health: u16,
        sprites: String,
    },
    Departure {
        finished_frames: u32,
        health: u16,
        subtitles: String,
        palette: String,
        sprites: String,
        effects: Option<String>,
        destination: String,
    },
    Load {
        destination: String,
        entry_door: String,
    },
    File {
        settings: Settings,
        snapshot: Snapshot,
    },
}
