use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use data::assets::art::{AffineTileIndex, Colour};
use data::assets::ridley_flyby::{
    Art, BABY_PATCHES, Flyby, MAP_SIDE, MapPatch, PathPicture, WING_PATCHES,
};
use data::assets::world::Pair;

const BANK: u8 = 0xa6;
const ZOOM: u16 = 0xae4d;
const X_SHIFT: u16 = 0xb00f;
const Y_SHIFT: u16 = 0xaf2f;
const BODY: u16 = 0xb107;
const BABY: u16 = 0xacda;
const WINGS: u16 = 0xad45;
const PICTURES: usize = 112;
const DESCRIPTOR_BYTES: usize = 9;
const SIDE: u16 = u16::from_le_bytes([MAP_SIDE, 0]);
const MAP_CELLS: u16 = SIDE * SIDE;

pub fn import(rom: Lorom<'_>) -> Result<Flyby, Refused> {
    let read = Reader::new(rom, "Ceres flyby path");
    let path = (0..PICTURES)
        .map(|picture| path_picture(read, picture))
        .collect::<Result<Vec<PathPicture>, Refused>>()?;
    if read.word(read.advance(RomAddress::new(BANK, ZOOM), PICTURES.saturating_mul(2))?)?
        == u16::MAX
    {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    let body_reader = read.record("Ceres flyby body colours");
    let body = (0..9)
        .map(|set| body_colours(body_reader, set))
        .collect::<Result<Vec<[Colour; 15]>, Refused>>()?
        .try_into()
        .map_err(|_| body_reader.refused(Why::Layout))?;
    Ok(Flyby {
        path,
        body,
        art: Art {
            baby: looks(body_reader.record("Ceres flyby baby"), BABY, BABY_PATCHES)?,
            wings: looks(body_reader.record("Ceres flyby wings"), WINGS, WING_PATCHES)?,
        },
    })
}

fn path_picture(read: Reader<'_>, picture: usize) -> Result<PathPicture, Refused> {
    let offset = picture.saturating_mul(2);
    let zoom = Some(read.word(read.advance(RomAddress::new(BANK, ZOOM), offset)?)?)
        .filter(|zoom| zoom <= &2048)
        .ok_or_else(|| read.refused(Why::Layout))?;
    let shift = |table| {
        read.word(read.advance(RomAddress::new(BANK, table), offset)?)
            .map(u16::cast_signed)
    };
    Ok(PathPicture {
        shift: Pair {
            x: shift(X_SHIFT)?.wrapping_neg(),
            y: shift(Y_SHIFT)?,
        },
        zoom,
    })
}

fn body_colours(read: Reader<'_>, set: usize) -> Result<[Colour; 15], Refused> {
    read.colours(read.advance(RomAddress::new(BANK, BODY), set.saturating_mul(32))?)
}

fn look_patches(
    read: Reader<'_>,
    table: u16,
    writes: usize,
    look: usize,
) -> Result<Vec<MapPatch>, Refused> {
    let pointer = read.word(read.advance(RomAddress::new(BANK, table), look.saturating_mul(2))?)?;
    let patches = (0..writes)
        .map(|index| tiles(read, pointer, index.saturating_mul(DESCRIPTOR_BYTES)))
        .collect::<Result<Vec<MapPatch>, Refused>>()?;
    let end = read.advance(
        RomAddress::new(BANK, pointer),
        writes.saturating_mul(DESCRIPTOR_BYTES),
    )?;
    match read.byte(end)? {
        0 => Ok(patches),
        _ => Err(read.refused(Why::Layout)),
    }
}

fn looks<const N: usize>(
    read: Reader<'_>,
    table: u16,
    writes: usize,
) -> Result<[Vec<MapPatch>; N], Refused> {
    (0..N)
        .map(|look| look_patches(read, table, writes, look))
        .collect::<Result<Vec<Vec<MapPatch>>, Refused>>()?
        .try_into()
        .map_err(|_| read.refused(Why::Layout))
}

fn tiles(read: Reader<'_>, table: u16, offset: usize) -> Result<MapPatch, Refused> {
    let bytes =
        read.array::<DESCRIPTOR_BYTES>(read.advance(RomAddress::new(BANK, table), offset)?)?;
    let [
        0x80,
        low,
        high,
        bank,
        count_low,
        count_high,
        start_low,
        start_high,
        0,
    ] = bytes
    else {
        return Err(read.refused(Why::Layout));
    };
    let count = u16::from_le_bytes([count_low, count_high]);
    let start = u16::from_le_bytes([start_low, start_high]);
    if count == 0 || !matches!(start.checked_add(count), Some(end) if end <= MAP_CELLS) {
        Err(read.refused(Why::Layout))
    } else {
        let source = crate::rom::address_from_long([low, high, bank]);
        Ok(MapPatch {
            first: Pair {
                x: u8::try_from(start % SIDE).map_err(|_| read.refused(Why::Layout))?,
                y: u8::try_from(start / SIDE).map_err(|_| read.refused(Why::Layout))?,
            },
            tiles: read
                .bytes(source, usize::from(count))?
                .iter()
                .copied()
                .map(AffineTileIndex)
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests;
