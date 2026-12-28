use crate::art::Depth;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::{Cell, TileSheet};
use data::assets::start::{NamedStartRow, NewGame, StartKey, StartPlace, Starts};
use data::room::{Area, RoomKey};
use types::NamedStart;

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
const HER_ROW: RomAddress = RomAddress::new(0x9a, 0x8180);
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
const NAMED: [NamedStartRow; 2] = [
    NamedStartRow {
        name: NamedStart::LandingSite,
        key: LANDING_SITE,
    },
    NamedStartRow {
        name: NamedStart::StationStart,
        key: STATION_START,
    },
];

pub fn import(rom: Lorom<'_>) -> Result<NewGame, Refused> {
    Ok(NewGame {
        her_row: Reader::new(rom, "new game Samus palette").palette(HER_ROW)?,
    })
}

pub fn starts(rom: Lorom<'_>) -> Result<Starts, Refused> {
    let read = Reader::new(rom, "load station lists");
    let lists = StationLists::read(read)?;
    let mut places = Vec::new();
    for &StationList { area, first } in &lists.areas {
        let area_places = (0..lists.count(first, read)?)
            .map(|number| place(read, StartKey { area, number }, first))
            .collect::<Result<Vec<StartPlace>, Refused>>()?;
        places.extend(area_places);
    }
    let named = Vec::from(NAMED);
    Starts::new(places, named).map_err(|_| read.refused(Why::Unknown))
}

fn place(read: Reader<'_>, key: StartKey, list: u16) -> Result<StartPlace, Refused> {
    let at = read.advance(
        RomAddress::new(LIST_BANK, list),
        usize::from(key.number).strict_mul(usize::from(ENTRY)),
    )?;
    let [room, door, _, view_x, view_y, offset_y, offset_x] = read.word_array(at)?;
    Ok(StartPlace {
        key,
        room: crate::world::id(RoomKey::from_room_pointer(room)),
        doorway: match door {
            NO_DOOR => None,
            address => crate::world::doorway(RomAddress::new(data::room::DOOR_BANK, address)),
        },
        view: (view_x, view_y),
        her: (
            types::bounded::add_words(
                types::bounded::add_words(view_x, MIDDLE).value.get(),
                offset_x,
            )
            .value
            .get(),
            types::bounded::add_words(view_y, offset_y).value.get(),
        ),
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
    if loaded.area != data::room::Area::Ceres {
        return Ok(None);
    }
    let read = Reader::new(rom, "opening HUD frame");
    let frame = opening_frame(read)?;
    let Some(masks) = map_masks(read.record("opening HUD preview masks"), &loaded.default)? else {
        return Ok(None);
    };
    Ok(Some(data::assets::start::Hud {
        frame,
        preview: preview(rom, &loaded, start, masks)?,
    }))
}

fn map_masks(
    read: Reader<'_>,
    state: &crate::room::RoomState,
) -> Result<Option<[u16; 3]>, Refused> {
    const ELEVATOR_FX: u8 = 0x2a;
    const FX_SCRIPT_BANK: RomAddress = RomAddress::new(0x89, 0xac45);
    const FX_ENTRIES: RomAddress = RomAddress::new(0x83, 0xac18);
    const REGISTER_FX: [u8; 4] = [0x22, 0x35, 0x84, 0x88];
    let fx_type = read.byte(read.advance(state.fx, 9)?)?;
    if fx_type != ELEVATOR_FX {
        return Ok(None);
    }
    let bank = read.byte(FX_SCRIPT_BANK)?;
    let entry = RomAddress::new(
        bank,
        read.word(read.advance(FX_ENTRIES, usize::from(fx_type))?)?,
    );
    if read.bytes(entry, REGISTER_FX.len())? != REGISTER_FX {
        return Ok(None);
    }

    let mut graphics = state.enemy_set;
    let mut last_bank = None;
    loop {
        let enemy = read.word(graphics)?;
        if enemy == u16::MAX {
            break;
        }
        last_bank = Some(read.byte(read.advance(RomAddress::new(0xa0, enemy), 0x38)?)?);
        let Some(next) = graphics.advance(4) else {
            return Ok(None);
        };
        graphics = next;
    }
    Ok(last_bank.map(|last| [u16::from(bank) << 8, u16::from(last), graphics.offset]))
}

fn preview(
    rom: Lorom<'_>,
    loaded: &crate::room::Room,
    start: &StartPlace,
    masks: [u16; 3],
) -> Result<data::assets::start::MapPreview, Refused> {
    use data::map::{MAP_ROWS, PAGE_COLUMNS};

    let read = Reader::new(rom, "opening HUD map preview");
    let maps = crate::map::load(rom).map_err(|error| error.in_record("opening HUD"))?;
    let area = types::Area::try_from(loaded.area).map_err(|_| read.refused(Why::Layout))?;
    let map = maps.get(area);
    let (horizontal_pixels, vertical_pixels) = start.her;
    let left = usize::from(loaded.map_position.x)
        .saturating_add(usize::from(horizontal_pixels / 256))
        .checked_sub(2)
        .ok_or_else(|| read.refused(Why::Layout))?;
    let top = usize::from(loaded.map_position.y).saturating_add(usize::from(vertical_pixels / 256));
    let columns = usize::from(PAGE_COLUMNS);
    let mut preview = std::array::repeat(std::array::repeat(None));
    let visible = preview
        .iter_mut()
        .zip(masks)
        .enumerate()
        .flat_map(|(row, (cells, mask))| {
            cells
                .iter_mut()
                .enumerate()
                .filter(move |(x, _)| mask & (0x8000 >> x) != 0)
                .map(move |(x, cell)| ((left.saturating_add(x), top.saturating_add(row)), cell))
        });
    for ((x, y), cell) in visible {
        if x >= columns || y >= usize::from(MAP_ROWS) {
            return Err(read.refused(Why::Layout));
        }
        let look = map.picture(x, y).ok_or_else(|| read.refused(Why::Layout))?;
        *cell = Some(look);
    }
    Ok(preview)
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
