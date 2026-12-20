pub mod vent;

use crate::art::Depth;
use crate::frames::FrameList;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use actors::shaft::look::{AlternatingLook, FigureId};
use actors::shaft::overlay::OverlayProgram;
use actors::shaft::pad::PadProgram;
use data::assets::shaft::{PlatformTile, ROTATION_SAMPLES, RotationSample, Shaft};
use data::spritemap::SpriteFigure;

const OVERLAY_RADIUS: RomAddress = RomAddress::new(0xa0, 0xe247);
const OVERLAY: RomAddress = RomAddress::new(0xb0, 0xc400);
const OVERLAY_TILES: usize = 32;
const DOOR_BANK: u8 = 0xa6;
const OVERLAY_LIST: u16 = 0xf610;
const OVERLAY_FIGURES: [(FigureId, u16, usize); 2] = [
    (FigureId(1), 0xf921, 12),
    (FigureId(2), crate::actors::LEFT_CLOSED_FIGURE, 8),
];
const PAD_BANK: u8 = 0x86;
const PAD_ART_BANK: u8 = 0x8d;
const PAD_LIST: u16 = 0xa28d;
const PAD_FIGURES: [(AlternatingLook, u16); 2] = [
    (AlternatingLook::First, 0xb1ba),
    (AlternatingLook::Second, 0xb1d0),
];
const PLATFORM: RomAddress = RomAddress::new(0xa6, 0xf918);
const ROTATION: RomAddress = RomAddress::new(0x89, 0xad5f);

pub fn import(rom: Lorom<'_>) -> Result<Shaft, Refused> {
    let read = Reader::new(rom, "shaft overlay strip");
    let overlay = read.sheet(OVERLAY, Depth::Four, OVERLAY_TILES)?;
    let platform = read.record("shaft platform looks");
    let looks = [PLATFORM, platform.advance(PLATFORM, 4)?];
    let [first, second] =
        looks.map(|source| platform.array::<4>(source).map(|row| row.map(PlatformTile)));
    let platform = [first?, second?];

    let mut rotation = [RotationSample::default(); ROTATION_SAMPLES];
    let (samples, _) = read
        .record("shaft rotation track")
        .bytes(ROTATION, ROTATION_SAMPLES * 6)?
        .as_chunks::<6>();
    for (
        sample,
        &[
            hold_lo,
            hold_hi,
            cross_lo,
            cross_hi,
            diagonal_lo,
            diagonal_hi,
        ],
    ) in rotation.iter_mut().zip(samples)
    {
        *sample = RotationSample {
            hold: u16::from_le_bytes([hold_lo, hold_hi]),
            cross: i16::from_le_bytes([cross_lo, cross_hi]),
            diagonal: i16::from_le_bytes([diagonal_lo, diagonal_hi]),
        };
    }

    Ok(Shaft {
        overlay,
        overlays: overlays(rom)?,
        overlay_radius: read.record("shaft overlay radius").word(OVERLAY_RADIUS)?,
        platform,
        rotation,
    })
}

fn overlays(rom: Lorom<'_>) -> Result<[(FigureId, SpriteFigure); 2], Refused> {
    let read = Reader::new(rom, "shaft overlay figures");
    let [whole, alternate] = OVERLAY_FIGURES.map(|(key, offset, pieces)| {
        let map = read.spritemap(RomAddress::new(DOOR_BANK, offset))?;
        if map.entries.len() != pieces {
            return Err(read.refused(Why::Layout));
        }
        Ok((
            key,
            map.wrapping_figure()
                .ok_or_else(|| read.refused(Why::Range))?,
        ))
    });
    Ok([whole?, alternate?])
}

pub fn overlay_program(rom: Lorom<'_>) -> Result<OverlayProgram, Refused> {
    let read = Reader::new(rom, "shaft overlay program");
    let mut list = FrameList::new(read, RomAddress::new(DOOR_BANK, OVERLAY_LIST), 0, DOOR_BANK);
    list.expect_words([0xf68b])?;
    let first = list.place().offset;
    let frame = list.frame()?;
    list.expect_words([0x80ed, first])?;
    let figure = OVERLAY_FIGURES
        .into_iter()
        .find(|(_, offset, _)| *offset == frame.picture.offset)
        .map(|(key, _, _)| key)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(OverlayProgram::new(figure, frame.frames(read)?))
}

pub fn pad_program(rom: Lorom<'_>) -> Result<PadProgram, Refused> {
    let read = Reader::new(rom, "elevator pad program");
    let mut list = FrameList::new(read, RomAddress::new(PAD_BANK, PAD_LIST), 0, PAD_ART_BANK);
    let mut show = || {
        let frame = list.frame()?;
        let look = PAD_FIGURES
            .into_iter()
            .find(|(_, offset)| *offset == frame.picture.offset)
            .map(|(look, _)| look)
            .ok_or_else(|| read.refused(Why::Unknown))?;
        let hold = frame.frames(read)?;
        let map = read.spritemap(frame.picture)?;
        if map.entries.len() != 4 || map.figure().is_none() {
            return Err(read.refused(Why::Layout));
        }
        Ok((look, hold))
    };
    let first = show()?;
    let second = show()?;
    list.expect_words([0x81ab, PAD_LIST])?;
    Ok(PadProgram::new(first, [second]))
}

#[cfg(test)]
mod tests;
