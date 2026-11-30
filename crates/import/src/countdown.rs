//! The countdown word and its ten digit drawings from bank 80.
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::countdown::{Figures, IndirectHdmaStart};
use data::spritemap::Spritemap;

/// Load the drawings used by the countdown picture.
///
/// # Errors
/// A map or pointer outside the player image is refused.
pub fn import(rom: Lorom<'_>) -> Result<Figures, Refused> {
    let read = Reader::new(rom, "countdown frame");
    let frame = read.spritemap(RomAddress::new(0x80, 0xa060))?;
    let read = read.record("countdown digit pointers");
    let pointers = read.word_array::<10>(RomAddress::new(0x80, 0x9fd4))?;
    let mut digits = std::array::from_fn(|_| Spritemap::default());
    for (index, (digit, pointer)) in digits.iter_mut().zip(pointers).enumerate() {
        let name = format!("countdown digit {index}");
        *digit = read
            .record(&name)
            .spritemap(RomAddress::new(0x80, pointer))?;
    }
    Ok(Figures { frame, digits })
}

/// Resolve a queued shaft platform map written to the low lane of Mode 7 VRAM.
///
/// # Errors
/// A source crossing the supplied player ROM bounds is rejected.
pub fn platform_tiles(rom: Lorom<'_>, source: RomAddress) -> Result<[u8; 4], Refused> {
    Reader::new(rom, "shaft platform tilemap").array(source)
}

/// Read the first indirect HDMA entry for a shaft channel.
///
/// # Errors
/// A source crossing the supplied player ROM bounds is rejected.
pub fn indirect_hdma_start(
    rom: Lorom<'_>,
    source: RomAddress,
) -> Result<IndirectHdmaStart, Refused> {
    indirect_start(Reader::new(rom, "shaft raster opening"), source)
}

fn indirect_start(read: Reader<'_>, source: RomAddress) -> Result<IndirectHdmaStart, Refused> {
    let [lines, low, high] = read.array(source)?;
    Ok(IndirectHdmaStart {
        source,
        lines,
        indirect_address: u16::from_le_bytes([low, high]),
    })
}

/// Import the haze, elevator mode split and HUD scroll programs of the return shaft.
///
/// # Errors
/// A spawn descriptor or table is invalid, or a table does not terminate in the visible frame.
pub fn shaft_raster(
    rom: Lorom<'_>,
) -> Result<[data::assets::countdown::IndirectHdmaProgram; 3], Refused> {
    const HAZE: RomAddress = RomAddress::new(0x88, 0xdddd);
    const ELEVATOR_MODE: RomAddress = RomAddress::new(0x88, 0xd92c);
    const HUD_SCROLL: RomAddress = RomAddress::new(0x88, 0xd869);
    let read = Reader::new(rom, "shaft haze raster");
    Ok([
        raster_program(read, HAZE, 17)?,
        raster_program(read.record("shaft elevator raster"), ELEVATOR_MODE, 10)?,
        raster_program(read.record("shaft HUD raster"), HUD_SCROLL, 8)?,
    ])
}

/// Import the direct main-screen layer table used in Ridley's room.
///
/// # Errors
/// The table is invalid, names an unsupported transfer, or runs past the visible frame.
pub fn ridley_main_screen(rom: Lorom<'_>) -> Result<data::dma::DirectHdmaProgram, Refused> {
    use data::dma::{BusAddress, DirectHdmaProgram};

    let read = Reader::new(rom, "Ceres Ridley main screen raster");
    let spawn = RomAddress::new(0x88, 0xd8ea);
    let [control, destination, low, high] = read.array(spawn)?;
    if control != 0 || destination != 0x2c {
        return Err(read.refused(Why::Layout));
    }
    let script = RomAddress::new(spawn.bank, u16::from_le_bytes([low, high]));
    let address = read.word(read.advance(script, 5)?)?;
    let table = RomAddress::new(read.byte(read.advance(script, 2)?)?, address);
    let mut cursor = table;
    let mut visible = 0u16;
    while visible < 224 {
        let lines = read.byte(cursor)?;
        if lines == 0 && visible > 0 {
            return Ok(DirectHdmaProgram {
                control,
                destination,
                source: BusAddress {
                    bank: table.bank,
                    offset: table.offset,
                },
                terminal_cursor: read.advance(cursor, 1)?.offset,
            });
        }
        if lines == 0 || lines > 127 {
            return Err(read.refused(Why::Layout));
        }
        visible = visible.saturating_add(u16::from(lines));
        cursor = read.advance(cursor, 2)?;
    }
    Err(read.refused(Why::Layout))
}

fn raster_program(
    read: Reader<'_>,
    spawn: RomAddress,
    table_pointer_offset: usize,
) -> Result<data::assets::countdown::IndirectHdmaProgram, Refused> {
    use data::assets::countdown::IndirectHdmaProgram;

    let [control, destination, script_low, script_high] = read.array(spawn)?;
    if control & 0x40 == 0 {
        return Err(read.refused(Why::Layout));
    }
    let script = RomAddress::new(spawn.bank, u16::from_le_bytes([script_low, script_high]));
    let table_bank = read.byte(read.advance(script, 2)?)?;
    let data_bank = read.byte(read.advance(script, 5)?)?;
    let table_register = read.advance(script, table_pointer_offset)?;
    let table = RomAddress::new(table_bank, read.word(table_register)?);
    let opening = indirect_start(read, table)?;
    if opening.lines == 0 {
        return Err(read.refused(Why::Layout));
    }

    let mut cursor = table;
    let mut lines = 0u16;
    // Fixed Ceres is a 224-line mode and these three tables all reach a terminator.
    while lines < 224 {
        let header = read.byte(cursor)?;
        if header == 0 {
            let terminal_address =
                u16::from_le_bytes([header, read.byte(read.advance(cursor, 1)?)?]);
            return Ok(IndirectHdmaProgram {
                control,
                destination,
                data_bank,
                opening,
                terminal_address,
                terminal_cursor: read.advance(cursor, 2)?.offset,
            });
        }
        let line_count = header & 0x7f;
        lines = lines.saturating_add(if line_count == 0 {
            128
        } else {
            u16::from(line_count)
        });
        cursor = read.advance(cursor, 3)?;
    }
    Err(read.refused(Why::Layout))
}

/// The tilemap selected by the escape shaft's room effects.
///
/// # Errors
/// Returns a refusal if the selected graphics are outside the ROM.
pub fn shaft_effects(rom: Lorom<'_>) -> Result<Vec<u16>, Refused> {
    Reader::new(rom, "escape shaft effects tilemap").words(RomAddress::new(0x8a, 0xb279), 0x420)
}
