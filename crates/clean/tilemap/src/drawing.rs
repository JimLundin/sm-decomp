use crate::block_program::Direction;
use types::{Cell, Look, Pair};

const CELL_PIXELS: u16 = 16;

const SCREEN_ROWS: i32 = 16;

const ROW_WINDOW_COLUMNS: i32 = 18;

const COLUMN_WINDOW_COLUMNS: i32 = 17;

const SCREEN_COLUMNS: u16 = 16;

const ROW_TRANSFERS: u32 = 2;

const CROSSING_ROW_TRANSFERS: u32 = 4;

const COLUMN_TRANSFERS: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub first: Cell,
    pub direction: Direction,
    pub looks: Vec<Look>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View(pub Pair<u16>);

#[derive(Clone, Copy)]
struct Span {
    first: i32,
    last: i32,
}

impl Span {
    const fn starting(first: i32, length: i32) -> Self {
        Self {
            first,
            last: first.saturating_add(length).saturating_sub(1),
        }
    }

    const fn has_coordinate(self, at: i32) -> bool {
        self.first <= at && at <= self.last
    }
}

struct LineWindow {
    fixed: Span,
    along: Span,
    fixed_at: i32,
    first_at: i32,
}

impl View {
    fn rows(self) -> Span {
        Span::starting(i32::from(self.0.y / CELL_PIXELS), SCREEN_ROWS)
    }

    fn row_window(self) -> Span {
        let first_whole = i32::from(self.0.x.div_ceil(CELL_PIXELS));
        Span::starting(first_whole.saturating_sub(1), ROW_WINDOW_COLUMNS)
    }

    fn column_window(self) -> Span {
        Span::starting(i32::from(self.0.x / CELL_PIXELS), COLUMN_WINDOW_COLUMNS)
    }

    fn window(self, line: &Line) -> LineWindow {
        let x = i32::from(line.first.x);
        let y = i32::from(line.first.y);
        match line.direction {
            Direction::Across => LineWindow {
                fixed: self.rows(),
                along: self.row_window(),
                fixed_at: y,
                first_at: x,
            },
            Direction::Down => LineWindow {
                fixed: self.column_window(),
                along: self.rows(),
                fixed_at: x,
                first_at: y,
            },
        }
    }

    fn keep(self, line: &Line) -> Option<Line> {
        let LineWindow {
            fixed,
            along,
            fixed_at,
            first_at,
        } = self.window(line);
        if !fixed.has_coordinate(fixed_at) {
            return None;
        }
        let first = first_at.max(along.first);
        if first > along.last {
            return None;
        }
        let before = usize::try_from(first.saturating_sub(first_at)).ok()?;
        let visible = usize::try_from(along.last.saturating_sub(first))
            .ok()?
            .saturating_add(1);
        let looks: Vec<Look> = line
            .looks
            .iter()
            .skip(before)
            .take(visible)
            .copied()
            .collect();
        if looks.is_empty() {
            None
        } else {
            Some(Line {
                first: line.direction.advance(line.first, before)?,
                direction: line.direction,
                looks,
            })
        }
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Row,
    CrossingRow,
    Column,
}

impl Shape {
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

    const fn transfers(self) -> u32 {
        match self {
            Self::Row => ROW_TRANSFERS,
            Self::CrossingRow => CROSSING_ROW_TRANSFERS,
            Self::Column => COLUMN_TRANSFERS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawLimits {
    pub row: u16,
    pub crossing_row: u16,
    pub column: u16,
    pub buffer_blocks: u16,
}

impl DrawLimits {
    pub const REFERENCE: Self = Self {
        row: 68,
        crossing_row: 32,
        column: 34,
        buffer_blocks: 64,
    };

    fn most_waiting(self, shape: Shape) -> u32 {
        u32::from(match shape {
            Shape::Row => self.row,
            Shape::CrossingRow => self.row.min(self.crossing_row),
            Shape::Column => self.column,
        })
    }
}

pub(crate) struct Drawing {
    limits: DrawLimits,
    view: View,
    queued: u32,
    blocks: usize,
}

impl Drawing {
    pub(crate) const fn new(limits: DrawLimits, view: View, transfers_before: u32) -> Self {
        Self {
            limits,
            view,
            queued: transfers_before,
            blocks: 0,
        }
    }

    pub(crate) const fn queue(&mut self, transfers: u32) {
        self.queued = self.queued.saturating_add(transfers);
    }

    pub(crate) fn draw(&mut self, lines: &[Line], drawn: &mut Vec<Line>) {
        drawn.extend(lines.iter().map_while(|line| self.weigh(line)));
    }

    fn weigh(&mut self, line: &Line) -> Option<Line> {
        let kept = self.view.keep(line)?;
        let shape = Shape::of(&kept);
        let buffer_left = usize::from(self.limits.buffer_blocks).saturating_sub(self.blocks);
        if self.queued > self.limits.most_waiting(shape) || kept.looks.len() > buffer_left {
            None
        } else {
            self.queued = self.queued.saturating_add(shape.transfers());
            self.blocks = self.blocks.saturating_add(kept.looks.len());
            Some(kept)
        }
    }
}
