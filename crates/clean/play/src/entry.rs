use enum_map::Enum;
use rooms::doors::{DoorCell, RoomMusic};
use rooms::loader::{RoomArrival, RoomParts, VersionSetup};
use rooms::shaft_entry::door::{RoomSetup, start_room_setup};
use rooms::shaft_entry::state::RoomView;
use rooms::shaft_entry::view::{affine_off, after_door_setup, split_ended};
use tilemap::{PackedSlopes, Places, RoomContent, Screens};
use types::{Area, Pair, ScreenKind, Set, set_of};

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

const HUD_MAP_ROW_SHIFT: i32 = 1;
const BLOCKS_PER_SCREEN: u16 = 16;

#[must_use]
pub fn room_map(place: Pair<i32>, size: Pair<u8>) -> hud::Room {
    hud::Room {
        cell: Pair {
            x: place.x,
            y: place.y.saturating_add(HUD_MAP_ROW_SHIFT),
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
        kinds: [ScreenKind; tilemap::SCREEN_COUNT],
        mut view: RoomView,
    ) -> Self {
        let RoomParts {
            room,
            plan,
            geometry,
            door,
            arrival,
        } = parts;
        let mut let_go = set_of([
            Belonging::AnimatedTiles,
            Belonging::BlockPlaces,
            Belonging::ColourEffects,
            Belonging::Projectiles,
            Belonging::Shots,
        ]);
        if arrival.completion.is_none() {
            view = split_ended(view);
            let_go[Belonging::LineEffects] = true;
        }
        view = affine_off(view);
        let mut blocks = tilemap::State {
            cells: geometry.cells.clone(),
            places: Places::default(),
            screens: Screens {
                size: geometry.size,
                kinds,
            },
        };
        blocks.start_screens(geometry.size, &plan.screens);
        blocks.lay_placements(&plan.placements);
        if let Some(rule) = door {
            view = after_door_setup(view, rule);
        }
        let setup = match plan.setup {
            VersionSetup::Nothing => None,
            VersionSetup::Shaft { version, door_top } => {
                start_room_setup(version, door_top, &mut blocks.cells)
            }
        };
        Self {
            cap_behind_her: arrival
                .completion
                .as_ref()
                .map(|completed| completed.doorway),
            arrival,
            blocks,
            content: plan.blocks.clone(),
            slopes: plan.slopes.clone(),
            door_cells: geometry.door_cells.clone(),
            music: plan.music.clone(),
            view,
            camera: geometry.camera.clone(),
            map: room_map(room.map_place, room.size),
            area: room.area,
            let_go,
            setup,
        }
    }
}
