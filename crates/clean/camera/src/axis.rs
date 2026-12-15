use core::num::Wrapping;

use types::{Fixed, Pair, Parts, Position, Px, ScreenKind, fixed};

use crate::follow::{Going, Move, before, chase, exceeds, max_by_before, min_by_exceeds, speed};
use crate::input::Frame;
use crate::room::SCREEN;
use crate::rules::Rules;

const WITHIN_SCREEN: Px = Wrapping(0xFF);
const READ_POINT: Px = Wrapping(128);
const ROOM_START: Px = Wrapping(0);
const NO_MARGIN: Px = Wrapping(0);

fn edge(p: Px) -> Px {
    p & !WITHIN_SCREEN
}

fn next_edge(p: Px) -> Px {
    edge(p) + SCREEN
}

#[derive(Clone, Copy)]
pub(crate) enum Axis {
    Across,
    Down,
}

pub(crate) struct Line<'a> {
    frame: &'a Frame<'a>,
    rules: &'a Rules,
    axis: Axis,
    camera: Fixed,
    read_point: Px,
    far: Px,
    margin: Px,
    moved: bool,
    speed: Fixed,
    whole: Px,
}

impl<'a> Line<'a> {
    pub(crate) fn new(
        frame: &'a Frame<'a>,
        rules: &'a Rules,
        axis: Axis,
        seen: Position,
        view: Pair<Fixed>,
    ) -> Self {
        let her = frame.samus.position;
        let last = frame.room.last;
        let (camera, other, her, seen, far, margin) = match axis {
            Axis::Across => (view.x, view.y, her.x, seen.x, last.x, NO_MARGIN),
            Axis::Down => (view.y, view.x, her.y, seen.y, last.y, rules.margin),
        };
        let speed = speed(rules, her, seen);
        Self {
            frame,
            rules,
            axis,
            camera,
            read_point: other.pixel() + READ_POINT,
            far,
            margin,
            moved: her.pixel() != seen.pixel(),
            speed,
            whole: speed.pixel(),
        }
    }

    pub(crate) fn follow(&self, aim: Px) -> Fixed {
        let camera = self.camera;
        if self.moved {
            return match chase(camera, aim, self.speed) {
                Some(m) => fixed(self.limit(m), m.stopped.sub()),
                None => camera,
            };
        }
        if self.frame.time_stopped {
            camera
        } else {
            fixed(self.settle(), camera.sub())
        }
    }

    fn screen(&self, p: Px) -> ScreenKind {
        let at = match self.axis {
            Axis::Across => Pair {
                x: p,
                y: self.read_point,
            },
            Axis::Down => Pair {
                x: self.read_point,
                y: p,
            },
        };
        self.frame.room.screen(at)
    }

    fn looks_from(&self, m: Move) -> Px {
        match self.axis {
            Axis::Across => m.stopped.pixel(),
            Axis::Down => m.reached,
        }
    }

    const fn stop_past(&self, bound: Px, back: Px) -> Px {
        match self.axis {
            Axis::Across => bound,
            Axis::Down => max_by_before(bound, back),
        }
    }

    const fn past_floor(&self, c: Px, floor: Px) -> bool {
        match self.axis {
            Axis::Across => true,
            Axis::Down => exceeds(c, floor),
        }
    }

    fn margin_at(&self, p: Px) -> Px {
        if self.screen(p) == ScreenKind::Short {
            NO_MARGIN
        } else {
            self.margin
        }
    }

    fn push_ahead(&self, p: Px) -> Px {
        let (sum, carried) = p.0.overflowing_add(self.whole.0);
        Wrapping(sum) + Wrapping(u16::from(carried)) + self.rules.push
    }

    fn push_back(&self, p: Px) -> Px {
        p - self.whole - self.rules.push
    }

    fn next_closed(&self, p: Px) -> bool {
        self.screen(p + SCREEN) == ScreenKind::Closed
    }

    fn limit(&self, m: Move) -> Px {
        match m.going {
            Going::Back => self.limit_back(m),
            Going::Forward => self.limit_forward(m),
        }
    }

    fn limit_back(&self, m: Move) -> Px {
        let c = m.stopped.pixel();
        if before(c, ROOM_START) {
            return ROOM_START;
        }
        if self.screen(c) == ScreenKind::Closed {
            return min_by_exceeds(next_edge(c), self.push_ahead(m.reached));
        }
        c
    }

    fn limit_forward(&self, m: Move) -> Px {
        let c = m.stopped.pixel();
        let looked = self.looks_from(m);
        let margin = self.margin_at(looked);
        let back = self.push_back(m.reached);
        let bound = self.far + margin;
        if exceeds(c, bound) {
            return self.stop_past(bound, back);
        }
        self.held_back(c, looked, margin, m.reached).unwrap_or(c)
    }

    fn settle(&self) -> Px {
        let found = self.camera.pixel();
        let margin = self.margin_at(found);
        let c = min_by_exceeds(max_by_before(found, ROOM_START), self.far + margin);
        if self.screen(c) == ScreenKind::Closed {
            self.ease_out(c, found)
        } else if let Some(held) = self.held_back(c, c, margin, found) {
            self.ease_back(edge(c) + margin, held)
        } else {
            c
        }
    }

    fn ease_out(&self, c: Px, found: Px) -> Px {
        let eased = self.push_ahead(found);
        let next = next_edge(c);
        if !exceeds(next, eased) {
            next
        } else if self.next_closed(eased) {
            edge(eased)
        } else {
            eased
        }
    }

    fn ease_back(&self, floor: Px, held: Px) -> Px {
        if before(floor, held) && self.screen(held) == ScreenKind::Closed {
            next_edge(held)
        } else {
            held
        }
    }

    fn held_back(&self, c: Px, looked: Px, margin: Px, from: Px) -> Option<Px> {
        let floor = edge(c) + margin;
        if self.next_closed(looked) && self.past_floor(c, floor) {
            Some(max_by_before(floor, self.push_back(from)))
        } else {
            None
        }
    }
}
