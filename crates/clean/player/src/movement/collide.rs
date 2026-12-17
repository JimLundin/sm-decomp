use crate::movement::refused::{Asked, Question, Refused};
use crate::movement::tick::MovementTurn;
use crate::movement::travel::TravelDistance;
use collision::wrapped_radii_overlap;
use core::num::Wrapping;
use types::{
    Block, Cell, Fixed, GridCell, Heading, Hitbox, Pair, Parity, Parts, Position, Px, Radius,
    Slope, SlopeFaces, Span, SpanLength, SpanWay, Touch, Way, World, ZERO, fixed, px,
};

const ONE: Px = Wrapping(1);
const NONE: Px = Wrapping(0);
const CELL_BITS: u32 = 4;
const IN_CELL: Px = Wrapping(15);
const CELL: Px = Wrapping(16);
const QUARTER_BITS: u32 = 3;
const QUARTERS: u16 = 8_191;
const QUARTER: Px = Wrapping(8);
const IN_QUARTER: Px = Wrapping(7);
const FLUSH: u16 = u16::MAX;
const FAR_PAST: Px = Wrapping(17);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub at: Position,
    pub r: Radius,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    Flat,
    Seats,
    Enemy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Probe {
    Walk,
    Move,
    NearWall,
    Enemies,
    Blocks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub to: Position,
    pub stop: Option<Stop>,
    pub gone: Px,
    pub accepted: TravelDistance,
}

const fn grows(h: Heading) -> bool {
    matches!(h, Heading::Right | Heading::Down)
}

pub fn vertical_heading(by: Fixed) -> Heading {
    if by.negative() {
        Heading::Up
    } else {
        Heading::Down
    }
}

const fn cell(p: Px) -> u16 {
    p.0 >> CELL_BITS
}

const fn below_zero(p: Px) -> bool {
    p.0.cast_signed() < 0
}

fn extent(p: Px, r: Px) -> (Px, Px) {
    (p - r, p + r - ONE)
}

fn edge(p: Px, r: Px, h: Heading) -> Px {
    let (lo, hi) = extent(p, r);
    if grows(h) { hi } else { lo }
}

fn past(s: Slope, h: Heading, at: Pair<Px>) -> Option<Px> {
    let floor = s.faces == SlopeFaces::Floor;
    let row = (if floor { at.y } else { !at.y }) & IN_CELL;
    let depth = s.depth.get(usize::from((at.x & IN_CELL).0));
    let past = row + ONE - depth.copied().unwrap_or(FAR_PAST);
    if !below_zero(past) && floor == (h == Heading::Down) {
        Some(past)
    } else {
        None
    }
}

fn onward(h: Heading) -> Px {
    if grows(h) { ONE } else { -ONE }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis {
    heading: Heading,
    probe: Probe,
    way: Way,
    dist: Fixed,
    terrain_target: Option<Fixed>,
    from: Fixed,
    across: Fixed,
    ra: Px,
    rc: Px,
}

impl Bounds {
    pub fn vertical(self, by: Fixed, probe: Probe) -> Axis {
        self.axis(vertical_heading(by), by.size(), probe)
    }

    pub const fn axis(self, heading: Heading, dist: Fixed, probe: Probe) -> Axis {
        let ((from, across), (ra, rc)) = (self.at.along(heading), self.r.along(heading));
        let way = if matches!(probe, Probe::Walk | Probe::Move) {
            Way::Move(heading)
        } else {
            Way::Look
        };
        Axis {
            heading,
            probe,
            way,
            dist,
            terrain_target: None,
            from,
            across,
            ra,
            rc,
        }
    }
}

impl Axis {
    fn signed_travel(&self, distance: Fixed) -> TravelDistance {
        TravelDistance(if grows(self.heading) {
            distance
        } else {
            -distance
        })
    }

    fn to(&self) -> Fixed {
        if grows(self.heading) {
            self.from + self.dist
        } else {
            self.from - self.dist
        }
    }

    fn ahead(&self, p: Px) -> Px {
        (p - self.from.pixel()) * onward(self.heading)
    }

    fn lead(&self) -> Px {
        let Some(target) = self.terrain_target else {
            return edge(self.to().pixel(), self.ra, self.heading);
        };
        edge(target.pixel(), self.ra, self.heading)
    }

    fn put(&self, by: Px, sub: u16, stop: Option<Stop>) -> Moved {
        let gone = if below_zero(by) { NONE } else { by };
        let moved = if self.way == Way::Look { NONE } else { gone };
        let along = fixed(self.from.pixel() + moved * onward(self.heading), sub);
        Moved {
            to: Pair::from_along(self.heading, along, self.across),
            stop,
            gone,
            accepted: self.signed_travel(px(gone)),
        }
    }

    fn flush(&self, within: Px, stop: Stop) -> Moved {
        let lead = self.lead();
        let (pixel, sub) = if grows(self.heading) {
            ((lead & !within) - self.ra, FLUSH)
        } else {
            ((lead | within) + ONE + self.ra, 0)
        };
        self.put(self.ahead(pixel), sub, Some(stop))
    }

    fn enemy(&self, e: Hitbox) -> Option<Moved> {
        let (ea, _) = e.centre.along(self.heading);
        let (era, _) = e.radius.along(self.heading);
        let gap = self.ahead(ea) - era - self.ra;
        let push = if grows(self.heading) {
            self.from.sub() | self.dist.sub()
        } else {
            self.to().sub()
        } != 0;
        let reach = self.to().pixel() + if push { onward(self.heading) } else { NONE };
        let body = Hitbox {
            centre: Pair::from_along(self.heading, reach, self.across.pixel()),
            radius: Pair::from_along(self.heading, self.ra, self.rc),
        };
        if !wrapped_radii_overlap(body, e) || below_zero(gap) {
            return None;
        }
        let mut moved = self.put(gap, self.from.sub(), Some(Stop::Enemy));
        if gap == NONE {
            moved.to.y = moved.to.y.with_sub(0);
        }
        Some(moved)
    }

    fn stop(&self, block: Block, k: u16) -> Option<Moved> {
        let seats = if self.heading == Heading::Down {
            Stop::Seats
        } else {
            Stop::Flat
        };
        let centre = self.heading.vertical() && k == cell(self.across.pixel());
        match block {
            Block::Solid | Block::Answered => Some(self.flush(IN_CELL, Stop::Flat)),
            Block::Stepped(q) if self.stepped(q, k) => Some(self.flush(IN_QUARTER, seats)),
            Block::Slope(s) if centre => self.slope(s),
            Block::Stepped(_) | Block::Slope(_) | Block::Air | Block::StandsFor(_) => None,
        }
    }

    fn stepped(&self, [upper, lower]: [[bool; 2]; 2], k: u16) -> bool {
        let (lo, hi) = extent(self.across.pixel(), self.rc);
        let first = lo.0 >> QUARTER_BITS;
        let overlaps = |q: u16| {
            q.wrapping_sub(first) & QUARTERS
                <= (hi.0 >> QUARTER_BITS).wrapping_sub(first) & QUARTERS
        };
        let half = self.lead() & QUARTER != NONE;
        let near = k << 1;
        [near, near | 1]
            .into_iter()
            .filter(|&q| overlaps(q))
            .any(|q| {
                let at = Pair::from_along(self.heading, half, q & 1 != 0);
                filled_quarter([upper, lower], at)
            })
    }

    fn slope(&self, s: Slope) -> Option<Moved> {
        let floor = s.faces == SlopeFaces::Floor;
        let at = Pair {
            x: self.across.pixel(),
            y: self.lead(),
        };
        let past = past(s, self.heading, at).filter(|_| floor || self.way != Way::Look)?;
        let by = if floor {
            self.dist.pixel() - past
        } else {
            NONE
        };
        Some(self.put(by, self.from.sub(), Some(Stop::Flat)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Line {
    span: Span,
    heading: Heading,
    lead: Px,
    from: Px,
    step: Px,
}

impl Line {
    fn cells(self) -> impl Iterator<Item = (u16, GridCell)> {
        (0..self.span.length.get())
            .scan(self.from, move |across, _| {
                let here = *across;
                *across += self.step;
                Some(here)
            })
            .map(move |across| {
                let at = Pair::from_along(self.heading, self.lead, across);
                (cell(across), GridCell::holding(at))
            })
    }
}

const fn filled_quarter([upper, lower]: [[bool; 2]; 2], at: Pair<bool>) -> bool {
    let [left, right] = if at.y { lower } else { upper };
    if at.x { right } else { left }
}

fn refusing<R>(span: Span, cell: GridCell) -> impl FnOnce(R) -> Refused<R> {
    move |reason| Refused {
        question: Question::Span { span, cell },
        reason,
    }
}

impl<W: World> MovementTurn<'_, W> {
    fn ask_one(&self, cell: GridCell) -> Asked<Block, W> {
        let span = Span::one(cell);
        (self.world.span(span))().map_err(refusing(span, cell))
    }

    fn follow(&self, block: Block, cell: GridCell) -> Asked<(Block, GridCell), W> {
        let (mut block, mut at) = (block, cell);
        while let Block::StandsFor(Some(next)) = block {
            at = next;
            block = self.ask_one(at)?;
        }
        if block == Block::StandsFor(None) {
            return Ok((Block::Air, at));
        }
        Ok((block, at))
    }

    fn resolve(&self, cell: GridCell) -> Asked<(Block, GridCell), W> {
        self.follow(self.ask_one(cell)?, cell)
    }

    fn touch(&self, touch: Touch) -> Asked<bool, W> {
        self.world
            .lets_through(touch.cell, touch.way)
            .map_err(|reason| Refused {
                question: Question::Touch(touch),
                reason,
            })
    }

    fn line(&self, a: &Axis) -> Line {
        let (lo, hi) = extent(a.across.pixel(), a.rc);
        let odd = self.frame.parity == Parity::Odd;
        let (way, from, step) = match (a.heading.vertical(), odd) {
            (false, _) => (SpanWay::Down, lo, CELL),
            (true, false) => (SpanWay::Right, lo, CELL),
            (true, true) => (SpanWay::Left, hi, -CELL),
        };
        let lead = a.lead();
        Line {
            span: Span {
                first: GridCell::holding(Pair::from_along(a.heading, lead, from)),
                way,
                length: SpanLength::across(lo, hi),
            },
            heading: a.heading,
            lead,
            from,
            step,
        }
    }

    fn sloped(&self, b: Bounds, h: Heading) -> Asked<Option<Px>, W> {
        let at = Pair {
            x: b.at.x.pixel(),
            y: edge(b.at.y.pixel(), b.r.y, h),
        };
        let (Block::Slope(surface), _) = self.resolve(GridCell::holding(at))? else {
            return Ok(None);
        };
        Ok(past(surface, h, at))
    }

    pub fn inside(&self, b: Bounds) -> Asked<Vec<Cell>, W> {
        let (x, y) = (b.at.x.pixel(), b.at.y.pixel());
        let (top, bottom) = extent(y, b.r.y);
        let [top_row, centre_row, bottom_row] = [top, y, bottom].map(cell);
        let rows = [
            Some(bottom),
            if centre_row == bottom_row {
                None
            } else {
                Some(y)
            },
            if top_row != bottom_row && bottom_row ^ centre_row ^ top_row != 0 {
                Some(top)
            } else {
                None
            },
        ];
        rows.into_iter()
            .flatten()
            .map(|y| Ok(self.resolve(GridCell::holding(Pair { x, y }))?.1.into()))
            .collect()
    }

    fn shorten(a: &mut Axis, block: Block) {
        let Block::Slope(slope) = block else {
            return;
        };
        if a.probe != Probe::Walk || slope.faces != SlopeFaces::Floor {
            return;
        }
        let cut = if grows(a.heading) {
            a.dist.to_8_8()
        } else {
            -(-a.dist).to_8_8()
        };
        a.dist = Wrapping(u32::from(cut.0)) * Wrapping(u32::from(slope.factor.0));
    }

    fn enemies(&self, a: &Axis) -> Option<Moved> {
        self.world.solid_enemies().iter().find_map(|&e| a.enemy(e))
    }

    pub fn go(&mut self, a: Axis) -> Asked<Moved, W> {
        let enemy_stop = match a.probe {
            Probe::Blocks => None,
            Probe::Enemies | Probe::Walk | Probe::Move | Probe::NearWall => self.enemies(&a),
        };
        if let Some(stopped) = enemy_stop {
            return Ok(stopped);
        }
        self.terrain_move(a)
    }

    pub(crate) fn shove_sideways(&mut self, terrain: Axis, enemy: Axis) -> Asked<Moved, W> {
        if enemy.heading == terrain.heading {
            return self.go(terrain);
        }
        let Some(enemy) = self.enemies(&enemy) else {
            return self.terrain_move(terrain);
        };
        let mut moved = terrain.put(enemy.gone, terrain.from.sub(), enemy.stop);
        moved.to.y = enemy.to.y;
        Ok(moved)
    }

    fn terrain_move(&mut self, mut a: Axis) -> Asked<Moved, W> {
        a.terrain_target = Some(a.to());
        let stopped = if a.probe == Probe::Enemies {
            None
        } else {
            self.blocks(&mut a)?
        };
        if let Some(stopped) = stopped {
            return Ok(stopped);
        }
        let mut moved = a.put(a.ahead(a.to().pixel()), a.to().sub(), None);
        moved.accepted = a.signed_travel(a.dist);
        Ok(moved)
    }

    fn blocks(&mut self, a: &mut Axis) -> Asked<Option<Moved>, W> {
        if a.dist == ZERO {
            return Ok(None);
        }
        let (line, world) = (self.line(a), self.world);
        let mut answers = world.span(line.span);
        line.cells()
            .find_map(|slot| {
                answers()
                    .map_err(refusing(line.span, slot.1))
                    .and_then(|answer| self.block_stop(a, slot, answer))
                    .transpose()
            })
            .transpose()
    }

    fn block_stop(
        &mut self,
        axis: &mut Axis,
        (index, cell): (u16, GridCell),
        answer: Block,
    ) -> Asked<Option<Moved>, W> {
        let (block, at) = self.follow(answer, cell)?;
        let touch = Touch {
            cell: at.into(),
            way: axis.way,
        };
        self.reached.push(touch);
        Self::shorten(axis, block);
        let through = matches!(block, Block::Answered) && self.touch(touch)?;
        Ok(axis.stop(block, index).filter(|_| !through))
    }

    pub(crate) fn sideways(&mut self, mut axis: Axis) -> Asked<Moved, W> {
        let limit = fixed(self.rules.move_limit, axis.dist.sub());
        axis.dist = axis.dist.min(limit);
        self.go(axis)
    }

    pub(crate) fn up_or_down(&mut self, axis: Axis) -> Asked<Moved, W> {
        let long = self.rules.long_look;
        if axis.probe != Probe::Blocks || axis.dist < long {
            return self.go(axis);
        }
        let first = self.go(Axis { dist: long, ..axis })?;
        if first.stop.is_some() {
            return Ok(first);
        }
        self.go(axis)
    }

    pub(crate) fn slope_check(&self, b: Bounds, h: Heading) -> Asked<Option<Px>, W> {
        let floor = h == Heading::Down;
        let past = self.sloped(b, h)?.filter(|p| !floor || *p != NONE);
        Ok(past.map(|past| past * if floor { -ONE } else { ONE }))
    }
}
