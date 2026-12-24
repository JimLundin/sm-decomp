use super::super::background::{Clip, TiledLayer};
use super::{ObservationLanes, Picture, native};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use data::assets::art::{BackgroundPriority, Cell};
use game::state::video::{CgramWord, Layer, Registers, Video};
use oracle_record::FrameRecord;
use std::ops::Range;

const RGB: u16 = 0x7fff;
#[derive(serde::Serialize)]
enum Ink {
    Transparent,
    Colour(u16),
}

#[derive(serde::Serialize)]
struct LetterDraw {
    pixels: Vec<Ink>,
    priority: Option<BackgroundPriority>,
}

pub(super) fn compare(
    picture: &Picture,
    phase: native::Phase,
    record: &FrameRecord,
    video: &Video,
) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
    let display = crate::ppu::registers(&record.ppu);
    if display.is_forced_blank() || display.brightness.0 == 0 {
        return Ok(ObservationLanes {
            expected: Vec::new(),
            actual: Vec::new(),
        });
    }

    let colours = video.memory.cgram.map(|CgramWord(word)| word);
    let original = Drawing {
        vram: &record.vram,
        colours: &record.cgram,
    };
    let produced = Drawing {
        vram: video.memory.vram.as_slice(),
        colours: &colours,
    };
    let footprint = &picture.footprint;
    let captions = footprint.captions(phase, picture.plane);
    let mut expected = Vec::new();
    let mut actual = Vec::new();
    if display.main_screen.contains(Layer::Bg1) {
        let plane = TiledLayer::from_screen(&display, 0)?;
        expected.push(letters(original, plane, &captions)?);
        actual.push(letters(produced, plane, &captions)?);
    }

    let art = background_reads(&display, original, &captions, footprint.loaded_art(phase))?;
    expected.push(artwork(original, &art)?);
    actual.push(artwork(produced, &art)?);
    Ok(ObservationLanes { expected, actual })
}

#[derive(Clone, Copy)]
struct Drawing<'a> {
    vram: &'a [u16],
    colours: &'a [u16],
}

impl Drawing<'_> {
    fn cell(self, at: usize) -> Result<Cell, Outcome> {
        self.vram
            .get(at)
            .copied()
            .map(Cell::from_tilemap_word)
            .ok_or_else(|| data_failure(None, "Ceres warning map"))
    }

    fn colour(self, slot: Option<usize>) -> Result<Ink, Outcome> {
        let Some(index) = slot else {
            return Ok(Ink::Transparent);
        };
        self.colours
            .get(index)
            .map(|word| Ink::Colour(word & RGB))
            .ok_or_else(|| data_failure(None, "warning colour"))
    }

    fn pixels(
        self,
        &ArtRead {
            cell,
            plane,
            ref shown,
        }: &ArtRead,
    ) -> Result<Vec<Ink>, Outcome> {
        shown
            .rows
            .clone()
            .flat_map(|y| shown.columns.clone().map(move |x| [x, y]))
            .map(|point| self.colour(plane.ink(self.vram, cell, point)?))
            .collect()
    }
}

fn letters(
    drawing: Drawing<'_>,
    plane: TiledLayer,
    positions: &[usize],
) -> Result<Observation, Outcome> {
    let mut letters = Vec::new();
    for &position in positions {
        let Some(shown) = plane.exposed(position) else {
            continue;
        };
        let cell = drawing.cell(position)?;
        let pixels = drawing.pixels(&ArtRead { cell, plane, shown })?;
        let priority = if pixels.iter().any(|ink| matches!(ink, Ink::Colour(_))) {
            Some(cell.priority)
        } else {
            None
        };
        letters.push(LetterDraw { pixels, priority });
    }
    Observation::encoded("ridley.warning.text", &letters)
}

struct ArtRead {
    cell: Cell,
    plane: TiledLayer,
    shown: Clip,
}

fn background_reads(
    display: &Registers,
    original: Drawing<'_>,
    captions: &[usize],
    loaded: &[Range<usize>],
) -> Result<Vec<ArtRead>, Outcome> {
    let mut reads = Vec::new();
    for (layer, name) in [Layer::Bg1, Layer::Bg2].into_iter().enumerate() {
        if !display.main_screen.contains(name) {
            continue;
        }
        let layer_captions = if name == Layer::Bg1 { captions } else { &[] };
        let plane = TiledLayer::from_screen(display, layer)?;
        reads.extend(background(plane, original, layer_captions, loaded)?);
    }
    Ok(reads)
}

fn background(
    plane: TiledLayer,
    original: Drawing<'_>,
    captions: &[usize],
    loaded: &[Range<usize>],
) -> Result<Vec<ArtRead>, Outcome> {
    let mut reads = Vec::new();
    for at in plane.map() {
        let Some(shown) = plane.exposed(at) else {
            continue;
        };
        let cell = original.cell(at)?;
        let address = plane.tile_address(cell.tile);
        if !captions.contains(&at) && loaded.iter().any(|span| span.contains(&address)) {
            reads.push(ArtRead { cell, plane, shown });
        }
    }
    Ok(reads)
}

fn artwork(drawing: Drawing<'_>, reads: &[ArtRead]) -> Result<Observation, Outcome> {
    let mut pixels = Vec::new();
    for read in reads {
        pixels.extend(drawing.pixels(read)?);
    }
    Observation::encoded("ridley.warning.art", &pixels)
}
