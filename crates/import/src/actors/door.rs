use crate::frames::FrameList;
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use actors::door::figure::{Figure, FigureLook};
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorVariant,
    OpeningSound, Presentation, RidleyDraw, Solidity, Visibility,
};
use enum_map::{EnumMap, enum_map};
use std::collections::BTreeMap;
use types::Side;
use types::program::{Frames, Program, Step, StepIndex};

pub(crate) const LEFT_CLOSED_FIGURE: u16 = 0xf95f;

const BANK: u8 = 0xa6;
const TABLE: Place = Place::new(BANK, 0xf52c);
const FIRST: u16 = 0xf53a;
const OVERLAY: u16 = 0xf610;
const SHAFT: u16 = 0xf61a;
const END: u16 = 0xf63e;
const RIGHT_CLOSED_ENTRY: u16 = 0xf598;
const PASSABLE: u16 = 0xf68b;
const SOLID: u16 = 0xf695;
const BORROW: u16 = 0xf69f;
const HIDE: u16 = 0xf6a6;
const RELEASE: u16 = 0xf6b0;
const VISIBLE: u16 = 0xf6b3;
const SOUND: u16 = 0xf6bd;
const IF_FAR: u16 = 0xf63e;
const IF_ALIVE: u16 = 0xf66a;
const IF_CALM: u16 = 0xf678;
const GOTO: u16 = 0x80ed;
const QUARTERS: [Quarter; 4] = [
    Quarter::First,
    Quarter::Second,
    Quarter::Third,
    Quarter::Fourth,
];

struct Display {
    visibility: Visibility,
    solidity: Solidity,
    ridley_draw: RidleyDraw,
}

struct DoorPresentation {
    phase: Phase,
    display: Display,
}

impl Display {
    const fn at(self, phase: Phase) -> DoorPresentation {
        DoorPresentation {
            phase,
            display: self,
        }
    }
}

struct DoorFrame {
    figure: Option<Figure>,
    frames: Frames,
}

const HIDDEN_OPEN: Display = Display {
    visibility: Visibility::Hidden,
    solidity: Solidity::Passable,
    ridley_draw: RidleyDraw::Separate,
};
const SHOWN_SOLID: Display = Display {
    visibility: Visibility::Shown,
    solidity: Solidity::Solid,
    ridley_draw: RidleyDraw::Separate,
};
const HIDDEN_SOLID: Display = Display {
    visibility: Visibility::Hidden,
    solidity: Solidity::Solid,
    ridley_draw: RidleyDraw::Separate,
};

pub fn door_program(rom: Lorom<'_>) -> Result<DoorProgram, Refused> {
    let read = Reader::new(rom, "Ceres door program");
    let [right, left, overlay, ridley, shaft, wall_left, wall_right] = read.word_array(TABLE)?;
    let mut list = DoorList::new(read, FIRST);
    let ridley_entry = list.entry(ridley)?;
    list.ridley()?;
    let right_entry = list.entry(right)?;
    list.ordinary(DoorVariant::DoorRight)?;
    let left_entry = list.entry(left)?;
    list.ordinary(DoorVariant::DoorLeft)?;
    list.expect_offset(list.offset(), OVERLAY)?;
    list.expect_offset(overlay, OVERLAY)?;
    list.expect_offset(shaft, SHAFT)?;
    list.source = FrameList::new(Place::new(BANK, SHAFT), 0, BANK);
    let shaft_entry = list.entry(shaft)?;
    list.shaft(left)?;
    let wall_left_entry = list.entry(wall_left)?;
    list.wall(DoorVariant::WallLeft)?;
    let wall_right_entry = list.entry(wall_right)?;
    list.wall(DoorVariant::WallRight)?;
    list.expect_offset(list.offset(), END)?;
    list.finish(enum_map! {
        DoorVariant::DoorRight => right_entry,
        DoorVariant::DoorLeft => left_entry,
        DoorVariant::RidleyDoor => ridley_entry,
        DoorVariant::ShaftDoor => shaft_entry,
        DoorVariant::WallLeft => wall_left_entry,
        DoorVariant::WallRight => wall_right_entry,
    })
}

enum Row {
    Typed(Step<DoorFamily>),
    Jump(u16),
    Branch(DoorCondition, u16),
}

struct DoorList<'a> {
    read: Reader<'a>,
    source: FrameList,
    labels: BTreeMap<u16, StepIndex>,
    rows: Vec<Row>,
}

impl DoorList<'_> {
    const fn new(read: Reader<'_>, first: u16) -> DoorList<'_> {
        DoorList {
            read,
            source: FrameList::new(Place::new(BANK, first), 0, BANK),
            labels: BTreeMap::new(),
            rows: Vec::new(),
        }
    }

    fn expect_offset(&self, actual: u16, expected: u16) -> Result<(), Refused> {
        if actual == expected {
            Ok(())
        } else {
            Err(self.read.refused(Why::Layout))
        }
    }

    const fn index(&self) -> StepIndex {
        StepIndex(self.rows.len())
    }

    const fn offset(&self) -> u16 {
        self.source.place().offset
    }

    fn mark(&mut self) -> u16 {
        let at = self.offset();
        let _ = self.labels.insert(at, self.index());
        at
    }

    fn entry(&mut self, at: u16) -> Result<StepIndex, Refused> {
        self.expect_offset(self.offset(), at)?;
        let _ = self.mark();
        Ok(self.index())
    }

    fn show(
        &mut self,
        variant: DoorVariant,
        DoorPresentation { phase, display }: DoorPresentation,
        hold: impl FnOnce(Frames) -> DoorHold,
    ) -> Result<(), Refused> {
        let _ = self.mark();
        let DoorFrame { figure, frames } = self.frame()?;
        let Display {
            visibility,
            solidity,
            ridley_draw,
        } = display;
        self.rows.push(Row::Typed(Step::Show {
            shows: DoorShow::new(
                variant,
                Presentation {
                    phase,
                    figure,
                    visibility,
                    solidity,
                },
                ridley_draw,
            )
            .ok_or_else(|| self.read.refused(Why::Layout))?,
            hold: hold(frames),
        }));
        Ok(())
    }

    fn frame(&mut self) -> Result<DoorFrame, Refused> {
        let frame = self.source.frame(self.read)?;
        let frames = frame.frames(self.read)?;
        let figure = figure_key(self.read, frame.picture.offset)?;
        Ok(DoorFrame { figure, frames })
    }

    fn branch(&mut self, opcode: u16, when: DoorCondition) -> Result<u16, Refused> {
        self.source.expect_words(self.read, [opcode])?;
        let [target] = self.source.words(self.read)?;
        self.rows.push(Row::Branch(when, target));
        Ok(target)
    }

    fn jump(&mut self) -> Result<u16, Refused> {
        self.source.expect_words(self.read, [GOTO])?;
        let [target] = self.source.words(self.read)?;
        self.rows.push(Row::Jump(target));
        Ok(target)
    }

    fn closing_slides(&mut self, variant: DoorVariant) -> Result<(), Refused> {
        self.source.expect_words(self.read, [SOLID, VISIBLE])?;
        for quarter in QUARTERS {
            self.show(
                variant,
                SHOWN_SOLID.at(Phase::Closing(quarter)),
                DoorHold::Slide,
            )?;
        }
        Ok(())
    }

    fn opening_slides(&mut self, variant: DoorVariant) -> Result<(), Refused> {
        self.source.expect_words(self.read, [SOUND])?;
        self.rows.push(Row::Typed(Step::Signal(OpeningSound)));
        for quarter in QUARTERS {
            self.show(
                variant,
                SHOWN_SOLID.at(Phase::Opening(quarter)),
                DoorHold::Slide,
            )?;
        }
        self.source.expect_words(self.read, [PASSABLE, HIDE])
    }

    fn ordinary(&mut self, variant: DoorVariant) -> Result<(), Refused> {
        self.source.expect_words(self.read, [PASSABLE, HIDE])?;
        self.show(variant, HIDDEN_OPEN.at(Phase::Starting), DoorHold::Poll)?;
        let start_far = self.branch(IF_FAR, DoorCondition::SamusNear)?;

        let open = self.offset();
        self.show(variant, HIDDEN_OPEN.at(Phase::Open), DoorHold::Poll)?;
        let open_far = self.branch(IF_FAR, DoorCondition::SamusNear)?;
        let stay_open = self.jump()?;

        let closing = self.mark();
        self.closing_slides(variant)?;
        let closing_done = self.mark();
        self.source.expect_words(self.read, [SOLID, VISIBLE])?;
        let closed = self.offset();
        self.show(variant, SHOWN_SOLID.at(Phase::Closed), DoorHold::Poll)?;
        let closed_far = self.branch(IF_FAR, DoorCondition::SamusNear)?;

        self.opening_slides(variant)?;
        let opened = self.jump()?;
        self.expect_offset(start_far, closing_done)?;
        self.expect_offset(open_far, closing)?;
        self.expect_offset(stay_open, open)?;
        self.expect_offset(closed_far, closed)?;
        self.expect_offset(opened, open)
    }

    fn ridley(&mut self) -> Result<(), Refused> {
        let variant = DoorVariant::RidleyDoor;
        self.source.expect_words(self.read, [PASSABLE, HIDE])?;
        self.show(variant, HIDDEN_OPEN.at(Phase::Lingering), DoorHold::Fixed)?;
        self.source.expect_words(self.read, [SOLID, VISIBLE])?;
        for quarter in QUARTERS {
            self.show(
                variant,
                SHOWN_SOLID.at(Phase::Slamming(quarter)),
                DoorHold::Slam,
            )?;
        }
        self.source.expect_words(self.read, [BORROW])?;
        self.show(
            variant,
            Display {
                ridley_draw: RidleyDraw::WithRidley,
                ..SHOWN_SOLID
            }
            .at(Phase::Slammed),
            DoorHold::Fixed,
        )?;
        self.source.expect_words(self.read, [HIDE])?;
        let locked = self.offset();
        self.show(
            variant,
            Display {
                ridley_draw: RidleyDraw::WithRidley,
                ..HIDDEN_SOLID
            }
            .at(Phase::Locked),
            DoorHold::Fixed,
        )?;
        let lock_again = self.branch(IF_ALIVE, DoorCondition::RidleyDefeated)?;
        self.source.expect_words(self.read, [RELEASE])?;
        let release_to = self.jump()?;
        self.expect_offset(lock_again, locked)?;
        self.expect_offset(release_to, RIGHT_CLOSED_ENTRY)
    }

    fn shaft(&mut self, left: u16) -> Result<(), Refused> {
        let calm = self.branch(IF_CALM, DoorCondition::RidleyHasFled)?;
        self.source.expect_words(self.read, [SOLID, HIDE])?;
        let barrier = self.offset();
        self.show(
            DoorVariant::ShaftDoor,
            HIDDEN_SOLID.at(Phase::Wall),
            DoorHold::Fixed,
        )?;
        let hold = self.jump()?;
        self.expect_offset(calm, left)?;
        self.expect_offset(hold, barrier)
    }

    fn wall(&mut self, variant: DoorVariant) -> Result<(), Refused> {
        let entry = self.index();
        self.source.expect_words(self.read, [PASSABLE])?;
        let at = self.offset();
        let DoorFrame {
            figure,
            frames: hold,
        } = self.frame()?;
        self.source.expect_words(self.read, [GOTO, at])?;
        let standing = entry.next();
        let unseen = standing.next().next();
        self.rows.push(Row::Typed(Step::Family(DoorChoice {
            when: DoorCondition::Getaway,
            then: standing,
            otherwise: unseen,
        })));
        let standing_presentation = Presentation {
            phase: Phase::Standing,
            figure,
            visibility: Visibility::Shown,
            solidity: Solidity::Passable,
        };
        let unseen_presentation = Presentation {
            phase: Phase::Unseen,
            visibility: Visibility::Hidden,
            ..standing_presentation
        };
        for presentation in [standing_presentation, unseen_presentation] {
            self.rows.push(Row::Typed(Step::Show {
                shows: DoorShow::new(variant, presentation, RidleyDraw::Separate)
                    .ok_or_else(|| self.read.refused(Why::Layout))?,
                hold: DoorHold::Fixed(hold),
            }));
            self.rows.push(Row::Typed(Step::Goto(entry)));
        }
        Ok(())
    }

    fn finish(mut self, entries: EnumMap<DoorVariant, StepIndex>) -> Result<DoorProgram, Refused> {
        let rows = core::mem::take(&mut self.rows)
            .into_iter()
            .enumerate()
            .map(|(index, row)| self.step(StepIndex(index), row))
            .collect::<Result<Vec<Step<DoorFamily>>, Refused>>()?;
        DoorProgram::new(entries, Program(rows)).ok_or_else(|| self.read.refused(Why::Layout))
    }

    fn step(&self, index: StepIndex, row: Row) -> Result<Step<DoorFamily>, Refused> {
        Ok(match row {
            Row::Typed(step) => step,
            Row::Jump(target) => Step::Goto(self.label(target)?),
            Row::Branch(when, target) => Step::Family(DoorChoice {
                when,
                then: index.next(),
                otherwise: self.label(target)?,
            }),
        })
    }

    fn label(&self, native: u16) -> Result<StepIndex, Refused> {
        self.labels
            .get(&native)
            .copied()
            .ok_or_else(|| self.read.refused(Why::Layout))
    }
}

const fn facing(facing: Side, look: FigureLook) -> Figure {
    Figure { facing, look }
}

fn figure_key(read: Reader<'_>, pointer: u16) -> Result<Option<Figure>, Refused> {
    match figure_look(pointer) {
        Some(figure) => checked_figure(read, pointer, figure).map(Some),
        None => empty_figure(read, pointer),
    }
}

fn empty_figure(read: Reader<'_>, pointer: u16) -> Result<Option<Figure>, Refused> {
    match pointer {
        0x804d => match read.word(Place::new(0xa0, pointer))? {
            0 => Ok(None),
            _ => Err(read.refused(Why::Layout)),
        },
        _ => Err(read.refused(Why::Unknown)),
    }
}

const fn figure_look(pointer: u16) -> Option<Figure> {
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};
    match pointer {
        LEFT_CLOSED_FIGURE => Some(facing(Side::Left, Closed)),
        0xf989 => Some(facing(Side::Left, Ajar1)),
        0xf9b3 => Some(facing(Side::Left, Ajar2)),
        0xf9d3 => Some(facing(Side::Left, Ajar3)),
        0xf9f3 => Some(facing(Side::Left, Open)),
        0xface => Some(facing(Side::Left, FigureLook::Side)),
        0xfa13 => Some(facing(Side::Right, Closed)),
        0xfa3d => Some(facing(Side::Right, Ajar1)),
        0xfa67 => Some(facing(Side::Right, Ajar2)),
        0xfa87 => Some(facing(Side::Right, Ajar3)),
        0xfaa7 => Some(facing(Side::Right, Open)),
        0xfb2f => Some(facing(Side::Right, FigureLook::Side)),
        _ => None,
    }
}

fn checked_figure(read: Reader<'_>, pointer: u16, figure: Figure) -> Result<Figure, Refused> {
    let place = Place::new(BANK, pointer);
    let count = usize::from(read.word(place)?);
    if (1..=32).contains(&count) {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }?;
    let _ = read.bytes(
        read.advance(place, 2)?,
        count.saturating_mul(crate::spritemap::ENTRY_BYTES),
    )?;
    Ok(figure)
}

#[cfg(test)]
mod tests;
