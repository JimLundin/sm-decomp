//! The places reactions run in (`Places`), and the run of what they hold (`TheScriptsRun`): at
//! most 40 run at once, each one started takes the highest free place, and every frame that isn't
//! paused each place from the highest down has its turn, drawing its lines in that order.

use std::sync::Arc;

use types::{Cell, Look, ScreenKind, Script};

use crate::cells::{Grid, ReactingBody, Tile, Tilemap, offset};
use crate::drawing::{Direction, Drawing, Line};
use crate::inputs::ScreenChange;
use crate::reactions::{Frames, PatternLine, Reaction, Step};
use crate::report::Report;
use crate::rules::Start;

/// The room's cells as the run writes them, travelling with the frame's report, which records
/// each cell written (`WhatTheScreenRedraws`), each line drawn (`ShownAtTheFramesEnd`) and each
/// sound asked for (`Sounds`), and with the run's drawing, which weighs each line.
struct Room<'a> {
    /// The room's cells.
    tiles: &'a mut Tilemap,
    /// The frame's report.
    report: &'a mut Report,
    /// The run's drawing.
    drawing: Drawing,
}

/// How many places there are: 40, numbered 0 to 39 (`Places`).
pub const PLACE_COUNT: usize = 40;

/// A place's number, 0 to 39.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

/// What the frame's other parts queue and draw, as the run weighs it (`QueueLimits`, `DrawBuffer`).
///
/// The transfers to the screen they queue before the run, and what each place holding another
/// part's reaction takes in the run. The transfers they queue after the run never change a draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherParts {
    /// The transfers the frame's other parts queue before the run.
    pub transfers_before: u32,
    /// What their places take in the run: each is taken when the run reaches its place, from the
    /// highest place down, and two for one place in the order listed.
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
    /// What the other parts take at place `number` in the run.
    fn at(&self, number: usize) -> impl Iterator<Item = &OtherDraw> {
        self.draws
            .iter()
            .filter(move |draw| draw.place.get() == number)
    }
}

/// The places, by number: `places.0[n]` is place `n`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places(pub [Place; PLACE_COUNT]);

/// What a place holds (spec §1).
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    /// The imported reaction it runs.
    pub reaction: Arc<Reaction>,
    /// The script it runs.
    pub script: Script,
    /// What it grows back as (`Regrowing`): what its cell was when it started, kept for as long
    /// as it runs, for a reaction whose script has a `Regrow` step; none for a script without one.
    pub grows_back_as: Option<ReactingBody>,
    /// Its cell.
    pub cell: Cell,
    /// The index of its next step in its script, from 0.
    pub next: usize,
    /// The frames it still waits.
    pub wait: Frames,
}

/// A scroll cell's reaction (`ScrollCells`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrollReaction {
    /// Its cell.
    pub cell: Cell,
    /// The screens it changes, in order.
    pub changes: Vec<ScreenChange>,
    /// Whether a touch waits for the run.
    pub touched: Touched,
}

/// Whether a scroll reaction's touch waits for the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// (`QueueLimits`, `DrawBuffer`); a touched scroll reaction sets its screens; a hold until the
    /// run is freed.
    pub(crate) fn run(
        &mut self,
        tiles: &mut Tilemap,
        screens: &mut Grid<ScreenKind>,
        report: &mut Report,
        drawing: Drawing,
        others: &OtherParts,
    ) {
        let mut room = Room {
            tiles,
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

impl Running {
    /// `Places`, `Regrowing`: a reaction started on `cell`, of this body: it waits its script's
    /// first wait before the step it starts from, and keeps the body to grow back as if its script
    /// has a `Regrow` step.
    pub(crate) fn started(
        reaction: Arc<Reaction>,
        start: Start,
        cell: Cell,
        body: ReactingBody,
    ) -> Self {
        Self {
            grows_back_as: reaction.regrows(start.script).then_some(body),
            next: start.from.index(&reaction.scripts[start.script]),
            wait: reaction.first_wait_of(start.script),
            script: start.script,
            reaction,
            cell,
        }
    }

    /// `TheScriptsRun`: its wait drops by one frame; when it runs out its steps run from its next
    /// step, until a step that waits or ends it. A script that runs out of steps ends.
    fn advance(&mut self, room: &mut Room) -> Progress {
        if let Some(left) = self.wait.less_one() {
            self.wait = left;
            return Progress::Waits;
        }
        loop {
            let step = self.reaction.scripts[self.script].get(self.next);
            self.next = self.next.saturating_add(1);
            match step {
                Some(Step::Sound(sound)) => room.report.sounds.push(sound.clone()),
                Some(Step::Show { pattern, frames }) => {
                    room.show(pattern, self.cell);
                    self.wait = *frames;
                    return Progress::Waits;
                }
                Some(Step::Regrow) => {
                    self.regrow(room);
                    self.wait = Frames::ONE;
                    return Progress::Waits;
                }
                Some(Step::End) | None => return Progress::Ends,
            }
        }
    }

    /// `Regrowing`: its cell grows back as the reacting kind it remembers, with its reaction's
    /// whole look, and draws one line, `Across`, of its one cell with that look. A reaction that
    /// remembers none has nothing to grow back, and writes and draws nothing.
    fn regrow(&self, room: &mut Room) {
        let Some(body) = self.grows_back_as else {
            return;
        };
        let written = room.write(self.cell, |tile| {
            tile.regrow(body, self.reaction.whole_look);
        });
        if let Some(look) = written {
            room.draw(&[Line {
                first: self.cell,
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
    fn write(&mut self, at: Cell, write: impl FnOnce(&mut Tile)) -> Option<Look> {
        let tile = self.tiles.get_mut(at)?;
        write(tile);
        self.report.written.push(at);
        Some(tile.look)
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
                self.write(at, |tile| tile.show(cell));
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

    /// `QueueLimits`, `DrawBuffer`: another part's reaction at its place in the run: first the
    /// transfers it queues there other than its lines, then its lines, weighed as a step's lines
    /// are and drawn at this place when kept.
    fn others_draw<'a>(&mut self, draws: impl Iterator<Item = &'a OtherDraw>) {
        for draw in draws {
            self.drawing.queue(draw.transfers);
            self.draw(&draw.lines);
        }
    }
}

impl ScrollReaction {
    /// `ScrollCells`: in a run, a touched scroll reaction sets each of its screens' kinds in the
    /// order listed, and is no longer touched.
    fn run(&mut self, screens: &mut Grid<ScreenKind>) {
        if self.touched == Touched::No {
            return;
        }
        for change in &self.changes {
            if let Some(screen) = screens.get_mut(change.screen) {
                *screen = change.becomes;
            }
        }
        self.touched = Touched::No;
    }
}
