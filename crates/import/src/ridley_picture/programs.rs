use super::{BABIES, BANK, BODIES};
use crate::actors::BABY_SETS;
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
use types::program::{Program, Step, StepIndex};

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
    let mut list = FrameList::new(read, Place::new(BANK, ROAR_START), 0, BANK);
    list.expect_words([FACE, ROAR_END])?;
    let first = show(read, &mut list, RoarPresence::Quiet)?;
    list.expect_words([CUE_ROAR])?;
    let opening = show(read, &mut list, RoarPresence::Voiced)?;
    let wide = show(read, &mut list, RoarPresence::Voiced)?;
    let closing = show(read, &mut list, RoarPresence::Voiced)?;
    list.expect_words([QUIET])?;
    let end = settled(read, &mut list, ROAR_END)?;
    Ok(Program(vec![
        first,
        Step::Signal(PictureSignal::Roar),
        opening,
        wide,
        closing,
        end,
    ]))
}

fn takeoff(read: Reader<'_>) -> Result<Program<PictureFamily>, Refused> {
    let mut list = FrameList::new(read, Place::new(BANK, TAKEOFF_START), 0, BANK);
    list.expect_words([FACE, TAKEOFF_END])?;
    let first = show(read, &mut list, RoarPresence::Quiet)?;
    let mut rows = vec![first];
    for _ in 0..2 {
        list.expect_words([HOP])?;
        let [x, y] = list.words::<2>()?.map(u16::cast_signed);
        rows.push(Step::Signal(PictureSignal::Hop(Pair { x, y })));
        rows.push(show(read, &mut list, RoarPresence::Quiet)?);
    }
    list.expect_words([LIFT])?;
    let lift_handler = Place::new(BANK, LIFT);
    if read.operand(lift_handler, LOAD_IMMEDIATE)? != RUN_LIFT
        || read.operand(read.advance(lift_handler, 3)?, STORE_ABSOLUTE)? != ACTOR_ROUTINE
        || read.operand(read.advance(lift_handler, 9)?, STORE_ABSOLUTE)? != VERTICAL_SPEED
        || read.byte(read.advance(lift_handler, 12)?)? != RETURN_LONG
    {
        return Err(read.refused(Why::Layout));
    }
    let velocity = read.operand(read.advance(lift_handler, 6)?, LOAD_IMMEDIATE)?;
    rows.push(Step::Signal(PictureSignal::Lift(velocity.cast_signed())));
    rows.push(show(read, &mut list, RoarPresence::Quiet)?);
    rows.push(settled(read, &mut list, TAKEOFF_END)?);
    Ok(Program(rows))
}

fn show(
    read: Reader<'_>,
    list: &mut FrameList<'_>,
    roaring: RoarPresence,
) -> Result<Step<PictureFamily>, Refused> {
    let frame = list.frame()?;
    let look = BODIES
        .into_iter()
        .find(|(_, left, _)| *left == frame.picture.offset)
        .map(|(look, _, _)| look)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(Step::Show {
        shows: RidleyPictureShow { look, roaring },
        hold: PictureHold::Timed(frame.frames(read)?),
    })
}

fn settled(
    read: Reader<'_>,
    list: &mut FrameList<'_>,
    end: u16,
) -> Result<Step<PictureFamily>, Refused> {
    let Step::Show { shows, .. } = show(read, list, RoarPresence::Quiet)? else {
        return Err(read.refused(Why::Layout));
    };
    list.expect_words([SLEEP])?;
    if list.place().offset != end {
        return Err(read.refused(Why::Layout));
    }
    Ok(Step::Show {
        shows,
        hold: PictureHold::Settled,
    })
}

pub(super) fn baby(rom: Lorom<'_>) -> Result<BabyProgram, Refused> {
    let read = Reader::new(rom, "Ceres held baby program");
    let mut list = FrameList::new(read, Place::new(BANK, BABY_ENTRY), 0, BANK);
    let mut rows = Vec::new();
    for index in 0..8 {
        if index == 0 || index == 4 {
            list.expect_words([MOVING, BABY_CHOICE])?;
        }
        rows.push(baby_show(read, &mut list, BabyFigure::Fidget(index))?);
    }
    if list.place().offset != BABY_CHOICE {
        return Err(read.refused(Why::Layout));
    }
    list.expect_words([CHOOSE_CRY, BABY_ENTRY])?;
    let first = StepIndex(0);
    rows.push(Step::Family(BabyChoice {
        odd: first,
        even: StepIndex(rows.len()).next(),
    }));
    rows.push(Step::Signal(BabySignal::Cry));
    for index in 0..12 {
        list.expect_words([COLOURS])?;
        let [offset] = list.words()?;
        let palettes = [
            BabyColours::Rest,
            BabyColours::Glow1,
            BabyColours::Glow2,
            BabyColours::Glow3,
        ];
        let colours = BABY_SETS
            .into_iter()
            .zip(palettes)
            .find(|(at, _)| at.offset == offset)
            .map(|(_, colours)| colours)
            .ok_or_else(|| read.refused(Why::Unknown))?;
        rows.push(Step::Signal(BabySignal::Colours(colours)));
        rows.push(baby_show(read, &mut list, BabyFigure::Glow(index))?);
    }
    let [rest, ..] = BABY_SETS;
    list.expect_words([
        COLOURS,
        rest.offset,
        MOVING,
        BABY_CHOICE,
        BABY_GOTO,
        BABY_ENTRY,
    ])?;
    if list.place().offset != CHOOSE_CRY {
        return Err(read.refused(Why::Layout));
    }
    rows.extend([
        Step::Signal(BabySignal::Colours(BabyColours::Rest)),
        Step::Goto(first),
    ]);
    BabyProgram::new(Program(rows)).ok_or_else(|| read.refused(Why::Layout))
}

fn baby_show(
    read: Reader<'_>,
    list: &mut FrameList<'_>,
    figure: BabyFigure,
) -> Result<Step<actors::bosses::ridley::baby::BabyFamily>, Refused> {
    let frame = list.frame()?;
    let look = BABIES
        .into_iter()
        .find(|(_, source)| *source == frame.picture.offset)
        .map(|(look, _)| look)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    Ok(Step::Show {
        shows: BabyShow { figure, look },
        hold: frame.frames(read)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::{Rom, write_test_words};

    #[test]
    fn the_terminal_roar_show_must_lead_to_sleep() {
        let mut image = vec![0; Rom::SIZE];
        let at = Place::new(BANK, ROAR_START);
        let (_, map, _) = BODIES[0];
        let words = [
            FACE, ROAR_END, 11, map, CUE_ROAR, 13, map, 17, map, 19, map, QUIET, 23, map, SLEEP,
        ];
        write_test_words(&mut image, at, &words);
        let read = Reader::new(Lorom::new(&image), "test roar");
        assert!(matches!(
            roar(read).unwrap().0.last(),
            Some(Step::Show {
                hold: PictureHold::Settled,
                ..
            })
        ));

        write_test_words(&mut image, Place::new(BANK, ROAR_END - 2), &[CUE_ROAR]);
        let read = Reader::new(Lorom::new(&image), "test roar");
        assert_eq!(roar(read).unwrap_err().why, Why::Layout);
    }

    #[test]
    fn takeoff_reads_signed_motion_and_checks_the_lift_handler() {
        let mut image = vec![0; Rom::SIZE];
        let (_, map, _) = BODIES[0];
        let hop = Pair {
            x: -9_i16,
            y: 11_i16,
        };
        let words = [
            FACE,
            TAKEOFF_END,
            7,
            map,
            HOP,
            hop.x.cast_unsigned(),
            hop.y.cast_unsigned(),
            13,
            map,
            HOP,
            17,
            19,
            23,
            map,
            LIFT,
            27,
            map,
            31,
            map,
            SLEEP,
        ];
        write_test_words(&mut image, Place::new(BANK, TAKEOFF_START), &words);
        let lift_handler = Place::new(BANK, LIFT);
        let speed = -127_i16;
        for (relative, opcode, argument) in [
            (0, LOAD_IMMEDIATE, RUN_LIFT),
            (3, STORE_ABSOLUTE, ACTOR_ROUTINE),
            (6, LOAD_IMMEDIATE, speed.cast_unsigned()),
            (9, STORE_ABSOLUTE, VERTICAL_SPEED),
        ] {
            let at = lift_handler.advance(relative).unwrap();
            let index = Lorom::new(&image).file_offset(at).unwrap();
            image[index] = opcode;
            write_test_words(&mut image, at.advance(1).unwrap(), &[argument]);
        }
        let return_at = lift_handler.advance(12).unwrap();
        let return_index = Lorom::new(&image).file_offset(return_at).unwrap();
        image[return_index] = RETURN_LONG;
        let read = Reader::new(Lorom::new(&image), "test takeoff");
        let rows = takeoff(read).unwrap().0;
        assert!(rows.contains(&Step::Signal(PictureSignal::Hop(hop))));
        assert!(rows.contains(&Step::Signal(PictureSignal::Lift(speed))));

        image[return_index] = LOAD_IMMEDIATE;
        let read = Reader::new(Lorom::new(&image), "test takeoff");
        assert_eq!(takeoff(read).unwrap_err().why, Why::Layout);
    }

    #[test]
    fn a_glow_requires_a_known_colour_source() {
        let mut image = vec![0; Rom::SIZE];
        let at = Place::new(BANK, BABY_ENTRY);
        let (_, map) = BABIES[0];
        let mut words = Vec::new();
        let fidgets = [17, map].repeat(4);
        for _ in 0..2 {
            words.extend([MOVING, BABY_CHOICE]);
            words.extend(&fidgets);
        }
        words.extend([CHOOSE_CRY, BABY_ENTRY, COLOURS, 0]);
        write_test_words(&mut image, at, &words);
        assert_eq!(baby(Lorom::new(&image)).unwrap_err().why, Why::Unknown);
    }
}
