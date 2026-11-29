//! Tilemap collision (`BlocksStopFlush`, `SolidEnemies`, `SlopesCarry`, `TouchedCells`,
//! `OtherBlockKinds`, `HerMotionAsksSpans`, `TheRoomRefuses`): one axis at a time, against the
//! room's grid of 16 px cells and the solid enemies' boxes. The world is data; each move asks the
//! room about the span of her leading edge's line, reads its answers in order, and reports the
//! cells it reaches; a refused question refuses the frame. Pixels are `Px`, whose arithmetic
//! wraps mod 2^16 as positions do. A frame's moves share their room, rules and cells in `Tick`,
//! whose collision methods these are.

use crate::refused::{Asked, Question, Refused};
use crate::tick::Tick;
use core::num::Wrapping;
use types::{
    Block, Cell, Fixed, GridCell, Heading, Hitbox, Pair, Parity, Parts, Position, Px, Radius,
    Slope, SlopeFaces, Span, SpanLength, SpanWay, Touch, TravelDistance, Way, World, ZERO, fixed,
    px,
};

/// `BlocksStopFlush`: one pixel.
const ONE: Px = Wrapping(1);
/// `BlocksStopFlush`: no pixels.
const NONE: Px = Wrapping(0);
/// `BlocksStopFlush`: a cell is 16 px: a pixel's cell is `p >> CELL_BITS`.
const CELL_BITS: u32 = 4;
/// `BlocksStopFlush`: a pixel's place within its cell, `p & IN_CELL`, and a cell's last row.
const IN_CELL: Px = Wrapping(15);
/// `HerMotionAsksSpans`: a cell is 16 px, the step from one cell of a span to the next.
const CELL: Px = Wrapping(16);
/// `BlocksStopFlush`: a stepped block's quarter is 8 px: a pixel's quarter is `p >> 3`.
const QUARTER_BITS: u32 = 3;
/// `BlocksStopFlush`: a quarter's place along an axis wraps as the pixels do: there are 8,192,
/// `q & QUARTERS`.
const QUARTERS: u16 = 8_191;
/// `BlocksStopFlush`: the bit of a pixel that says which half of its cell it is in.
const QUARTER: Px = Wrapping(8);
/// `BlocksStopFlush`: a pixel's place within its quarter.
const IN_QUARTER: Px = Wrapping(7);
/// `BlocksStopFlush`: the subpixel a stop moving right or down writes.
const FLUSH: u16 = u16::MAX;
/// `SlopesCarry`: a column far past's depth, which never meets her. A pixel's column in its
/// block, `x & 15`, is always one of a sloped block's 16; were it not, the column would hold none
/// of the surface, as one far past.
const FAR_PAST: Px = Wrapping(17);

/// `BlocksStopFlush`: a body's box, her centre and half-sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Her centre.
    pub at: Position,
    /// Her half-width and half-height.
    pub r: Radius,
}

/// What stopped a move.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// `BlocksStopFlush`'s solid block, a stepped block met any way but downward, or
    /// `SlopesCarry`'s sloped surface.
    Flat,
    /// `BlocksStopFlush`'s stepped block, met by a downward move or look, which seats her
    /// (`SlopesCarry`).
    Seats,
    /// `SolidEnemies`.
    Enemy,
}

/// What a move or a look is tested against, and the way its cells are reported (`TouchedCells`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Probe {
    /// `SlopesSlowTheWalk`: a horizontal move made with her vertical speed exactly 0, which a
    /// sloped floor at her leading edge shortens; else as a move.
    Walk,
    /// A move: solid enemies first, then blocks; its cells with its direction.
    Move,
    /// The near-wall test (`WallJump`), a look: tested as a move, its cells with the way `Look`.
    NearWall,
    /// Pose fit's enemy look: solid enemies alone, reaching no cells.
    Enemies,
    /// Pose fit's and the shrink's block look: blocks alone, its cells with the way `Look`.
    Blocks,
}

/// Where a move leaves her, what stopped it, and how far it got in whole px (a look's room). A
/// look doesn't move her: it leaves her where she was, with what it wrote to her as a stop would.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    /// Her position.
    pub to: Position,
    /// What stopped the move.
    pub stop: Option<Stop>,
    /// How far it went along its way, in whole px.
    pub gone: Px,
    /// Spec: `TravelledDistances`. Signed accepted travel before independent subpixel snapping.
    pub accepted: TravelDistance,
}

/// `BlocksStopFlush`: whether a move goes right or down, the way positions grow.
const fn grows(h: Heading) -> bool {
    matches!(h, Heading::Right | Heading::Down)
}

/// The way a signed vertical distance goes: up below zero, else down.
pub fn vertical_heading(by: Fixed) -> Heading {
    if by.negative() {
        Heading::Up
    } else {
        Heading::Down
    }
}

/// `BlocksStopFlush`: the cell a pixel is in, along one axis.
const fn cell(p: Px) -> u16 {
    p.0 >> CELL_BITS
}

/// Whether a pixel difference, read signed, is below zero: a stop behind where she starts
/// (`BlocksStopFlush`), an edge short of a slope's air row (`SlopesCarry`), boxes already
/// overlapping (`SolidEnemies`).
const fn below_zero(p: Px) -> bool {
    p.0.cast_signed() < 0
}

/// `TouchedCells`, `BlocksStopFlush`: the first and last pixel a body of half-size `r` spans
/// about `p`.
fn extent(p: Px, r: Px) -> (Px, Px) {
    (p - r, p + r - ONE)
}

/// `BlocksStopFlush`: her leading edge heading `h`: `p + r − 1` right or down, `p − r` left or up.
fn edge(p: Px, r: Px, h: Heading) -> Px {
    let (lo, hi) = extent(p, r);
    if grows(h) { hi } else { lo }
}

/// `SlopesCarry`, the one comparison every slope rule reads: how many rows past the air row next
/// to its surface (a floor's last air row above, a ceiling's first air row below) an edge on
/// a sloped block, at pixel `at`, is, where it is on that row or past it, and the surface faces
/// a move heading `h` (a floor one down, a ceiling one up). 0 is that air row, 1 the surface's
/// solid edge row, more is deeper into its solid part. The row and the surface's depth are both
/// counted from the block's open side, so an empty column's air row is the block's far row, and
/// a column far past is never reached.
fn past(s: Slope, h: Heading, at: Pair<Px>) -> Option<Px> {
    let floor = s.faces == SlopeFaces::Floor;
    let row = (if floor { at.y } else { !at.y }) & IN_CELL;
    let depth = s.depth.get(usize::from((at.x & IN_CELL).0));
    let past = row + ONE - depth.copied().unwrap_or(FAR_PAST);
    (!below_zero(past) && floor == (h == Heading::Down)).then_some(past)
}

/// `BlocksStopFlush`: one pixel on along a move heading `h`, as a signed pixel: +1 or −1.
fn onward(h: Heading) -> Px {
    if grows(h) { ONE } else { -ONE }
}

/// `BlocksStopFlush`: one move or look along its axis (`Tick::go` makes it), in the parts of it
/// its stops read, each worked out once where the move starts (`Bounds::axis`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis {
    /// The way she moves.
    heading: Heading,
    /// What it is tested against.
    probe: Probe,
    /// `TouchedCells`: the way its cells are reported: a walk's or a move's direction, or a look.
    way: Way,
    /// The move (`SlopesCarry`: a sloped floor's stop counts its pixel part, not the carry).
    dist: Fixed,
    /// Unshortened terrain target after the horizontal limit.
    terrain_target: Option<Fixed>,
    /// Her centre along the axis where she starts.
    from: Fixed,
    /// Her centre across it, its subpixel kept for where the move puts her.
    across: Fixed,
    /// Her half-size along the axis.
    ra: Px,
    /// Her half-size across it.
    rc: Px,
}

impl Bounds {
    /// `BlocksStopFlush`: a move of `dist` from this box heading `heading`, tested as `probe`
    /// says: the box's parts along the axis and across it. `TouchedCells`: a walk or a move
    /// reports its cells with its direction, anything else with the way `Look`.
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
    /// Spec: `TravelledDistances`. Keep signed travel's fractional borrow, left and up negative.
    fn signed_travel(&self, distance: Fixed) -> TravelDistance {
        TravelDistance(if grows(self.heading) {
            distance
        } else {
            -distance
        })
    }

    /// `BlocksStopFlush`: her centre along the axis at the move's target, the move added.
    fn to(&self) -> Fixed {
        if grows(self.heading) {
            self.from + self.dist
        } else {
            self.from - self.dist
        }
    }

    /// `BlocksStopFlush`: how far pixel `p` lies ahead of where she starts, along the move.
    fn ahead(&self, p: Px) -> Px {
        (p - self.from.pixel()) * onward(self.heading)
    }

    /// `BlocksStopFlush`: her leading edge at the target.
    fn lead(&self) -> Px {
        edge(
            self.terrain_target.unwrap_or_else(|| self.to()).pixel(),
            self.ra,
            self.heading,
        )
    }

    /// `BlocksStopFlush`, `SlopesCarry`: the move ending `by` whole px on from where she starts,
    /// with subpixel `sub`, stopped by `stop`; a stop never moves her backwards. A look leaves
    /// her pixel where it was (`PoseFitAfterMoves`, `WallJump`). Her position is rebuilt from
    /// her part along the axis and her part across it.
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

    /// `BlocksStopFlush`: flush against the face of the block or quarter her leading edge is in
    /// (`within`, a pixel's place within it), her subpixel FFFF moving right or down, 0 left or
    /// up: her edge on its near side's pixel, or just past its far side's.
    fn flush(&self, within: Px, stop: Stop) -> Moved {
        let lead = self.lead();
        let (pixel, sub) = if grows(self.heading) {
            ((lead & !within) - self.ra, FLUSH)
        } else {
            ((lead | within) + ONE + self.ra, 0)
        };
        self.put(self.ahead(pixel), sub, Some(stop))
    }

    /// `SolidEnemies`: an enemy she reaches is judged by the gap between the boxes from where
    /// she starts, its near side less hers: 0 is touching (no move, her y subpixel 0), a larger
    /// gap stops her that many whole pixels on, her subpixel kept, and a negative one never
    /// stops her. The centres must be closer than the half-sizes summed on both axes, along the
    /// move at her reach: her box at the move's end pushed 1 px on, moving left or up unless the
    /// end's subpixel is 0, right or down unless both her start's and the move's are 0.
    fn enemy(&self, e: &Hitbox) -> Option<Moved> {
        let ((ea, ec), (era, erc)) = (e.centre.along(self.heading), e.radius.along(self.heading));
        let gap = self.ahead(ea) - era - self.ra;
        let push = if grows(self.heading) {
            self.from.sub() | self.dist.sub()
        } else {
            self.to().sub()
        } != 0;
        let reach = self.to().pixel() + if push { onward(self.heading) } else { NONE };
        let near = |a: Px, b: Px, sum: Px| (a - b).0.cast_signed().unsigned_abs() < sum.0;
        let reached =
            near(reach, ea, self.ra + era) && near(self.across.pixel(), ec, self.rc + erc);
        if !reached || below_zero(gap) {
            return None;
        }
        let mut moved = self.put(gap, self.from.sub(), Some(Stop::Enemy));
        if gap == NONE {
            moved.to.y = moved.to.y.with_sub(0);
        }
        Some(moved)
    }

    /// `BlocksStopFlush`, `SlopesCarry`: what a block on her leading edge's line, the `k`th
    /// cell across the move, does to it: a solid one stops her against its face, a stepped one
    /// against its quarter's (seating her, met downward), and a sloped surface at her centre
    /// column as `slope` says.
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

    /// `BlocksStopFlush`: whether a stepped block, the `k`th cell across the move, stops it: a
    /// solid quarter in the half her leading edge reaches, among those her body overlaps across
    /// it (the block's quarters across are `2k`, its near half, and `2k + 1`, its far half),
    /// counted across the room's edge as her span is (`HerMotionAsksSpans`).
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
                let [l, r] = if at.y { lower } else { upper };
                if at.x { r } else { l }
            })
    }

    /// `SlopesCarry`: a sloped surface stops a vertical move only in the block at her centre
    /// column. A floor stops a move or a look down once her bottom edge at the target (her
    /// position plus the whole move, subpixels added) is on its last air row or past it: she
    /// moves the move's pixel part less how far past that row the edge is, by whole pixels, her
    /// subpixel kept, so a carried pixel leaves her 1 px higher. A ceiling stops a rise once her
    /// top edge reaches its first air row, with no move at all. A look up passes every sloped
    /// ceiling.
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

/// `HerMotionAsksSpans`: the line a move or a look tests, and the span it asks: the cells of
/// her leading edge's line at the target, in every cell her body spans across the move where
/// she stands before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Line {
    /// The span asked.
    span: Span,
    /// The way the move goes.
    heading: Heading,
    /// Her leading edge at the target, along the move.
    lead: Px,
    /// The pixel across the move in the span's first cell.
    from: Px,
    /// The pixels across the move from one cell of the span to the next.
    step: Px,
}

impl Line {
    /// `HerMotionAsksSpans`: the span's cells in its order, each with its column or row across
    /// the move.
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

/// `TheRoomRefuses`: the refusal of the cell `cell` of the span `span`, for the room's reason.
fn refusing<R>(span: Span, cell: GridCell) -> impl FnOnce(R) -> Refused<R> {
    move |reason| Refused {
        question: Question::Span { span, cell },
        reason,
    }
}

impl<W: World> Tick<'_, W> {
    /// `HerMotionAsksSpans`: what her motion meets at the one cell `cell`, asked as a span of 1
    /// cell, way `Right`.
    fn ask_one(&self, cell: GridCell) -> Asked<Block, W> {
        let span = Span::one(cell);
        (self.world.span(span))().map_err(refusing(span, cell))
    }

    /// `OtherBlockKinds`, `HerMotionAsksSpans`: the answer `block` at `cell`, and the cell it is
    /// reported as. A stand-in is followed to the cell it names, each asked as a span of 1 cell,
    /// along the chain to a cell of another kind; one that names nothing is air. A chain that
    /// loops never ends: the world's to refuse (`Block::StandsFor`).
    fn follow(&self, block: Block, cell: GridCell) -> Asked<(Block, GridCell), W> {
        let (mut block, mut at) = (block, cell);
        while let Block::StandsFor(names) = block {
            let Some(next) = names else {
                return Ok((Block::Air, at));
            };
            at = next;
            block = self.ask_one(at)?;
        }
        Ok((block, at))
    }

    /// `HerMotionAsksSpans`: the one cell `cell` asked, as its stand-in leads.
    fn resolve(&self, cell: GridCell) -> Asked<(Block, GridCell), W> {
        self.follow(self.ask_one(cell)?, cell)
    }

    /// `OtherBlockKinds`, `TheRoomRefuses`: whether a cell answered per touch lets her through
    /// on `touch`, as the room answers it.
    fn touch(&self, touch: Touch) -> Asked<bool, W> {
        self.world
            .lets_through(touch.cell, touch.way)
            .map_err(|reason| Refused {
                question: Question::Touch(touch),
                reason,
            })
    }

    /// `HerMotionAsksSpans`, `TouchedCells`, `BlocksStopFlush`: the line of a move along `a`. A
    /// horizontal move's span is down the column of her leading edge, from her top edge's row;
    /// a vertical move's is along the row of her leading edge, rightward from her left edge's
    /// column, or leftward from her right edge's on an `Odd` frame. Its length runs from edge to
    /// edge of her body across the move.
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

    /// `SlopesCarry`, the one helper for a seat's lift and push: at her centre column and her
    /// edge heading `h` (her bottom edge for a floor, her top edge for a ceiling), asked as a
    /// span of 1 cell, how many rows past the air row next to its surface that edge is, where
    /// the cell is a sloped surface facing that way and the edge is on that air row or past it.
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

    /// `TouchedCells`, `HerMotionAsksSpans`: the cells she is inside, from her box at the
    /// frame's start, each asked as a span of 1 cell and reported as the cell a stand-in names:
    /// her centre column at her bottom edge's row; at her centre's row, when it differs; at her
    /// top edge's row, when it differs from her bottom edge's and the three rows' numbers
    /// combined by exclusive-or are not 0. The exclusive-or is the spec's own test, not a test
    /// that the rows differ: it is 0 for some three different rows (1, 2 and 3), which skips the
    /// top's cell; and where her top and centre share a row it is her bottom's row, not 0 (but at
    /// row 0), so that shared row's cell is reported twice.
    pub fn inside(&self, b: Bounds) -> Asked<Vec<Cell>, W> {
        let (x, y) = (b.at.x.pixel(), b.at.y.pixel());
        let (top, bottom) = extent(y, b.r.y);
        let [top_row, centre_row, bottom_row] = [top, y, bottom].map(cell);
        let rows = [
            Some(bottom),
            (centre_row != bottom_row).then_some(y),
            (top_row != bottom_row && bottom_row ^ centre_row ^ top_row != 0).then_some(top),
        ];
        rows.into_iter()
            .flatten()
            .map(|y| Ok(self.resolve(GridCell::holding(Pair { x, y }))?.1.into()))
            .collect()
    }

    /// `SlopesSlowTheWalk`: a walk shortened by the walk factor of each sloped floor in her
    /// leading edge's column at the unshortened target, in each row her body spans, top row
    /// first: cut to a multiple of 1/256 px towards minus infinity (read as 8.8 from the signed
    /// move), its pixel part kept mod 256, multiplied by the factor exactly, its direction put
    /// back. Each actually tested floor applies its factor once; later cells after a stop
    /// do not contribute. The leading-edge line remains the complete limited request's line.
    fn shorten(a: &mut Axis, block: Block) {
        if a.probe == Probe::Walk
            && let Block::Slope(s) = block
            && s.faces == SlopeFaces::Floor
        {
            let cut = if grows(a.heading) {
                a.dist.to_8_8()
            } else {
                -(-a.dist).to_8_8()
            };
            a.dist = Wrapping(u32::from(cut.0)) * Wrapping(u32::from(s.factor.0));
        }
    }

    /// `SolidEnemies`: the first enemy in the world's order that she reaches and doesn't already
    /// overlap decides the move, if any; the ones after it play no part.
    fn enemies(&self, a: &Axis) -> Option<Moved> {
        self.world.solid_enemies().iter().find_map(|e| a.enemy(e))
    }

    /// `BlocksStopFlush`, `SolidEnemies`, `TouchedCells`: a move along axis `a`, tested as its
    /// probe says: where it leaves her, and what stopped it; its cells go to the frame's report.
    /// Solid enemies judge the whole move first (`SlopesSlowTheWalk` shortens it only after,
    /// and an enemy that stops it leaves no shortening and no cells); blocks stop her only on a
    /// path free of solid enemies, a sloped floor's line found from the unshortened target. A
    /// move of exactly 0 meets a solid enemy she touches as any move does, and nothing else.
    pub fn go(&mut self, a: Axis) -> Asked<Moved, W> {
        let enemy_stop = match a.probe {
            Probe::Blocks => None,
            Probe::Enemies | Probe::Walk | Probe::Move | Probe::NearWall => self.enemies(&a),
        };
        enemy_stop.map_or_else(|| self.terrain_move(a), Ok)
    }

    /// `GetawayTravels`: actors are checked along the stored side; terrain uses the signed
    /// request's actual heading. The request is already limited in signed whole pixels.
    pub(crate) fn shove_sideways(
        &mut self,
        b: Bounds,
        stored: Heading,
        actual: Heading,
        magnitude: Fixed,
    ) -> Asked<Moved, W> {
        let terrain = b.axis(actual, magnitude, Probe::Move);
        if stored == actual {
            return self.go(terrain);
        }
        let Some(enemy) = self.enemies(&b.axis(stored, magnitude, Probe::Move)) else {
            return self.terrain_move(terrain);
        };
        // Use the gap and the contact's y write, but travel in the requested direction.
        let mut moved = terrain.put(enemy.gone, b.at.x.sub(), enemy.stop);
        moved.to.y = enemy.to.y;
        Ok(moved)
    }

    /// `BlocksStopFlush`: a move along `a` clear of the solid enemies, which the blocks on its
    /// leading edge's line stop, or which goes its whole way.
    fn terrain_move(&mut self, mut a: Axis) -> Asked<Moved, W> {
        a.terrain_target = Some(a.to());
        let stopped = if a.probe == Probe::Enemies {
            None
        } else {
            self.blocks(&mut a)?
        };
        Ok(stopped.unwrap_or_else(|| {
            let mut moved = a.put(a.ahead(a.to().pixel()), a.to().sub(), None);
            // `TravelledDistances`: unstopped, the move travels its whole limited and shortened
            // distance, whatever wrapping or alignment does to her position.
            moved.accepted = a.signed_travel(a.dist);
            moved
        }))
    }

    /// `BlocksStopFlush`, `HerMotionAsksSpans`: the span of her leading edge's line at the
    /// target, its answers read in order; the first cell that stops her decides, and the cells
    /// after it are neither read nor reached. `TouchedCells`: the cells it reaches, up to the one
    /// that stops it, with the way it reached them. `OtherBlockKinds`: an answered cell is air on
    /// a touch its reaction lets through. `TheRoomRefuses`: a refused cell she reads, or a
    /// refused touch, refuses the frame. A move of exactly 0 asks no span, and blocks never stop
    /// it.
    fn blocks(&mut self, a: &mut Axis) -> Asked<Option<Moved>, W> {
        if a.dist == ZERO {
            return Ok(None);
        }
        let (line, world) = (self.line(a), self.world);
        let mut answers = world.span(line.span);
        for (k, cell) in line.cells() {
            let answer = answers().map_err(refusing(line.span, cell))?;
            let (block, at) = self.follow(answer, cell)?;
            let touch = Touch {
                cell: at.into(),
                way: a.way,
            };
            self.reached.push(touch);
            Self::shorten(a, block);
            let through = matches!(block, Block::Answered) && self.touch(touch)?;
            if let Some(stop) = a.stop(block, k).filter(|_| !through) {
                return Ok(Some(stop));
            }
        }
        Ok(None)
    }

    /// `BlocksStopFlush`: a horizontal move or test of `dist` heading `heading` from box `b`,
    /// limited to the longest horizontal move in whole px, its subpixel part kept.
    pub(crate) fn sideways(
        &mut self,
        b: Bounds,
        heading: Heading,
        dist: Fixed,
        probe: Probe,
    ) -> Asked<Moved, W> {
        let limit = fixed(self.rules.move_limit, dist.sub());
        self.go(b.axis(heading, dist.min(limit), probe))
    }

    /// A vertical move or look by the signed distance `by` from box `b`. `PoseFitAfterMoves`: a
    /// block look of the long look's length or more is stopped by whatever a look of that
    /// length would stop, with the room that look found; only where nothing stops it is it the
    /// look of its own distance, whose span then follows the long look's.
    pub(crate) fn up_or_down(&mut self, b: Bounds, by: Fixed, probe: Probe) -> Asked<Moved, W> {
        let (heading, dist, long) = (vertical_heading(by), by.size(), self.rules.long_look);
        if probe == Probe::Blocks && dist >= long {
            let first = self.go(b.axis(heading, long, probe))?;
            if first.stop.is_some() {
                return Ok(first);
            }
        }
        self.go(b.axis(heading, dist, probe))
    }

    /// `SlopesCarry`: the check after a horizontal move, of the floor (`h` down) or the ceiling
    /// (`h` up), each asking the one cell at her centre column and that edge's row. A sloped
    /// floor with her bottom edge in its solid part lifts her, by whole pixels, until it is on
    /// the last air row; a sloped ceiling with her top edge in its solid part or on the first
    /// air row under it pushes her down to that row, 0 px included. Returns the signed whole
    /// pixels it moves her, where it does: that seats her.
    pub(crate) fn slope_check(&self, b: Bounds, h: Heading) -> Asked<Option<Px>, W> {
        let floor = h == Heading::Down;
        let past = self.sloped(b, h)?.filter(|p| !floor || *p != NONE);
        Ok(past.map(|past| past * if floor { -ONE } else { ONE }))
    }
}
