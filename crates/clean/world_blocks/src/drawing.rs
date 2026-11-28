//! What reaches the screen: a step draws its pattern's lines, rows or columns of cells;
//! the view keeps each line's cells near the screen (`LinesInView`), the queue of transfers and
//! the blocks a frame may hold let a kept line through or drop it (`QueueLimits`, `DrawBuffer`),
//! and the first line dropped ends the rest of its draw (`OutOfViewEndsTheDraw`). The lines drawn
//! are returned, in order, for the frame's end (`ShownAtTheFramesEnd`); where each lands in the
//! screen's memory is the tile encoder's (E2).

use types::serde::{Deserialize, Serialize};
use types::{Cell, Look, Pair};

/// A cell's size, in pixels: 16 (Notation).
const CELL_PIXELS: u16 = 16;

/// `LinesInView`: the screen's rows: 16, from the row the view's top edge lies in.
const SCREEN_ROWS: i32 = 16;

/// `LinesInView`: a row's window: 18 columns.
const ROW_WINDOW_COLUMNS: i32 = 18;

/// `LinesInView`: a column's window: 17 columns, from the column the view's left edge lies in.
const COLUMN_WINDOW_COLUMNS: i32 = 17;

/// `QueueLimits`: the columns of one of the room's screens: 16, each screen starting at a multiple
/// of 16.
const SCREEN_COLUMNS: u16 = 16;

/// `QueueLimits`: the transfers a row within one of the room's screens adds: 2.
const ROW_TRANSFERS: u32 = 2;

/// `QueueLimits`: the transfers a row crossing into the next of the room's screens adds: 4.
const CROSSING_ROW_TRANSFERS: u32 = 4;

/// `QueueLimits`: the transfers a column adds: 2.
const COLUMN_TRANSFERS: u32 = 2;

/// The way a line runs from its first cell: a row or a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Direction {
    /// A row of cells, rightward.
    Across,
    /// A column of cells, downward.
    Down,
}

impl Direction {
    /// The cell `by` cells along this way from `first`, if it is in the room's range of cells.
    #[must_use]
    pub fn advance(self, first: Cell, by: usize) -> Option<Cell> {
        let by = u16::try_from(by).ok()?;
        Some(match self {
            Self::Across => Pair {
                x: first.x.checked_add(by)?,
                y: first.y,
            },
            Self::Down => Pair {
                x: first.x,
                y: first.y.checked_add(by)?,
            },
        })
    }

    /// `cell` as the coordinate a line this way keeps fixed (its row for a row, its column for a
    /// column), and the one it runs along.
    fn split(self, cell: Cell) -> (i32, i32) {
        let (x, y) = (i32::from(cell.x), i32::from(cell.y));
        match self {
            Self::Across => (y, x),
            Self::Down => (x, y),
        }
    }
}

/// A line drawn: its first cell in the room, its way, and its cells' looks, first cell first.
///
/// Another part gives the lines its reaction draws in this form, and the frame reports the lines
/// it draws in it (`ShownAtTheFramesEnd`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Its first cell.
    pub first: Cell,
    /// Its way from there.
    pub direction: Direction,
    /// Its cells' looks, first cell first.
    pub looks: Vec<Look>,
}

/// The view the run draws against: the screen's top-left in the room, in pixels, as the camera
/// left it the frame before (`LinesInView`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View(pub Pair<u16>);

/// A run of cells along one axis, its first and last included.
#[derive(Clone, Copy)]
struct Span {
    /// Its first cell.
    first: i32,
    /// Its last cell.
    last: i32,
}

impl Span {
    /// The `length` cells from `first`.
    const fn starting(first: i32, length: i32) -> Self {
        Self {
            first,
            last: first.saturating_add(length).saturating_sub(1),
        }
    }

    /// Whether it holds the cell at `at`.
    const fn holds(self, at: i32) -> bool {
        self.first <= at && at <= self.last
    }
}

impl View {
    /// `LinesInView`: the screen's 16 rows, from the row the view's top edge lies in (`top`).
    fn rows(self) -> Span {
        Span::starting(i32::from(self.0.y / CELL_PIXELS), SCREEN_ROWS)
    }

    /// `LinesInView`: a row's window: 18 columns from the column just left of the first column
    /// that starts at or right of the view's left edge (`start` to `end`).
    fn row_window(self) -> Span {
        let first_whole = i32::from(self.0.x.div_ceil(CELL_PIXELS));
        Span::starting(first_whole.saturating_sub(1), ROW_WINDOW_COLUMNS)
    }

    /// `LinesInView`: a column's window: 17 columns from the column the view's left edge lies in.
    fn column_window(self) -> Span {
        Span::starting(i32::from(self.0.x / CELL_PIXELS), COLUMN_WINDOW_COLUMNS)
    }

    /// `LinesInView`: what the screen keeps of `line`: its cells within the window of its way,
    /// if its row lies in the screen's rows (a row) or its column in the column's window (a
    /// column). A row keeps its cells from `start` to `end`, a column its cells in the screen's
    /// rows; none when the line's fixed row or column is outside, or all its cells lie before the
    /// window or its first cell past it.
    fn keep(self, line: &Line) -> Option<Line> {
        let (fixed, along) = match line.direction {
            Direction::Across => (self.rows(), self.row_window()),
            Direction::Down => (self.column_window(), self.rows()),
        };
        let (fixed_at, first_at) = line.direction.split(line.first);
        if !fixed.holds(fixed_at) {
            return None;
        }
        let placed = || line.looks.iter().zip(first_at..);
        let before = placed().take_while(|&(_, at)| at < along.first).count();
        let looks: Vec<Look> = placed()
            .skip(before)
            .take_while(|&(_, at)| along.holds(at))
            .map(|(look, _)| *look)
            .collect();
        if looks.is_empty() {
            return None;
        }
        Some(Line {
            first: line.direction.advance(line.first, before)?,
            direction: line.direction,
            looks,
        })
    }
}

/// The kind of a kept line, as the queue weighs it (`QueueLimits`).
#[derive(Clone, Copy)]
enum Shape {
    /// A row within one of the room's screens.
    Row,
    /// A row that crosses from one of the room's screens into the next.
    CrossingRow,
    /// A column.
    Column,
}

impl Shape {
    /// `QueueLimits`: a kept line's shape. A row crosses into the next of the room's screens when
    /// its first kept column's place in its screen plus its kept length passes the screen's 16
    /// columns.
    fn of(kept: &Line) -> Self {
        let in_screen = usize::from(kept.first.x % SCREEN_COLUMNS);
        match kept.direction {
            Direction::Down => Self::Column,
            Direction::Across
                if in_screen.saturating_add(kept.looks.len()) > usize::from(SCREEN_COLUMNS) =>
            {
                Self::CrossingRow
            }
            Direction::Across => Self::Row,
        }
    }

    /// `QueueLimits`: the transfers a line of this shape adds to the queue.
    const fn transfers(self) -> u32 {
        match self {
            Self::Row => ROW_TRANSFERS,
            Self::CrossingRow => CROSSING_ROW_TRANSFERS,
            Self::Column => COLUMN_TRANSFERS,
        }
    }
}

/// The drawing limits, a part of the rules (`QueueLimits`, `DrawBuffer`): a caller may adjust
/// them, which makes an adjusted game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawLimits {
    /// `QueueLimits`: the most transfers waiting with which a row is still drawn, a crossing row
    /// included.
    pub row: u16,
    /// `QueueLimits`: the most transfers waiting with which a row that crosses into the next of
    /// the room's screens is still drawn.
    pub crossing_row: u16,
    /// `QueueLimits`: the most transfers waiting with which a column is still drawn.
    pub column: u16,
    /// `DrawBuffer`: the blocks a frame's draws may hold.
    pub buffer_blocks: u16,
}

impl DrawLimits {
    /// The game's limits: 68, 32 and 34 transfers waiting, and 64 blocks.
    pub const REFERENCE: Self = Self {
        row: 68,
        crossing_row: 32,
        column: 34,
        buffer_blocks: 64,
    };

    /// `QueueLimits`: the most transfers waiting with which a line of this shape is drawn: a
    /// crossing row is held to both the row's limit and its own.
    fn most_waiting(self, shape: Shape) -> u32 {
        u32::from(match shape {
            Shape::Row => self.row,
            Shape::CrossingRow => self.row.min(self.crossing_row),
            Shape::Column => self.column,
        })
    }
}

/// A frame's run as it draws: the view it draws against, the transfers waiting in the queue and
/// the blocks drawn so far. Each frame's run starts its own, with no blocks drawn (`DrawBuffer`).
pub struct Drawing {
    /// The limits it weighs each line by.
    limits: DrawLimits,
    /// The view it keeps each line's cells within.
    view: View,
    /// The transfers queued so far in the frame.
    queued: u32,
    /// The blocks drawn in this run.
    blocks: usize,
}

impl Drawing {
    /// A run's drawing, against `view`, after `transfers_before` transfers the frame's other parts
    /// queue before the run.
    pub(crate) const fn new(limits: DrawLimits, view: View, transfers_before: u32) -> Self {
        Self {
            limits,
            view,
            queued: transfers_before,
            blocks: 0,
        }
    }

    /// `QueueLimits`: transfers queued at a place other than its lines.
    pub(crate) const fn queue(&mut self, transfers: u32) {
        self.queued = self.queued.saturating_add(transfers);
    }

    /// `OutOfViewEndsTheDraw` (a quirk): one draw's lines, in order, each weighed after the lines
    /// before it; the kept ones drawn go to `drawn`. The first line dropped, for any reason, ends
    /// the draw: it and every later line are dropped, though they may be in view.
    pub(crate) fn draw(&mut self, lines: &[Line], drawn: &mut Vec<Line>) {
        for line in lines {
            let Some(kept) = self.weigh(line) else {
                return;
            };
            drawn.push(kept);
        }
    }

    /// What of `line` is drawn, if any: the part the view keeps (`LinesInView`), drawn only while
    /// the transfers waiting are within its shape's limit (`QueueLimits`) and its blocks fit what
    /// the buffer has left (`DrawBuffer`); a line drawn adds its transfers and its blocks.
    fn weigh(&mut self, line: &Line) -> Option<Line> {
        let kept = self.view.keep(line)?;
        let shape = Shape::of(&kept);
        let buffer_left = usize::from(self.limits.buffer_blocks).saturating_sub(self.blocks);
        if self.queued > self.limits.most_waiting(shape) || kept.looks.len() > buffer_left {
            return None;
        }
        self.queued = self.queued.saturating_add(shape.transfers());
        self.blocks = self.blocks.saturating_add(kept.looks.len());
        Some(kept)
    }
}
