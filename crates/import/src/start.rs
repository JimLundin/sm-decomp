use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::Cell;
use data::assets::start::NewGame;
use data::room::RoomKey;

const AREAS: RomAddress = RomAddress::new(0x80, 0xc4b5);
const CERES: usize = 6;
const ROOM: usize = 0;
const VIEW_X: usize = 6;
const VIEW_Y: usize = 8;
const OFFSET_Y: usize = 10;
const OFFSET_X: usize = 12;
const ENTRY: usize = 14;
const HER_ROW: RomAddress = RomAddress::new(0x9a, 0x8180);
const MIDDLE: u16 = 0x80;
const STATION: u16 = 0;

pub fn import(rom: Lorom<'_>) -> Result<NewGame, Refused> {
    let read = Reader::new(rom, "new game starting station");
    let list = read.word(read.advance(AREAS, CERES * 2)?)?;
    let first = RomAddress::new(0x80, list);
    let start = read.advance(first, usize::from(STATION) * ENTRY)?;
    let view = (
        read.word(read.advance(start, VIEW_X)?)?,
        read.word(read.advance(start, VIEW_Y)?)?,
    );
    Ok(NewGame {
        room: RoomKey::from_room_pointer(read.word(read.advance(start, ROOM)?)?),
        view,
        her: (
            view.0
                .wrapping_add(MIDDLE)
                .wrapping_add(read.word(read.advance(start, OFFSET_X)?)?),
            view.1
                .wrapping_add(read.word(read.advance(start, OFFSET_Y)?)?),
        ),
        station: STATION,
        her_row: read.record("new game Samus palette").palette(HER_ROW)?,
    })
}

pub fn beam_tiles(rom: Lorom<'_>) -> Result<(data::dma::BusAddress, Vec<u16>), Refused> {
    let read = Reader::new(rom, "new game beam tiles");
    let source = RomAddress::new(0x9a, read.word(RomAddress::new(0x90, 0xc3b1))?);
    let words = read.words(source, 0x80)?;
    Ok((
        data::dma::BusAddress {
            bank: source.bank,
            offset: source.offset,
        },
        words,
    ))
}

#[cfg(test)]
mod tests;

pub fn hud(rom: Lorom<'_>, start: &NewGame) -> Result<Option<data::assets::start::Hud>, Refused> {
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
    start: &NewGame,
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
    for (y, (row, mask)) in preview.iter_mut().zip(masks).enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            if mask & (0x8000 >> x) != 0 {
                let x = left.saturating_add(x);
                let y = top.saturating_add(y);
                if x >= columns || y >= usize::from(MAP_ROWS) {
                    return Err(read.refused(Why::Layout));
                }
                let index = y.saturating_mul(columns).saturating_add(x);
                let value = map
                    .tiles
                    .get(index)
                    .ok_or_else(|| read.refused(Why::Layout))?;
                *cell = Some(crate::hud::look(*value).ok_or_else(|| read.refused(Why::Layout))?);
            }
        }
    }
    Ok(preview)
}

fn opening_frame(read: Reader<'_>) -> Result<[[Cell; 32]; 4], Refused> {
    const FRAME: RomAddress = RomAddress::new(0x80, 0x988b);
    let cells = read.cells(FRAME, 4 * 32)?;
    if cells.iter().any(|cell| !cell.priority) {
        return Err(read.refused(Why::Layout));
    }
    let (rows, _) = cells.as_chunks::<32>();
    rows.try_into().map_err(|_| read.refused(Why::Layout))
}
