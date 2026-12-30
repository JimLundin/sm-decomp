use core::num;

use serde::{Deserialize, Serialize};
use types::program::{At, Cursor, StepIndex, clip};
use types::{bounded::Bounded, bounded_quantity};

use crate::warning::text::WarningTerminalRest;

pub const WARNING_GLOW_LOOKS: usize = 16;
const HEADING_RUNS: u16 = 128;

bounded_quantity! {
    pub struct HeadingHold(Bounded<u8, 1, HEADING_RUNS>) as u8;
}

impl HeadingHold {
    pub const FULL: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn spend(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningArtProgress(num::NonZeroUsize);

impl WarningArtProgress {
    #[must_use]
    pub const fn new(loaded: usize, schedule_len: usize) -> Option<Self> {
        if loaded >= schedule_len {
            None
        } else {
            match num::NonZeroUsize::new(loaded) {
                Some(value) => Some(Self(value)),
                None => None,
            }
        }
    }

    #[must_use]
    pub const fn get(self) -> usize {
        self.0.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarningTypingProgress {
    Running(Cursor),
    EarlyEnd(WarningTerminalRest),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarningPhase {
    WarningReady,
    SettingArt(WarningArtProgress),
    Heading(HeadingHold),
    SubtitleWait { subtitle: Cursor, english: Cursor },
    Typing(WarningTypingProgress),
    EscapeReady,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningState {
    pub phase: WarningPhase,
    pub glow: Cursor,
}

impl WarningState {
    #[must_use]
    pub const fn ready() -> Self {
        Self {
            phase: WarningPhase::WarningReady,
            glow: Cursor {
                at: At::On(StepIndex(0)),
                ..clip::START
            },
        }
    }
}
