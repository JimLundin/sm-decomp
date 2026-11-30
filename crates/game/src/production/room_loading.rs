use super::connected::inputs::{CameraInputs, Screen};
use super::played::passage::{ActorFetch, Room};
use super::shaft_entry;
use super::world::MovementWorld;
use boss_ceres_ridley::{
    CeresDoor, CeresRidley, ColourSet, DoorColours, DoorKind, DoorPalette, GoalColours,
    RidleyPlacing, Stage, Vent, VentFacing,
};
use data::assets::actors::{self, Actors, SpriteRow};
use data::assets::art::{Colour, ROW_COLOURS};
use data::assets::world::{self, CeresDoorKind, CeresVentFacing, Door, ItemLighting, World};
use data::id::DoorwayId;
use data::level::slope::{Shape, Slopes};
use data::level::{BlockKind, ScrollArea};
use data::plm::PlmKind;
use data::room::Area;
use run_progress::{EnteredRoom, Progress, RoomStates, Version};
use types::{BossKind, Item, Pair, Px, RandomSequence, Side};
use world_doors::{COLOURS, DoorCell, Leads, Palette, RoomCall};

pub use data::assets::Rooms;

#[derive(Clone, Copy, Debug)]
pub struct Run<'a> {
    pub progress: &'a Progress,
    pub ceres: Stage,
}

#[must_use]
pub fn ridley_beaten(progress: &Progress) -> bool {
    progress.defeated[types::Area::Ceres][BossKind::MainBoss]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadFault {
    Room(DoorwayId),
    NotInWorld(data::id::RoomId),
    DoorNotListed(data::id::RoomId),
    Area(Area),
    Tileset,
    Beams,
    Species(data::id::SpeciesId),
    OtherActors,
    TurningShaftVent,
    UnplacedPart,
    Cell(data::blocks::Refused),
    Placement(world_blocks::Refused),

    Slope,
    Start,
    Geometry,
    ShaftSeed,
}

pub(super) const SPRITE_ROW: usize = 8;

pub fn load(
    call: Option<RoomCall>,
    through: DoorwayId,
    run: Run<'_>,
    rooms: &Rooms,
    palette: &mut Palette,
) -> Result<(), LoadFault> {
    let progress = run.progress;
    match call {
        Some(RoomCall::FetchContents) => {
            fetch_palette(through, run, rooms, palette, ActorFetch::Place)
        }
        Some(RoomCall::FetchTiles) => {
            let version = version(rooms, through, progress)?;
            tileset_colours(rooms, version.tileset, &mut palette.goal)?;
            Ok(())
        }
        None
        | Some(
            RoomCall::LeaveRoom
            | RoomCall::DrawTopRow
            | RoomCall::BuildRoom(_)
            | RoomCall::AnimateTiles
            | RoomCall::PlayMusic
            | RoomCall::ReadLiquid,
        ) => Ok(()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeresActors {
    pub ridley: Option<RidleyPlacing>,
    pub doors: Vec<CeresDoor>,
    pub vents: Vec<Vent>,
    pub slots: ActorSlots,
    pub mounted_vents: Vec<usize>,
    pub shaft_overlay: Option<Pair<Px>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActorSlots {
    pub vents: Vec<usize>,
    pub doors: Vec<usize>,
}

struct Placed {
    ridley: Option<RidleyPlacing>,
    doors: Vec<CeresDoor>,
    door_colours: Vec<DoorColours>,
    shaft_overlay: Option<Pair<Px>>,
}

fn placed(version: &world::Version, run: Run<'_>) -> Placed {
    let ridley = version
        .ceres_ridley
        .then(|| CeresRidley::place(ridley_beaten(run.progress)))
        .flatten();
    let mut placed = Placed {
        ridley,
        doors: Vec::new(),
        door_colours: Vec::new(),
        shaft_overlay: None,
    };
    let stage = ridley.map_or(run.ceres, |ridley| ridley.stage);
    for door in &version.ceres_doors {
        let (kind, facing) = match door.kind {
            CeresDoorKind::Door(facing) => (DoorKind::Door, facing),
            CeresDoorKind::GetawayWall(side) => (DoorKind::GetawayWall, side),
            CeresDoorKind::RidleyDoor => (DoorKind::RidleyDoor, Side::Right),
            CeresDoorKind::ShaftDoor => (DoorKind::ShaftDoor, Side::Left),
            CeresDoorKind::ShaftOverlay => {
                placed.shaft_overlay = Some(door.position);
                (DoorKind::Door, Side::Left)
            }
        };
        let placement = CeresDoor::place(kind, facing, door.position, stage);
        placed.door_colours.push(placement.colours);
        if door.kind != CeresDoorKind::ShaftOverlay {
            placed.doors.push(placement.door);
        }
    }
    placed
}

pub fn ceres_actors(
    through: DoorwayId,
    run: Run<'_>,
    rooms: &Rooms,
    random: &mut RandomSequence,
) -> Result<CeresActors, LoadFault> {
    let version = version(rooms, through, run.progress)?;
    actors_of(version, run, false, random)
}

pub fn ceres_shaft_actors(
    through: DoorwayId,
    run: Run<'_>,
    rooms: &Rooms,
    view: &shaft_entry::View,
    random: &mut RandomSequence,
) -> Result<CeresActors, LoadFault> {
    let version = version(rooms, through, run.progress)?;
    let mounts = run.ceres == Stage::Escape && view.affine();
    actors_of(version, run, mounts, random)
}

pub fn setup(
    rooms: &Rooms,
    through: DoorwayId,
    progress: &Progress,
) -> Result<shaft_entry::Setup, LoadFault> {
    Ok(shaft_entry::Setup {
        door: rooms
            .world
            .doorway(through)
            .ok_or(LoadFault::Room(through))?
            .rule,
        room: version(rooms, through, progress)?.setup,
        ridley_beaten: ridley_beaten(progress),
    })
}

fn actors_of(
    version: &world::Version,
    run: Run<'_>,
    mount_vents: bool,
    random: &mut RandomSequence,
) -> Result<CeresActors, LoadFault> {
    let placed = placed(version, run);
    let owned = |species| {
        species == actors::CERES_DOOR || (version.ceres_ridley && species == actors::CERES_RIDLEY)
    };
    if !version.enemies.iter().all(|loaded| owned(loaded.species)) {
        return Err(LoadFault::OtherActors);
    }
    let mut drawn = *random;
    let mut vents = Vec::with_capacity(version.ceres_vents.len());
    let mut mounted_vents = Vec::new();
    for vent in &version.ceres_vents {
        let (facing, mounted) = match vent.facing {
            CeresVentFacing::Up => (VentFacing::Up, false),
            CeresVentFacing::Left => (VentFacing::Left, false),
            CeresVentFacing::Down => (VentFacing::Down, false),
            CeresVentFacing::Right => (VentFacing::Right, false),
            CeresVentFacing::ShaftLeft => (VentFacing::Left, true),
            CeresVentFacing::ShaftRight => (VentFacing::Right, true),
        };
        if mounted {
            if !mount_vents || placed.shaft_overlay.is_none() {
                return Err(LoadFault::TurningShaftVent);
            }
            mounted_vents.push(vent.slot);
        }
        game_random::advance_random(&mut drawn);
        vents.push(Vent::place(facing, vent.position, drawn.number.0));
    }
    *random = drawn;
    Ok(CeresActors {
        vents,
        mounted_vents,
        slots: ActorSlots {
            vents: version.ceres_vents.iter().map(|vent| vent.slot).collect(),
            doors: version
                .ceres_doors
                .iter()
                .filter(|door| door.kind != CeresDoorKind::ShaftOverlay)
                .map(|door| door.slot)
                .collect(),
        },
        ridley: placed.ridley,
        doors: placed.doors,
        shaft_overlay: placed.shaft_overlay,
    })
}

pub fn room(
    through: DoorwayId,
    run: Run<'_>,
    rooms: &Rooms,
    before: &[types::ScreenKind; world_blocks::SCREEN_COUNT],
) -> Result<Room, LoadFault> {
    let room = entered(rooms, through)?;
    let (place, version) = version_of(room, Some(types::Entrance(through.0)), run.progress)?
        .ok_or(LoadFault::Room(through))?;
    built(room, Some(through), place, version, rooms, before)
}

fn built(
    room: &world::Room,
    entered_through: Option<DoorwayId>,
    version_place: usize,
    version: &world::Version,
    rooms: &Rooms,
    before: &[types::ScreenKind; world_blocks::SCREEN_COUNT],
) -> Result<Room, LoadFault> {
    let unplaced = |kind| matches!(kind, PlmKind::Item(..) | PlmKind::Unmodelled { .. });
    if version
        .plms
        .entries
        .iter()
        .any(|entry| unplaced(entry.kind))
    {
        return Err(LoadFault::UnplacedPart);
    }
    let width = room.size.blocks_across();
    let level = room.level(version_place).ok_or(LoadFault::Geometry)?;
    let cells = cells(
        &level,
        width,
        room.place.area,
        &rooms.reactions,
        &rooms.slopes,
    )?;
    let size = world_blocks::ScreensSize::new(room.size.width, room.size.height)
        .ok_or(LoadFault::Geometry)?;
    let at_start = screens_at_start(&version.scrolls, size)?;
    let mut blocks = world_blocks::State {
        cells,
        places: world_blocks::Places::default(),
        screens: world_blocks::Screens {
            size,
            kinds: *before,
        },
    };
    let placements = placements(&version.plms, size)?;
    blocks
        .start_room(&at_start, &placements)
        .map_err(LoadFault::Placement)?;
    let doors =
        room.doors
            .iter()
            .zip(0_u16..=u16::MAX)
            .map(|(door, key)| world_blocks::PlacedDoor {
                key: types::room_cell::DoorPlace(key),
                footprint: door
                    .footprint
                    .iter()
                    .filter(|placement| placement.version == version_place)
                    .map(|placement| placement.cell)
                    .collect(),
                exit: match door.exit {
                    Door::To(through) => {
                        world_blocks::DoorLeads::ToAnotherRoom(types::DoorwayId(through.0))
                    }
                    Door::Nowhere => world_blocks::DoorLeads::Nowhere,
                },
            });
    let content = content(doors);
    let level = blocks
        .cells
        .cells()
        .iter()
        .zip(level)
        .map(|(cell, source)| data::level::cell::block(cell, source.kind))
        .collect();
    let camera = CameraInputs {
        screens: blocks.screens.kinds.iter().copied().map(screen).collect(),
        size: [room.size.width, room.size.height].map(u16::from),
        heights: [room.scrollers.up, room.scrollers.down].map(u16::from),
    };
    Ok(Room {
        id: room.id,
        area: room.place.area,
        entered_through,
        tileset: Some(version.tileset),
        entry: shaft_entry::State {
            width,
            cells: level,
            ..shaft_entry::State::default()
        },
        geometry: MovementWorld::new(blocks.cells, content, Vec::new())
            .map_err(|_| LoadFault::Geometry)?,
        places: blocks.places,
        screens: blocks.screens,
        camera,
    })
}

const fn screen(kind: types::ScreenKind) -> Screen {
    match kind {
        types::ScreenKind::Closed => Screen::Closed,
        types::ScreenKind::Short => Screen::Short,
        types::ScreenKind::Open => Screen::Open,
    }
}

fn screens_at_start(
    scrolls: &[ScrollArea],
    size: world_blocks::ScreensSize,
) -> Result<world_blocks::ScreensAtStart, LoadFault> {
    let kinds = scrolls.iter().map(|area| area.screen());
    Ok(if scrolls.len() == data::level::SCROLL_TABLE_BYTES {
        world_blocks::ScreensAtStart::Table {
            size,
            kinds: kinds
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| LoadFault::Geometry)?,
        }
    } else {
        world_blocks::ScreensAtStart::Preset {
            size,
            own: kinds.collect(),
        }
    })
}

fn placements(
    plms: &data::plm::PlmPopulation,
    size: world_blocks::ScreensSize,
) -> Result<Vec<world_blocks::Placement>, LoadFault> {
    let across = size.across();
    plms.entries
        .iter()
        .map(|entry| {
            let cell = types::Cell {
                x: u16::from(entry.x),
                y: u16::from(entry.y),
            };
            Ok(match entry.kind {
                PlmKind::Scroll(id) => world_blocks::Placement::Scroll {
                    cell,
                    changes: plms
                        .changes(id)
                        .ok_or(LoadFault::Geometry)?
                        .iter()
                        .map(|change| world_blocks::ScreenChange {
                            screen: types::Pair {
                                x: u16::from(change.screen.checked_rem(across).unwrap_or(0)),
                                y: u16::from(change.screen.checked_div(across).unwrap_or(0)),
                            },
                            becomes: change.area.screen(),
                        })
                        .collect(),
                },
                PlmKind::Extension(extension) => {
                    let kind = BlockKind::from(extension);
                    let (
                        types::room_cell::CellKind::StandIn(way),
                        Some(types::room_cell::Mark::Reach(reach)),
                    ) = (
                        data::level::cell::cell_kind(kind),
                        data::level::cell::layout_mark(kind),
                    )
                    else {
                        return Err(LoadFault::Geometry);
                    };
                    world_blocks::Placement::StandIn { cell, way, reach }
                }
                PlmKind::Item(..) | PlmKind::Unmodelled { .. } => {
                    return Err(LoadFault::UnplacedPart);
                }
            })
        })
        .collect()
}

pub fn cells(
    level: &[data::level::Block],
    width: u16,
    area: Area,
    reactions: &data::blocks::Reactions,
    slopes: &Slopes,
) -> Result<world_blocks::RoomCells, LoadFault> {
    let slopes = slope_shapes(slopes)?;
    let cells = level
        .iter()
        .map(|block| {
            reactions
                .room_cell(*block, area, resolved_slope(block.kind, &slopes)?)
                .map_err(LoadFault::Cell)
        })
        .collect::<Result<Vec<_>, _>>()?;
    world_blocks::RoomCells::new(u8::try_from(width).map_err(|_| LoadFault::Geometry)?, cells)
        .ok_or(LoadFault::Geometry)
}

pub fn content(
    doors: impl IntoIterator<Item = world_blocks::PlacedDoor>,
) -> world_blocks::RoomContent {
    world_blocks::RoomContent {
        reactions: std::collections::BTreeMap::new(),
        doors: doors.into_iter().collect(),
    }
}

pub(super) fn slope_shapes(slopes: &Slopes) -> Result<world_blocks::SlopeShapes, LoadFault> {
    let shapes = slopes.shapes().enumerate().map(|(number, shape)| {
        let number = u16::try_from(number).map_err(|_| LoadFault::Slope)?;
        let resolved = match shape {
            Shape::Square(square) => world_blocks::SlopeShape::Square(
                [false, true]
                    .map(|bottom| [false, true].map(|right| square.solid_at(right, bottom))),
            ),
            Shape::Surface(surface) => world_blocks::SlopeShape::Surface {
                depths: surface
                    .tops
                    .map(world_blocks::SurfaceDepth::new)
                    .map(|depth| depth.ok_or(LoadFault::Slope))
                    .into_iter()
                    .collect::<Result<Vec<_>, _>>()?
                    .try_into()
                    .map_err(|_| LoadFault::Slope)?,
                factor: types::SlopeFactor(surface.factor),
            },
        };
        Ok((types::room_cell::ShapeNumber(number), resolved))
    });
    Ok(world_blocks::SlopeShapes(shapes.collect::<Result<_, _>>()?))
}

pub(super) fn resolved_slope(
    kind: BlockKind,
    slopes: &world_blocks::SlopeShapes,
) -> Result<Option<types::room_cell::SlopeMark>, LoadFault> {
    let BlockKind::Slope(mark) = kind else {
        return Ok(None);
    };
    slopes
        .resolve(
            types::room_cell::ShapeNumber(mark.shape),
            mark.flip(),
            mark.bit5,
        )
        .map(Some)
        .map_err(|_| LoadFault::Slope)
}

fn cell(index: u16, width: u16) -> types::Cell {
    types::Cell {
        x: index.checked_rem(width).unwrap_or(index),
        y: index.checked_div(width).unwrap_or(0),
    }
}

pub fn door_cells(
    world: &World,
    here: data::id::RoomId,
    geometry: &MovementWorld,
) -> Result<Vec<DoorCell>, LoadFault> {
    use world_blocks::DoorContact;

    world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    let grid = geometry.cells();
    let width = u16::from(grid.width());
    let mut cells = Vec::new();
    for at in (0_u16..).take(grid.cells().len()) {
        let at = cell(at, width);
        let leads = match grid
            .door_contact(geometry.content(), at)
            .map_err(|_| LoadFault::DoorNotListed(here))?
        {
            DoorContact::Passage { exit, .. } => Leads::Doorway {
                doorway: exit,
                items_dark: items_dark(world, entered_room(world, DoorwayId(exit.0))?)?,
            },
            DoorContact::NoPassage(_) => Leads::Nowhere,
            DoorContact::NotDoor => continue,
        };
        cells.push(DoorCell { cell: at, leads });
    }
    Ok(cells)
}

pub fn items_dark(world: &World, here: data::id::RoomId) -> Result<bool, LoadFault> {
    let room = world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    Ok(room.item_lighting == ItemLighting::Dark)
}

fn entered_room(world: &World, through: DoorwayId) -> Result<data::id::RoomId, LoadFault> {
    world
        .doorway(through)
        .map(|doorway| doorway.room)
        .ok_or(LoadFault::Room(through))
}

pub fn area_entered(world: &World, through: DoorwayId) -> Result<Area, LoadFault> {
    let room = entered_room(world, through)?;
    Ok(world.room(room).ok_or(LoadFault::Room(through))?.place.area)
}

pub fn arrival(world: &World, through: DoorwayId) -> Result<world_doors::Arrival, LoadFault> {
    let doorway = world.doorway(through).ok_or(LoadFault::Room(through))?;
    Ok(world_doors::Arrival {
        way: doorway.arrival.way,
        view: types::Pair {
            x: doorway.arrival.view.x.pixels(),
            y: doorway.arrival.view.y.pixels(),
        },
        speed: doorway.arrival.speed,
        spawn: doorway.arrival.spawn,
    })
}

#[must_use]
pub fn map_room(room: &world::Room) -> interface_hud::Room {
    interface_hud::Room {
        cell: types::Pair {
            x: i32::from(room.place.x),
            y: i32::from(room.place.y).saturating_add(1),
        },
        blocks: types::Pair {
            x: room.size.blocks_across(),
            y: u16::from(room.size.height).wrapping_mul(16),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub room: Room,
    pub actors: CeresActors,
    pub goal: [types::Colour; COLOURS],
    pub enemy_tiles: Vec<actors::EnemyTilePatch>,
    pub map: (interface_hud::Room, Area),
}

pub fn start(
    room: data::id::RoomId,
    run: Run<'_>,
    rooms: &Rooms,
    goal: &[types::Colour; COLOURS],
    before: &[types::ScreenKind; world_blocks::SCREEN_COUNT],
    random: &mut RandomSequence,
) -> Result<Started, LoadFault> {
    let room = rooms.world.room(room).ok_or(LoadFault::Start)?;
    let (place, version) = version_of(room, None, run.progress)?.ok_or(LoadFault::Start)?;
    let mut palette = Palette {
        screen: *goal,
        goal: *goal,
    };
    tileset_colours(rooms, version.tileset, &mut palette.goal)?;
    contents(version, run, rooms, &mut palette, ActorFetch::Place)?;
    Ok(Started {
        room: built(room, None, place, version, rooms, before)?,
        actors: actors_of(version, run, false, random)?,
        goal: palette.goal,
        enemy_tiles: version.starting_enemy_tiles.clone(),
        map: (map_room(room), room.place.area),
    })
}

fn tileset_colours(
    rooms: &Rooms,
    id: data::id::TilesetId,
    goal: &mut [Colour; COLOURS],
) -> Result<(), LoadFault> {
    let tileset = rooms.tilesets.get(id).ok_or(LoadFault::Tileset)?;
    let colours = tileset.palettes.rows().flat_map(|row| row.0);
    for (slot, colour) in goal.iter_mut().zip(colours) {
        *slot = colour;
    }
    Ok(())
}

pub(crate) fn suit_row(
    colours: &mut [types::Colour; COLOURS],
) -> Option<&mut [types::Colour; ROW_COLOURS]> {
    colours
        .as_chunks_mut::<ROW_COLOURS>()
        .0
        .iter_mut()
        .skip(SPRITE_ROW)
        .nth(usize::from(SpriteRow::SUIT.get()))
}

fn entered(rooms: &Rooms, through: DoorwayId) -> Result<&world::Room, LoadFault> {
    rooms
        .world
        .doorway(through)
        .and_then(|doorway| rooms.world.room(doorway.room))
        .ok_or(LoadFault::Room(through))
}

pub(super) fn fetch_palette(
    through: DoorwayId,
    run: Run<'_>,
    rooms: &Rooms,
    palette: &mut Palette,
    fetched: ActorFetch,
) -> Result<(), LoadFault> {
    contents(
        version(rooms, through, run.progress)?,
        run,
        rooms,
        palette,
        fetched,
    )
}

fn contents(
    version: &world::Version,
    run: Run<'_>,
    rooms: &Rooms,
    palette: &mut Palette,
    fetched: ActorFetch,
) -> Result<(), LoadFault> {
    let inventory = &run.progress.inventory;
    let mut screen = palette.screen;
    let mut goal = palette.goal;
    let beam = rooms
        .samus
        .beam(inventory.beams_switched_on)
        .ok_or(LoadFault::Beams)?;
    set(&mut screen, SpriteRow::BEAM, 0, &beam.0);
    set(&mut goal, SpriteRow::BEAM, 0, &beam.0);
    set(&mut goal, SpriteRow::FLASH, 0, &rooms.actors.flash.0);
    set(&mut goal, SpriteRow::COMMON, 0, &rooms.actors.common.0);
    if !matches!(fetched, ActorFetch::Clearing(_)) {
        for loaded in &version.enemies {
            let own = rooms
                .actors
                .species(loaded.species)
                .and_then(|species| species.palette)
                .ok_or(LoadFault::Species(loaded.species))?;
            set(&mut goal, loaded.row, 0, &own.0);
        }
    }
    if fetched == ActorFetch::Place {
        let placed = placed(version, run);
        if let Some(ridley) = placed.ridley {
            room_colours(ridley, &rooms.actors.ceres_ridley, &mut goal);
        }
        for colours in placed.door_colours {
            door_goal(colours, &rooms.actors, &mut goal);
        }
        set(&mut goal, SpriteRow::SUIT, 0, &suit(rooms, inventory).0);
    }
    palette.screen = screen;
    palette.goal = goal;
    Ok(())
}

#[must_use]
pub fn suit<'a>(
    rooms: &'a Rooms,
    inventory: &run_progress::Inventory,
) -> &'a data::assets::art::RowColours {
    let suits = &rooms.samus.suits;
    let on = &inventory.items_switched_on;
    if on[Item::GravitySuit] {
        &suits.gravity
    } else if on[Item::VariaSuit] {
        &suits.varia
    } else {
        &suits.power
    }
}

fn room_colours(
    ridley: RidleyPlacing,
    content: &actors::CeresRidleyColours,
    goal: &mut [types::Colour; COLOURS],
) {
    const BLACK: [Colour; ROW_COLOURS] = [Colour::BLACK; ROW_COLOURS];
    let colours = ridley.colours;
    for (palette, row, own) in [
        (colours.baby, SpriteRow::BABY, &content.baby.0),
        (colours.door, SpriteRow::RIDLEY_DOOR, &content.door.0),
        (colours.ridley, SpriteRow::CERES_DOORS, &BLACK),
    ] {
        match palette {
            GoalColours::RoomContent => set(goal, row, 0, own),
            GoalColours::BlackButFirst => set(goal, row, 1, &BLACK),
        }
    }
}

pub(super) fn door_goal(
    colours: DoorColours,
    actors: &Actors,
    goal: &mut [types::Colour; COLOURS],
) {
    let shades = match colours.set {
        ColourSet::Calm => &actors.ceres_doors.calm,
        ColourSet::Escape => &actors.ceres_doors.escape,
    };
    let row = match colours.palette {
        DoorPalette::Doors => SpriteRow::CERES_DOORS,
        DoorPalette::Own => SpriteRow::RIDLEY_DOOR,
    };
    set(goal, row, 1, shades);
}

fn set(screen: &mut [types::Colour; COLOURS], row: SpriteRow, from: usize, colours: &[Colour]) {
    let rows = screen.as_chunks_mut::<ROW_COLOURS>().0.iter_mut();
    let Some(target) = rows.skip(SPRITE_ROW).nth(usize::from(row.get())) else {
        return;
    };
    for (place, &colour) in target.iter_mut().skip(from).zip(colours) {
        *place = colour;
    }
}

pub(super) fn tileset_sheet<'a>(
    rooms: &'a Rooms,
    through: DoorwayId,
    progress: &Progress,
) -> Result<&'a data::assets::art::TileSheet, LoadFault> {
    let version = version(rooms, through, progress)?;
    rooms
        .tilesets
        .get(version.tileset)
        .map(|tileset| &tileset.sheet)
        .ok_or(LoadFault::Tileset)
}

pub fn tileset_of(
    room: &world::Room,
    entrance: Option<DoorwayId>,
    progress: &Progress,
) -> Result<Option<data::id::TilesetId>, LoadFault> {
    version_of(room, entrance.map(|door| types::Entrance(door.0)), progress)
        .map(|version| version.map(|(_, version)| version.tileset))
}

pub(super) fn door_enemy_tiles<'a>(
    rooms: &'a Rooms,
    through: DoorwayId,
    progress: &Progress,
) -> Result<&'a [actors::DoorEnemyTiles], LoadFault> {
    Ok(&version(rooms, through, progress)?.door_enemy_tiles)
}

fn version<'a>(
    rooms: &'a Rooms,
    through: DoorwayId,
    progress: &Progress,
) -> Result<&'a world::Version, LoadFault> {
    let room = entered(rooms, through)?;
    version_of(room, Some(types::Entrance(through.0)), progress)?
        .map(|(_, version)| version)
        .ok_or(LoadFault::Room(through))
}

fn version_of<'a>(
    room: &'a world::Room,
    entered_by: Option<types::Entrance>,
    progress: &Progress,
) -> Result<Option<(usize, &'a world::Version)>, LoadFault> {
    let conditions: Vec<_> = room
        .conditional
        .iter()
        .map(|entry| condition(entry.condition))
        .collect();
    let entered = EnteredRoom {
        area: area(room.place.area)?,
        entered_by,
    };
    let place = match (RoomStates {
        conditional: &conditions,
    })
    .choose(progress, entered)
    {
        Version::Conditional(place) => place,
        Version::Default => room.conditional.len(),
    };
    Ok(room.version(place).map(|version| (place, version)))
}

const fn condition(condition: world::Condition) -> run_progress::Condition {
    use run_progress::Condition as Progress;
    match condition {
        world::Condition::EnteredBy(doorway) => Progress::EnteredBy(types::Entrance(doorway.0)),
        world::Condition::Happened(event) => Progress::Happened(event),
        world::Condition::Defeated(kinds) => Progress::Defeated(kinds),
        world::Condition::Has(item) => Progress::Has(item),
        world::Condition::MorphBallAndMissiles => Progress::MorphBallAndMissiles,
        world::Condition::PowerBombs => Progress::PowerBombs,
    }
}

pub(super) const fn area(area: Area) -> Result<types::Area, LoadFault> {
    Ok(match area {
        Area::Crateria => types::Area::Crateria,
        Area::Brinstar => types::Area::Brinstar,
        Area::Norfair => types::Area::Norfair,
        Area::WreckedShip => types::Area::WreckedShip,
        Area::Maridia => types::Area::Maridia,
        Area::Tourian => types::Area::Tourian,
        Area::Ceres => types::Area::Ceres,
        Area::Debug => return Err(LoadFault::Area(area)),
    })
}

#[cfg(test)]
mod tests;
