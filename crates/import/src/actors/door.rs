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

type Display = (Visibility, Solidity, RidleyDraw);
const HIDDEN_OPEN: Display = (Visibility::Hidden, Solidity::Passable, RidleyDraw::Separate);
const SHOWN_SOLID: Display = (Visibility::Shown, Solidity::Solid, RidleyDraw::Separate);
const HIDDEN_SOLID: Display = (Visibility::Hidden, Solidity::Solid, RidleyDraw::Separate);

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
    list.check([list.offset(), overlay, shaft], [OVERLAY, OVERLAY, SHAFT])?;
    list.source = FrameList::new(read, Place::new(BANK, SHAFT), 0, BANK);
    let shaft_entry = list.entry(shaft)?;
    list.shaft(left)?;
    let wall_left_entry = list.entry(wall_left)?;
    list.wall(DoorVariant::WallLeft)?;
    let wall_right_entry = list.entry(wall_right)?;
    list.wall(DoorVariant::WallRight)?;
    list.check([list.offset()], [END])?;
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
    source: FrameList<'a>,
    labels: BTreeMap<u16, StepIndex>,
    rows: Vec<Row>,
}

impl<'a> DoorList<'a> {
    const fn new(read: Reader<'a>, first: u16) -> Self {
        Self {
            read,
            source: FrameList::new(read, Place::new(BANK, first), 0, BANK),
            labels: BTreeMap::new(),
            rows: Vec::new(),
        }
    }

    fn check<const N: usize>(&self, actual: [u16; N], expected: [u16; N]) -> Result<(), Refused> {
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
        self.labels.insert(at, self.index());
        at
    }

    fn entry(&mut self, at: u16) -> Result<StepIndex, Refused> {
        self.check([self.offset()], [at])?;
        self.mark();
        Ok(self.index())
    }

    fn show(
        &mut self,
        (variant, phase): (DoorVariant, Phase),
        (visibility, solidity, ridley_draw): Display,
        hold: fn(Frames) -> DoorHold,
    ) -> Result<(), Refused> {
        self.mark();
        let (figure, frames) = self.frame()?;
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

    fn frame(&mut self) -> Result<(Option<Figure>, Frames), Refused> {
        let frame = self.source.frame()?;
        let hold = frame.frames(self.read)?;
        let figure = figure_key(self.read, frame.picture.offset)?;
        Ok((figure, hold))
    }

    fn branch(&mut self, opcode: u16, when: DoorCondition) -> Result<u16, Refused> {
        self.source.expect_words([opcode])?;
        let [target] = self.source.words()?;
        self.rows.push(Row::Branch(when, target));
        Ok(target)
    }

    fn jump(&mut self) -> Result<u16, Refused> {
        self.source.expect_words([GOTO])?;
        let [target] = self.source.words()?;
        self.rows.push(Row::Jump(target));
        Ok(target)
    }

    fn ordinary(&mut self, variant: DoorVariant) -> Result<(), Refused> {
        self.source.expect_words([PASSABLE, HIDE])?;
        self.show((variant, Phase::Starting), HIDDEN_OPEN, DoorHold::Poll)?;
        let start_far = self.branch(IF_FAR, DoorCondition::SamusNear)?;

        let open = self.offset();
        self.show((variant, Phase::Open), HIDDEN_OPEN, DoorHold::Poll)?;
        let open_far = self.branch(IF_FAR, DoorCondition::SamusNear)?;
        let stay_open = self.jump()?;

        let closing = self.mark();
        self.source.expect_words([SOLID, VISIBLE])?;
        for quarter in QUARTERS {
            self.show(
                (variant, Phase::Closing(quarter)),
                SHOWN_SOLID,
                DoorHold::Slide,
            )?;
        }
        let closing_done = self.mark();
        self.source.expect_words([SOLID, VISIBLE])?;
        let closed = self.offset();
        self.show((variant, Phase::Closed), SHOWN_SOLID, DoorHold::Poll)?;
        let closed_far = self.branch(IF_FAR, DoorCondition::SamusNear)?;

        self.source.expect_words([SOUND])?;
        self.rows.push(Row::Typed(Step::Signal(OpeningSound)));
        for quarter in QUARTERS {
            self.show(
                (variant, Phase::Opening(quarter)),
                SHOWN_SOLID,
                DoorHold::Slide,
            )?;
        }
        self.source.expect_words([PASSABLE, HIDE])?;
        let opened = self.jump()?;
        self.check(
            [start_far, open_far, stay_open, closed_far, opened],
            [closing_done, closing, open, closed, open],
        )
    }

    fn ridley(&mut self) -> Result<(), Refused> {
        let variant = DoorVariant::RidleyDoor;
        self.source.expect_words([PASSABLE, HIDE])?;
        self.show((variant, Phase::Lingering), HIDDEN_OPEN, DoorHold::Fixed)?;
        self.source.expect_words([SOLID, VISIBLE])?;
        for quarter in QUARTERS {
            self.show(
                (variant, Phase::Slamming(quarter)),
                SHOWN_SOLID,
                DoorHold::Slam,
            )?;
        }
        self.source.expect_words([BORROW])?;
        self.show(
            (variant, Phase::Slammed),
            (Visibility::Shown, Solidity::Solid, RidleyDraw::WithRidley),
            DoorHold::Fixed,
        )?;
        self.source.expect_words([HIDE])?;
        let locked = self.offset();
        self.show(
            (variant, Phase::Locked),
            (Visibility::Hidden, Solidity::Solid, RidleyDraw::WithRidley),
            DoorHold::Fixed,
        )?;
        let lock_again = self.branch(IF_ALIVE, DoorCondition::RidleyDefeated)?;
        self.source.expect_words([RELEASE])?;
        let release_to = self.jump()?;
        self.check([lock_again, release_to], [locked, RIGHT_CLOSED_ENTRY])
    }

    fn shaft(&mut self, left: u16) -> Result<(), Refused> {
        let calm = self.branch(IF_CALM, DoorCondition::RidleyHasFled)?;
        self.source.expect_words([SOLID, HIDE])?;
        let barrier = self.offset();
        self.show(
            (DoorVariant::ShaftDoor, Phase::Wall),
            HIDDEN_SOLID,
            DoorHold::Fixed,
        )?;
        let hold = self.jump()?;
        self.check([calm, hold], [left, barrier])
    }

    fn wall(&mut self, variant: DoorVariant) -> Result<(), Refused> {
        let entry = self.index();
        self.source.expect_words([PASSABLE])?;
        let at = self.offset();
        let (figure, hold) = self.frame()?;
        self.source.expect_words([GOTO, at])?;
        let standing = entry.next();
        let unseen = standing.next().next();
        self.rows.push(Row::Typed(Step::Family(DoorChoice {
            when: DoorCondition::Getaway,
            then: standing,
            otherwise: unseen,
        })));
        for (phase, visibility) in [
            (Phase::Standing, Visibility::Shown),
            (Phase::Unseen, Visibility::Hidden),
        ] {
            self.rows.push(Row::Typed(Step::Show {
                shows: DoorShow::new(
                    variant,
                    Presentation {
                        phase,
                        figure,
                        visibility,
                        solidity: Solidity::Passable,
                    },
                    RidleyDraw::Separate,
                )
                .ok_or_else(|| self.read.refused(Why::Layout))?,
                hold: DoorHold::Fixed(hold),
            }));
            self.rows.push(Row::Typed(Step::Goto(entry)));
        }
        Ok(())
    }

    fn finish(self, entries: EnumMap<DoorVariant, StepIndex>) -> Result<DoorProgram, Refused> {
        let resolve = |native| {
            self.labels
                .get(&native)
                .copied()
                .ok_or_else(|| self.read.refused(Why::Layout))
        };
        let rows = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                Ok(match row {
                    Row::Typed(step) => step,
                    Row::Jump(target) => Step::Goto(resolve(target)?),
                    Row::Branch(when, target) => Step::Family(DoorChoice {
                        when,
                        then: StepIndex(index).next(),
                        otherwise: resolve(target)?,
                    }),
                })
            })
            .collect::<Result<_, Refused>>()?;
        DoorProgram::new(entries, Program(rows)).ok_or_else(|| self.read.refused(Why::Layout))
    }
}

fn figure_key(read: Reader<'_>, pointer: u16) -> Result<Option<Figure>, Refused> {
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open, Side as SideWall};
    let (facing, look) = match pointer {
        0x804d if read.word(Place::new(0xa0, pointer))? == 0 => return Ok(None),
        0x804d => return Err(read.refused(Why::Layout)),
        LEFT_CLOSED_FIGURE => (Side::Left, Closed),
        0xf989 => (Side::Left, Ajar1),
        0xf9b3 => (Side::Left, Ajar2),
        0xf9d3 => (Side::Left, Ajar3),
        0xf9f3 => (Side::Left, Open),
        0xface => (Side::Left, SideWall),
        0xfa13 => (Side::Right, Closed),
        0xfa3d => (Side::Right, Ajar1),
        0xfa67 => (Side::Right, Ajar2),
        0xfa87 => (Side::Right, Ajar3),
        0xfaa7 => (Side::Right, Open),
        0xfb2f => (Side::Right, SideWall),
        _ => return Err(read.refused(Why::Unknown)),
    };
    let place = Place::new(BANK, pointer);
    let count = usize::from(read.word(place)?);
    if !(1..=32).contains(&count) {
        return Err(read.refused(Why::Layout));
    }
    read.bytes(
        read.advance(place, 2)?,
        count.saturating_mul(crate::spritemap::ENTRY_BYTES),
    )?;
    Ok(Some(Figure { facing, look }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::{Rom, write_test_words};

    #[test]
    fn authored_door_shows_keep_their_canonical_layout() {
        #[derive(serde::Serialize)]
        struct AuthoredShow {
            variant: DoorVariant,
            presentation: AuthoredPresentation,
        }

        #[derive(serde::Serialize)]
        struct AuthoredPresentation {
            phase: Phase,
            figure: Option<Figure>,
            visibility: Visibility,
            solidity: Solidity,
            ridley_draw: RidleyDraw,
        }

        let variant = DoorVariant::RidleyDoor;
        let presentation = Presentation {
            phase: Phase::Locked,
            figure: Some(Figure {
                facing: Side::Right,
                look: FigureLook::Ajar2,
            }),
            visibility: Visibility::Shown,
            solidity: Solidity::Passable,
        };
        let mut authored = AuthoredShow {
            variant,
            presentation: AuthoredPresentation {
                phase: presentation.phase,
                figure: presentation.figure,
                visibility: presentation.visibility,
                solidity: presentation.solidity,
                ridley_draw: RidleyDraw::WithRidley,
            },
        };
        let saved = canonical::try_to_bytes(&authored).unwrap();
        let restored: DoorShow = canonical::from_bytes(&saved).unwrap();
        assert_eq!(restored.presentation(), presentation);
        assert_eq!(canonical::try_to_bytes(&restored).unwrap(), saved);

        authored.presentation.ridley_draw = RidleyDraw::Separate;
        let contradictory = canonical::try_to_bytes(&authored).unwrap();
        assert!(canonical::from_bytes::<DoorShow>(&contradictory).is_err());
    }

    #[test]
    fn the_boss_lock_rejects_a_return_to_the_show_operand() {
        let mut image = vec![0; Rom::SIZE];
        let at = Place::new(BANK, FIRST);
        let lock = at.advance(0x24).unwrap();
        let mut words = vec![PASSABLE, HIDE, 17, LEFT_CLOSED_FIGURE, SOLID, VISIBLE];
        for _ in QUARTERS {
            words.extend([19, LEFT_CLOSED_FIGURE]);
        }
        words.extend([BORROW, 23, LEFT_CLOSED_FIGURE, HIDE, 29, LEFT_CLOSED_FIGURE]);
        words.extend([IF_ALIVE, lock.offset, RELEASE, GOTO, RIGHT_CLOSED_ENTRY]);
        write_test_words(&mut image, Place::new(BANK, LEFT_CLOSED_FIGURE), &[1]);
        write_test_words(&mut image, at, &words);
        let mut list = DoorList::new(Reader::new(Lorom::new(&image), "test door"), FIRST);
        list.ridley().unwrap();

        let target = lock.advance(6).unwrap();
        write_test_words(&mut image, target, &[lock.advance(2).unwrap().offset]);
        let mut list = DoorList::new(Reader::new(Lorom::new(&image), "test door"), FIRST);
        assert_eq!(list.ridley().unwrap_err().why, Why::Layout);
    }
}
