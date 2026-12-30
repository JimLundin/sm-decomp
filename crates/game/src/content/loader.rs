use core::num::NonZeroU16;
use std::collections::BTreeMap;

use actors::Species;
use actors::colour::PaletteOwners;
use actors::population::placing::{PopulationColourSets, RidleyRoomColours};
use actors::population::stage::ColourSet;
use data::assets::Rooms;
use data::assets::actors::{Actors, FLYBY_TILE_ROW, GETAWAY_TILE_ROW, SpriteRow};
use data::assets::samus::palettes::SamusPalettes;
use data::assets::start::Starts;
use data::assets::world::{self, Door, PlacedDoor};
use data::level::slope::{Shape, Slopes};
use data::level::{BlockKind, ScrollArea};
use data::plm::{PlmEntry, PlmKind, PlmPopulation};
use enum_map::{Enum, EnumMap};
use render::{
    ActorOwner, ActorSet, ColourOwner, OwnerSets, SeenColours, SpriteSet, TileColours, TileSet,
};
use rooms::loader::{
    BeamColours, BeamPalettes, ConditionalVersion, DoorwayPlan, DuplicateBeamPalette,
    FlashbackRooms, HazePlacement, LoaderContent, LoaderPlans, NamedPlace, RoomPlan, SamusColours,
    SpeciesRow, StartPlace, StartPlacePlan, TilePatchId, Tileset, TilesetId, VersionPlan,
    VersionSetup,
};
use rooms::shaft_entry::door::ShaftVersion;
use tilemap::{
    DoorExit, DoorExits, DoorLeads, DuplicateDoor, PackedSlope, PackedSlopes, Placement, RoomCells,
    RoomContent, ScreenChange, ScreensAtStart, SlopeShape, SlopeShapes, SurfaceDepth,
};
use types::room_cell::{DoorPlace, ShapeNumber, SlopeMark};
use types::{Cell, Pair};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentFault {
    Area(data::room::Area),
    Cell(data::blocks::Refused),
    Geometry,
    Slope,
    SpriteRow,
    StartPlace,
    FlashbackRoom,
    BeamPalette(DuplicateBeamPalette),
    DuplicateDoor(DuplicateDoor),
}

pub fn loader_content(
    rooms: &Rooms,
    flashbacks: FlashbackRooms,
) -> Result<LoaderContent, ContentFault> {
    let slope_shapes = slope_shapes(&rooms.slopes)?;
    let base_plans = rooms
        .world
        .rooms()
        .map(|room| Ok((room.id, room_plan(room, rooms, &slope_shapes)?)))
        .collect::<Result<BTreeMap<rooms::loader::RoomId, RoomPlan>, ContentFault>>()?;
    let AdmittedStarts {
        plans,
        named_starts,
    } = admit_start_places(&rooms.starts, base_plans)?;
    Ok(LoaderPlans {
        rooms: plans,
        doorways: doorways(&rooms.world),
        named_starts,
        tilesets: tilesets(rooms),
        species: rooms
            .actors
            .species
            .iter()
            .filter_map(
                |&data::assets::actors::Species {
                     id: data::id::SpeciesId(id),
                     palette,
                 }| Some((Species(id), palette?.seen())),
            )
            .collect(),
        samus: samus_colours(&rooms.samus, &rooms.actors)?,
        slope_shapes,
        flashbacks,
    }
    .prepare())
}

struct AdmittedStarts {
    plans: BTreeMap<rooms::loader::RoomId, RoomPlan>,
    named_starts: EnumMap<types::NamedStart, Option<NamedPlace>>,
}

fn admit_start_places(
    starts: &Starts,
    plans: BTreeMap<rooms::loader::RoomId, RoomPlan>,
) -> Result<AdmittedStarts, ContentFault> {
    let mut admitted = AdmittedStarts {
        plans,
        named_starts: EnumMap::default(),
    };
    for place in starts.places() {
        admitted.admit(starts, place)?;
    }
    Ok(admitted)
}

impl AdmittedStarts {
    fn admit(
        &mut self,
        starts: &Starts,
        place: &data::assets::start::StartPlace,
    ) -> Result<(), ContentFault> {
        let Some(room) = place.room else {
            return Ok(());
        };
        let Some(plan) = self.plans.get_mut(&room) else {
            return Ok(());
        };
        let number =
            u16::try_from(plan.start_places.len()).map_err(|_| ContentFault::StartPlace)?;
        plan.start_places.push(start_place(place));
        let named = NamedPlace {
            room,
            place: StartPlace(number),
        };
        for name in starts.names_at(place.key) {
            self.named_starts[name] = Some(named);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Enum)]
enum CeresExtraOwner {
    Ridley,
    Flyby,
    WallTiles,
}

impl CeresExtraOwner {
    fn number(self) -> Result<ActorOwner, ContentFault> {
        let offset = u16::try_from(self.into_usize()).map_err(|_| ContentFault::SpriteRow)?;
        u16::from(SpriteRow::ROWS)
            .checked_add(offset)
            .map(ActorOwner)
            .ok_or(ContentFault::SpriteRow)
    }
}

pub fn owner_sets() -> Result<OwnerSets, ContentFault> {
    let set = |row: SpriteRow| SpriteSet::new(row.get()).ok_or(ContentFault::SpriteRow);
    let extra: EnumMap<CeresExtraOwner, Option<ActorSet>> = EnumMap::from_array([
        Some(ActorSet::Sprite(set(SpriteRow::CERES_DOORS)?)),
        TileSet::new(FLYBY_TILE_ROW).map(ActorSet::Tile),
        TileSet::new(GETAWAY_TILE_ROW).map(ActorSet::Tile),
    ]);
    Ok(OwnerSets {
        beam: set(SpriteRow::BEAM)?,
        suit: set(SpriteRow::SUIT)?,
        flashing: set(SpriteRow::FLASH)?,
        common: set(SpriteRow::COMMON)?,
        actors_by_number: (0..SpriteRow::ROWS)
            .map(|row| SpriteSet::new(row).map(ActorSet::Sprite))
            .chain(extra.into_array())
            .collect::<Option<Vec<ActorSet>>>()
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
        doors: EnumMap::from_fn(|set| match set {
            ColourSet::Calm => SeenColours(actors.ceres_doors.calm),
            ColourSet::Escape => SeenColours(actors.ceres_doors.escape),
        }),
        ridley_room: RidleyRoomColours {
            baby: actors.ceres_ridley.baby.seen(),
            his_door: actors.ceres_ridley.door.seen(),
        },
        owners: PaletteOwners {
            doors: actor_number(SpriteRow::CERES_DOORS),
            his_door: actor_number(SpriteRow::RIDLEY_DOOR),
            baby: actor_number(SpriteRow::BABY),
            ridley: CeresExtraOwner::Ridley.number()?,
            ridley_species: actor_number(SpriteRow::RIDLEY_SECOND),
            flyby: CeresExtraOwner::Flyby.number()?,
            wall_tiles: CeresExtraOwner::WallTiles.number()?,
        },
    })
}

pub fn flashback_rooms(
    intro: &data::assets::intro::RoomCells,
) -> Result<FlashbackRooms, ContentFault> {
    Ok(FlashbackRooms {
        fight: intro.fight.content().ok_or(ContentFault::FlashbackRoom)?,
        discovery: intro
            .discovery
            .content()
            .ok_or(ContentFault::FlashbackRoom)?,
    })
}

fn start_place(place: &data::assets::start::StartPlace) -> StartPlacePlan {
    let whole = |Pair { x, y }| Pair {
        x: types::fixed(core::num::Wrapping(x), 0),
        y: types::fixed(core::num::Wrapping(y), 0),
    };
    StartPlacePlan {
        doorway: None,
        samus: whole(place.samus),
        view: camera::ViewPosition(whole(place.view)),
    }
}

pub(crate) const fn item_visibility(
    lighting: Option<world::ItemLighting>,
) -> rooms::doors::ItemVisibility {
    use rooms::doors::ItemVisibility;
    match lighting {
        Some(world::ItemLighting::Lit) | None => ItemVisibility::Visible,
        Some(world::ItemLighting::Dark) => ItemVisibility::Dark,
    }
}

fn doorways(world: &world::World) -> BTreeMap<types::DoorwayId, DoorwayPlan> {
    world
        .doorways()
        .map(|doorway| (doorway.id, doorway_plan(world, doorway)))
        .collect()
}

fn doorway_plan(world: &world::World, doorway: &world::Doorway) -> DoorwayPlan {
    let lighting = world.room(doorway.room).map(|room| room.item_lighting);
    DoorwayPlan {
        room: doorway.room,
        rule: doorway.rule,
        items_dark: item_visibility(lighting),
    }
}

fn tilesets(rooms: &Rooms) -> BTreeMap<TilesetId, Tileset> {
    rooms
        .tilesets
        .sets
        .iter()
        .filter_map(|tileset| Some((tileset.id, tileset_colours(tileset)?)))
        .collect()
}

fn tileset_colours(tileset: &data::assets::tilesets::Tileset) -> Option<Tileset> {
    let rows: Vec<render::RowColours> = tileset.palettes.rows().copied().collect();
    Some(Tileset {
        colours: TileColours(rows.try_into().ok()?),
    })
}

fn samus_colours(samus: &SamusPalettes, actors: &Actors) -> Result<SamusColours, ContentFault> {
    let beams = samus.beams.iter().map(|beam| BeamColours {
        switched_on: beam.beams,
        colours: beam.palette.seen(),
    });
    Ok(SamusColours {
        beams: BeamPalettes::new(&beams.collect::<Vec<BeamColours>>())
            .map_err(ContentFault::BeamPalette)?,
        suits: samus.suits.map(|_, row| row.seen()),
        flashing: actors.flash.seen(),
        common: actors.common.seen(),
    })
}

fn map_place(room: &world::Room) -> Pair<i32> {
    Pair {
        x: i32::from(room.place.x),
        y: i32::from(room.place.y),
    }
}

const fn room_size(room: &world::Room) -> Pair<u8> {
    Pair {
        x: room.size.width,
        y: room.size.height,
    }
}

#[must_use]
pub fn room_map(room: &world::Room) -> hud::Room {
    play::room_map(map_place(room), room_size(room))
}

fn room_plan(
    room: &world::Room,
    rooms: &Rooms,
    shapes: &SlopeShapes,
) -> Result<RoomPlan, ContentFault> {
    let area = types::Area::try_from(room.place.area).map_err(ContentFault::Area)?;
    let blocks = room_content(room)?;
    let cell_rules = CellRules {
        reactions: &rooms.reactions,
        shapes,
    };
    let versions = room
        .conditional
        .iter()
        .enumerate()
        .map(|(place, conditional)| {
            Ok(ConditionalVersion {
                condition: conditional.condition,
                plan: version_plan(room, place, &blocks, cell_rules)?,
            })
        })
        .collect::<Result<Vec<ConditionalVersion>, ContentFault>>()?;
    Ok(RoomPlan {
        area,
        map_place: map_place(room),
        size: room_size(room),
        heights: camera::Heights {
            while_not_rising: core::num::Wrapping(u16::from(room.scrollers.up)),
            while_rising: core::num::Wrapping(u16::from(room.scrollers.down)),
        },
        versions,
        usual: version_plan(room, room.conditional.len(), &blocks, cell_rules)?,
        start_places: Vec::new(),
    })
}

fn version_plan(
    room: &world::Room,
    place: usize,
    blocks: &RoomContent,
    rules: CellRules<'_>,
) -> Result<VersionPlan, ContentFault> {
    let level = room.level(place).ok_or(ContentFault::Geometry)?;
    let version = room.version(place).ok_or(ContentFault::Geometry)?;
    let width = room.size.blocks_across();
    let across = room.size.width;
    Ok(VersionPlan {
        cells: cells(&level, width, room.place.area, rules)?,
        slopes: packed_slopes(&level, width)?,
        blocks: blocks.clone(),
        screens: screens(&version.scrolls)?,
        placements: placements(&version.plms, across)?,
        tileset: version.tileset,
        patches: patches(version)?,
        species: species(version),
        population: version.population.clone(),
        haze: haze(version),
        setup: version_setup(version),
        music: version.music.clone(),
    })
}

fn patches(version: &world::Version) -> Result<Vec<TilePatchId>, ContentFault> {
    (0..version.starting_enemy_tiles.len())
        .map(|patch| u16::try_from(patch).map(TilePatchId))
        .collect::<Result<Vec<TilePatchId>, std::num::TryFromIntError>>()
        .map_err(|_| ContentFault::Geometry)
}

fn species(version: &world::Version) -> Vec<SpeciesRow> {
    version
        .enemies
        .iter()
        .map(
            |&data::assets::actors::EnemyGraphics {
                 species: data::id::SpeciesId(species),
                 row,
             }| SpeciesRow {
                species: Species(species),
                owner: actor_owner(row),
            },
        )
        .collect()
}

const fn haze(version: &world::Version) -> HazePlacement {
    match version.setup {
        world::RoomSetup::CeresHaze
        | world::RoomSetup::ShutHazeDoor { .. }
        | world::RoomSetup::CeresRidleyHaze => HazePlacement::Ceres,
        world::RoomSetup::Nothing => HazePlacement::None,
    }
}

const fn version_setup(version: &world::Version) -> VersionSetup {
    match version.setup.closing_anchor() {
        Some([x, y]) => VersionSetup::Shaft {
            version: ShaftVersion::Escape,
            door_top: Cell { x, y },
        },
        None => VersionSetup::Nothing,
    }
}

fn screens(scrolls: &[ScrollArea]) -> Result<ScreensAtStart, ContentFault> {
    let kinds = Vec::from_iter(scrolls.iter().map(|area| area.screen()));
    Ok(if kinds.len() == data::level::SCROLL_TABLE_BYTES {
        ScreensAtStart::Table(kinds.try_into().map_err(|_| ContentFault::Geometry)?)
    } else {
        ScreensAtStart::Preset(kinds)
    })
}

fn placements(plms: &PlmPopulation, across: u8) -> Result<Vec<Placement>, ContentFault> {
    plms.entries
        .iter()
        .map(|&entry| placement(plms, entry, across))
        .collect()
}

fn placement(plms: &PlmPopulation, entry: PlmEntry, across: u8) -> Result<Placement, ContentFault> {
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
}

fn stand_in(cell: Cell, kind: BlockKind) -> Result<Placement, ContentFault> {
    use types::room_cell::{CellKind, Mark};
    let CellKind::StandIn(way) = data::level::cell::cell_kind(kind) else {
        return Err(ContentFault::Geometry);
    };
    let Some(Mark::Reach(reach)) = data::level::cell::layout_mark(kind) else {
        return Err(ContentFault::Geometry);
    };
    Ok(Placement::StandIn { cell, way, reach })
}

#[derive(Clone, Copy)]
pub struct CellRules<'a> {
    pub reactions: &'a data::blocks::Reactions,
    pub shapes: &'a SlopeShapes,
}

pub fn cells(
    level: &[data::level::Block],
    width: u16,
    area: data::room::Area,
    CellRules { reactions, shapes }: CellRules<'_>,
) -> Result<RoomCells, ContentFault> {
    let cells = level
        .iter()
        .map(|&block| room_cell(block, area, reactions, shapes))
        .collect::<Result<Vec<types::room_cell::RoomCell>, ContentFault>>()?;
    RoomCells::new(
        u8::try_from(width).map_err(|_| ContentFault::Geometry)?,
        cells,
    )
    .ok_or(ContentFault::Geometry)
}

pub fn packed_slopes(
    level: &[data::level::Block],
    room_width: u16,
) -> Result<PackedSlopes, ContentFault> {
    let width = NonZeroU16::new(room_width).ok_or(ContentFault::Geometry)?;
    level
        .iter()
        .enumerate()
        .filter_map(|(position, block)| packed_slope(position, block.kind, width).transpose())
        .collect::<Result<Vec<PackedSlope>, ContentFault>>()
        .map(PackedSlopes)
}

fn packed_slope(
    position: usize,
    kind: BlockKind,
    width: NonZeroU16,
) -> Result<Option<PackedSlope>, ContentFault> {
    let index = u16::try_from(position).map_err(|_| ContentFault::Geometry)?;
    Ok(match kind {
        BlockKind::Slope(mark) => Some(PackedSlope {
            at: Cell {
                x: index % width,
                y: index / width,
            },
            shape: ShapeNumber(mark.shape),
            flip: mark.flip(),
            flag: mark.bit5,
        }),
        BlockKind::Air(_)
        | BlockKind::SpikeAir(_)
        | BlockKind::SpecialAir(_)
        | BlockKind::ShootableAir(_)
        | BlockKind::HorizontalExtension(_)
        | BlockKind::UnusedAir(_)
        | BlockKind::BombableAir(_)
        | BlockKind::Solid(_)
        | BlockKind::Door(_)
        | BlockKind::Spike(_)
        | BlockKind::Special(_)
        | BlockKind::Shootable(_)
        | BlockKind::VerticalExtension(_)
        | BlockKind::Grapple(_)
        | BlockKind::Bombable(_) => None,
    })
}

pub fn room_content(room: &world::Room) -> Result<RoomContent, ContentFault> {
    let rows = room
        .doors
        .iter()
        .enumerate()
        .filter_map(|(position, door)| door_exit(position, door).transpose())
        .collect::<Result<Vec<DoorExit>, ContentFault>>()?;
    exits(rows)
}

fn door_exit(position: usize, door: &PlacedDoor) -> Result<Option<DoorExit>, ContentFault> {
    let key = DoorPlace(u16::try_from(position).map_err(|_| ContentFault::Geometry)?);
    if door.footprint.is_empty() {
        Ok(None)
    } else {
        Ok(Some(DoorExit {
            key,
            exit: match door.exit {
                Door::To(through) => DoorLeads::ToAnotherRoom(through),
                Door::Nowhere => DoorLeads::Nowhere,
            },
        }))
    }
}

fn room_cell(
    block: data::level::Block,
    area: data::room::Area,
    reactions: &data::blocks::Reactions,
    slopes: &SlopeShapes,
) -> Result<types::room_cell::RoomCell, ContentFault> {
    reactions
        .room_cell(block, area, resolved_slope(block.kind, slopes)?)
        .map_err(ContentFault::Cell)
}

pub fn exits(doors: Vec<DoorExit>) -> Result<RoomContent, ContentFault> {
    Ok(RoomContent {
        reactions: BTreeMap::new(),
        doors: DoorExits::new(doors).map_err(ContentFault::DuplicateDoor)?,
    })
}

pub fn slope_shapes(slopes: &Slopes) -> Result<SlopeShapes, ContentFault> {
    Result::map(
        slopes
            .shapes()
            .enumerate()
            .map(|(number, shape)| Ok((shape_number(number)?, slope_shape(shape)?)))
            .collect(),
        SlopeShapes,
    )
}

fn shape_number(number: usize) -> Result<ShapeNumber, ContentFault> {
    u16::try_from(number)
        .map(ShapeNumber)
        .map_err(|_| ContentFault::Slope)
}

fn slope_shape(shape: Shape) -> Result<SlopeShape, ContentFault> {
    Ok(match shape {
        Shape::Square(square) => SlopeShape::Square(square.quarters()),
        Shape::Surface(surface) => SlopeShape::Surface {
            depths: surface
                .tops
                .map(SurfaceDepth::new)
                .map(|depth| depth.ok_or(ContentFault::Slope))
                .into_iter()
                .collect::<Result<Vec<SurfaceDepth>, ContentFault>>()?
                .try_into()
                .map_err(|_| ContentFault::Slope)?,
            factor: types::SlopeFactor(surface.factor),
        },
    })
}

pub fn resolved_slope(
    kind: BlockKind,
    slopes: &SlopeShapes,
) -> Result<Option<SlopeMark>, ContentFault> {
    let BlockKind::Slope(mark) = kind else {
        return Ok(None);
    };
    slopes
        .resolve(ShapeNumber(mark.shape), mark.flip(), mark.bit5)
        .map(Some)
        .map_err(|_| ContentFault::Slope)
}

#[cfg(test)]
mod tests;
