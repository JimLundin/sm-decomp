use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::{Pair, Px, ScreenKind};

pub(crate) const SCREEN: Px = Wrapping(256);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heights {
    pub while_not_rising: Px,
    pub while_rising: Px,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RoomError {
    MissingScreens,
    NoScreens,
    TooLarge,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    width: usize,
    pub(crate) last: Pair<Px>,
    pub(crate) heights: Heights,
}

impl Room {
    pub fn new(
        screen_count: usize,
        size: Pair<usize>,
        heights: Heights,
    ) -> Result<Self, RoomError> {
        let last = Pair {
            x: last_edge(size.x)?,
            y: last_edge(size.y)?,
        };
        if matches!(size.x.checked_mul(size.y), Some(room) if room <= screen_count) {
            Ok(Self {
                width: size.x,
                last,
                heights,
            })
        } else {
            Err(RoomError::MissingScreens)
        }
    }

    pub(crate) fn screen(&self, screens: &[ScreenKind], at: Pair<Px>) -> ScreenKind {
        screen_number(at.y)
            .checked_mul(self.width)
            .and_then(|row| row.checked_add(screen_number(at.x)))
            .and_then(|place| screens.get(place).copied())
            .unwrap_or(ScreenKind::Closed)
    }
}

fn last_edge(count: usize) -> Result<Px, RoomError> {
    let last = count.checked_sub(1).ok_or(RoomError::NoScreens)?;
    let last_screen = u8::try_from(last).map_err(|_| RoomError::TooLarge)?;
    Ok(Wrapping(u16::from(last_screen)) * SCREEN)
}

fn screen_number(p: Px) -> usize {
    let Wrapping(pixel) = p;
    let [number, _] = pixel.to_be_bytes();
    usize::from(number)
}
