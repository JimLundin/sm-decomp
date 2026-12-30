use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use data::assets::flashback::Scene;
use data::assets::samus::{SpriteId, SpriteSheet};
use data::spritemap::Spritemap;
use scenes::flashback::{ClipImage, EncounterContent, RingLook, RingMotion};
use std::ops::Range;
use types::program::clip::{Clip, show};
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
    let normal_palette = read.palette(RomAddress::new(ART_BANK, NORMAL_BOSS))?;
    let brain = brain_clip(read)?;
    let DecodedClip {
        program: ring,
        art: ring_art,
    } = read_clip(read.record("flashback ring"), &RING, ring_look)?;
    let DecodedClip {
        program: small_burst,
        art: small_art,
    } = burst_clip(read, "flashback small burst", &SMALL)?;
    let DecodedClip {
        program: large_burst,
        art: large_art,
    } = burst_clip(read, "flashback large burst", &LARGE)?;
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

fn brain_clip(read: Reader<'_>) -> Result<DecodedClip<ClipImage>, Refused> {
    let brain = read_clip(read.record("flashback brain"), &BRAIN, drawn_image)?;
    let returning = read.record("flashback returning brain");
    if read_clip(returning, &RETURN, drawn_image)? == brain {
        Ok(brain)
    } else {
        Err(returning.refused(Why::Layout))
    }
}

fn burst_clip(
    read: Reader<'_>,
    record: &str,
    source: &ClipSource,
) -> Result<DecodedClip<Option<ClipImage>>, Refused> {
    read_clip(read.record(record), source, |image, _| Some(image))
}

const fn drawn_image(image: Option<ClipImage>, _: RingMotion) -> Option<ClipImage> {
    image
}

fn ring_look(image: Option<ClipImage>, motion: RingMotion) -> Option<RingLook> {
    Some(RingLook {
        image: image?,
        motion,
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
    let bad = || read.refused(Why::Layout);
    let mut walk = ClipWalk::new(source);
    let rows = std::iter::repeat(())
        .scan(&mut walk, |clip, ()| clip.next_frame(read).transpose())
        .map(|shown| shown.map(|row| look(row.image, row.motion).map(|it| show(it, row.hold))))
        .map(|step| step.and_then(|shows| shows.ok_or_else(|| read.refused(Why::Layout))))
        .collect::<Result<Vec<Step<Clip<T>>>, Refused>>()?;
    let repeat = walk.list.place();
    let (ClipMotion::Fixed(target) | ClipMotion::Moving(target)) = walk.motion else {
        return Err(bad());
    };
    if target.step >= StepIndex(rows.len())
        || read.advance(repeat, 4)?.offset != source.span.end
        || read.word(read.advance(repeat, 2)?)? != target.destination
    {
        Err(bad())
    } else {
        Ok(())
    }?;
    let crate::frames::FinishedSheet {
        sheet: SpriteSheet { sprites: art, .. },
        ..
    } = walk.sheet.finish();
    Ok(DecodedClip {
        program: Program(rows.into_iter().chain([Step::Goto(target.step)]).collect()),
        art,
    })
}

struct ShownFrame {
    image: Option<ClipImage>,
    motion: RingMotion,
    hold: Frames,
}

struct ClipWalk {
    list: FrameList,
    motion: ClipMotion,
    sheet: SheetBuilder,
    shown: usize,
    end: u16,
}

impl ClipWalk {
    fn new(source: &ClipSource) -> Self {
        let ClipSource {
            span,
            motion: commands,
        } = source;
        Self {
            list: FrameList::new(RomAddress::new(PROGRAM_BANK, span.start), 0, ART_BANK),
            motion: match commands {
                MotionCommands::Fixed => ClipMotion::Fixed(RepeatTarget {
                    destination: span.start,
                    step: StepIndex(0),
                }),
                MotionCommands::BeginMoving => ClipMotion::Forming,
            },
            sheet: SheetBuilder::default(),
            shown: 0,
            end: span.end,
        }
    }

    fn next_frame(&mut self, read: Reader<'_>) -> Result<Option<ShownFrame>, Refused> {
        let at = self.list.place();
        if at.offset >= self.end {
            Err(read.refused(Why::Layout))
        } else {
            Ok(())
        }?;
        match self.list.entry(read)? {
            Entry::Frame(frame) => self.show(read, &frame).map(Some),
            Entry::Control(BEGIN_MOVING) => self.begin_moving(read, at),
            Entry::Control(REPEAT) => Ok(None),
            Entry::Control(_) => Err(read.refused(Why::Layout)),
        }
    }

    fn show(
        &mut self,
        read: Reader<'_>,
        frame: &crate::frames::Frame,
    ) -> Result<ShownFrame, Refused> {
        let motion = match self.motion {
            ClipMotion::Moving(_) => RingMotion::Moving,
            ClipMotion::Fixed(_) | ClipMotion::Forming => RingMotion::Forming,
        };
        let hold =
            Frames::new(frame.duration(read)?.get()).ok_or_else(|| read.refused(Why::Layout))?;
        let image = clip_image(read, &mut self.sheet, frame.picture, self.shown)?;
        self.shown = self.shown.saturating_add(1);
        Ok(ShownFrame {
            image,
            motion,
            hold,
        })
    }

    fn begin_moving(
        &mut self,
        read: Reader<'_>,
        at: RomAddress,
    ) -> Result<Option<ShownFrame>, Refused> {
        let next = match (&self.motion, self.shown) {
            (ClipMotion::Forming, 1..) => read.advance(at, 2),
            _ => Err(read.refused(Why::Layout)),
        }?;
        self.motion = ClipMotion::Moving(RepeatTarget {
            destination: next.offset,
            step: StepIndex(self.shown),
        });
        self.list = FrameList::new(next, 0, ART_BANK);
        self.next_frame(read)
    }
}

fn clip_image(
    read: Reader<'_>,
    sheet: &mut SheetBuilder,
    picture: RomAddress,
    prior: usize,
) -> Result<Option<ClipImage>, Refused> {
    if picture.offset == 0 && prior > 0 {
        Ok(None)
    } else {
        let SpriteId(slot) = sheet.drawing(read, picture)?;
        let word = slot
            .checked_add(1)
            .and_then(|word| u8::try_from(word).ok())
            .ok_or_else(|| read.refused(Why::Range))?;
        Ok(Some(ClipImage(word)))
    }
}

#[cfg(test)]
mod tests;
