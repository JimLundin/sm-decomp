use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::{Pair, Px, ScreenKind};

pub(crate) const SCREEN: Px = Wrapping(256);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heights {
    pub while_not_rising: Px,
    pub while_rising: Px,
}

impl Heights {
    pub(crate) const fn height(self, rising: bool) -> Px {
        if rising {
            self.while_rising
        } else {
            self.while_not_rising
        }
    }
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
    run: Vec<ScreenKind>,
    pub(crate) heights: Heights,
}

impl Room {
    pub fn new(
        run: Vec<ScreenKind>,
        size: Pair<usize>,
        heights: Heights,
    ) -> Result<Self, RoomError> {
        let last = Pair {
            x: last_edge(size.x)?,
            y: last_edge(size.y)?,
        };
        let screens_cover_room = match size.x.checked_mul(size.y) {
            Some(room) => room <= run.len(),
            None => false,
        };
        if !screens_cover_room {
            return Err(RoomError::MissingScreens);
        }
        Ok(Self {
            width: size.x,
            last,
            run,
            heights,
        })
    }

    pub(crate) fn screen(&self, at: Pair<Px>) -> ScreenKind {
        screen_number(at.y)
            .checked_mul(self.width)
            .and_then(|row| row.checked_add(screen_number(at.x)))
            .and_then(|place| self.run.get(place).copied())
            .unwrap_or(ScreenKind::Closed)
    }
}

fn last_edge(count: usize) -> Result<Px, RoomError> {
    let last = count.checked_sub(1).ok_or(RoomError::NoScreens)?;
    let last = u8::try_from(last).map_err(|_| RoomError::TooLarge)?;
    Ok(Wrapping(u16::from(last)) * SCREEN)
}

fn screen_number(p: Px) -> usize {
    let [number, _] = p.0.to_be_bytes();
    usize::from(number)
}
