use crate::block_program::{
    Blocks, Direction, OwnStep, PatternCell, PatternLine, Reaction, Script,
};
use core::fmt;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::program::{self, At, Cursor, Flow, Frames, Owner, StepIndex};
use types::room_cell::{ReactingKind, ReactionName};
use types::{Cell, Look, Picture};

use crate::cells::{self, RoomCells, offset};
use crate::content::RoomContent;
use crate::drawing::{Drawing, Line};
use crate::inputs::ScreenChange;
use crate::report::Report;
use crate::rules::{Change, FirstStep, ReactionCapacity, Start};
use crate::screens::Screens;

pub(crate) struct Room<'a> {
    pub(crate) cells: &'a mut RoomCells,
    pub(crate) content: &'a RoomContent,
    pub(crate) report: &'a mut Report,
    pub(crate) drawing: Drawing,
}

const LAST_PLACE: u16 = 39;
pub const PLACE_COUNT: usize = Bounded::<u8, 0, LAST_PLACE>::COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlaceNumber(Bounded<u8, 0, LAST_PLACE>);

impl PlaceNumber {
    #[must_use]
    pub const fn new(number: usize) -> Option<Self> {
        if number >= PLACE_COUNT {
            None
        } else {
            let [low, ..] = number.to_le_bytes();
            match Bounded::<u8, 0, LAST_PLACE>::new(low) {
                Some(place) => Some(Self(place)),
                None => None,
            }
        }
    }

    #[must_use]
    pub const fn get(self) -> usize {
        types::bounded::byte_index(self.0.get())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherParts {
    pub transfers_before: u32,
    pub draws: Vec<OtherDraw>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherDraw {
    pub place: PlaceNumber,
    pub transfers: u32,
    pub lines: Vec<Line>,
}

impl OtherParts {
    fn at(&self, index: usize) -> Option<&OtherDraw> {
        self.draws.iter().find(|draw| draw.place.get() == index)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "Vec<Place>", try_from = "Vec<Place>")]
pub struct Places(pub [Place; PLACE_COUNT]);

impl Places {
    pub fn iter(&self) -> core::slice::Iter<'_, Place> {
        self.0.iter()
    }

    #[must_use]
    pub(crate) fn at(&self, place: PlaceNumber) -> Option<&Place> {
        self.0.get(place.get())
    }

    fn into_vec(self) -> Vec<Place> {
        self.0.into()
    }
}

impl<'a> IntoIterator for &'a Places {
    type Item = &'a Place;
    type IntoIter = core::slice::Iter<'a, Place>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl From<Places> for Vec<Place> {
    fn from(places: Places) -> Self {
        places.into_vec()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceCount {
    pub found: usize,
}

impl fmt::Display for PlaceCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the places are 40, numbered 0 to 39")
    }
}

impl TryFrom<Vec<Place>> for Places {
    type Error = PlaceCount;

    fn try_from(saved: Vec<Place>) -> Result<Self, Self::Error> {
        let found = saved.len();
        let places: [Place; PLACE_COUNT] = saved.try_into().map_err(|_| PlaceCount { found })?;
        Ok(Self(places))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Free,
    Running(Running),
    Scroll(ScrollReaction),
    OtherPart,
    HeldUntilRun,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    pub reaction: ReactionName,
    pub script: Script,
    pub grows_back_as: Option<ReactingKind>,
    pub cell: Cell,
    pub cursor: Cursor,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrollReaction {
    pub cell: Cell,
    pub changes: Vec<ScreenChange>,
    pub touched: Touched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Touched {
    No,
    Yes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    Waits,
    Ends,
}

impl Default for Places {
    fn default() -> Self {
        Self(std::array::repeat(Place::Free))
    }
}

#[derive(PartialEq, Eq)]
pub(crate) enum Acquisition {
    FoundFreeSlot,
    NoFreeSlot,
}

impl Places {
    pub(crate) fn take(&mut self, occupant: Place) -> Acquisition {
        let Some(place) = self
            .0
            .iter_mut()
            .rev()
            .find(|place| matches!(place, Place::Free))
        else {
            return Acquisition::NoFreeSlot;
        };
        *place = occupant;
        Acquisition::FoundFreeSlot
    }

    pub(crate) fn capacity(&self) -> ReactionCapacity {
        if self.0.contains(&Place::Free) {
            ReactionCapacity::Available
        } else {
            ReactionCapacity::Full
        }
    }

    pub(crate) fn hold_until_run(&mut self) -> Acquisition {
        self.take(Place::HeldUntilRun)
    }

    pub(crate) fn start_running(&mut self, running: Running, change: Change) -> Change {
        match self.take(Place::Running(running)) {
            Acquisition::FoundFreeSlot => change,
            Acquisition::NoFreeSlot => Change::Stays,
        }
    }

    pub(crate) fn touch_scroll(&mut self, cell: Cell) {
        if self.hold_until_run() == Acquisition::FoundFreeSlot {
            self.mark_touched(cell);
        }
    }

    fn mark_touched(&mut self, cell: Cell) {
        let scrolls_at_cell = self
            .0
            .iter_mut()
            .filter_map(scroll_mut)
            .filter(|scroll| scroll.cell == cell);
        for scroll in scrolls_at_cell {
            scroll.touch();
        }
    }

    pub(crate) fn run(&mut self, mut room: Room<'_>, screens: &mut Screens, others: &OtherParts) {
        for (index, place) in self.0.iter_mut().enumerate().rev() {
            match place {
                Place::Free => (),
                Place::OtherPart => room.others_draw(others.at(index)),
                Place::HeldUntilRun => *place = Place::Free,
                Place::Scroll(scroll) => scroll.run(screens),
                Place::Running(running) => match running.advance(&mut room) {
                    Progress::Ends => *place = Place::Free,
                    Progress::Waits => (),
                },
            }
        }
    }
}

const REGROW_HOLD: Frames = Frames::ONE;

pub(crate) struct ReactingCell {
    pub at: Cell,
    pub kind: ReactingKind,
}

impl Running {
    pub(crate) fn started(
        name: &ReactionName,
        reaction: &Reaction,
        start: Start,
        ReactingCell { at: cell, kind }: ReactingCell,
    ) -> Self {
        Self {
            reaction: name.clone(),
            script: start.script,
            grows_back_as: if reaction.has_regrow_step(start.script) {
                Some(kind)
            } else {
                None
            },
            cell,
            cursor: Cursor {
                at: At::Before(first_step(reaction, start)),
                hold: reaction.first_wait_of(start.script),
                counter: None,
            },
        }
    }

    fn advance(&mut self, room: &mut Room) -> Progress {
        let content = room.content;
        let Some(reaction) = content.reaction(&self.reaction) else {
            return Progress::Ends;
        };
        let regrowth = self.grows_back_as.map(|kind| Regrowth {
            cell: ReactingCell {
                at: self.cell,
                kind,
            },
            whole_look: reaction.whole_look,
        });
        let mut turn = Turn { room, regrowth };
        let ran = program::run(self.cursor, &reaction.scripts[self.script], &mut turn);
        for event in ran.handed {
            match event {
                program::Event::Show { shows, .. } => room.show(shows, self.cell),
                program::Event::Signal(&offer) => room.report.sounds.push(offer),
                program::Event::Spawn(_) => (),
            }
        }
        match ran.after {
            Some(cursor) => {
                self.cursor = cursor;
                Progress::Waits
            }
            None => Progress::Ends,
        }
    }
}

fn first_step(reaction: &Reaction, start: Start) -> StepIndex {
    let first = StepIndex(0);
    let leading = reaction.scripts[start.script].steps().first();
    match (start.from, leading) {
        (FirstStep::PastLeadingSound, Some(program::Step::Signal(_))) => first.next(),
        (FirstStep::First | FirstStep::PastLeadingSound, _) => first,
    }
}

const fn scroll_mut(place: &mut Place) -> Option<&mut ScrollReaction> {
    match place {
        Place::Scroll(scroll) => Some(scroll),
        Place::Free | Place::Running(_) | Place::OtherPart | Place::HeldUntilRun => None,
    }
}

struct Turn<'t, 'a> {
    room: &'t mut Room<'a>,
    regrowth: Option<Regrowth>,
}

struct Regrowth {
    cell: ReactingCell,
    whole_look: Option<Picture>,
}

impl Owner<Blocks> for Turn<'_, '_> {
    fn frames(&self, &hold: &Frames) -> Frames {
        hold
    }

    fn carry_out(&mut self, own: &OwnStep) -> Flow {
        match own {
            OwnStep::Regrow => {
                self.regrow();
                Flow::Hold(REGROW_HOLD)
            }
        }
    }
}

impl Turn<'_, '_> {
    fn regrow(&mut self) {
        if let Some(regrowth) = &self.regrowth {
            self.room.regrow(regrowth);
        }
    }
}

impl Room<'_> {
    fn regrow(&mut self, regrowth: &Regrowth) {
        let &Regrowth {
            cell: ReactingCell { at: cell, kind },
            whole_look,
        } = regrowth;
        let written = self.write(cell, &RoomCellEdit::Regrow { kind, whole_look });
        if let Some(look) = written {
            self.draw(&[Line {
                first: cell,
                direction: Direction::Across,
                looks: ::std::vec::Vec::from([look]),
            }]);
        }
    }
}

enum RoomCellEdit {
    Show(PatternCell),
    Regrow {
        kind: ReactingKind,
        whole_look: Option<Picture>,
    },
}

impl Room<'_> {
    fn write(&mut self, at: Cell, edit: &RoomCellEdit) -> Option<Look> {
        let cell = self.cells.get_mut(at)?;
        match edit {
            RoomCellEdit::Show(source) => {
                let &pattern = source;
                cells::show(cell, pattern);
            }
            RoomCellEdit::Regrow {
                kind: reaction,
                whole_look: picture,
            } => {
                let &kind = reaction;
                let &whole_look = picture;
                cells::regrow(cell, kind, whole_look);
            }
        }
        self.report.written.push(at);
        Some(cell.look)
    }

    fn show(&mut self, pattern: &[PatternLine], origin: Cell) {
        let lines: Vec<Line> = pattern
            .iter()
            .filter_map(|line| self.show_line(line, origin))
            .collect();
        self.draw(&lines);
    }

    fn show_line(&mut self, line: &PatternLine, origin: Cell) -> Option<Line> {
        let first = offset(origin, line.offset)?;
        let placed = line
            .cells
            .iter()
            .enumerate()
            .filter_map(|(along, cell)| Some((line.direction.advance(first, along)?, cell)));
        for (at, &cell) in placed {
            let _ = self.write(at, &RoomCellEdit::Show(cell));
        }
        Some(Line {
            first,
            direction: line.direction,
            looks: line.cells.iter().map(|cell| cell.look).collect(),
        })
    }

    fn draw(&mut self, lines: &[Line]) {
        self.drawing.draw(lines, &mut self.report.drawn);
    }

    fn others_draw(&mut self, draw: Option<&OtherDraw>) {
        if let Some(drawing) = draw {
            self.drawing.queue(drawing.transfers);
            self.draw(&drawing.lines);
        }
    }
}

impl ScrollReaction {
    const fn touch(&mut self) {
        self.touched = Touched::Yes;
    }

    fn run(&mut self, screens: &mut Screens) {
        if self.touched == Touched::Yes {
            screens.apply(&self.changes);
            self.touched = Touched::No;
        }
    }
}
