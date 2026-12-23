use core::num::Wrapping;

use types::bounded::add_words;
use types::{Fixed, Pair, Parts, Position, Px, ScreenKind, fixed};

use crate::follow::{Going, Move, before, chase, exceeds, max_by_before, min_by_exceeds, speed};
use crate::input::{CameraTime, Frame};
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
enum Axis {
    Across,
    Down,
}

pub(crate) struct ViewLine {
    axis: Axis,
    origin: Fixed,
    read_point: Px,
}

impl ViewLine {
    pub(crate) fn across(view: Pair<Fixed>) -> Self {
        Self {
            axis: Axis::Across,
            origin: view.x,
            read_point: view.y.pixel() + READ_POINT,
        }
    }

    pub(crate) fn down(view: Pair<Fixed>) -> Self {
        Self {
            axis: Axis::Down,
            origin: view.y,
            read_point: view.x.pixel() + READ_POINT,
        }
    }

    const fn at(&self, p: Px) -> Pair<Px> {
        match self.axis {
            Axis::Across => Pair {
                x: p,
                y: self.read_point,
            },
            Axis::Down => Pair {
                x: self.read_point,
                y: p,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PixelMotion {
    Moved,
    Still,
}

pub(crate) struct Line<'a> {
    frame: &'a Frame<'a>,
    rules: &'a Rules,
    view: ViewLine,
    far: Px,
    margin: Px,
    motion: PixelMotion,
    speed: Fixed,
    whole: Px,
}

impl<'a> Line<'a> {
    pub(crate) fn new(
        frame: &'a Frame<'a>,
        rules: &'a Rules,
        seen: Position,
        view: ViewLine,
    ) -> Self {
        let her = frame.samus.position;
        let last = frame.room.last;
        let (player_axis, seen_axis, far, margin) = match view.axis {
            Axis::Across => (her.x, seen.x, last.x, NO_MARGIN),
            Axis::Down => (her.y, seen.y, last.y, rules.margin),
        };
        let speed = speed(rules, player_axis, seen_axis);
        Self {
            frame,
            rules,
            view,
            far,
            margin,
            motion: if player_axis.pixel() == seen_axis.pixel() {
                PixelMotion::Still
            } else {
                PixelMotion::Moved
            },
            speed,
            whole: speed.pixel(),
        }
    }

    pub(crate) fn follow(&self, aim: Px) -> Fixed {
        let camera = self.view.origin;
        let moved = self.motion == PixelMotion::Moved;
        if moved && let Some(m) = chase(camera, aim, self.speed) {
            return fixed(self.limit(m), m.stopped.sub());
        }
        if moved || self.frame.time == CameraTime::Stopped {
            camera
        } else {
            fixed(self.settle(), camera.sub())
        }
    }

    fn screen(&self, p: Px) -> ScreenKind {
        self.frame.room.screen(self.frame.screens, self.view.at(p))
    }

    fn looks_from(&self, m: Move) -> Px {
        match self.view.axis {
            Axis::Across => m.stopped.pixel(),
            Axis::Down => m.reached,
        }
    }

    const fn stop_past(&self, bound: Px, back: Px) -> Px {
        match self.view.axis {
            Axis::Across => bound,
            Axis::Down => max_by_before(bound, back),
        }
    }

    const fn can_use_floor(&self, c: Px, floor: Px) -> bool {
        match self.view.axis {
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

    const fn push_ahead(&self, Wrapping(position): Px) -> Px {
        let Wrapping(whole) = self.whole;
        let Wrapping(push) = self.rules.push;
        let moved = add_words(position, whole);
        let advanced = add_words(moved.value.get(), moved.carry.bit());
        Wrapping(add_words(advanced.value.get(), push).value.get())
    }

    fn push_back(&self, p: Px) -> Px {
        p - self.whole - self.rules.push
    }

    fn is_next_closed(&self, p: Px) -> bool {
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
            min_by_exceeds(next_edge(c), self.push_ahead(m.reached))
        } else {
            c
        }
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
        let Some(floor) = self.back_floor(c, looked, margin) else {
            return c;
        };
        max_by_before(floor, back)
    }

    fn settle(&self) -> Px {
        let found = self.view.origin.pixel();
        let margin = self.margin_at(found);
        let c = min_by_exceeds(max_by_before(found, ROOM_START), self.far + margin);
        if self.screen(c) == ScreenKind::Closed {
            self.ease_out(c, found)
        } else if let Some(floor) = self.back_floor(c, c, margin) {
            let held = max_by_before(floor, self.push_back(found));
            self.ease_back(floor, held)
        } else {
            c
        }
    }

    fn ease_out(&self, c: Px, found: Px) -> Px {
        let eased = self.push_ahead(found);
        let next = next_edge(c);
        if !exceeds(next, eased) {
            next
        } else if self.is_next_closed(eased) {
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

    fn back_floor(&self, c: Px, looked: Px, margin: Px) -> Option<Px> {
        let floor = edge(c) + margin;
        if self.is_next_closed(looked) && self.can_use_floor(c, floor) {
            Some(floor)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CameraTime, Frame, Line, Pair, Rules, ScreenKind, ViewLine, Wrapping};
    use crate::input::{LeadChanges, Motion, Samus};
    use crate::room::{Heights, Room};
    use types::{Facing, ZERO};

    #[test]
    fn push_ahead_feeds_back_only_the_displacement_carry() {
        let room = Room::new(
            1,
            Pair { x: 1, y: 1 },
            Heights {
                while_not_rising: Wrapping(0),
                while_rising: Wrapping(0),
            },
        )
        .unwrap();
        let position = Pair { x: ZERO, y: ZERO };
        let frame = Frame {
            samus: Samus {
                position,
                facing: Facing::Right,
                motion: Motion::Held,
            },
            room: &room,
            screens: &[ScreenKind::Open],
            lead: LeadChanges::NONE,
            time: CameraTime::Running,
        };
        let rules = Rules {
            push: Wrapping(u16::MAX),
            ..Rules::REFERENCE
        };
        let line = Line {
            whole: Wrapping(2),
            ..Line::new(&frame, &rules, position, ViewLine::across(position))
        };
        assert_eq!(line.push_ahead(Wrapping(65_533)), Wrapping(65_534));
        assert_eq!(line.push_ahead(Wrapping(65_534)), Wrapping(0));
        assert_eq!(line.push_ahead(Wrapping(65_535)), Wrapping(1));
    }
}
