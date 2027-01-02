use crate::art::Depth;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use crate::room::RoomKey;
use data::assets::art::{Cell, TileSheet};
use data::assets::start::{Names, NewGame, PlaceRow, StartKey, StartPlace, Starts};
use data::room::Area;
use types::keyed::Table;

const AREAS: RomAddress = RomAddress::new(0x80, 0xc4b5);
const LIST_BANK: u8 = 0x80;
struct StationList {
    area: Area,
    first: u16,
}

impl StationList {
    const fn new(area: Area, first: u16) -> Self {
        Self { area, first }
    }
}

struct StationLists {
    areas: [StationList; 7],
    debug: u16,
}

impl StationLists {
    fn read(read: Reader<'_>) -> Result<Self, Refused> {
        let [
            crateria,
            brinstar,
            norfair,
            wrecked_ship,
            maridia,
            tourian,
            ceres,
            debug,
        ] = read.word_array(AREAS)?;
        Ok(Self {
            areas: [
                StationList::new(Area::Crateria, crateria),
                StationList::new(Area::Brinstar, brinstar),
                StationList::new(Area::Norfair, norfair),
                StationList::new(Area::WreckedShip, wrecked_ship),
                StationList::new(Area::Maridia, maridia),
                StationList::new(Area::Tourian, tourian),
                StationList::new(Area::Ceres, ceres),
            ],
            debug,
        })
    }

    fn count(&self, first: u16, read: Reader<'_>) -> Result<u16, Refused> {
        let end = self
            .areas
            .iter()
            .map(|list| list.first)
            .chain([self.debug])
            .filter(|&other| other > first)
            .min()
            .ok_or_else(|| read.refused(Why::Layout))?;
        let span = end.strict_sub(first);
        if span.is_multiple_of(ENTRY) {
            Ok(span / ENTRY)
        } else {
            Err(read.refused(Why::Layout))
        }
    }
}

const ENTRY: u16 = 14;
const SAMUS_ROW: RomAddress = RomAddress::new(0x9a, 0x8180);
const MIDDLE: u16 = 0x80;
const NO_DOOR: u16 = 0;
const STATION_START: StartKey = StartKey {
    area: Area::Ceres,
    number: 0,
};
const LANDING_SITE: StartKey = StartKey {
    area: Area::Crateria,
    number: 0x12,
};
const NAMED: Names = Names {
    station: STATION_START,
    landing: LANDING_SITE,
    elsewhere: None,
};

pub fn import(rom: Lorom<'_>) -> Result<NewGame, Refused> {
    Ok(NewGame {
        samus_row: Reader::new(rom, "new game Samus palette").palette(SAMUS_ROW)?,
    })
}

pub fn starts(rom: Lorom<'_>) -> Result<Starts, Refused> {
    let read = Reader::new(rom, "load station lists");
    let lists = StationLists::read(read)?;
    let places = lists
        .areas
        .iter()
        .map(|list| area_places(read, &lists, list))
        .collect::<Result<Vec<Vec<PlaceRow>>, Refused>>()?
        .into_iter()
        .flatten()
        .collect();
    let places = Table::new(places).map_err(|_| read.refused(Why::Layout))?;
    Starts::new(places, NAMED).map_err(|_| read.refused(Why::Unknown))
}

fn area_places(
    read: Reader<'_>,
    lists: &StationLists,
    &StationList { area, first }: &StationList,
) -> Result<Vec<PlaceRow>, Refused> {
    (0..lists.count(first, read)?)
        .map(|number| place(read, StartKey { area, number }, first))
        .collect()
}

fn place(read: Reader<'_>, key: StartKey, list: u16) -> Result<PlaceRow, Refused> {
    let at = read.advance(
        RomAddress::new(LIST_BANK, list),
        usize::from(key.number).strict_mul(usize::from(ENTRY)),
    )?;
    let [room, door, _, view_x, view_y, offset_y, offset_x] = read.word_array(at)?;
    Ok(PlaceRow {
        key,
        value: StartPlace {
            room: crate::world::id(RoomKey::from_room_pointer(room)),
            doorway: match door {
                NO_DOOR => None,
                address => crate::world::doorway(RomAddress::new(crate::room::DOOR_BANK, address)),
            },
            view: types::Pair {
                x: view_x,
                y: view_y,
            },
            samus: types::Pair {
                x: types::bounded::add_words(
                    types::bounded::add_words(view_x, MIDDLE).value.get(),
                    offset_x,
                )
                .value
                .get(),
                y: types::bounded::add_words(view_y, offset_y).value.get(),
            },
        },
    })
}

pub fn beam_tiles(rom: Lorom<'_>) -> Result<TileSheet, Refused> {
    let read = Reader::new(rom, "new game beam tiles");
    let source = RomAddress::new(0x9a, 0xf200);
    if read.word(RomAddress::new(0x90, 0xc3b1))? == source.offset {
        read.sheet(source, Depth::Four, data::assets::landing_site::BEAM_TILES)
    } else {
        Err(read.refused(Why::Layout))
    }
}

#[cfg(test)]
mod tests;

pub fn hud(
    rom: Lorom<'_>,
    start: &StartPlace,
) -> Result<Option<data::assets::start::Hud>, Refused> {
    let Some(key) = start.room.and_then(crate::world::key) else {
        return Ok(None);
    };
    let loaded = crate::room::decode(rom, key).map_err(|error| error.in_record("opening HUD"))?;
    if loaded.area == data::room::Area::Ceres {
        ceres_hud(rom, &loaded, start)
    } else {
        Ok(None)
    }
}

fn ceres_hud(
    rom: Lorom<'_>,
    loaded: &crate::room::Room,
    start: &StartPlace,
) -> Result<Option<data::assets::start::Hud>, Refused> {
    let read = Reader::new(rom, "opening HUD frame");
    let frame = opening_frame(read)?;
    let Some(masks) = map_masks(read.record("opening HUD preview masks"), &loaded.default)? else {
        return Ok(None);
    };
    Ok(Some(data::assets::start::Hud {
        frame,
        preview: preview(rom, loaded, start, masks)?,
    }))
}

const ELEVATOR_FX: u8 = 0x2a;

fn map_masks(
    read: Reader<'_>,
    state: &crate::room::RoomState,
) -> Result<Option<[u16; 3]>, Refused> {
    let fx_type = read.byte(read.advance(state.fx, 9)?)?;
    if fx_type == ELEVATOR_FX {
        elevator_masks(read, state, fx_type)
    } else {
        Ok(None)
    }
}

fn elevator_masks(
    read: Reader<'_>,
    state: &crate::room::RoomState,
    fx_type: u8,
) -> Result<Option<[u16; 3]>, Refused> {
    const FX_SCRIPT_BANK: RomAddress = RomAddress::new(0x89, 0xac45);
    const FX_ENTRIES: RomAddress = RomAddress::new(0x83, 0xac18);
    const REGISTER_FX: [u8; 4] = [0x22, 0x35, 0x84, 0x88];
    let bank = read.byte(FX_SCRIPT_BANK)?;
    let entry = RomAddress::new(
        bank,
        read.word(read.advance(FX_ENTRIES, usize::from(fx_type))?)?,
    );
    if read.bytes(entry, REGISTER_FX.len())? == REGISTER_FX {
        enemy_masks(read, state, bank)
    } else {
        Ok(None)
    }
}

struct GraphicsWalk {
    cursor: Option<RomAddress>,
}

impl GraphicsWalk {
    fn step(&mut self, read: Reader<'_>) -> Result<Option<u8>, Refused> {
        let Some(graphics) = self.cursor else {
            return Ok(None);
        };
        let enemy = read.word(graphics)?;
        if enemy == u16::MAX {
            Ok(None)
        } else {
            let bank = read.byte(read.advance(RomAddress::new(0xa0, enemy), 0x38)?)?;
            self.cursor = graphics.advance(4);
            Ok(Some(bank))
        }
    }
}

fn enemy_masks(
    read: Reader<'_>,
    state: &crate::room::RoomState,
    bank: u8,
) -> Result<Option<[u16; 3]>, Refused> {
    let mut walk = GraphicsWalk {
        cursor: Some(state.enemy_set),
    };
    let banks = std::iter::repeat(())
        .scan(&mut walk, |turn, ()| turn.step(read).transpose())
        .collect::<Result<Vec<u8>, Refused>>()?;
    Ok(match (walk.cursor, banks.last()) {
        (Some(graphics), Some(&last)) => {
            Some([u16::from(bank) << 8, u16::from(last), graphics.offset])
        }
        _ => None,
    })
}

fn preview(
    rom: Lorom<'_>,
    loaded: &crate::room::Room,
    start: &StartPlace,
    masks: [u16; 3],
) -> Result<[[Option<types::Look>; 5]; 3], Refused> {
    let read = Reader::new(rom, "opening HUD map preview");
    let maps = crate::map::load(rom).map_err(|error| error.in_record("opening HUD"))?;
    let area = types::Area::try_from(loaded.area).map_err(|_| read.refused(Why::Layout))?;
    let map = maps.get(area);
    let types::Pair {
        x: horizontal_pixels,
        y: vertical_pixels,
    } = start.samus;
    let left = usize::from(loaded.map_position.x)
        .saturating_add(usize::from(horizontal_pixels / 256))
        .checked_sub(2)
        .ok_or_else(|| read.refused(Why::Layout))?;
    let top = usize::from(loaded.map_position.y).saturating_add(usize::from(vertical_pixels / 256));
    let [first, second, third] = masks;
    let row = |offset: usize, mask| PreviewRow {
        left,
        top: top.saturating_add(offset),
        mask,
    };
    [row(0, first), row(1, second), row(2, third)]
        .map(|place| preview_row(read, map, &place))
        .into_iter()
        .collect::<Result<Vec<[Option<types::Look>; 5]>, Refused>>()?
        .try_into()
        .map_err(|_| read.refused(Why::Layout))
}

struct PreviewRow {
    left: usize,
    top: usize,
    mask: u16,
}

fn preview_row(
    read: Reader<'_>,
    map: &data::map::AreaMap,
    place: &PreviewRow,
) -> Result<[Option<types::Look>; 5], Refused> {
    (0..5_usize)
        .map(|x| preview_cell(read, map, place, x))
        .collect::<Result<Vec<Option<types::Look>>, Refused>>()?
        .try_into()
        .map_err(|_| read.refused(Why::Layout))
}

fn preview_cell(
    read: Reader<'_>,
    map: &data::map::AreaMap,
    place: &PreviewRow,
    x: usize,
) -> Result<Option<types::Look>, Refused> {
    if place.mask & (0x8000 >> x) == 0 {
        Ok(None)
    } else {
        shown_cell(read, map, place.left.saturating_add(x), place.top).map(Some)
    }
}

fn shown_cell(
    read: Reader<'_>,
    map: &data::map::AreaMap,
    column: usize,
    row: usize,
) -> Result<types::Look, Refused> {
    use data::map::{MAP_ROWS, PAGE_COLUMNS};

    if column >= usize::from(PAGE_COLUMNS) || row >= usize::from(MAP_ROWS) {
        Err(read.refused(Why::Layout))
    } else {
        map.picture(column, row)
            .ok_or_else(|| read.refused(Why::Layout))
    }
}

fn opening_frame(read: Reader<'_>) -> Result<[[Cell; 32]; 4], Refused> {
    const FRAME: RomAddress = RomAddress::new(0x80, 0x988b);
    let cells = read.cells(FRAME, 4 * 32)?;
    if cells
        .iter()
        .any(|cell| cell.priority != data::assets::art::BackgroundPriority::Front)
    {
        Err(read.refused(Why::Layout))
    } else {
        crate::reader::complete_records::<Cell, 32>(&cells)
            .and_then(|rows| rows.try_into().ok())
            .ok_or_else(|| read.refused(Why::Layout))
    }
}
