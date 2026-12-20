use crate::art::Depth;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::{Cell, TileSheet};
use data::assets::start::{NewGame, StartKey, StartPlace, Starts};
use data::room::{Area, DoorKey, RoomKey};
use types::NamedStart;

const AREAS: RomAddress = RomAddress::new(0x80, 0xc4b5);
const LIST_BANK: u8 = 0x80;
const LISTED: [Area; 8] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
    Area::Ceres,
    Area::Debug,
];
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
const NAMED: [(NamedStart, StartKey); 2] = [
    (NamedStart::LandingSite, LANDING_SITE),
    (NamedStart::StationStart, STATION_START),
];

pub fn import(rom: Lorom<'_>) -> Result<NewGame, Refused> {
    Ok(NewGame {
        her_row: Reader::new(rom, "new game Samus palette").palette(HER_ROW)?,
    })
}

pub fn starts(rom: Lorom<'_>) -> Result<Starts, Refused> {
    let read = Reader::new(rom, "load station lists");
    let lists: [u16; LISTED.len()] = read.word_array(AREAS)?;
    let mut places = Vec::new();
    for (&area, &first) in LISTED.iter().zip(&lists) {
        if area == Area::Debug {
            continue;
        }
        let end = lists
            .iter()
            .copied()
            .filter(|&other| other > first)
            .min()
            .ok_or_else(|| read.refused(Why::Layout))?;
        let span = end.wrapping_sub(first);
        if span % ENTRY != 0 {
            return Err(read.refused(Why::Layout));
        }
        let area_places = (0..span / ENTRY)
            .map(|number| place(read, StartKey { area, number }, first))
            .collect::<Result<Vec<_>, _>>()?;
        places.extend(area_places);
    }
    let starts = Starts {
        places,
        named: NAMED.to_vec(),
    };
    if NAMED.iter().any(|&(name, _)| starts.named(name).is_none()) {
        return Err(read.refused(Why::Unknown));
    }
    Ok(starts)
}

fn place(read: Reader<'_>, key: StartKey, list: u16) -> Result<StartPlace, Refused> {
    let at = read.advance(
        RomAddress::new(LIST_BANK, list),
        usize::from(key.number).wrapping_mul(usize::from(ENTRY)),
    )?;
    let [room, door, _, view_x, view_y, offset_y, offset_x] = read.word_array(at)?;
    Ok(StartPlace {
        key,
        room: RoomKey::from_room_pointer(room),
        doorway: match door {
            NO_DOOR => None,
            door => Some(DoorKey::from_door_pointer(door)),
        },
        view: (view_x, view_y),
        her: (
            view_x.wrapping_add(MIDDLE).wrapping_add(offset_x),
            view_y.wrapping_add(offset_y),
        ),
    })
}

pub fn beam_tiles(rom: Lorom<'_>) -> Result<TileSheet, Refused> {
    let read = Reader::new(rom, "new game beam tiles");
    let observed_source = data::dma::BEAM_TILE_SOURCE;
    if read.word(RomAddress::new(0x90, 0xc3b1))? != observed_source.offset {
        return Err(read.refused(Why::Layout));
    }
    let source = RomAddress::new(observed_source.bank, observed_source.offset);
    read.sheet(source, Depth::Four, 8)
}

#[cfg(test)]
mod tests;

pub fn hud(
    rom: Lorom<'_>,
    start: &StartPlace,
) -> Result<Option<data::assets::start::Hud>, Refused> {
    let loaded =
        crate::room::decode(rom, start.room).map_err(|error| error.in_record("opening HUD"))?;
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
    Ok(last_bank.map(|last_bank| [u16::from(bank) << 8, u16::from(last_bank), graphics.offset]))
}

fn preview(
    rom: Lorom<'_>,
    loaded: &crate::room::Room,
    start: &StartPlace,
    masks: [u16; 3],
) -> Result<data::assets::start::MapPreview, Refused> {
    use data::map::{MAP_ROWS, PAGE_COLUMNS};

    let read = Reader::new(rom, "opening HUD map preview");
    let map = crate::map::load(rom)
        .map_err(|error| error.in_record("opening HUD"))?
        .0
        .into_iter()
        .find(|map| map.area == loaded.area)
        .ok_or_else(|| read.refused(Why::Layout))?;
    let left = usize::from(loaded.map_position.x)
        .saturating_add(usize::from(start.her.0 / 256))
        .checked_sub(2)
        .ok_or_else(|| read.refused(Why::Layout))?;
    let top = usize::from(loaded.map_position.y).saturating_add(usize::from(start.her.1 / 256));
    let columns = usize::from(PAGE_COLUMNS);
    let mut preview = [[None; 5]; 3];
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
        let index = y.saturating_mul(columns).saturating_add(x);
        let look = map
            .tiles
            .get(index)
            .and_then(|&value| crate::hud::look(value))
            .ok_or_else(|| read.refused(Why::Layout))?;
        *cell = Some(look);
    }
    Ok(preview)
}

fn opening_frame(read: Reader<'_>) -> Result<[[Cell; 32]; 4], Refused> {
    const FRAME: RomAddress = RomAddress::new(0x80, 0x988b);
    let cells = read.cells(FRAME, 4 * 32)?;
    if cells.iter().any(|cell| !bool::from(cell.priority)) {
        return Err(read.refused(Why::Layout));
    }
    let (rows, _) = cells.as_chunks::<32>();
    rows.try_into().map_err(|_| read.refused(Why::Layout))
}
