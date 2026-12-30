use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, WramWord};
use camera::VerticalFraction;
use camera::{
    Camera, CameraTime, Frame, Heights, LeadChanges, LeadSetting, Motion, MotionOutputs,
    RememberedPosition, Room, Samus, Travel, TurnsRound, ViewPosition,
};
use core::num::Wrapping;
use types::{Facing, Pair, Parts, ScreenKind, fixed};

const VERTICAL_FRACTION: u16 = 0x0da8;
pub(crate) const FIELDS: usize = 9;

fn word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    WramWord {
        name: "camera record word",
        offset,
    }
    .read(wram)
    .map_err(|_| data_failure(None, "camera record word"))
}

pub(crate) fn time(wram: &[u8]) -> Result<CameraTime, Outcome> {
    Ok(match word(wram, 0x0a78)? {
        0 => CameraTime::Running,
        _ => CameraTime::Stopped,
    })
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

#[derive(Clone, Copy)]
struct AxisWords {
    pixel: u16,
    sub: u16,
}

fn axis(wram: &[u8], AxisWords { pixel, sub }: AxisWords) -> Result<types::Fixed, Outcome> {
    Ok(fixed(Wrapping(word(wram, pixel)?), word(wram, sub)?))
}

fn position(wram: &[u8], x: AxisWords, y: AxisWords) -> Result<types::Position, Outcome> {
    Ok(Pair {
        x: axis(wram, x)?,
        y: axis(wram, y)?,
    })
}

fn lead(wram: &[u8]) -> Result<LeadSetting, Outcome> {
    match word(wram, 0x0941)? {
        0 => Ok(LeadSetting::Ahead),
        2 => Ok(LeadSetting::Near),
        4 => Ok(LeadSetting::KeepLeft),
        6 => Ok(LeadSetting::KeepRight),
        _ => Err(data_failure(None, "camera lead observation")),
    }
}

fn outputs(wram: &[u8]) -> Result<MotionOutputs, Outcome> {
    Ok(MotionOutputs {
        placed: None,
        turns: TurnsRound {
            skid: if word(wram, 0x0b4a)? == 1 {
                Travel::Backwards
            } else {
                Travel::WithFacing
            },
            moonwalk: if word(wram, 0x0a1e)? >> 8 == 0x10 {
                Travel::Backwards
            } else {
                Travel::WithFacing
            },
            push: if word(wram, 0x0a52)? != 0 {
                Travel::Backwards
            } else {
                Travel::WithFacing
            },
        },
        leap: Travel::WithFacing,
        ascent: if word(wram, 0x0b36)? == 1 {
            camera::Ascent::Rising
        } else {
            camera::Ascent::NotRising
        },
    })
}

pub(crate) fn seed(wram: &[u8]) -> Result<Camera, Outcome> {
    Ok(Camera::restore(
        ViewPosition(position(wram, VIEW_X, VIEW_Y)?),
        RememberedPosition(position(wram, SEEN_X, SEEN_Y)?),
        VerticalFraction(word(wram, VERTICAL_FRACTION)?),
        lead(wram)?,
    )
    .with_reading(camera::motion_reading(outputs(wram)?)))
}

pub(crate) struct OwnedInput {
    room: Room,
    screens: Vec<ScreenKind>,
    samus: Samus,
    time: CameraTime,
}
impl OwnedInput {
    pub(crate) const fn frame(&self) -> Frame<'_> {
        Frame {
            room: &self.room,
            screens: self.screens.as_slice(),
            samus: self.samus,
            lead: LeadChanges::NONE,
            time: self.time,
        }
    }
}

pub(crate) fn validate_step(prior: &[u8], current: &[u8]) -> Result<(), Outcome> {
    for record in [prior, current] {
        if word(record, 0x0998)? != 8
            || word(record, 0x0cf8)? != 0
            || word(record, 0x07e9)? != 0
            || matches!(word(record, 0x0a1e)?.to_le_bytes()[1], 0x16 | 0x1a | 0x1b)
        {
            Err(unsupported("camera complete ordinary follow producer"))
        } else {
            Ok(())
        }?;
    }
    if word(current, 0x05b6)?.wrapping_sub(word(prior, 0x05b6)?) == 1 {
        Ok(())
    } else {
        Err(unsupported("camera exactly one gameplay tick"))
    }?;
    for at in [
        0x079b, 0x0af6, 0x0af8, 0x0afa, 0x0afc, 0x0a1c, 0x0a1e, 0x0a52, 0x0b4a, 0x0b36, 0x0941,
        0x0a78, 0x07a9, 0x07ab, 0x07ad, 0x07af,
    ] {
        if word(prior, at)? == word(current, at)? {
            Ok(())
        } else {
            Err(unsupported(
                "camera unchanged borrowed movement and room producers",
            ))
        }?;
    }
    if screens(prior)? == screens(current)? {
        Ok(())
    } else {
        Err(unsupported("camera unchanged borrowed scroll producer"))
    }
}
fn screens(wram: &[u8]) -> Result<&[u8], Outcome> {
    crate::source::SCROLLS
        .read(wram)
        .map_err(|_| data_failure(None, "camera scroll run"))
}

pub(crate) fn input(prior: &[u8]) -> Result<OwnedInput, Outcome> {
    let facing = match word(prior, 0x0a1e)? & 0xff {
        0 => Ok(Facing::Screen),
        4 => Ok(Facing::Left),
        8 => Ok(Facing::Right),
        _ => Err(data_failure(None, "camera facing observation")),
    }?;
    let screen_kinds = super::played::seed::screen_kinds(prior)?;
    let room = Room::new(
        screen_kinds.len(),
        Pair {
            x: usize::from(word(prior, 0x07a9)?),
            y: usize::from(word(prior, 0x07ab)?),
        },
        Heights {
            while_not_rising: Wrapping(word(prior, 0x07ad)?),
            while_rising: Wrapping(word(prior, 0x07af)?),
        },
    )
    .map_err(|_| data_failure(None, "camera room relation"))?;
    Ok(OwnedInput {
        room,
        screens: screen_kinds,
        samus: Samus {
            position: position(prior, SAMUS_X, SAMUS_Y)?,
            facing,
            motion: Motion::Runs(outputs(prior)?),
        },
        time: time(prior)?,
    })
}

const VIEW_X: AxisWords = AxisWords {
    pixel: source::LAYER1_X_POS.offset,
    sub: source::LAYER1_X_SUBPOS.offset,
};
const VIEW_Y: AxisWords = AxisWords {
    pixel: source::LAYER1_Y_POS.offset,
    sub: source::LAYER1_Y_SUBPOS.offset,
};
const SEEN_X: AxisWords = AxisWords {
    pixel: source::SAMUS_PREV_X_POS.offset,
    sub: source::SAMUS_PREV_X_SUBPOS.offset,
};
const SEEN_Y: AxisWords = AxisWords {
    pixel: source::SAMUS_PREV_Y_POS.offset,
    sub: source::SAMUS_PREV_Y_SUBPOS.offset,
};
const SAMUS_X: AxisWords = AxisWords {
    pixel: 0x0af6,
    sub: 0x0af8,
};
const SAMUS_Y: AxisWords = AxisWords {
    pixel: 0x0afa,
    sub: 0x0afc,
};

struct AxisReading {
    pixel: u16,
    fraction: u16,
}

impl AxisReading {
    fn recorded(wram: &[u8], offsets: AxisWords) -> Result<Self, Outcome> {
        Ok(Self {
            pixel: word(wram, offsets.pixel)?,
            fraction: word(wram, offsets.sub)?,
        })
    }

    fn played(value: types::Fixed) -> Self {
        let types::FixedWords {
            pixel,
            sub: fraction,
        } = value.words();
        Self { pixel, fraction }
    }
}

struct CameraReading {
    view: Pair<AxisReading>,
    remembered: Pair<AxisReading>,
    vertical_fraction: VerticalFraction,
}

impl CameraReading {
    fn observations(self) -> [Observation; FIELDS] {
        let VerticalFraction(vertical) = self.vertical_fraction;
        [
            quantity("camera.view.x.pixel", self.view.x.pixel),
            quantity("camera.view.x.fraction", self.view.x.fraction),
            quantity("camera.view.y.pixel", self.view.y.pixel),
            quantity("camera.view.y.fraction", self.view.y.fraction),
            quantity("camera.remembered.x.pixel", self.remembered.x.pixel),
            quantity("camera.remembered.x.fraction", self.remembered.x.fraction),
            quantity("camera.remembered.y.pixel", self.remembered.y.pixel),
            quantity("camera.remembered.y.fraction", self.remembered.y.fraction),
            quantity("camera.vertical-fraction", vertical),
        ]
    }
}

fn quantity(name: &str, value: u16) -> Observation {
    Observation::quantity(name, i64::from(value))
}

pub(crate) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    reading(wram).map(Vec::from)
}

pub(crate) fn reading(wram: &[u8]) -> Result<[Observation; FIELDS], Outcome> {
    let recorded = CameraReading {
        view: Pair {
            x: AxisReading::recorded(wram, VIEW_X)?,
            y: AxisReading::recorded(wram, VIEW_Y)?,
        },
        remembered: Pair {
            x: AxisReading::recorded(wram, SEEN_X)?,
            y: AxisReading::recorded(wram, SEEN_Y)?,
        },
        vertical_fraction: VerticalFraction(word(wram, VERTICAL_FRACTION)?),
    };
    Ok(recorded.observations())
}

pub(crate) fn initial(state: &Camera) -> Vec<Observation> {
    let view = state.position();
    let remembered = state.seen();
    let played = CameraReading {
        view: Pair {
            x: AxisReading::played(view.x),
            y: AxisReading::played(view.y),
        },
        remembered: Pair {
            x: AxisReading::played(remembered.x),
            y: AxisReading::played(remembered.y),
        },
        vertical_fraction: state.vertical_fraction(),
    };
    Vec::from(played.observations())
}

#[cfg(test)]
mod tests;
