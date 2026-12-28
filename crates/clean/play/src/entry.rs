use enum_map::Enum;
use rooms::doors::{DoorCell, RoomMusic};
use rooms::loader::{RoomArrival, RoomParts, VersionSetup};
use rooms::shaft_entry::door::{RoomSetup, start_room_setup};
use rooms::shaft_entry::state::RoomView;
use rooms::shaft_entry::view::{affine_off, after_door_setup, split_ended};
use tilemap::{PackedSlopes, RoomCells, RoomContent, Screens};
use types::{Area, Pair, Set, set_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, types::serde::Deserialize)]
#[serde(crate = "types::serde")]
pub enum Belonging {
    AnimatedTiles,
    BlockPlaces,
    ColourEffects,
    LineEffects,
    Projectiles,
    Shots,
}

const MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;

#[must_use]
pub fn room_map(place: Pair<i32>, size: Pair<u8>) -> hud::Room {
    hud::Room {
        cell: Pair {
            x: place.x,
            y: place.y.saturating_add(MAP_ROW_SHIFT),
        },
        blocks: Pair {
            x: u16::from(size.x).saturating_mul(BLOCKS_PER_SCREEN),
            y: u16::from(size.y).saturating_mul(BLOCKS_PER_SCREEN),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomEntry {
    pub arrival: RoomArrival,
    pub blocks: tilemap::State,
    pub content: RoomContent,
    pub slopes: PackedSlopes,
    pub door_cells: Vec<DoorCell>,
    pub music: RoomMusic,
    pub view: RoomView,
    pub camera: camera::Room,
    pub map: hud::Room,
    pub area: Area,
    pub let_go: Set<Belonging>,
    pub setup: Option<RoomSetup>,
    pub cap_behind_her: Option<types::DoorwayId>,
}

impl RoomEntry {
    #[must_use]
    pub fn build(
        parts: RoomParts<'_>,
        preceding_screens: Option<&Screens>,
        initial_view: RoomView,
    ) -> Self {
        let RoomParts {
            room,
            plan,
            geometry,
            door,
            arrival,
        } = parts;
        let mut let_go = released_on_entry();
        let split_view = entry_split_view(initial_view, &arrival, &mut let_go);
        let affine_view = affine_off(split_view);
        let mut blocks = geometry.start_blocks(preceding_screens);
        let view = match door {
            Some(rule) => after_door_setup(affine_view, rule),
            None => affine_view,
        };
        let setup = version_setup(plan.setup, &mut blocks.cells);
        Self {
            cap_behind_her: arrival
                .completion
                .as_ref()
                .map(|completed| completed.doorway),
            arrival,
            blocks,
            content: plan.blocks.clone(),
            slopes: plan.slopes.clone(),
            door_cells: geometry.door_cells().to_vec(),
            music: plan.music.clone(),
            view,
            camera: geometry.camera().clone(),
            map: room_map(room.map_place, room.size),
            area: room.area,
            let_go,
            setup,
        }
    }
}

fn released_on_entry() -> Set<Belonging> {
    set_of([
        Belonging::AnimatedTiles,
        Belonging::BlockPlaces,
        Belonging::ColourEffects,
        Belonging::Projectiles,
        Belonging::Shots,
    ])
}

fn entry_split_view(
    initial_view: RoomView,
    arrival: &RoomArrival,
    let_go: &mut Set<Belonging>,
) -> RoomView {
    match arrival.completion {
        Some(_) => initial_view,
        None => {
            let ended = split_ended(initial_view);
            let_go.insert(Belonging::LineEffects);
            ended
        }
    }
}

fn version_setup(setup: VersionSetup, cells: &mut RoomCells) -> Option<RoomSetup> {
    match setup {
        VersionSetup::Nothing => None,
        VersionSetup::Shaft { version, door_top } => start_room_setup(version, door_top, cells),
    }
}
