use serde::{Deserialize, Serialize};
use types::program::clip::{self, Clip};
use types::program::{Cursor, Frames, Program, Ran, Step};
use types::{Look, Pair, bounded_quantity};

use crate::refusal::ActorContentError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionedGlyph {
    pub cell: Pair<u16>,
    pub glyph: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarningStroke {
    Silent,
    Offered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarningEnglishCell {
    Blank(Pair<u16>),
    Letter {
        glyph: PositionedGlyph,
        stroke: WarningStroke,
    },
}

const FOREGROUND_PLANE_SIDE: u16 = 32;
const MAX_TERMINAL_REST: u16 = 65_534;

bounded_quantity! {
    pub struct WarningTerminalRest(Bounded<u16, 0, MAX_TERMINAL_REST>) as u16;
}

impl WarningTerminalRest {
    pub(super) const fn spend(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WarningEnglishRows")]
pub struct WarningEnglishProgram {
    cells: Program<Clip<WarningEnglishCell>>,
    terminal_rest: WarningTerminalRest,
}

#[derive(Deserialize)]
struct WarningEnglishRows {
    cells: Program<Clip<WarningEnglishCell>>,
    terminal_rest: WarningTerminalRest,
}

impl TryFrom<WarningEnglishRows> for WarningEnglishProgram {
    type Error = ActorContentError;

    fn try_from(rows: WarningEnglishRows) -> Result<Self, Self::Error> {
        Self::new(rows.cells, rows.terminal_rest)
    }
}

impl WarningEnglishProgram {
    pub fn new(
        cells: Program<Clip<WarningEnglishCell>>,
        terminal_rest: WarningTerminalRest,
    ) -> Result<Self, ActorContentError> {
        match cells.steps().split_last() {
            Some((Step::End, shows @ [_, ..])) if shows.iter().all(Self::is_within_plane) => {
                Ok(Self {
                    cells,
                    terminal_rest,
                })
            }
            _ => Err(ActorContentError::WarningEnglish),
        }
    }

    #[must_use]
    pub const fn cells(&self) -> &Program<Clip<WarningEnglishCell>> {
        &self.cells
    }

    #[must_use]
    pub const fn terminal_rest(&self) -> WarningTerminalRest {
        self.terminal_rest
    }

    const fn is_within_plane(step: &Step<Clip<WarningEnglishCell>>) -> bool {
        matches!(step, Step::Show { shows: cell, .. } if Self::is_in_plane(cell))
    }

    const fn is_in_plane(cell: &WarningEnglishCell) -> bool {
        let position = match cell {
            WarningEnglishCell::Blank(position) => position,
            WarningEnglishCell::Letter { glyph, .. } => &glyph.cell,
        };
        position.x < FOREGROUND_PLANE_SIDE && position.y < FOREGROUND_PLANE_SIDE
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WarningSubtitleRows")]
pub struct WarningSubtitle {
    delay: Frames,
    rows: Program<Clip<Vec<PositionedGlyph>>>,
}

#[derive(Deserialize)]
struct WarningSubtitleRows {
    delay: Frames,
    rows: Program<Clip<Vec<PositionedGlyph>>>,
}

impl TryFrom<WarningSubtitleRows> for WarningSubtitle {
    type Error = ActorContentError;

    fn try_from(subtitle: WarningSubtitleRows) -> Result<Self, Self::Error> {
        if matches!(
            subtitle.rows.steps(),
            [Step::Show { hold, .. }] if *hold == Frames::ONE
        ) {
            Ok(Self {
                delay: subtitle.delay,
                rows: subtitle.rows,
            })
        } else {
            Err(ActorContentError::WarningSubtitle)
        }
    }
}

impl WarningSubtitle {
    #[must_use]
    pub fn new(delay: Frames, cells: Vec<PositionedGlyph>) -> Self {
        Self {
            delay,
            rows: Program(Vec::from([clip::show(cells, Frames::ONE)])),
        }
    }

    #[must_use]
    pub const fn start(&self) -> Cursor {
        Cursor {
            hold: self.delay,
            ..clip::START
        }
    }

    pub(super) fn can_resume(&self, cursor: Cursor) -> bool {
        let armed = self.start();
        cursor.hold <= armed.hold
            && Cursor {
                hold: armed.hold,
                ..cursor
            } == armed
    }

    pub(super) fn run(&self, cursor: Cursor) -> Ran<'_, Clip<Vec<PositionedGlyph>>> {
        clip::run(cursor, &self.rows)
    }
}
