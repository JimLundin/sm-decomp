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
        ..Line::new(
            &frame,
            &rules,
            position,
            ViewLine::across(position, Wrapping(0)),
        )
    };
    assert_eq!(line.push_ahead(Wrapping(65_533)), Wrapping(65_534));
    assert_eq!(line.push_ahead(Wrapping(65_534)), Wrapping(0));
    assert_eq!(line.push_ahead(Wrapping(65_535)), Wrapping(1));
}
