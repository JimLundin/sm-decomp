pub mod vent;

use crate::art::Depth;
use crate::frames::FrameList;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use actors::shaft::look::{AlternatingLook, FigureId};
use actors::shaft::overlay::OverlayProgram;
use actors::shaft::pad::{PadFrame, PadProgram};
use data::assets::shaft::{
    OVERLAY_TILES, OverlayDrawing, PlatformTile, ROTATION_SAMPLES, RotationSample, Shaft,
};

const OVERLAY_RADIUS: RomAddress = RomAddress::new(0xa0, 0xe247);
const OVERLAY: RomAddress = RomAddress::new(0xb0, 0xc400);
const DOOR_BANK: u8 = 0xa6;
const OVERLAY_LIST: u16 = 0xf610;
struct OverlayFigure {
    id: FigureId,
    offset: u16,
    pieces: usize,
}

const OVERLAY_FIGURES: [OverlayFigure; 2] = [
    OverlayFigure {
        id: FigureId(1),
        offset: 0xf921,
        pieces: 12,
    },
    OverlayFigure {
        id: FigureId(2),
        offset: crate::actors::LEFT_CLOSED_FIGURE,
        pieces: 8,
    },
];
const PAD_BANK: u8 = 0x86;
const PAD_ART_BANK: u8 = 0x8d;
const PAD_LIST: u16 = 0xa28d;
struct PadFigure {
    look: AlternatingLook,
    offset: u16,
}

const PAD_FIGURES: [PadFigure; 2] = [
    PadFigure {
        look: AlternatingLook::First,
        offset: 0xb1ba,
    },
    PadFigure {
        look: AlternatingLook::Second,
        offset: 0xb1d0,
    },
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
    let platforms = [first?, second?];

    let rotation = rotation(read.record("shaft rotation track"))?;

    Ok(Shaft {
        overlay,
        overlays: overlays(rom)?,
        overlay_radius: read.record("shaft overlay radius").word(OVERLAY_RADIUS)?,
        platform: platforms,
        rotation,
    })
}

fn rotation(read: Reader<'_>) -> Result<[RotationSample; ROTATION_SAMPLES], Refused> {
    let records = read.records::<6>(ROTATION, ROTATION_SAMPLES)?;
    let samples: &[[u8; 6]; ROTATION_SAMPLES] =
        records.try_into().map_err(|_| read.refused(Why::Layout))?;
    Ok(samples.map(
        |[
            hold_lo,
            hold_hi,
            cross_lo,
            cross_hi,
            diagonal_lo,
            diagonal_hi,
        ]| RotationSample {
            hold: u16::from_le_bytes([hold_lo, hold_hi]),
            cross: i16::from_le_bytes([cross_lo, cross_hi]),
            diagonal: i16::from_le_bytes([diagonal_lo, diagonal_hi]),
        },
    ))
}

fn overlays(rom: Lorom<'_>) -> Result<[OverlayDrawing; 2], Refused> {
    let read = Reader::new(rom, "shaft overlay figures");
    let [whole, alternate] = OVERLAY_FIGURES.map(|figure| overlay(read, figure));
    Ok([whole?, alternate?])
}

fn overlay(
    read: Reader<'_>,
    OverlayFigure { id, offset, pieces }: OverlayFigure,
) -> Result<OverlayDrawing, Refused> {
    let map = read.spritemap(RomAddress::new(DOOR_BANK, offset))?;
    if map.entries.len() == pieces {
        Ok(OverlayDrawing {
            figure: id,
            drawing: map
                .wrapping_figure()
                .ok_or_else(|| read.refused(Why::Range))?,
        })
    } else {
        Err(read.refused(Why::Layout))
    }
}

pub fn overlay_program(rom: Lorom<'_>) -> Result<OverlayProgram, Refused> {
    let read = Reader::new(rom, "shaft overlay program");
    let mut list = FrameList::new(RomAddress::new(DOOR_BANK, OVERLAY_LIST), 0, DOOR_BANK);
    list.expect_words(read, [0xf68b])?;
    let first = list.place().offset;
    let frame = list.frame(read)?;
    list.expect_words(read, [0x80ed, first])?;
    let figure = OVERLAY_FIGURES
        .into_iter()
        .find(|figure| figure.offset == frame.picture.offset)
        .map(|figure| figure.id)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(OverlayProgram::new(figure, frame.frames(read)?))
}

pub fn pad_program(rom: Lorom<'_>) -> Result<PadProgram, Refused> {
    let read = Reader::new(rom, "elevator pad program");
    let mut list = FrameList::new(RomAddress::new(PAD_BANK, PAD_LIST), 0, PAD_ART_BANK);
    let first = pad_frame(read, &mut list)?;
    let second = pad_frame(read, &mut list)?;
    list.expect_words(read, [0x81ab, PAD_LIST])?;
    Ok(PadProgram::new(first, Vec::from([second])))
}

fn pad_frame(read: Reader<'_>, list: &mut FrameList) -> Result<PadFrame, Refused> {
    let frame = list.frame(read)?;
    let look = PAD_FIGURES
        .into_iter()
        .find(|figure| figure.offset == frame.picture.offset)
        .map(|figure| figure.look)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    let hold = frame.frames(read)?;
    let map = read.spritemap(frame.picture)?;
    if map.entries.len() != 4 || map.figure().is_none() {
        Err(read.refused(Why::Layout))
    } else {
        Ok(PadFrame { look, hold })
    }
}

#[cfg(test)]
mod tests;
