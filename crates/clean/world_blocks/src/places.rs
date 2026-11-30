//! The places reactions run in (`Places`), and the run of what they hold (`TheScriptsRun`): at
//! most 40 run at once, each one started takes the highest free place, and every frame that isn't
//! paused each place from the highest down has its turn, drawing its lines in that order.

use types::program::{self, At, Cursor, Flow, Frames, Owner, StepIndex};
use types::room_cell::{ReactingKind, ReactionName, RoomCell};
use types::serde::{Deserialize, Serialize};
use types::{Cell, Look, Script};

use crate::cells::{self, RoomCells, offset};
use crate::content::RoomContent;
use crate::drawing::{Direction, Drawing, Line};
use crate::inputs::ScreenChange;
use crate::reactions::{Blocks, OwnStep, PatternLine, Reaction};
use crate::report::Report;
use crate::rules::{FirstStep, Start};
use crate::screens::Screens;

/// The room's cells as the run writes them, travelling with the room's reactions, the frame's
/// report, which records each cell written (`WhatTheScreenRedraws`), each line drawn
/// (`ShownAtTheFramesEnd`) and each sound asked for (`Sounds`), and the run's drawing, which
/// weighs each line.
struct Room<'a> {
    /// The room's cells.
    cells: &'a mut RoomCells,
    /// The room's content, its reactions among it.
    content: &'a RoomContent,
    /// The frame's report.
    report: &'a mut Report,
    /// The run's drawing.
    drawing: Drawing,
}

/// How many places there are: 40, numbered 0 to 39 (`Places`).
pub const PLACE_COUNT: usize = 40;

/// A place's number as it is saved, which loads only through `PlaceNumber::new`.
#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "PlaceNumber")]
struct SavedPlaceNumber(usize);

/// A place's number, 0 to 39.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedPlaceNumber")]
pub struct PlaceNumber(usize);

impl PlaceNumber {
    /// Place `number`, if there is one (0 to 39).
    #[must_use]
    pub const fn new(number: usize) -> Option<Self> {
        if number < PLACE_COUNT {
            Some(Self(number))
        } else {
            None
        }
    }

    /// Its number.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl TryFrom<SavedPlaceNumber> for PlaceNumber {
    type Error = &'static str;

    fn try_from(saved: SavedPlaceNumber) -> Result<Self, Self::Error> {
        Self::new(saved.0).ok_or("a place's number is 0 to 39")
    }
}

/// What the frame's other parts queue and draw, as the run weighs it (`QueueLimits`, `DrawBuffer`).
///
/// The transfers to the screen they queue before the run, and what each place holding another
/// part's reaction takes in the run. The transfers they queue after the run never change a draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherParts {
    /// The transfers the frame's other parts queue before the run.
    pub transfers_before: u32,
    /// What their places take in the run, in any order: each is taken when the run reaches its
    /// place, from the highest place down (`DrawsByPlace`). At most one names a place, and only a
    /// place that holds another part's reaction.
    pub draws: Vec<OtherDraw>,
}

/// What a place holding another part's reaction takes at its place in the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherDraw {
    /// The place.
    pub place: PlaceNumber,
    /// The transfers it queues there other than its lines, taken before them.
    pub transfers: u32,
    /// The lines its reaction draws, in order, weighed as a step's lines are.
    pub lines: Vec<Line>,
}

impl OtherParts {
    /// What the other parts take at place `number` in the run, if they take anything there.
    fn at(&self, number: usize) -> Option<&OtherDraw> {
        self.draws.iter().find(|draw| draw.place.get() == number)
    }
}

/// The places, by number: `places.0[n]` is place `n`. They save as a list of the 40 places, and
/// a saved list of any other length fails to load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", into = "Vec<Place>", try_from = "Vec<Place>")]
pub struct Places(pub [Place; PLACE_COUNT]);

impl From<Places> for Vec<Place> {
    fn from(places: Places) -> Self {
        places.0.into()
    }
}

impl TryFrom<Vec<Place>> for Places {
    type Error = &'static str;

    fn try_from(saved: Vec<Place>) -> Result<Self, Self::Error> {
        <[Place; PLACE_COUNT]>::try_from(saved)
            .map(Self)
            .map_err(|_| "the places are 40, numbered 0 to 39")
    }
}

/// What a place holds (spec §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Place {
    /// Nothing: a start may take it.
    Free,
    /// A running reaction.
    Running(Running),
    /// A scroll cell's reaction, placed by the room (`ScrollCells`).
    Scroll(ScrollReaction),
    /// Another part's reaction, which its part answers.
    OtherPart,
    /// A hold until the next run that isn't paused: it only takes its place.
    HeldUntilRun,
}

/// A running reaction (spec §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct Running {
    /// The name of the imported reaction it runs.
    pub reaction: ReactionName,
    /// The script it runs.
    pub script: Script,
    /// What it grows back as (`Regrowing`): the reacting kind its cell had when it started, kept
    /// for as long as it runs, for a reaction whose script has a `Regrow` step; none for a script
    /// without one.
    pub grows_back_as: Option<ReactingKind>,
    /// Its cell.
    pub cell: Cell,
    /// Where its script stands: before a step or on the step that holds, the frames it still
    /// holds, its wait, and the count left of a repeat it is in.
    pub cursor: Cursor,
}

/// A scroll cell's reaction (`ScrollCells`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct ScrollReaction {
    /// Its cell.
    pub cell: Cell,
    /// The screens it changes, in order.
    pub changes: Vec<ScreenChange>,
    /// Whether a touch waits for the run.
    pub touched: Touched,
}

/// Whether a scroll reaction's touch waits for the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Touched {
    /// No touch waits.
    No,
    /// Touched: the next run that isn't paused sets its screens.
    Yes,
}

/// Whether a running reaction goes on after its turn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// It waits for a later frame.
    Waits,
    /// It ended: its place is free.
    Ends,
}

impl Default for Places {
    /// Every place free.
    fn default() -> Self {
        Self(core::array::from_fn(|_| Place::Free))
    }
}

impl Places {
    /// `Places`: `occupant` takes the highest-numbered free place; with every place taken it takes
    /// none. Returns whether it took one.
    pub(crate) fn take(&mut self, occupant: Place) -> bool {
        let highest_free = self.0.iter_mut().rev().find(|place| **place == Place::Free);
        highest_free.map(|place| *place = occupant).is_some()
    }

    /// Whether every place is taken.
    pub(crate) fn full(&self) -> bool {
        !self.0.contains(&Place::Free)
    }

    /// `BlocksMarkedNothing`, `ScrollCells`: a request takes the highest free place until the next
    /// run that isn't paused; with every place taken it takes none. Returns whether it took one.
    pub(crate) fn hold_until_run(&mut self) -> bool {
        self.take(Place::HeldUntilRun)
    }

    /// `ScrollCells`: the scroll cell at `cell` touched takes the highest free place until the
    /// run, and its reaction is touched; with every place taken it isn't touched.
    pub(crate) fn touch_scroll(&mut self, cell: Cell) {
        if !self.hold_until_run() {
            return;
        }
        for place in &mut self.0 {
            if let Place::Scroll(scroll) = place
                && scroll.cell == cell
            {
                scroll.touched = Touched::Yes;
            }
        }
    }

    /// `TheScriptsRun`: each place from the highest down: a running reaction counts down and runs
    /// its steps, writing the room's cells, drawing its lines with `drawing` and writing the
    /// frame's report; another part's reaction takes what `others` says it takes at its place
    /// (`DrawsByPlace`, `QueueLimits`, `DrawBuffer`); a touched scroll reaction sets its screens;
    /// a hold until the run is freed.
    pub(crate) fn run(
        &mut self,
        cells: &mut RoomCells,
        content: &RoomContent,
        screens: &mut Screens,
        report: &mut Report,
        drawing: Drawing,
        others: &OtherParts,
    ) {
        let mut room = Room {
            cells,
            content,
            report,
            drawing,
        };
        for (number, place) in self.0.iter_mut().enumerate().rev() {
            match place {
                Place::Free => {}
                Place::OtherPart => room.others_draw(others.at(number)),
                Place::HeldUntilRun => *place = Place::Free,
                Place::Scroll(scroll) => scroll.run(screens),
                Place::Running(running) => {
                    if running.advance(&mut room) == Progress::Ends {
                        *place = Place::Free;
                    }
                }
            }
        }
    }
}

/// `Regrowing`: what a `Regrow` step holds, one frame.
const REGROW_HOLD: Frames = Frames::ONE;

impl Running {
    /// `Places`, `Regrowing`: the reaction named `name` started on `cell`, of this reacting
    /// kind: its cursor stands before the step it starts from, holding the reaction's first wait
    /// for that script, and it keeps the kind to grow back as if its script has a `Regrow` step.
    pub(crate) fn started(
        name: &ReactionName,
        reaction: &Reaction,
        start: Start,
        cell: Cell,
        kind: ReactingKind,
    ) -> Self {
        Self {
            reaction: name.clone(),
            script: start.script,
            grows_back_as: reaction.regrows(start.script).then_some(kind),
            cell,
            cursor: Cursor {
                at: At::Before(first_step(reaction, start)),
                hold: reaction.first_wait_of(start.script),
                counter: None,
            },
        }
    }

    /// `TheScriptsRun`: its script runs one frame (`program::run`), and then what the run handed
    /// it is carried out, in the order handed: each show's pattern written and drawn, each sound
    /// asked for. A reaction the room doesn't have ends (the room's loading refuses a mark that
    /// names none, R2).
    fn advance(&mut self, room: &mut Room) -> Progress {
        let content = room.content;
        let Some(reaction) = content.reaction(&self.reaction) else {
            return Progress::Ends;
        };
        let mut turn = Turn {
            room,
            running: self,
            reaction,
        };
        let ran = program::run(self.cursor, &reaction.scripts[self.script], &mut turn);
        for event in ran.handed {
            match event {
                program::Event::Show { shows, .. } => room.show(shows, self.cell),
                program::Event::Signal(sound) => room.report.sounds.push(sound.clone()),
                // The blocks have no spawn (`NoSpawn`), so none is ever handed.
                program::Event::Spawn(_) => {}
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

/// `Places`: the step a start runs its script from: its first, or for a start past its leading
/// `Sound` step, the step after that sound if the script begins with one.
fn first_step(reaction: &Reaction, start: Start) -> StepIndex {
    let first = StepIndex(0);
    let begins_with_sound = matches!(
        reaction.scripts[start.script].0.first(),
        Some(program::Step::Signal(_))
    );
    match start.from {
        FirstStep::PastLeadingSound if begins_with_sound => first.next(),
        FirstStep::First | FirstStep::PastLeadingSound => first,
    }
}

/// A running reaction's turn in the run, as the owner of its script: its holds are its frames as
/// they are, and it carries out the blocks' own step, `Regrow`, on the room.
struct Turn<'t, 'a> {
    /// The room it writes and draws.
    room: &'t mut Room<'a>,
    /// The running reaction.
    running: &'t Running,
    /// Its reaction.
    reaction: &'t Reaction,
}

impl Owner<Blocks> for Turn<'_, '_> {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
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
    /// `Regrowing`: its cell grows back as the reacting kind it remembers, with its reaction's
    /// whole look, and draws one line, `Across`, of its one cell with that look. A reaction that
    /// remembers none has nothing to grow back, and writes and draws nothing.
    fn regrow(&mut self) {
        let Some(kind) = self.running.grows_back_as else {
            return;
        };
        let cell = self.running.cell;
        let whole_look = self.reaction.whole_look;
        let written = self.room.write(cell, |written| {
            cells::regrow(written, kind, whole_look);
        });
        if let Some(look) = written {
            self.room.draw(&[Line {
                first: cell,
                direction: Direction::Across,
                looks: vec![look],
            }]);
        }
    }
}

impl Room<'_> {
    /// `WhatTheScreenRedraws`: a step writes the cell at `at` with `write`, and it is reported
    /// written, whether or not its look changed; returns the look it then has. A cell past the
    /// room's edge, which no reaction's pattern reaches (the room's loading refuses such a room,
    /// R2), is neither.
    fn write(&mut self, at: Cell, write: impl FnOnce(&mut RoomCell)) -> Option<Look> {
        let cell = self.cells.get_mut(at)?;
        write(cell);
        self.report.written.push(at);
        Some(cell.look)
    }

    /// `PatternCells`: a show writes each of its pattern's cells, line by line, at `origin` plus
    /// its line's offset and its place along the line, as the pattern says, in the pattern's
    /// order; then it draws the pattern's lines, in order, as one draw.
    fn show(&mut self, pattern: &[PatternLine], origin: Cell) {
        let lines: Vec<Line> = pattern
            .iter()
            .filter_map(|line| self.show_line(line, origin))
            .collect();
        self.draw(&lines);
    }

    /// `PatternCells`: one of a show's lines writes its cells, and becomes the line it draws, from
    /// its first cell with its cells' looks; none for a line whose first cell lies past the room's
    /// range of cells, which no reaction's pattern reaches (R2).
    fn show_line(&mut self, line: &PatternLine, origin: Cell) -> Option<Line> {
        let first = offset(origin, line.offset)?;
        for (along, cell) in line.cells.iter().enumerate() {
            if let Some(at) = line.direction.advance(first, along) {
                self.write(at, |written| cells::show(written, *cell));
            }
        }
        Some(Line {
            first,
            direction: line.direction,
            looks: line.cells.iter().map(|cell| cell.look).collect(),
        })
    }

    /// `OutOfViewEndsTheDraw`: one step's draw, its lines weighed in order, the kept ones drawn.
    fn draw(&mut self, lines: &[Line]) {
        self.drawing.draw(lines, &mut self.report.drawn);
    }

    /// `DrawsByPlace`, `QueueLimits`, `DrawBuffer`: another part's reaction at its place in the
    /// run: first the transfers it queues there other than its lines, then its lines, weighed as
    /// a step's lines are and drawn at this place when kept.
    fn others_draw(&mut self, draw: Option<&OtherDraw>) {
        if let Some(draw) = draw {
            self.drawing.queue(draw.transfers);
            self.draw(&draw.lines);
        }
    }
}

impl ScrollReaction {
    /// `ScrollCells`: in a run, a touched scroll reaction sets each of its screens' kinds in the
    /// order listed, and is no longer touched.
    fn run(&mut self, screens: &mut Screens) {
        if self.touched == Touched::No {
            return;
        }
        for change in &self.changes {
            screens.set(change.screen, change.becomes);
        }
        self.touched = Touched::No;
    }
}
