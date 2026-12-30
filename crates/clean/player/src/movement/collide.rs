use crate::movement::refused::{Question, Refused};
use crate::movement::tick::MovementTurn;
use crate::movement::travel::TravelDistance;
use crate::pose::Pose;
use collision::is_wrapped_overlap;
use core::num::Wrapping;
use types::{
    Block, Fixed, GridCell, Heading, Hitbox, InsidePoint, InsideTouch, Oriented, Pair, Parity,
    Parts, Position, Px, Quarter, Radius, ReachedTouch, Slope, SlopeFaces, Span, SpanCell,
    SpanLength, SpanWay, Touch, TouchPassage, Way, World, ZERO, fixed, px,
};

const ONE: Px = Wrapping(1);
const NONE: Px = Wrapping(0);
const CELL_BITS: u32 = 4;
const IN_CELL: Px = Wrapping(15);
const QUARTER_BITS: u32 = 3;
const QUARTER_COUNT: u16 = 1 << u16::BITS.strict_sub(QUARTER_BITS);
const QUARTER_MASK: u16 = QUARTER_COUNT.strict_sub(1);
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

const fn is_positive_heading(h: Heading) -> bool {
    matches!(h, Heading::Right | Heading::Down)
}

pub(crate) fn vertical_heading(by: Fixed) -> Heading {
    if by.is_negative() {
        Heading::Up
    } else {
        Heading::Down
    }
}

const fn cell(Wrapping(pixel): Px) -> u16 {
    pixel >> CELL_BITS
}

const fn is_negative_pixel(Wrapping(pixel): Px) -> bool {
    pixel.cast_signed() < 0
}

struct Extent {
    first: Px,
    last: Px,
}

fn extent(p: Px, r: Px) -> Extent {
    Extent {
        first: p - r,
        last: p + r - ONE,
    }
}

struct QuarterSpan {
    first: u16,
    distance: u16,
}

impl QuarterSpan {
    const fn of(
        Extent {
            first: Wrapping(first),
            last: Wrapping(last),
        }: Extent,
    ) -> Self {
        let first_quarter = first >> QUARTER_BITS;
        let last_quarter = last >> QUARTER_BITS;
        Self {
            first: first_quarter,
            distance: Self::forward_distance(first_quarter, last_quarter),
        }
    }

    const fn forward_distance(from: u16, to: u16) -> u16 {
        let from_quarter = from & QUARTER_MASK;
        let to_quarter = to & QUARTER_MASK;
        QUARTER_COUNT
            .strict_add(to_quarter)
            .strict_sub(from_quarter)
            % QUARTER_COUNT
    }

    const fn has_quarter(&self, quarter: u16) -> bool {
        Self::forward_distance(self.first, quarter) <= self.distance
    }
}

fn edge(p: Px, r: Px, h: Heading) -> Px {
    let Extent { first, last } = extent(p, r);
    if is_positive_heading(h) { last } else { first }
}

enum SlopeContact {
    Floor { past: Px },
    Ceiling { past: Px },
}

fn slope_contact(s: Slope, h: Heading, at: Pair<Px>) -> Option<SlopeContact> {
    let row = match s.faces {
        SlopeFaces::Floor => at.y,
        SlopeFaces::Ceiling => !at.y,
    } & IN_CELL;
    let Wrapping(column) = at.x & IN_CELL;
    let depth = s.depth.get(usize::from(column));
    let past = row + ONE - depth.copied().unwrap_or(FAR_PAST);
    if is_negative_pixel(past) {
        None
    } else {
        match (s.faces, h) {
            (SlopeFaces::Floor, Heading::Down) => Some(SlopeContact::Floor { past }),
            (SlopeFaces::Ceiling, Heading::Left | Heading::Right | Heading::Up) => {
                Some(SlopeContact::Ceiling { past })
            }
            (SlopeFaces::Floor, Heading::Left | Heading::Right | Heading::Up)
            | (SlopeFaces::Ceiling, Heading::Down) => None,
        }
    }
}

fn onward(h: Heading) -> Px {
    if is_positive_heading(h) { ONE } else { -ONE }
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
    fn inside_samples(self) -> [Option<InsideSample>; 3] {
        let y = self.at.y.pixel();
        let Extent {
            first: top,
            last: bottom,
        } = extent(y, self.r.y);
        let [top_row, centre_row, bottom_row] = [top, y, bottom].map(cell);
        [
            Some(InsideSample {
                height: bottom,
                point: InsidePoint::Bottom,
            }),
            if centre_row == bottom_row {
                None
            } else {
                Some(InsideSample {
                    height: y,
                    point: InsidePoint::Centre,
                })
            },
            if top_row != bottom_row && bottom_row ^ centre_row ^ top_row != 0 {
                Some(InsideSample {
                    height: top,
                    point: InsidePoint::Top,
                })
            } else {
                None
            },
        ]
    }

    pub fn vertical(self, by: Fixed, probe: Probe) -> Axis {
        self.axis(vertical_heading(by), by.size(), probe)
    }

    pub const fn axis(self, heading: Heading, dist: Fixed, probe: Probe) -> Axis {
        let Oriented {
            along: from,
            across,
        } = self.at.along(heading);
        let Oriented {
            along: ra,
            across: rc,
        } = self.r.along(heading);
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

struct FlushBoundary {
    pixel: Px,
    fraction: u16,
}

impl Axis {
    fn shorten(&mut self, block: Block) {
        if let Some(dist) = slope_walk(self, block) {
            self.dist = dist;
        }
    }

    fn signed_travel(&self, distance: Fixed) -> TravelDistance {
        TravelDistance(if is_positive_heading(self.heading) {
            distance
        } else {
            -distance
        })
    }

    fn to(&self) -> Fixed {
        if is_positive_heading(self.heading) {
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
        let gone = if is_negative_pixel(by) { NONE } else { by };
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
        let boundary = if is_positive_heading(self.heading) {
            FlushBoundary {
                pixel: (lead & !within) - self.ra,
                fraction: FLUSH,
            }
        } else {
            FlushBoundary {
                pixel: (lead | within) + ONE + self.ra,
                fraction: 0,
            }
        };
        self.put(self.ahead(boundary.pixel), boundary.fraction, Some(stop))
    }

    fn enemy(&self, e: Hitbox) -> Option<Moved> {
        let ea = e.centre.along(self.heading).along;
        let era = e.radius.along(self.heading).along;
        let gap = self.ahead(ea) - era - self.ra;
        let fraction = if is_positive_heading(self.heading) {
            self.from.sub() | self.dist.sub()
        } else {
            self.to().sub()
        };
        let reach = self.to().pixel()
            + if fraction != 0 {
                onward(self.heading)
            } else {
                NONE
            };
        let body = Hitbox {
            centre: Pair::from_along(self.heading, reach, self.across.pixel()),
            radius: Pair::from_along(self.heading, self.ra, self.rc),
        };
        if !is_wrapped_overlap(body, e) || is_negative_pixel(gap) {
            None
        } else {
            Some(self.enemy_stop(gap))
        }
    }

    fn enemy_stop(&self, gap: Px) -> Moved {
        let moved = self.put(gap, self.from.sub(), Some(Stop::Enemy));
        let to = if gap == NONE {
            Position {
                x: moved.to.x,
                y: moved.to.y.with_sub(0),
            }
        } else {
            moved.to
        };
        Moved { to, ..moved }
    }

    fn unblocked(&self) -> Moved {
        let moved = self.put(self.ahead(self.to().pixel()), self.to().sub(), None);
        Moved {
            accepted: self.signed_travel(self.dist),
            ..moved
        }
    }

    fn stop(&self, block: Block, k: u16) -> Option<Moved> {
        let seats = if self.heading == Heading::Down {
            Stop::Seats
        } else {
            Stop::Flat
        };
        match block {
            Block::Solid | Block::Answered => Some(self.flush(IN_CELL, Stop::Flat)),
            Block::Stepped(q) => self.quarter_stop(q, k, seats),
            Block::Slope(s) => self.centre_slope(s, k),
            Block::Air | Block::StandsFor(_) => None,
        }
    }

    fn centre_slope(&self, slope: Slope, k: u16) -> Option<Moved> {
        if self.heading.is_vertical() && k == cell(self.across.pixel()) {
            self.slope(slope)
        } else {
            None
        }
    }

    fn quarter_stop(&self, quarters: [[Quarter; 2]; 2], k: u16, seats: Stop) -> Option<Moved> {
        if self.has_quarter_contact(quarters, k) {
            Some(self.flush(IN_QUARTER, seats))
        } else {
            None
        }
    }

    fn has_quarter_contact(&self, quarters: [[Quarter; 2]; 2], k: u16) -> bool {
        let quarters_reached = QuarterSpan::of(extent(self.across.pixel(), self.rc));
        let Wrapping(lead) = self.lead();
        let half = usize::from((lead >> QUARTER_BITS) & 1);
        let near = k << 1;
        [near, near | 1]
            .into_iter()
            .filter(|&q| quarters_reached.has_quarter(q))
            .any(|q| self.is_solid_quarter(quarters, half, q))
    }

    fn is_solid_quarter(&self, quarters: [[Quarter; 2]; 2], half: usize, q: u16) -> bool {
        let at = Pair::from_along(self.heading, half, usize::from(q & 1));
        quarters.get(at.y).and_then(|row| row.get(at.x)) == Some(&Quarter::Solid)
    }

    fn slope(&self, s: Slope) -> Option<Moved> {
        let at = Pair {
            x: self.across.pixel(),
            y: self.lead(),
        };
        let by = match (slope_contact(s, self.heading, at)?, self.way) {
            (SlopeContact::Floor { past }, _) => Some(self.dist.pixel() - past),
            (SlopeContact::Ceiling { .. }, Way::Move(_)) => Some(NONE),
            (SlopeContact::Ceiling { .. }, Way::Look) => None,
        }?;
        Some(self.put(by, self.from.sub(), Some(Stop::Flat)))
    }
}

fn slope_walk(a: &Axis, block: Block) -> Option<Fixed> {
    let Block::Slope(slope) = block else {
        return None;
    };
    if a.probe == Probe::Walk && slope.faces == SlopeFaces::Floor {
        Some(walked_slope(a, slope))
    } else {
        None
    }
}

fn walked_slope(a: &Axis, slope: Slope) -> Fixed {
    let cut = if is_positive_heading(a.heading) {
        a.dist.to_8_8()
    } else {
        -(-a.dist).to_8_8()
    };
    let Wrapping(distance) = cut;
    let types::SlopeFactor(factor) = slope.factor;
    Wrapping(u32::from(distance)) * Wrapping(u32::from(factor))
}

const fn across(heading: Heading, cell: GridCell) -> u16 {
    if heading.is_vertical() {
        cell.x()
    } else {
        cell.y()
    }
}

const fn refused<R>(span: Span, cell: GridCell, reason: R) -> Refused<R> {
    Refused {
        question: Question::Span { span, cell },
        reason,
    }
}

struct SpanOrigin {
    offset: Px,
    way: SpanWay,
}

struct InsideSample {
    height: Px,
    point: InsidePoint,
}

struct ResolvedCell {
    answer: SpanCell,
    coordinate: GridCell,
}

impl<W: World, B: FnMut(Pose) -> Radius> MovementTurn<'_, W, B> {
    fn ask_one(&self, cell: GridCell) -> Result<SpanCell, Refused<W::Reason>> {
        let span = Span::one(cell);
        self.world
            .span_cell(span, 0)
            .map_err(|reason| refused(span, cell, reason))
    }

    fn follow(
        &self,
        answer: SpanCell,
        coordinate: GridCell,
    ) -> Result<ResolvedCell, Refused<W::Reason>> {
        match answer.block {
            Block::StandsFor(Some(next)) => self.follow(self.ask_one(next)?, next),
            Block::StandsFor(None) => Ok(ResolvedCell {
                answer: SpanCell {
                    block: Block::Air,
                    ..answer
                },
                coordinate,
            }),
            Block::Air | Block::Solid | Block::Answered | Block::Slope(_) | Block::Stepped(_) => {
                Ok(ResolvedCell { answer, coordinate })
            }
        }
    }

    fn touch(&self, reached: ReachedTouch) -> Result<TouchPassage, Refused<W::Reason>> {
        self.world
            .lets_through(reached.room_cell, reached.touch.way)
            .map_err(|reason| Refused {
                question: Question::Touch(reached.touch),
                reason,
            })
    }

    fn span(&self, a: &Axis) -> Span {
        let Extent { first, last } = extent(a.across.pixel(), a.rc);
        let origin = match (a.heading, self.frame.parity) {
            (Heading::Left | Heading::Right, _) => SpanOrigin {
                offset: first,
                way: SpanWay::Down,
            },
            (Heading::Up | Heading::Down, Parity::Even) => SpanOrigin {
                offset: first,
                way: SpanWay::Right,
            },
            (Heading::Up | Heading::Down, Parity::Odd) => SpanOrigin {
                offset: last,
                way: SpanWay::Left,
            },
        };
        Span {
            first: GridCell::holding(Pair::from_along(a.heading, a.lead(), origin.offset)),
            way: origin.way,
            length: SpanLength::across(first, last),
        }
    }

    fn sloped(&self, b: Bounds, h: Heading) -> Result<Option<SlopeContact>, Refused<W::Reason>> {
        let at = Pair {
            x: b.at.x.pixel(),
            y: edge(b.at.y.pixel(), b.r.y, h),
        };
        let cell = GridCell::holding(at);
        let ResolvedCell { answer, .. } = self.follow(self.ask_one(cell)?, cell)?;
        let Block::Slope(surface) = answer.block else {
            return Ok(None);
        };
        Ok(slope_contact(surface, h, at))
    }

    pub fn inside(&self, b: Bounds) -> Result<Vec<InsideTouch>, Refused<W::Reason>> {
        let x = b.at.x.pixel();
        b.inside_samples()
            .into_iter()
            .flatten()
            .map(|sample| self.inside_touch(x, sample))
            .collect()
    }

    fn inside_touch(
        &self,
        x: Px,
        InsideSample { height, point }: InsideSample,
    ) -> Result<InsideTouch, Refused<W::Reason>> {
        let cell = GridCell::holding(Pair { x, y: height });
        let answer = self
            .world
            .inside_sample(cell)
            .map_err(|reason| refused(Span::one(cell), cell, reason))?;
        let resolved = self.follow(answer, cell)?;
        Ok(InsideTouch {
            cell: resolved.coordinate.into(),
            room_cell: resolved.answer.cell,
            point,
        })
    }

    fn enemies(&self, a: &Axis) -> Option<Moved> {
        self.world.solid_enemies().iter().find_map(|&e| a.enemy(e))
    }

    pub fn go(&mut self, a: Axis) -> Result<Moved, Refused<W::Reason>> {
        let enemy_stop = match a.probe {
            Probe::Blocks => None,
            Probe::Enemies | Probe::Walk | Probe::Move | Probe::NearWall => self.enemies(&a),
        };
        match enemy_stop {
            Some(stopped) => Ok(stopped),
            None => self.terrain_move(a),
        }
    }

    pub(crate) fn shove_sideways(
        &mut self,
        terrain: Axis,
        enemy: Axis,
    ) -> Result<Moved, Refused<W::Reason>> {
        if enemy.heading == terrain.heading {
            self.go(terrain)
        } else {
            self.shove_past_enemy(terrain, enemy)
        }
    }

    fn shove_past_enemy(
        &mut self,
        terrain: Axis,
        enemy: Axis,
    ) -> Result<Moved, Refused<W::Reason>> {
        let Some(target) = self.enemies(&enemy) else {
            return self.terrain_move(terrain);
        };
        let moved = terrain.put(target.gone, terrain.from.sub(), target.stop);
        let to = Position {
            x: moved.to.x,
            y: target.to.y,
        };
        Ok(Moved { to, ..moved })
    }

    fn terrain_move(&mut self, aimed: Axis) -> Result<Moved, Refused<W::Reason>> {
        let mut a = Axis {
            terrain_target: Some(aimed.to()),
            ..aimed
        };
        let stopped = if a.probe == Probe::Enemies {
            None
        } else {
            self.blocks(&mut a)?
        };
        match stopped {
            Some(stop) => Ok(stop),
            None => Ok(a.unblocked()),
        }
    }

    fn blocks(&mut self, a: &mut Axis) -> Result<Option<Moved>, Refused<W::Reason>> {
        if a.dist == ZERO {
            Ok(None)
        } else {
            self.first_block_stop(a)
        }
    }

    fn first_block_stop(&mut self, a: &mut Axis) -> Result<Option<Moved>, Refused<W::Reason>> {
        let span = self.span(a);
        span.geometric_cells()
            .enumerate()
            .find_map(|(number, cell)| {
                self.world
                    .span_cell(span, number)
                    .map_err(|reason| refused(span, cell, reason))
                    .and_then(|answer| self.block_stop(a, cell, answer))
                    .transpose()
            })
            .transpose()
    }

    fn block_stop(
        &mut self,
        axis: &mut Axis,
        cell: GridCell,
        answer: SpanCell,
    ) -> Result<Option<Moved>, Refused<W::Reason>> {
        let ResolvedCell {
            answer: SpanCell {
                cell: room_cell,
                block,
            },
            coordinate,
        } = self.follow(answer, cell)?;
        let reached = ReachedTouch {
            touch: Touch {
                cell: coordinate.into(),
                way: axis.way,
            },
            room_cell,
        };
        self.reached.push(reached);
        axis.shorten(block);
        if matches!(block, Block::Answered) && self.touch(reached)? == TouchPassage::Open {
            Ok(None)
        } else {
            Ok(axis.stop(block, across(axis.heading, cell)))
        }
    }

    pub(crate) fn sideways(&mut self, axis: Axis) -> Result<Moved, Refused<W::Reason>> {
        let limit = fixed(self.rules.move_limit, axis.dist.sub());
        self.go(Axis {
            dist: axis.dist.min(limit),
            ..axis
        })
    }

    pub(crate) fn probe_vertical(&mut self, axis: Axis) -> Result<Moved, Refused<W::Reason>> {
        let long = self.rules.long_look;
        if axis.probe != Probe::Blocks || axis.dist < long {
            self.go(axis)
        } else {
            let first = self.go(Axis { dist: long, ..axis })?;
            match first {
                hit @ Moved { stop: Some(_), .. } => Ok(hit),
                Moved { stop: None, .. } => self.go(axis),
            }
        }
    }

    pub(crate) fn slope_check(
        &self,
        b: Bounds,
        h: Heading,
    ) -> Result<Option<Px>, Refused<W::Reason>> {
        Ok(match self.sloped(b, h)? {
            Some(SlopeContact::Floor { past: NONE }) | None => None,
            Some(SlopeContact::Floor { past }) => Some(past * -ONE),
            Some(SlopeContact::Ceiling { past }) => Some(past),
        })
    }
}
