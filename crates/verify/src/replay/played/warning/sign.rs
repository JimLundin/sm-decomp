use super::super::background::{Clip, TiledLayer};
use super::{ObservationLanes, Picture, ridley_warning_native};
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
    phase: ridley_warning_native::Phase,
    record: &FrameRecord,
    video: &Video,
) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
    let display = crate::ppu::registers(&record.ppu);
    if display.is_forced_blank() || display.brightness == game::state::video::Brightness(0) {
        Ok(ObservationLanes {
            expected: Vec::new(),
            actual: Vec::new(),
        })
    } else {
        compare_shown(picture, phase, record, video)
    }
}

fn compare_shown(
    picture: &Picture,
    phase: ridley_warning_native::Phase,
    record: &FrameRecord,
    video: &Video,
) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
    let display = crate::ppu::registers(&record.ppu);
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
    let [expected_text, actual_text] = text(&display, original, produced, &captions)?;

    let art = background_reads(&display, original, &captions, footprint.loaded_art(phase))?;
    let expected_art = artwork(original, &art)?;
    let actual_art = artwork(produced, &art)?;
    Ok(ObservationLanes {
        expected: expected_text.into_iter().chain([expected_art]).collect(),
        actual: actual_text.into_iter().chain([actual_art]).collect(),
    })
}

fn text(
    display: &Registers,
    original: Drawing<'_>,
    produced: Drawing<'_>,
    captions: &[usize],
) -> Result<[Option<Observation>; 2], Outcome> {
    if display.main_screen.contains(Layer::Bg1) {
        let plane = TiledLayer::from_screen(display, 0)?;
        Ok([
            Some(letters(original, plane, captions)?),
            Some(letters(produced, plane, captions)?),
        ])
    } else {
        Ok([None, None])
    }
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

    fn art_at(self, plane: TiledLayer, at: usize) -> Result<Option<ArtRead>, Outcome> {
        let Some(shown) = plane.exposed(at) else {
            return Ok(None);
        };
        let cell = self.cell(at)?;
        Ok(Some(ArtRead { cell, plane, shown }))
    }

    fn letter_at(self, plane: TiledLayer, position: usize) -> Result<Option<LetterDraw>, Outcome> {
        let Some(read) = self.art_at(plane, position)? else {
            return Ok(None);
        };
        let pixels = self.pixels(&read)?;
        let priority = if pixels.iter().any(|ink| matches!(ink, Ink::Colour(_))) {
            Some(read.cell.priority)
        } else {
            None
        };
        Ok(Some(LetterDraw { pixels, priority }))
    }

    fn pixels(self, read: &ArtRead) -> Result<Vec<Ink>, Outcome> {
        let cell = read.cell;
        let plane = read.plane;
        let shown = &read.shown;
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
    let letters: Result<Vec<LetterDraw>, Outcome> = positions
        .iter()
        .filter_map(|&position| drawing.letter_at(plane, position).transpose())
        .collect();
    Observation::encoded("ridley.warning.text", &letters?)
}

struct ArtRead {
    cell: Cell,
    plane: TiledLayer,
    shown: Clip,
}

impl ArtRead {
    fn background(self, at: usize, captions: &[usize], loaded: &[Range<usize>]) -> Option<Self> {
        let address = self.plane.tile_address(self.cell.tile);
        if !captions.contains(&at) && loaded.iter().any(|span| span.contains(&address)) {
            Some(self)
        } else {
            None
        }
    }
}

fn background_reads(
    display: &Registers,
    original: Drawing<'_>,
    captions: &[usize],
    loaded: &[Range<usize>],
) -> Result<Vec<ArtRead>, Outcome> {
    let layer_reads = |(layer, name)| {
        background(
            TiledLayer::from_screen(display, layer)?,
            original,
            layer_captions(name, captions),
            loaded,
        )
    };
    let layers = [Layer::Bg1, Layer::Bg2]
        .into_iter()
        .enumerate()
        .filter(|&(_, name)| display.main_screen.contains(name))
        .map(layer_reads)
        .collect::<Result<Vec<Vec<ArtRead>>, Outcome>>()?;
    Ok(layers.into_iter().flatten().collect())
}

fn layer_captions(name: Layer, captions: &[usize]) -> &[usize] {
    if name == Layer::Bg1 { captions } else { &[] }
}

fn background(
    plane: TiledLayer,
    original: Drawing<'_>,
    captions: &[usize],
    loaded: &[Range<usize>],
) -> Result<Vec<ArtRead>, Outcome> {
    plane
        .map()
        .filter_map(|at| match original.art_at(plane, at) {
            Ok(Some(art)) => art.background(at, captions, loaded).map(Ok),
            Ok(None) => None,
            Err(failure) => Some(Err(failure)),
        })
        .collect()
}

fn artwork(drawing: Drawing<'_>, reads: &[ArtRead]) -> Result<Observation, Outcome> {
    let pixels = reads
        .iter()
        .map(|read| drawing.pixels(read))
        .collect::<Result<Vec<Vec<Ink>>, Outcome>>()?;
    Observation::encoded(
        "ridley.warning.art",
        &pixels.into_iter().flatten().collect::<Vec<Ink>>(),
    )
}
