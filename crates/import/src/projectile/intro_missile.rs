//! Read the ordinary missile clips and the one-sided exhaust used in the intro.

use super::{Pools, SHOTS, TRAIL_CODE};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::projectile::{
    ClipEnd, Damage, ExhaustFrame, IntroMissile, Offset, TrailAppearanceId,
};
use data::spritemap::SpriteAttributes;
use std::num::NonZeroU16;

const MISSILE_DESCRIPTOR: u16 = 0x8641;
const LEFT_FLIGHT: u16 = 0x9f03;
const IMPACT: u16 = 0xa039;
const EXHAUST: u16 = 0xb5a1;
const EMPTY_EXHAUST: u16 = 0xb4c9;
const EXHAUST_FRAME_LIMIT: usize = 32;

/// Import the cinematic missile's art, animation holds and damage.
///
/// # Errors
/// Invalid sprite, clip, damage or exhaust records.
pub fn import_intro_missile(rom: Lorom<'_>) -> Result<IntroMissile, Refused> {
    let read = Reader::new(rom, "intro missile damage");
    let damage = Damage::try_from(read.word(Place::new(SHOTS, MISSILE_DESCRIPTOR))?)
        .map_err(|_| read.refused(Why::Range))?;
    let mut pool = Pools::new(read);
    let read = read.record("intro missile flight");
    let (flight, _, _) = pool.read_clip(read, LEFT_FLIGHT, |_, _| Ok(TrailAppearanceId(0)))?;
    if !matches!(flight.end, ClipEnd::RepeatFrom(_)) {
        return Err(read.refused(Why::Layout));
    }
    let read = read.record("intro missile impact");
    let (impact, _, _) = pool.read_clip(read, IMPACT, |_, _| Ok(TrailAppearanceId(0)))?;
    if impact.end != ClipEnd::Remove {
        return Err(read.refused(Why::Layout));
    }
    let read = read.record("intro missile exhaust");
    if read.word(Place::new(TRAIL_CODE, EMPTY_EXHAUST))? != 0 {
        return Err(read.refused(Why::Layout));
    }
    Ok(IntroMissile {
        sheet: pool.sheet.finish().0,
        flight,
        impact,
        damage,
        exhaust_offset: Offset { x: -4, y: -4 },
        exhaust: exhaust(read)?,
    })
}

fn exhaust(read: Reader<'_>) -> Result<Vec<ExhaustFrame>, Refused> {
    let mut frames = Vec::new();
    let mut pointer = Place::new(TRAIL_CODE, EXHAUST);
    for _ in 0..EXHAUST_FRAME_LIMIT {
        let Some(hold) = NonZeroU16::new(read.word(pointer)?) else {
            return if frames.is_empty() {
                Err(read.refused(Why::Layout))
            } else {
                Ok(frames)
            };
        };
        if hold.get() > i16::MAX.unsigned_abs() {
            return Err(read.refused(Why::Layout));
        }
        let look = SpriteAttributes::from_word(read.word(read.advance(pointer, 2)?)?);
        frames.push(ExhaustFrame { hold, look });
        pointer = read.advance(pointer, 4)?;
    }
    Err(read.refused(Why::Layout))
}
