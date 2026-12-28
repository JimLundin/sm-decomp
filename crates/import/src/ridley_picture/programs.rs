use super::{BABIES, BANK, BODIES};
use crate::actors::baby_sets;
use crate::frames::FrameList;
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use actors::bosses::ridley::baby::{
    BabyChoice, BabyColours, BabyFigure, BabyProgram, BabyShow, BabySignal,
};
use actors::bosses::ridley::picture_program::{
    PictureFamily, PictureHold, PictureSignal, RidleyPictureShow, RidleyPictures, RoarPresence,
};
use types::Pair;
use types::program::{Frames, Program, Step, StepIndex};

const FACE: u16 = 0xe517;
const SLEEP: u16 = 0x812f;
const ROAR_START: u16 = 0xe690;
const ROAR_END: u16 = 0xe6ae;
const TAKEOFF_START: u16 = 0xe91d;
const TAKEOFF_END: u16 = 0xe945;
const CUE_ROAR: u16 = 0xe4be;
const QUIET: u16 = 0xe4ca;
const HOP: u16 = 0xe51f;
const LIFT: u16 = 0xe969;
const RUN_LIFT: u16 = 0xa6af;
const LOAD_IMMEDIATE: u8 = 0xa9;
const STORE_ABSOLUTE: u8 = 0x8d;
const RETURN_LONG: u8 = 0x6b;
const ACTOR_ROUTINE: u16 = 0x0fa8;
const VERTICAL_SPEED: u16 = 0x0fac;

const BABY_ENTRY: u16 = 0xbf31;
const BABY_CHOICE: u16 = 0xbf59;
const MOVING: u16 = 0xbff2;
const CHOOSE_CRY: u16 = 0xbfc9;
const COLOURS: u16 = 0xbfe1;
const BABY_GOTO: u16 = 0xbff8;

pub(super) fn pictures(rom: Lorom<'_>) -> Result<RidleyPictures, Refused> {
    let read = Reader::new(rom, "Ceres Ridley picture programs");
    let roar = roar(read.record("Ceres Ridley roar program"))?;
    let takeoff = takeoff(read.record("Ceres Ridley takeoff program"))?;
    RidleyPictures::new(roar, takeoff).ok_or_else(|| read.refused(Why::Layout))
}

fn roar(read: Reader<'_>) -> Result<Program<PictureFamily>, Refused> {
    let mut list = FrameList::new(Place::new(BANK, ROAR_START), 0, BANK);
    list.expect_words(read, [FACE, ROAR_END])?;
    let first = show(read, &mut list, RoarPresence::Quiet)?.step();
    list.expect_words(read, [CUE_ROAR])?;
    let opening = show(read, &mut list, RoarPresence::Voiced)?.step();
    let wide = show(read, &mut list, RoarPresence::Voiced)?.step();
    let closing = show(read, &mut list, RoarPresence::Voiced)?.step();
    list.expect_words(read, [QUIET])?;
    let end = settled(read, &mut list, ROAR_END)?;
    Ok(Program(::std::vec::Vec::from([
        first,
        Step::Signal(PictureSignal::Roar),
        opening,
        wide,
        closing,
        end,
    ])))
}

fn takeoff(read: Reader<'_>) -> Result<Program<PictureFamily>, Refused> {
    let mut list = FrameList::new(Place::new(BANK, TAKEOFF_START), 0, BANK);
    list.expect_words(read, [FACE, TAKEOFF_END])?;
    let first = show(read, &mut list, RoarPresence::Quiet)?.step();
    let mut rows = Vec::from([first]);
    for _ in 0..2 {
        list.expect_words(read, [HOP])?;
        let [x, y] = list.words::<2>(read)?.map(u16::cast_signed);
        rows.push(Step::Signal(PictureSignal::Hop(Pair { x, y })));
        rows.push(show(read, &mut list, RoarPresence::Quiet)?.step());
    }
    list.expect_words(read, [LIFT])?;
    let lift_handler = Place::new(BANK, LIFT);
    if read.operand(lift_handler, LOAD_IMMEDIATE)? != RUN_LIFT
        || read.operand(read.advance(lift_handler, 3)?, STORE_ABSOLUTE)? != ACTOR_ROUTINE
        || read.operand(read.advance(lift_handler, 9)?, STORE_ABSOLUTE)? != VERTICAL_SPEED
        || read.byte(read.advance(lift_handler, 12)?)? != RETURN_LONG
    {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let velocity = read.operand(read.advance(lift_handler, 6)?, LOAD_IMMEDIATE)?;
    rows.push(Step::Signal(PictureSignal::Lift(velocity.cast_signed())));
    rows.push(show(read, &mut list, RoarPresence::Quiet)?.step());
    rows.push(settled(read, &mut list, TAKEOFF_END)?);
    Ok(Program(rows))
}

struct TimedShow {
    shows: RidleyPictureShow,
    duration: Frames,
}

impl TimedShow {
    const fn step(self) -> Step<PictureFamily> {
        Step::Show {
            shows: self.shows,
            hold: PictureHold::Timed(self.duration),
        }
    }
}

fn show(
    read: Reader<'_>,
    list: &mut FrameList,
    roaring: RoarPresence,
) -> Result<TimedShow, Refused> {
    let frame = list.frame(read)?;
    let look = BODIES
        .into_iter()
        .find(|entry| entry.left == frame.picture.offset)
        .map(|entry| entry.look)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(TimedShow {
        shows: RidleyPictureShow { look, roaring },
        duration: frame.frames(read)?,
    })
}

fn settled(
    read: Reader<'_>,
    list: &mut FrameList,
    end: u16,
) -> Result<Step<PictureFamily>, Refused> {
    let TimedShow { shows, .. } = show(read, list, RoarPresence::Quiet)?;
    list.expect_words(read, [SLEEP])?;
    if list.place().offset == end {
        Ok(Step::Show {
            shows,
            hold: PictureHold::Settled,
        })
    } else {
        Err(read.refused(Why::Layout))
    }
}

pub(super) fn baby(rom: Lorom<'_>) -> Result<BabyProgram, Refused> {
    let read = Reader::new(rom, "Ceres held baby program");
    let mut list = FrameList::new(Place::new(BANK, BABY_ENTRY), 0, BANK);
    let mut rows = Vec::new();
    for index in 0..8 {
        if index == 0 || index == 4 {
            list.expect_words(read, [MOVING, BABY_CHOICE])?;
        }
        rows.push(baby_show(read, &mut list, BabyFigure::Fidget(index))?);
    }
    if list.place().offset == BABY_CHOICE {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    list.expect_words(read, [CHOOSE_CRY, BABY_ENTRY])?;
    let first = StepIndex(0);
    rows.push(Step::Family(BabyChoice {
        odd: first,
        even: StepIndex(rows.len()).next(),
    }));
    rows.push(Step::Signal(BabySignal::Cry));
    let palette_addresses = baby_sets();
    for index in 0..12 {
        list.expect_words(read, [COLOURS])?;
        let [offset] = list.words(read)?;
        let colours = baby_palette_key(&palette_addresses, offset)
            .ok_or_else(|| read.refused(Why::Unknown))?;
        rows.push(Step::Signal(BabySignal::Colours(colours)));
        rows.push(baby_show(read, &mut list, BabyFigure::Glow(index))?);
    }
    list.expect_words(
        read,
        [
            COLOURS,
            palette_addresses[BabyColours::Rest].offset,
            MOVING,
            BABY_CHOICE,
            BABY_GOTO,
            BABY_ENTRY,
        ],
    )?;
    if list.place().offset == CHOOSE_CRY {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    rows.extend([
        Step::Signal(BabySignal::Colours(BabyColours::Rest)),
        Step::Goto(first),
    ]);
    BabyProgram::new(Program(rows)).ok_or_else(|| read.refused(Why::Layout))
}

fn baby_palette_key(
    palettes: &enum_map::EnumMap<BabyColours, crate::rom::RomAddress>,
    offset: u16,
) -> Option<BabyColours> {
    palettes.iter().find_map(|(colours, address)| {
        if address.offset == offset {
            Some(colours)
        } else {
            None
        }
    })
}

fn baby_show(
    read: Reader<'_>,
    list: &mut FrameList,
    figure: BabyFigure,
) -> Result<Step<actors::bosses::ridley::baby::BabyFamily>, Refused> {
    let frame = list.frame(read)?;
    let look = BABIES
        .into_iter()
        .find(|entry| entry.offset == frame.picture.offset)
        .map(|entry| entry.look)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(Step::Show {
        shows: BabyShow { figure, look },
        hold: frame.frames(read)?,
    })
}

#[cfg(test)]
mod tests;
