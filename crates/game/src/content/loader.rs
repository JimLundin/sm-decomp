use std::collections::BTreeMap;

use actors::ceres::CeresEntry;
use actors::ceres::{CeresOwners, PopulationColourSets, RidleyRoomColours};
use actors::{ActorFamily, PopulationEntry, Species};
use data::assets::Rooms;
use data::assets::actors::{Actors, FLYBY_TILE_ROW, GETAWAY_WALLS_TILE_ROW, SpriteRow};
use data::assets::intro::RoomCells as IntroRooms;
use data::assets::world::{self, Door};
use data::level::slope::{Shape, Slopes};
use data::level::{BlockKind, ScrollArea};
use data::plm::{PlmKind, PlmPopulation};
use data::room::RoomKey;
use enum_map::{Enum, EnumMap, enum_map};
use render::{
    ActorOwner, ActorSet, ColourOwner, OwnerSets, RowColours, SeenColours, SpriteSet, TileColours,
    TileSet,
};
use rooms::loader::{
    BeamColours, ConditionalVersion, DoorwayPlan, EachSuitColours, FlashbackRooms, HazePlacement,
    HerColours, LoaderContent, NamedPlace, RoomId, RoomPlan, SpeciesRow, StartPlace,
    StartPlacePlan, TilePatchId, Tileset, TilesetId, VersionPlan, VersionSetup,
};
use rooms::shaft_entry::door::ShaftVersion;
use tilemap::{
    DoorExit, DoorLeads, PackedSlope, PackedSlopes, Placement, RoomCells, RoomContent,
    ScreenChange, ScreensAtStart, SlopeShape, SlopeShapes, SurfaceDepth,
};
use types::room_cell::{DoorPlace, ShapeNumber, SlopeMark};
use types::{Beam, Cell, Pair};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentFault {
    Area(data::room::Area),
    Cell(data::blocks::Refused),
    Geometry,
    Slope,
    SpriteRow,
    StartPlace,
    FlashbackRoom,
}

pub type RoomOf = fn(RoomKey) -> Option<data::id::RoomId>;

pub fn loader_content(
    rooms: &Rooms,
    flashbacks: FlashbackRooms,
    room_of: RoomOf,
) -> Result<LoaderContent, ContentFault> {
    let slope_shapes = slope_shapes(&rooms.slopes)?;
    let mut plans = rooms
        .world
        .rooms()
        .map(|room| Ok((RoomId(room.id.0), room_plan(room, rooms, &slope_shapes)?)))
        .collect::<Result<BTreeMap<_, _>, ContentFault>>()?;
    let mut named_starts = EnumMap::default();
    for place in &rooms.starts.places {
        let Some((room, plan)) = room_of(place.room)
            .and_then(|room| plans.get_mut(&RoomId(room.0)).map(|plan| (room, plan)))
        else {
            continue;
        };
        let number =
            u16::try_from(plan.start_places.len()).map_err(|_| ContentFault::StartPlace)?;
        plan.start_places.push(start_place(place));
        let named = NamedPlace {
            room: RoomId(room.0),
            place: StartPlace(number),
        };
        for (name, _) in rooms
            .starts
            .named
            .iter()
            .filter(|(_, key)| *key == place.key)
        {
            named_starts[*name] = Some(named);
        }
    }
    Ok(LoaderContent {
        rooms: plans,
        doorways: doorways(&rooms.world),
        named_starts,
        tilesets: tilesets(rooms),
        species: rooms
            .actors
            .species
            .iter()
            .filter_map(|species| Some((Species(species.id.0), seen(&species.palette?).ok()?)))
            .collect(),
        her: her_colours(rooms)?,
        slope_shapes,
        flashbacks,
    })
}

#[derive(Clone, Copy, Enum)]
enum CeresExtraOwner {
    Ridley,
    Flyby,
    WallTiles,
}

impl CeresExtraOwner {
    fn number(self) -> ActorOwner {
        ActorOwner(
            u16::from(SpriteRow::ROWS)
                .saturating_add(u16::try_from(self.into_usize()).unwrap_or(u16::MAX)),
        )
    }
}

pub fn owner_sets() -> Result<OwnerSets, ContentFault> {
    let set = |row: SpriteRow| SpriteSet::new(row.get()).ok_or(ContentFault::SpriteRow);
    let extra = enum_map! {
        CeresExtraOwner::Ridley => Some(ActorSet::Sprite(set(SpriteRow::CERES_DOORS)?)),
        CeresExtraOwner::Flyby => TileSet::new(FLYBY_TILE_ROW).map(ActorSet::Tile),
        CeresExtraOwner::WallTiles => TileSet::new(GETAWAY_WALLS_TILE_ROW).map(ActorSet::Tile),
    };
    Ok(OwnerSets {
        beam: set(SpriteRow::BEAM)?,
        suit: set(SpriteRow::SUIT)?,
        flashing: set(SpriteRow::FLASH)?,
        common: set(SpriteRow::COMMON)?,
        actors_by_number: (0..SpriteRow::ROWS)
            .map(|row| SpriteSet::new(row).map(ActorSet::Sprite))
            .chain(extra.into_array())
            .collect::<Option<_>>()
            .ok_or(ContentFault::SpriteRow)?,
    })
}

fn actor_owner(row: SpriteRow) -> ColourOwner {
    ColourOwner::Actor(actor_number(row))
}

fn actor_number(row: SpriteRow) -> ActorOwner {
    ActorOwner(u16::from(row.get()))
}

pub fn ceres_colours(actors: &Actors) -> Result<PopulationColourSets, ContentFault> {
    Ok(PopulationColourSets {
        doors: EnumMap::from_array([
            SeenColours(actors.ceres_doors.calm),
            SeenColours(actors.ceres_doors.escape),
        ]),
        ridley_room: RidleyRoomColours {
            baby: seen(&actors.ceres_ridley.baby)?,
            his_door: seen(&actors.ceres_ridley.door)?,
        },
        owners: CeresOwners {
            doors: actor_number(SpriteRow::CERES_DOORS),
            his_door: actor_number(SpriteRow::RIDLEY_DOOR),
            baby: actor_number(SpriteRow::BABY),
            ridley: CeresExtraOwner::Ridley.number(),
            ridley_species: actor_number(SpriteRow::RIDLEY_SECOND),
            flyby: CeresExtraOwner::Flyby.number(),
            wall_tiles: CeresExtraOwner::WallTiles.number(),
        },
    })
}

fn seen(row: &RowColours) -> Result<SeenColours, ContentFault> {
    row.0
        .get(1..)
        .and_then(|seen| seen.try_into().ok())
        .map(SeenColours)
        .ok_or(ContentFault::SpriteRow)
}

pub fn flashback_rooms(intro: &IntroRooms) -> Result<FlashbackRooms, ContentFault> {
    Ok(FlashbackRooms {
        fight: intro.fight.content().ok_or(ContentFault::FlashbackRoom)?,
        discovery: intro
            .discovery
            .content()
            .ok_or(ContentFault::FlashbackRoom)?,
    })
}

fn start_place(place: &data::assets::start::StartPlace) -> StartPlacePlan {
    let whole = |(x, y): (u16, u16)| Pair {
        x: types::fixed(core::num::Wrapping(x), 0),
        y: types::fixed(core::num::Wrapping(y), 0),
    };
    StartPlacePlan {
        doorway: None,
        her: whole(place.her),
        view: camera::ViewPosition(whole(place.view)),
    }
}

fn doorways(world: &world::World) -> BTreeMap<types::DoorwayId, DoorwayPlan> {
    world
        .doorways()
        .map(|doorway| {
            let lighting = world.room(doorway.room).map(|room| room.item_lighting);
            let plan = DoorwayPlan {
                room: RoomId(doorway.room.0),
                rule: doorway.rule,
                items_dark: (lighting == Some(world::ItemLighting::Dark)).into(),
            };
            (doorway.id, plan)
        })
        .collect()
}

fn tilesets(rooms: &Rooms) -> BTreeMap<TilesetId, Tileset> {
    rooms
        .tilesets
        .sets
        .iter()
        .filter_map(|tileset| {
            let rows: Vec<_> = tileset.palettes.rows().copied().collect();
            Some((
                TilesetId(tileset.id.0),
                Tileset {
                    colours: TileColours(rows.try_into().ok()?),
                },
            ))
        })
        .collect()
}

fn her_colours(rooms: &Rooms) -> Result<HerColours, ContentFault> {
    let samus = &rooms.samus;
    let mut beams = Vec::new();
    for beam in &samus.beams {
        let colours = seen(&beam.palette)?;
        for charge in [false, true] {
            let mut switched_on = beam.beams;
            switched_on[Beam::Charge] = charge;
            beams.push(BeamColours {
                switched_on,
                colours,
            });
        }
    }
    Ok(HerColours {
        beams,
        suits: EachSuitColours {
            power: seen(&samus.suits.power)?,
            varia: seen(&samus.suits.varia)?,
            gravity: seen(&samus.suits.gravity)?,
        },
        flashing: seen(&rooms.actors.flash)?,
        common: seen(&rooms.actors.common)?,
    })
}

fn room_plan(
    room: &world::Room,
    rooms: &Rooms,
    shapes: &SlopeShapes,
) -> Result<RoomPlan, ContentFault> {
    let area = types::Area::try_from(room.place.area).map_err(ContentFault::Area)?;
    let blocks = room_content(room);
    let version = |place: usize, version: &world::Version| {
        version_plan(room, place, version, &blocks, rooms, shapes)
    };
    let versions = room
        .conditional
        .iter()
        .enumerate()
        .map(|(place, conditional)| {
            Ok(ConditionalVersion {
                condition: conditional.condition,
                plan: version(place, &conditional.version)?,
            })
        })
        .collect::<Result<_, ContentFault>>()?;
    Ok(RoomPlan {
        area,
        map_place: Pair {
            x: i32::from(room.place.x),
            y: i32::from(room.place.y),
        },
        size: Pair {
            x: room.size.width,
            y: room.size.height,
        },
        heights: camera::Heights {
            while_not_rising: core::num::Wrapping(u16::from(room.scrollers.up)),
            while_rising: core::num::Wrapping(u16::from(room.scrollers.down)),
        },
        versions,
        usual: version(room.conditional.len(), &room.default)?,
        start_places: Vec::new(),
    })
}

fn version_plan(
    room: &world::Room,
    place: usize,
    version: &world::Version,
    blocks: &RoomContent,
    rooms: &Rooms,
    shapes: &SlopeShapes,
) -> Result<VersionPlan, ContentFault> {
    let level = room.level(place).ok_or(ContentFault::Geometry)?;
    let width = room.size.blocks_across();
    let across = room.size.width;
    Ok(VersionPlan {
        cells: cells(&level, width, room.place.area, &rooms.reactions, shapes)?,
        slopes: packed_slopes(&level, width)?,
        blocks: blocks.clone(),
        screens: screens(&version.scrolls)?,
        placements: placements(&version.plms, across)?,
        tileset: TilesetId(version.tileset.0),
        patches: (0..version.starting_enemy_tiles.len())
            .map(|patch| u16::try_from(patch).map(TilePatchId))
            .collect::<Result<_, _>>()
            .map_err(|_| ContentFault::Geometry)?,
        species: version
            .enemies
            .iter()
            .map(|loaded| SpeciesRow {
                species: Species(loaded.species.0),
                owner: actor_owner(loaded.row),
            })
            .collect(),
        population: population(version),
        haze: match version.setup {
            world::RoomSetup::CeresHaze
            | world::RoomSetup::CeresHazeDoorShut { .. }
            | world::RoomSetup::CeresRidleyHaze => HazePlacement::Ceres,
            _ => HazePlacement::None,
        },
        setup: match version.setup.closing_anchor() {
            Some([x, y]) => VersionSetup::Shaft {
                version: ShaftVersion::Escape,
                door_top: Cell { x, y },
            },
            None => VersionSetup::Nothing,
        },
        music: version.music.clone(),
    })
}

fn screens(scrolls: &[ScrollArea]) -> Result<ScreensAtStart, ContentFault> {
    let kinds: Vec<_> = scrolls.iter().map(|area| area.screen()).collect();
    Ok(if kinds.len() == data::level::SCROLL_TABLE_BYTES {
        ScreensAtStart::Table(kinds.try_into().map_err(|_| ContentFault::Geometry)?)
    } else {
        ScreensAtStart::Preset(kinds)
    })
}

fn placements(plms: &PlmPopulation, across: u8) -> Result<Vec<Placement>, ContentFault> {
    plms.entries
        .iter()
        .map(|entry| {
            let cell = Cell {
                x: u16::from(entry.x),
                y: u16::from(entry.y),
            };
            Ok(match entry.kind {
                PlmKind::Scroll(id) => Placement::Scroll {
                    cell,
                    changes: plms
                        .changes(id)
                        .ok_or(ContentFault::Geometry)?
                        .iter()
                        .map(|change| ScreenChange {
                            screen: Pair {
                                x: u16::from(change.screen.checked_rem(across).unwrap_or(0)),
                                y: u16::from(change.screen.checked_div(across).unwrap_or(0)),
                            },
                            becomes: change.area.screen(),
                        })
                        .collect(),
                },
                PlmKind::Extension(extension) => stand_in(cell, BlockKind::from(extension))?,
                PlmKind::Item(..) | PlmKind::Unmodelled { .. } => Placement::OtherPart,
            })
        })
        .collect()
}

fn stand_in(cell: Cell, kind: BlockKind) -> Result<Placement, ContentFault> {
    use types::room_cell::{CellKind, Mark};
    let (CellKind::StandIn(way), Some(Mark::Reach(reach))) = (
        data::level::cell::cell_kind(kind),
        data::level::cell::layout_mark(kind),
    ) else {
        return Err(ContentFault::Geometry);
    };
    Ok(Placement::StandIn { cell, way, reach })
}

#[must_use]
pub fn population(version: &world::Version) -> Vec<PopulationEntry> {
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

pub fn cells(
    level: &[data::level::Block],
    width: u16,
    area: data::room::Area,
    reactions: &data::blocks::Reactions,
    slopes: &SlopeShapes,
) -> Result<RoomCells, ContentFault> {
    let cells = level
        .iter()
        .map(|block| {
            reactions
                .room_cell(*block, area, resolved_slope(block.kind, slopes)?)
                .map_err(ContentFault::Cell)
        })
        .collect::<Result<Vec<_>, _>>()?;
    RoomCells::new(
        u8::try_from(width).map_err(|_| ContentFault::Geometry)?,
        cells,
    )
    .ok_or(ContentFault::Geometry)
}

pub fn packed_slopes(
    level: &[data::level::Block],
    width: u16,
) -> Result<PackedSlopes, ContentFault> {
    let slopes = (0_u16..).zip(level).filter_map(|(index, block)| {
        let BlockKind::Slope(mark) = block.kind else {
            return None;
        };
        let at = Cell {
            x: index.checked_rem(width)?,
            y: index.checked_div(width)?,
        };
        Some(PackedSlope {
            at,
            shape: ShapeNumber(mark.shape),
            flip: mark.flip(),
            flag: mark.bit5,
        })
    });
    let slopes: Vec<_> = slopes.collect();
    let every_block = level
        .iter()
        .filter(|block| matches!(block.kind, BlockKind::Slope(_)));
    if every_block.count() == slopes.len() {
        Ok(PackedSlopes(slopes))
    } else {
        Err(ContentFault::Geometry)
    }
}

#[must_use]
pub fn room_content(room: &world::Room) -> RoomContent {
    exits(
        room.doors
            .iter()
            .zip(0_u16..)
            .filter(|(door, _)| !door.footprint.is_empty())
            .map(|(door, key)| DoorExit {
                key: DoorPlace(key),
                exit: match door.exit {
                    Door::To(through) => DoorLeads::ToAnotherRoom(through),
                    Door::Nowhere => DoorLeads::Nowhere,
                },
            }),
    )
}

pub fn exits(doors: impl IntoIterator<Item = DoorExit>) -> RoomContent {
    RoomContent {
        reactions: BTreeMap::new(),
        doors: doors.into_iter().collect(),
    }
}

pub fn slope_shapes(slopes: &Slopes) -> Result<SlopeShapes, ContentFault> {
    let shapes = slopes.shapes().enumerate().map(|(number, shape)| {
        let number = u16::try_from(number).map_err(|_| ContentFault::Slope)?;
        let resolved = match shape {
            Shape::Square(square) => SlopeShape::Square(
                [false, true]
                    .map(|bottom| [false, true].map(|right| square.solid_at(right, bottom))),
            ),
            Shape::Surface(surface) => SlopeShape::Surface {
                depths: surface
                    .tops
                    .map(SurfaceDepth::new)
                    .map(|depth| depth.ok_or(ContentFault::Slope))
                    .into_iter()
                    .collect::<Result<Vec<_>, _>>()?
                    .try_into()
                    .map_err(|_| ContentFault::Slope)?,
                factor: types::SlopeFactor(surface.factor),
            },
        };
        Ok((ShapeNumber(number), resolved))
    });
    Ok(SlopeShapes(shapes.collect::<Result<_, _>>()?))
}

pub fn resolved_slope(
    kind: BlockKind,
    slopes: &SlopeShapes,
) -> Result<Option<SlopeMark>, ContentFault> {
    let BlockKind::Slope(mark) = kind else {
        return Ok(None);
    };
    slopes
        .resolve(ShapeNumber(mark.shape), mark.flip(), mark.bit5.into())
        .map(Some)
        .map_err(|_| ContentFault::Slope)
}
