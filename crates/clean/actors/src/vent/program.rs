use core::num::NonZeroU8;
use core::ops::Index;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::program::{self, At, Cursor, Flow, Frames, NoRow, Program, Step, StepIndex};

use super::puff::{PUFF_FIGURES, PuffFigure, VentFacing};

const FIRST_SHOW: StepIndex = StepIndex(0);
const LONGEST_REST: u16 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VentShow {
    pub figure: PuffFigure,
    pub hold: Frames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VentImage {
    Puff(PuffFigure),
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VentHold {
    Authored(Frames),
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VentFamily;

impl program::Family for VentFamily {
    type Shows = VentImage;
    type Hold = VentHold;
    type Signal = NoRow;
    type Spawn = NoRow;
    type Own = NoRow;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct VentPrograms(EnumMap<VentFacing, VentProgram>);

impl VentPrograms {
    #[must_use]
    pub fn new(visible: EnumMap<VentFacing, [VentShow; PUFF_FIGURES]>) -> Self {
        Self(visible.map(|_, shows| VentProgram::new(shows)))
    }

    #[must_use]
    pub fn for_facing(&self, facing: VentFacing) -> &VentProgram {
        &self.0[facing]
    }

    #[must_use]
    pub fn restore_cursor(
        &self,
        facing: VentFacing,
        program_facing: VentFacing,
        cursor: Cursor,
    ) -> Option<Cursor> {
        if facing == program_facing && self.for_facing(facing).admits(cursor) {
            Some(cursor)
        } else {
            None
        }
    }
}

impl Index<VentFacing> for VentPrograms {
    type Output = VentProgram;

    fn index(&self, facing: VentFacing) -> &Self::Output {
        self.for_facing(facing)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VentPicture {
    Puff {
        row: usize,
        figure: PuffFigure,
        hold: Frames,
    },
    Rest {
        hold: Frames,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VentProgram(#[serde(deserialize_with = "VentProgram::read_rows")] Program<VentFamily>);

impl VentProgram {
    fn read_rows<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Program<VentFamily>, D::Error> {
        let rows = Program::deserialize(deserializer)?;
        if let [
            visible @ ..,
            Step::Show {
                shows: VentImage::Hidden,
                hold: VentHold::Rest,
            },
            Step::Goto(FIRST_SHOW),
        ] = rows.0.as_slice()
            && visible.len() == PUFF_FIGURES
            && visible.iter().all(|row| {
                matches!(
                    row,
                    Step::Show {
                        shows: VentImage::Puff(_),
                        hold: VentHold::Authored(_),
                    }
                )
            })
        {
            Ok(rows)
        } else {
            Err(serde::de::Error::custom("invalid vent program"))
        }
    }

    fn new(visible: [VentShow; PUFF_FIGURES]) -> Self {
        let mut rows: Vec<_> = visible
            .into_iter()
            .map(|show| Step::Show {
                shows: VentImage::Puff(show.figure),
                hold: VentHold::Authored(show.hold),
            })
            .collect();
        rows.extend([
            Step::Show {
                shows: VentImage::Hidden,
                hold: VentHold::Rest,
            },
            Step::Goto(FIRST_SHOW),
        ]);
        Self(Program(rows))
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<VentFamily> {
        &self.0
    }

    #[must_use]
    pub fn puff_cursor(&self, row: usize, hold: Frames) -> Option<Cursor> {
        let cursor = Cursor {
            at: At::On(StepIndex(row.checked_sub(1)?)),
            hold,
            counter: None,
        };
        if matches!(self.picture(cursor), Some(VentPicture::Puff { .. })) {
            Some(cursor)
        } else {
            None
        }
    }

    #[must_use]
    pub fn rest_cursor(&self, hold: Frames) -> Option<Cursor> {
        let cursor = Cursor {
            at: At::On(StepIndex(PUFF_FIGURES)),
            hold,
            counter: None,
        };
        if matches!(self.picture(cursor), Some(VentPicture::Rest { .. })) {
            Some(cursor)
        } else {
            None
        }
    }

    #[must_use]
    pub fn admits(&self, cursor: Cursor) -> bool {
        self.picture(cursor).is_some()
    }

    #[must_use]
    pub fn picture(&self, cursor: Cursor) -> Option<VentPicture> {
        let Cursor {
            at: At::On(at),
            hold,
            counter: None,
        } = cursor
        else {
            return None;
        };
        match self.rows().0.get(at.0)? {
            Step::Show {
                shows: VentImage::Puff(figure),
                hold: VentHold::Authored(authored),
            } if hold <= *authored => Some(VentPicture::Puff {
                row: at.next().0,
                figure: *figure,
                hold,
            }),
            Step::Show {
                shows: VentImage::Hidden,
                hold: VentHold::Rest,
            } if hold.get() <= LONGEST_REST => Some(VentPicture::Rest { hold }),
            Step::Show { .. }
            | Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        }
    }

    pub(super) fn start(&self, rest: NonZeroU8) -> Option<Cursor> {
        self.run(
            Cursor {
                at: At::Before(FIRST_SHOW),
                hold: Frames::ONE,
                counter: None,
            },
            rest,
        )
    }

    pub(super) fn run(&self, cursor: Cursor, rest: NonZeroU8) -> Option<Cursor> {
        program::run(cursor, &self.0, &mut VentTurnHold(rest)).after
    }
}

struct VentTurnHold(NonZeroU8);

impl program::Owner<VentFamily> for VentTurnHold {
    fn frames(&self, hold: &VentHold) -> Frames {
        match *hold {
            VentHold::Authored(frames) => frames,
            VentHold::Rest => Frames::new(u16::from(self.0.get())).unwrap_or(Frames::ONE),
        }
    }

    fn carry_out(&mut self, _: &NoRow) -> Flow {
        Flow::End
    }
}
