use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::flashback::Scene;
use data::assets::samus::{SpriteId, SpriteSheet};
use data::spritemap::Spritemap;
use scenes::flashback::{ClipImage, EncounterContent, RingLook, RingMotion};
use std::ops::Range;
use types::program::clip::{self, Clip};
use types::program::{Frames, Program, Row, Step, StepIndex};

const ART_BANK: u8 = 0x8c;
const PROGRAM_BANK: u8 = 0x8b;
enum MotionCommands {
    Fixed,
    BeginMoving,
}

struct ClipSource {
    span: Range<u16>,
    motion: MotionCommands,
}

const BRAIN: ClipSource = ClipSource {
    span: 0xcb05..0xcb19,
    motion: MotionCommands::Fixed,
};
const RETURN: ClipSource = ClipSource {
    span: 0xcb1f..0xcb33,
    motion: MotionCommands::Fixed,
};
const RING: ClipSource = ClipSource {
    span: 0xcdeb..0xce0d,
    motion: MotionCommands::BeginMoving,
};
const SMALL: ClipSource = ClipSource {
    span: 0xcdcb..0xcdeb,
    motion: MotionCommands::Fixed,
};
const LARGE: ClipSource = ClipSource {
    span: 0xcdab..0xcdcb,
    motion: MotionCommands::Fixed,
};
const NORMAL_BOSS: u16 = 0xe5c9;
const REPEAT: u16 = 0x94bc;
const BEGIN_MOVING: u16 = 0xb8c5;

pub fn load(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "flashback boss palette");
    let normal_palette = read.palette(Place::new(ART_BANK, NORMAL_BOSS))?;
    let brain = read_clip(read.record("flashback brain"), &BRAIN, |image, _| image)?;
    let returning = read.record("flashback returning brain");
    if read_clip(returning, &RETURN, |image, _| image)? == brain {
        Ok(())
    } else {
        Err(returning.refused(Why::Layout))
    }?;
    let DecodedClip {
        program: ring,
        art: ring_art,
    } = read_clip(read.record("flashback ring"), &RING, |image, motion| {
        Some(RingLook {
            image: image?,
            motion,
        })
    })?;
    let DecodedClip {
        program: small_burst,
        art: small_art,
    } = read_clip(read.record("flashback small burst"), &SMALL, |image, _| {
        Some(image)
    })?;
    let DecodedClip {
        program: large_burst,
        art: large_art,
    } = read_clip(read.record("flashback large burst"), &LARGE, |image, _| {
        Some(image)
    })?;
    let DecodedClip {
        program: brain_program,
        art: brain_art,
    } = brain;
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

#[derive(PartialEq)]
struct DecodedClip<T: Row> {
    program: Program<Clip<T>>,
    art: Vec<Spritemap>,
}

struct RepeatTarget {
    destination: u16,
    step: StepIndex,
}

enum ClipMotion {
    Fixed(RepeatTarget),
    Forming,
    Moving(RepeatTarget),
}

fn read_clip<T: Row>(
    read: Reader<'_>,
    source: &ClipSource,
    look: impl Fn(Option<ClipImage>, RingMotion) -> Option<T>,
) -> Result<DecodedClip<T>, Refused> {
    let ClipSource {
        span,
        motion: commands,
    } = source;
    let mut sheet = SheetBuilder::new(read);
    let mut list = FrameList::new(read, Place::new(PROGRAM_BANK, span.start), 0, ART_BANK);
    let mut rows = Vec::new();
    let mut motion = match commands {
        MotionCommands::Fixed => ClipMotion::Fixed(RepeatTarget {
            destination: span.start,
            step: StepIndex(0),
        }),
        MotionCommands::BeginMoving => ClipMotion::Forming,
    };
    let bad = || read.refused(Why::Layout);
    let repeat = loop {
        let at = list.place();
        if at.offset >= span.end {
            Err(bad())
        } else {
            Ok(())
        }?;
        let frame_motion = match motion {
            ClipMotion::Moving(_) => RingMotion::Moving,
            ClipMotion::Fixed(_) | ClipMotion::Forming => RingMotion::Forming,
        };
        match list.entry()? {
            Entry::Frame(frame) => {
                let hold = Frames::new(frame.duration(read)?.get()).ok_or_else(bad)?;
                let image = clip_image(read, &mut sheet, frame.picture, rows.len())?;
                rows.push(clip::show(look(image, frame_motion).ok_or_else(bad)?, hold));
            }
            Entry::Control(BEGIN_MOVING) => {
                let next = match (&motion, rows.as_slice()) {
                    (ClipMotion::Forming, [_, ..]) => read.advance(at, 2),
                    _ => Err(bad()),
                }?;
                motion = ClipMotion::Moving(RepeatTarget {
                    destination: next.offset,
                    step: StepIndex(rows.len()),
                });
                list = FrameList::new(read, next, 0, ART_BANK);
            }
            Entry::Control(REPEAT) => break at,
            Entry::Control(_) => return Err(bad()),
        }
    };
    let (ClipMotion::Fixed(target) | ClipMotion::Moving(target)) = motion else {
        return Err(bad());
    };
    if target.step >= StepIndex(rows.len())
        || read.advance(repeat, 4)?.offset != span.end
        || read.word(read.advance(repeat, 2)?)? != target.destination
    {
        Err(bad())
    } else {
        Ok(())
    }?;
    rows.push(Step::Goto(target.step));
    let crate::frames::FinishedSheet {
        sheet: SpriteSheet { sprites: art, .. },
        ..
    } = sheet.finish();
    Ok(DecodedClip {
        program: Program(rows),
        art,
    })
}

fn clip_image(
    read: Reader<'_>,
    sheet: &mut SheetBuilder<'_>,
    picture: Place,
    prior: usize,
) -> Result<Option<ClipImage>, Refused> {
    if picture.offset == 0 && prior > 0 {
        Ok(None)
    } else {
        let SpriteId(slot) = sheet.drawing(picture, read.name())?;
        let word = slot
            .checked_add(1)
            .and_then(|word| u8::try_from(word).ok())
            .ok_or_else(|| read.refused(Why::Range))?;
        Ok(Some(ClipImage(word)))
    }
}

#[cfg(test)]
mod tests;
