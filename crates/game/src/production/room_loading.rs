use super::connected::inputs::{CameraInputs, Screen};
use super::played::passage::{ActorFetch, Room};
use super::shaft_entry;
use super::world::MovementWorld;
use ::actors::ceres::{
    CeresDoor, CeresEntry, CeresRidley, ColourSet, DoorColours, DoorEntry, DoorKind, DoorPalette,
    PopulationColourSets, RidleyPlacing, RidleyRoomRows, Stage, StationActors, StationProgress,
    Vent, VentFacing, VentMount, answer_population,
};
use ::actors::{ActorFamily, ActorSlot, FamiliesAnswer, Population, PopulationEntry, Species};
use data::assets::actors::{self, Actors, SpriteRow};
use data::assets::art::{Colour, ROW_COLOURS};
use data::assets::world::{self, Door, ItemLighting, World};
use data::level::slope::{Shape, Slopes};
use data::level::{BlockKind, ScrollArea};
use data::plm::PlmKind;
use data::room::Area;
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{DoorCell, RoomCall, Unlisted};
use session::progress::{EnteredRoom, Progress, RoomStates, Version};
use shared_random::RandomSequence;
use types::DoorwayId;
use types::{BossKind, Item, Pair, Px, Side};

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
    Placement(tilemap::Refused),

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
    palette: &mut Palettes,
) -> Result<(), LoadFault> {
    let progress = run.progress;
    match call {
        Some(RoomCall::FetchContents) => {
            fetch_palette(through, run, rooms, palette, ActorFetch::Place)
        }
        Some(RoomCall::FetchTiles) => {
            let version = version(rooms, through, progress)?;
            tileset_colours(rooms, version.tileset, &mut palette.target.0)?;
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
    shaft_overlay: Option<Pair<Px>>,
}

fn placed(version: &world::Version, run: Run<'_>) -> Placed {
    let ridley = version
        .ceres_ridley
        .is_some()
        .then(|| CeresRidley::place(ridley_beaten(run.progress)))
        .flatten();
    let mut placed = Placed {
        ridley,
        doors: Vec::new(),
        shaft_overlay: None,
    };
    let stage = placed
        .ridley
        .as_ref()
        .map_or(run.ceres, |ridley| ridley.stage);
    for door in &version.ceres_doors {
        let (kind, facing) = match door.kind {
            DoorEntry::Door(facing) => (DoorKind::Door, facing),
            DoorEntry::GetawayWall(side) => (DoorKind::GetawayWall, side),
            DoorEntry::RidleyDoor => (DoorKind::RidleyDoor, Side::Right),
            DoorEntry::ShaftDoor => (DoorKind::ShaftDoor, Side::Left),
            DoorEntry::Overlay => {
                placed.shaft_overlay = Some(door.position);
                (DoorKind::Door, Side::Left)
            }
        };
        let placement = CeresDoor::place(kind, facing, door.position, stage);
        if door.kind != DoorEntry::Overlay {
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
        species == actors::CERES_DOOR
            || (version.ceres_ridley.is_some() && species == actors::CERES_RIDLEY)
    };
    if !version.enemies.iter().all(|loaded| owned(loaded.species)) {
        return Err(LoadFault::OtherActors);
    }
    let mut drawn = *random;
    let mut vents = Vec::with_capacity(version.ceres_vents.len());
    let mut mounted_vents = Vec::new();
    for vent in &version.ceres_vents {
        let (facing, mounted) = match vent.mount {
            VentMount::Facing(facing) => (facing, false),
            VentMount::ShaftLeft => (VentFacing::Left, true),
            VentMount::ShaftRight => (VentFacing::Right, true),
        };
        if mounted {
            if !mount_vents || placed.shaft_overlay.is_none() {
                return Err(LoadFault::TurningShaftVent);
            }
            mounted_vents.push(vent.slot);
        }
        shared_random::advance_random(&mut drawn);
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
                .filter(|door| door.kind != DoorEntry::Overlay)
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
    before: &[types::ScreenKind; tilemap::SCREEN_COUNT],
) -> Result<Room, LoadFault> {
    let room = entered(rooms, through)?;
    let (place, version) =
        version_of(room, Some(through), run.progress)?.ok_or(LoadFault::Room(through))?;
    built(room, Some(through), place, version, rooms, before)
}

fn built(
    room: &world::Room,
    entered_through: Option<DoorwayId>,
    version_place: usize,
    version: &world::Version,
    rooms: &Rooms,
    before: &[types::ScreenKind; tilemap::SCREEN_COUNT],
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
    let size =
        tilemap::ScreensSize::new(room.size.width, room.size.height).ok_or(LoadFault::Geometry)?;
    let at_start = screens_at_start(&version.scrolls, size)?;
    let mut blocks = tilemap::State {
        cells,
        places: tilemap::Places::default(),
        screens: tilemap::Screens {
            size,
            kinds: *before,
        },
    };
    let placements = placements(&version.plms, size)?;
    blocks.start_screens(&at_start);
    blocks
        .start_placements(&placements)
        .map_err(LoadFault::Placement)?;
    let content = imported_exits(room);
    let packed_slopes = shaft_entry::packed_slopes(level.into_iter().map(|block| block.kind));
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
            packed_slopes,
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
    size: tilemap::ScreensSize,
) -> Result<tilemap::ScreensAtStart, LoadFault> {
    let kinds = scrolls.iter().map(|area| area.screen());
    Ok(if scrolls.len() == data::level::SCROLL_TABLE_BYTES {
        tilemap::ScreensAtStart::Table {
            size,
            kinds: kinds
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| LoadFault::Geometry)?,
        }
    } else {
        tilemap::ScreensAtStart::Preset {
            size,
            own: kinds.collect(),
        }
    })
}

fn placements(
    plms: &data::plm::PlmPopulation,
    size: tilemap::ScreensSize,
) -> Result<Vec<tilemap::Placement>, LoadFault> {
    let across = size.across();
    plms.entries
        .iter()
        .map(|entry| {
            let cell = types::Cell {
                x: u16::from(entry.x),
                y: u16::from(entry.y),
            };
            Ok(match entry.kind {
                PlmKind::Scroll(id) => tilemap::Placement::Scroll {
                    cell,
                    changes: plms
                        .changes(id)
                        .ok_or(LoadFault::Geometry)?
                        .iter()
                        .map(|change| tilemap::ScreenChange {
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
                    tilemap::Placement::StandIn { cell, way, reach }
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
) -> Result<tilemap::RoomCells, LoadFault> {
    let slopes = slope_shapes(slopes)?;
    let cells = level
        .iter()
        .map(|block| {
            reactions
                .room_cell(*block, area, resolved_slope(block.kind, &slopes)?)
                .map_err(LoadFault::Cell)
        })
        .collect::<Result<Vec<_>, _>>()?;
    tilemap::RoomCells::new(u8::try_from(width).map_err(|_| LoadFault::Geometry)?, cells)
        .ok_or(LoadFault::Geometry)
}

#[must_use]
pub fn imported_exits(room: &world::Room) -> tilemap::RoomContent {
    content(
        room.doors
            .iter()
            .zip(0_u16..=u16::MAX)
            .map(|(door, key)| tilemap::DoorExit {
                key: types::room_cell::DoorPlace(key),
                exit: match door.exit {
                    Door::To(through) => tilemap::DoorLeads::ToAnotherRoom(through),
                    Door::Nowhere => tilemap::DoorLeads::Nowhere,
                },
            }),
    )
}

pub fn content(doors: impl IntoIterator<Item = tilemap::DoorExit>) -> tilemap::RoomContent {
    tilemap::RoomContent {
        reactions: std::collections::BTreeMap::new(),
        doors: doors.into_iter().collect(),
    }
}

pub fn slope_shapes(slopes: &Slopes) -> Result<tilemap::SlopeShapes, LoadFault> {
    let shapes = slopes.shapes().enumerate().map(|(number, shape)| {
        let number = u16::try_from(number).map_err(|_| LoadFault::Slope)?;
        let resolved = match shape {
            Shape::Square(square) => tilemap::SlopeShape::Square(
                [false, true]
                    .map(|bottom| [false, true].map(|right| square.solid_at(right, bottom))),
            ),
            Shape::Surface(surface) => tilemap::SlopeShape::Surface {
                depths: surface
                    .tops
                    .map(tilemap::SurfaceDepth::new)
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
    Ok(tilemap::SlopeShapes(shapes.collect::<Result<_, _>>()?))
}

pub(super) fn resolved_slope(
    kind: BlockKind,
    slopes: &tilemap::SlopeShapes,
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

pub fn door_cells(
    world: &World,
    here: data::id::RoomId,
    geometry: &MovementWorld,
) -> Result<Vec<DoorCell>, LoadFault> {
    world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    DoorCell::of_room(geometry.cells(), geometry.content(), |exit| {
        items_dark(world, entered_room(world, exit)?)
    })
    .map_err(|unlisted| match unlisted {
        Unlisted::Refused(_) => LoadFault::DoorNotListed(here),
        Unlisted::Beyond(fault) => fault,
    })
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

pub fn arrival(world: &World, through: DoorwayId) -> Result<rooms::doors::Arrival, LoadFault> {
    let doorway = world.doorway(through).ok_or(LoadFault::Room(through))?;
    Ok(rooms::doors::Arrival {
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
pub fn map_room(room: &world::Room) -> hud::Room {
    hud::Room {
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
    pub goal: [render::Colour; PALETTE_SLOTS],
    pub enemy_tiles: Vec<actors::EnemyTilePatch>,
    pub map: (hud::Room, Area),
}

pub fn start(
    room: data::id::RoomId,
    run: Run<'_>,
    rooms: &Rooms,
    goal: &[render::Colour; PALETTE_SLOTS],
    before: &[types::ScreenKind; tilemap::SCREEN_COUNT],
    random: &mut RandomSequence,
) -> Result<Started, LoadFault> {
    let room = rooms.world.room(room).ok_or(LoadFault::Start)?;
    let (place, version) = version_of(room, None, run.progress)?.ok_or(LoadFault::Start)?;
    let mut palette = Palettes {
        current: render::Palette(*goal),
        target: render::Palette(*goal),
    };
    tileset_colours(rooms, version.tileset, &mut palette.target.0)?;
    contents(version, run, rooms, &mut palette, ActorFetch::Place)?;
    Ok(Started {
        room: built(room, None, place, version, rooms, before)?,
        actors: actors_of(version, run, false, random)?,
        goal: palette.target.0,
        enemy_tiles: version.starting_enemy_tiles.clone(),
        map: (map_room(room), room.place.area),
    })
}

fn tileset_colours(
    rooms: &Rooms,
    id: data::id::TilesetId,
    goal: &mut [Colour; PALETTE_SLOTS],
) -> Result<(), LoadFault> {
    let tileset = rooms.tilesets.get(id).ok_or(LoadFault::Tileset)?;
    let colours = tileset.palettes.rows().flat_map(|row| row.0);
    for (slot, colour) in goal.iter_mut().zip(colours) {
        *slot = colour;
    }
    Ok(())
}

pub(crate) fn suit_row(
    colours: &mut [render::Colour; PALETTE_SLOTS],
) -> Option<&mut [render::Colour; ROW_COLOURS]> {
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
    palette: &mut Palettes,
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
    palette: &mut Palettes,
    fetched: ActorFetch,
) -> Result<(), LoadFault> {
    let inventory = &run.progress.inventory;
    let mut screen = palette.current.0;
    let mut goal = palette.target.0;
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
    palette.current.0 = screen;
    palette.target.0 = goal;
    if fetched == ActorFetch::Place {
        let population = Population {
            first: ActorSlot(0),
            entries: population(version),
            station: StationProgress {
                stage: run.ceres,
                ridley_beaten: ridley_beaten(run.progress),
            },
            random: shared_random::RandomNumber(0),
        };
        let placing = answer_population(
            &population,
            &StationActors::empty(),
            &colour_sets(&rooms.actors),
        );
        let FamiliesAnswer::Reply(reply) = placing.answer else {
            return Err(LoadFault::OtherActors);
        };
        for run in &reply.colours {
            palette
                .target
                .lay(render::PaletteRow::Sprite(run.row), run.from, &run.colours);
        }
        set(
            &mut palette.target.0,
            SpriteRow::SUIT,
            0,
            &suit(rooms, inventory).0,
        );
    }
    Ok(())
}

const fn colour_sets(actors: &Actors) -> PopulationColourSets {
    PopulationColourSets {
        calm: actors.ceres_doors.calm,
        escape: actors.ceres_doors.escape,
        ridley_room: RidleyRoomRows {
            baby: actors.ceres_ridley.baby,
            door_own: actors.ceres_ridley.door,
        },
    }
}

fn population(version: &world::Version) -> Vec<PopulationEntry> {
    let doors = version.ceres_doors.iter().map(|door| {
        (
            door.slot,
            ActorFamily::Ceres(CeresEntry::Door(door.kind)),
            door.position,
        )
    });
    let vents = version.ceres_vents.iter().map(|vent| {
        (
            vent.slot,
            ActorFamily::Ceres(CeresEntry::Vent(vent.mount)),
            vent.position,
        )
    });
    let ridley = version.ceres_ridley.iter().map(|ridley| {
        (
            ridley.slot,
            ActorFamily::Ceres(CeresEntry::Ridley),
            ridley.position,
        )
    });
    let others = version.other_actors.iter().map(|other| {
        (
            other.slot,
            ActorFamily::Other(Species(other.species.0)),
            other.position,
        )
    });
    let mut slotted: Vec<_> = doors.chain(vents).chain(ridley).chain(others).collect();
    slotted.sort_by_key(|&(slot, _, _)| slot);
    slotted
        .into_iter()
        .map(|(_, family, place)| PopulationEntry { family, place })
        .collect()
}

#[must_use]
pub fn suit<'a>(
    rooms: &'a Rooms,
    inventory: &session::progress::Inventory,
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

pub(super) fn door_goal(
    colours: DoorColours,
    actors: &Actors,
    goal: &mut [render::Colour; PALETTE_SLOTS],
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

fn set(
    screen: &mut [render::Colour; PALETTE_SLOTS],
    row: SpriteRow,
    from: usize,
    colours: &[Colour],
) {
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
    version_of(room, entrance, progress).map(|version| version.map(|(_, version)| version.tileset))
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
    version_of(room, Some(through), progress)?
        .map(|(_, version)| version)
        .ok_or(LoadFault::Room(through))
}

fn version_of<'a>(
    room: &'a world::Room,
    entered_by: Option<DoorwayId>,
    progress: &Progress,
) -> Result<Option<(usize, &'a world::Version)>, LoadFault> {
    let conditions: Vec<_> = room
        .conditional
        .iter()
        .map(|entry| entry.condition)
        .collect();
    let entered = EnteredRoom {
        area: types::Area::try_from(room.place.area).map_err(LoadFault::Area)?,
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

#[cfg(test)]
mod tests;
