use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::flashback::Scene;
use data::spritemap::Spritemap;
use scenes::flashback::{ClipImage, EncounterContent, RingLook, RingMotion};
use std::ops::Range;
use types::program::clip::{self, Clip};
use types::program::{Frames, Program, Row, Step, StepIndex};

const ART_BANK: u8 = 0x8c;
const PROGRAM_BANK: u8 = 0x8b;
const BRAIN: Range<u16> = 0xcb05..0xcb19;
const RETURN: Range<u16> = 0xcb1f..0xcb33;
const RING: Range<u16> = 0xcdeb..0xce0d;
const SMALL: Range<u16> = 0xcdcb..0xcdeb;
const LARGE: Range<u16> = 0xcdab..0xcdcb;
const NORMAL_BOSS: u16 = 0xe5c9;
const REPEAT: u16 = 0x94bc;
const BEGIN_MOVING: u16 = 0xb8c5;

pub fn load(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "flashback boss palette");
    let normal_palette = read.palette(Place::new(ART_BANK, NORMAL_BOSS))?;
    let brain = read_clip(read.record("flashback brain"), BRAIN, |image, _| image)?;
    let returning = read.record("flashback returning brain");
    if read_clip(returning, RETURN, |image, _| image)? != brain {
        return Err(returning.refused(Why::Layout));
    }
    let (ring, ring_art) = read_clip(read.record("flashback ring"), RING, |image, motion| {
        Some(RingLook {
            image: image?,
            motion,
        })
    })?;
    let (small_burst, small_art) =
        read_clip(read.record("flashback small burst"), SMALL, |image, _| {
            Some(image)
        })?;
    let (large_burst, large_art) =
        read_clip(read.record("flashback large burst"), LARGE, |image, _| {
            Some(image)
        })?;
    let (brain_program, brain_art) = brain;
    Ok(Scene {
        scene: EncounterContent {
            normal_palette,
            brain: brain_program,
            ring,
            small_burst,
            large_burst,
        },
        art: data::assets::flashback::Art {
            brain: brain_art,
            ring: ring_art,
            small_burst: small_art,
            large_burst: large_art,
        },
    })
}

struct RepeatTarget {
    destination: u16,
    step: StepIndex,
}

fn read_clip<T: Row>(
    read: Reader<'_>,
    span: Range<u16>,
    look: impl Fn(Option<ClipImage>, RingMotion) -> Option<T>,
) -> Result<(Program<Clip<T>>, Vec<Spritemap>), Refused> {
    let mut sheet = SheetBuilder::new(read);
    let mut list = FrameList::new(read, Place::new(PROGRAM_BANK, span.start), 0, ART_BANK);
    let mut rows = Vec::new();
    let mut moving = None;
    let bad = || read.refused(Why::Layout);
    let repeat = loop {
        let at = list.place();
        if at.offset >= span.end {
            return Err(bad());
        }
        let motion = if moving.is_some() {
            RingMotion::Moving
        } else {
            RingMotion::Forming
        };
        match list.entry()? {
            Entry::Frame(frame) => {
                let hold = Frames::new(frame.duration(read)?.get()).ok_or_else(bad)?;
                let image = clip_image(read, &mut sheet, frame.picture, rows.len())?;
                rows.push(clip::show(look(image, motion).ok_or_else(bad)?, hold));
            }
            Entry::Control(BEGIN_MOVING)
                if span == RING && moving.is_none() && !rows.is_empty() =>
            {
                let next = read.advance(at, 2)?;
                moving = Some(RepeatTarget {
                    destination: next.offset,
                    step: StepIndex(rows.len()),
                });
                list = FrameList::new(read, next, 0, ART_BANK);
            }
            Entry::Control(REPEAT) => break at,
            Entry::Control(_) => return Err(bad()),
        }
    };
    let fallback = RepeatTarget {
        destination: span.start,
        step: StepIndex(0),
    };
    let target = moving.as_ref().unwrap_or(&fallback);
    if (span == RING) != moving.is_some()
        || target.step.0 >= rows.len()
        || read.advance(repeat, 4)?.offset != span.end
        || read.word(read.advance(repeat, 2)?)? != target.destination
    {
        return Err(bad());
    }
    rows.push(Step::Goto(target.step));
    Ok((Program(rows), sheet.finish().0.sprites))
}

fn clip_image(
    read: Reader<'_>,
    sheet: &mut SheetBuilder<'_>,
    picture: Place,
    prior: usize,
) -> Result<Option<ClipImage>, Refused> {
    if picture.offset == 0 && prior > 0 {
        return Ok(None);
    }
    let id = sheet.drawing(picture, read.name())?;
    let image =
        id.0.checked_add(1)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| read.refused(Why::Range))?;
    Ok(Some(ClipImage(image)))
}

#[cfg(test)]
mod tests;
