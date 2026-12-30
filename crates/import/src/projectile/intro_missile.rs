use super::{Pools, SHOTS, TRAIL_CODE, TrailSource};
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use data::assets::projectile::{ExhaustFrame, IntroMissile, Offset};
use data::spritemap::SpriteAttributes;
use projectiles::{ClipEnding, Damage};
use std::num::NonZeroU16;

const MISSILE_DESCRIPTOR: u16 = 0x8641;
const LEFT_FLIGHT: u16 = 0x9f03;
const IMPACT: u16 = 0xa039;
const EXHAUST: u16 = 0xb5a1;
const EMPTY_EXHAUST: u16 = 0xb4c9;
const EXHAUST_FRAME_LIMIT: usize = 32;

pub fn import_intro_missile(rom: Lorom<'_>) -> Result<IntroMissile, Refused> {
    let read = Reader::new(rom, "intro missile damage");
    let damage = Damage::try_from(read.word(RomAddress::new(SHOTS, MISSILE_DESCRIPTOR))?)
        .map_err(|_| read.refused(Why::Range))?;
    let mut pool = Pools::default();
    let flight_reader = read.record("intro missile flight");
    let flight = pool
        .read_clip(flight_reader, LEFT_FLIGHT, &TrailSource::IntroMissile)?
        .clip;
    if matches!(flight.end, ClipEnding::RepeatFrom(_)) {
        Ok(())
    } else {
        Err(flight_reader.refused(Why::Layout))
    }?;
    let impact_reader = flight_reader.record("intro missile impact");
    let impact = pool
        .read_clip(impact_reader, IMPACT, &TrailSource::IntroMissile)?
        .clip;
    if impact.end == ClipEnding::Remove {
        Ok(())
    } else {
        Err(impact_reader.refused(Why::Layout))
    }?;
    let exhaust_reader = impact_reader.record("intro missile exhaust");
    if exhaust_reader.word(RomAddress::new(TRAIL_CODE, EMPTY_EXHAUST))? != 0 {
        Err(exhaust_reader.refused(Why::Layout))
    } else {
        Ok(IntroMissile {
            sheet: pool.sheet.finish().sheet,
            flight,
            impact,
            damage,
            exhaust_offset: Offset { x: -4, y: -4 },
            exhaust: exhaust(exhaust_reader)?,
        })
    }
}

fn exhaust(read: Reader<'_>) -> Result<Vec<ExhaustFrame>, Refused> {
    let frames = (0..EXHAUST_FRAME_LIMIT)
        .map(|index| exhaust_frame(read, index))
        .map_while(Result::transpose)
        .collect::<Result<Vec<ExhaustFrame>, Refused>>()?;
    match frames.len() {
        0 | EXHAUST_FRAME_LIMIT => Err(read.refused(Why::Layout)),
        _ => Ok(frames),
    }
}

fn exhaust_frame(read: Reader<'_>, index: usize) -> Result<Option<ExhaustFrame>, Refused> {
    let pointer = read.advance(
        RomAddress::new(TRAIL_CODE, EXHAUST),
        index.saturating_mul(4),
    )?;
    match NonZeroU16::new(read.word(pointer)?) {
        None => Ok(None),
        Some(hold) if hold.get() > i16::MAX.unsigned_abs() => Err(read.refused(Why::Layout)),
        Some(hold) => Ok(Some(ExhaustFrame {
            hold,
            look: SpriteAttributes::from_word(read.word(read.advance(pointer, 2)?)?),
        })),
    }
}
