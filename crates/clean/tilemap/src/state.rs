use types::room_cell::{
    CellKind, Inside, Mark, MarkMeaning, OtherMetAs, ReactingBody, ReactingKind, ReactingMark,
    ReactsTo,
};
use types::serde::{Deserialize, Serialize};
use types::{MetAs, Set};

use crate::cells::RoomCells;
use crate::content::RoomContent;
use crate::drawing::Drawing;
use crate::frame::{Frame, Refused};
use crate::inputs::{Meeting, Motion, Placement, Point, Request, Run};
use crate::motion::by_kind;
use crate::places::{Place, Places, Room, Running, ScrollReaction, Touched};
use crate::report::{Answer, Report};
use crate::rules::{HoldUntilRun, ReactionContact, Rules};
use crate::screens::{Screens, ScreensAtStart, ScreensSize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct State {
    pub cells: RoomCells,
    pub places: Places,
    pub screens: Screens,
}

const SCROLL_AIR: CellKind = CellKind::Reacting(ReactingKind {
    reacts_to: ReactsTo::Touches,
    body: ReactingBody::Air,
});

impl State {
    pub fn start_screens(&mut self, size: ScreensSize, screens: &ScreensAtStart) {
        self.screens.lay_at_room_start(size, screens);
    }

    pub fn start_placements(&mut self, placements: &[Placement]) -> Result<(), Refused> {
        self.cells.hold_placements(placements)?;
        self.lay_placements(placements);
        Ok(())
    }

    pub fn lay_placements(&mut self, placements: &[Placement]) {
        for placement in placements {
            self.place(placement);
        }
    }

    fn place(&mut self, placement: &Placement) {
        let (cell, kind, occupant) = match placement {
            Placement::OtherPart => {
                self.places.take(Place::OtherPart);
                return;
            }
            Placement::Scroll { cell, changes } => (
                *cell,
                SCROLL_AIR,
                Place::Scroll(ScrollReaction {
                    cell: *cell,
                    changes: changes.clone(),
                    touched: Touched::No,
                }),
            ),
            Placement::StandIn { cell, way, .. } => (*cell, CellKind::StandIn(*way), Place::Free),
        };
        if !self.places.take(occupant) {
            return;
        }
        if let Some(placed) = self.cells.get_mut(cell) {
            placed.mark = match placement {
                Placement::StandIn { reach, .. } => Mark::Reach(*reach),
                Placement::Scroll { .. } | Placement::OtherPart => Mark::Reacting(ReactingMark {
                    number: room_number(&placed.mark),
                    means: MarkMeaning::Scroll,
                    inside: Inside::HoldsNoPlace,
                }),
            };
            placed.kind = kind;
        }
    }

    pub fn step(
        &mut self,
        rules: &Rules,
        content: &RoomContent,
        frame: Frame,
    ) -> Result<Report, Refused> {
        if let Some(refused) = frame.refusal(&self.cells, &self.places) {
            return Err(refused);
        }
        let mut report = Report::default();
        for &request in frame.requests {
            let answer = answer_request(self, (rules, content), request, frame.moving)?;
            let touch = matches!(
                request,
                Request::Meets {
                    meeting: Meeting::Touch(_),
                    ..
                }
            );
            report.answers.extend(answer.filter(|_| touch));
        }
        if frame.run == Run::Runs {
            let drawing = Drawing::new(rules.limits, frame.view, frame.others.transfers_before);
            self.places.run(
                Room {
                    cells: &mut self.cells,
                    content,
                    report: &mut report,
                    drawing,
                },
                &mut self.screens,
                frame.others,
            );
        }
        Ok(report)
    }
}

fn answer_request(
    state: &mut State,
    (rules, content): (&Rules, &RoomContent),
    request: Request,
    moving: Set<Motion>,
) -> Result<Option<Answer>, Refused> {
    let State { cells, places, .. } = state;
    let Request::Meets { cell, meeting } = request else {
        places.take(Place::OtherPart);
        return Ok(None);
    };
    let outside = Refused::OutsideTheRoom(cell);
    let count = cells.count_of(cell).ok_or(outside)?;
    let by_motion = cells.met(content, count).ok_or(outside)?;
    let tile = cells.get_mut(cell).ok_or(outside)?;
    let (CellKind::Reacting(reacting), Mark::Reacting(ReactingMark { means, inside, .. })) =
        (tile.kind, &tile.mark)
    else {
        return Ok(Some(Answer::by_motion(by_motion)));
    };
    let body = reacting.body;
    let contact = match meeting {
        Meeting::Touch(way) => ReactionContact::Touch {
            way,
            moving,
            capacity: places.capacity(),
        },
        Meeting::Hit(by) => ReactionContact::Hit(by),
        Meeting::Inside(_) => ReactionContact::Inside,
    };
    Ok(Some(match (meeting, means) {
        (Meeting::Inside(_), _) if body == ReactingBody::Air && *inside == Inside::HoldsPlace => {
            places.hold_until_run();
            Answer::by_body(body)
        }
        (Meeting::Inside(Point::Centre) | Meeting::Touch(_), MarkMeaning::Scroll) => {
            places.touch_scroll(cell);
            Answer::by_body(body)
        }
        (Meeting::Touch(_), MarkMeaning::Other(_)) => Answer::Other,
        (_, MarkMeaning::Reaction(name)) => {
            let Some(entry @ (_, reaction)) = content.reactions.get_key_value(name) else {
                return Ok(Some(Answer::by_body(body)));
            };
            let row = &rules.families[reaction.family];
            row.response(contact, body).answer(body, |start| {
                let running = Running::started(entry, start, cell, reacting);
                let change = places.start_running(running, start.change);
                change.apply(tile, body, reaction.whole_look);
                Answer::by_motion(by_kind(tile.kind))
            })
        }
        (_, other) => {
            let Some(met_as) = marked_nothing_row(other) else {
                return Ok(Some(Answer::by_body(body)));
            };
            let row = &rules.marked_nothing[met_as];
            row.response(contact, body).answer(body, |HoldUntilRun| {
                places.hold_until_run();
                Answer::Air
            })
        }
    }))
}

impl RoomCells {
    pub fn hold_placements(&self, placements: &[Placement]) -> Result<(), Refused> {
        for cell in placements.iter().filter_map(Placement::cell) {
            self.get(cell).ok_or(Refused::OutsideTheRoom(cell))?;
        }
        Ok(())
    }
}

const fn marked_nothing_row(means: &MarkMeaning) -> Option<MetAs> {
    match means {
        MarkMeaning::Nothing(met_as) => Some(*met_as),
        MarkMeaning::Other(OtherMetAs::Crumble) => Some(MetAs::Crumble),
        MarkMeaning::Other(OtherMetAs::NoFamily)
        | MarkMeaning::Reaction(_)
        | MarkMeaning::Scroll
        | MarkMeaning::Inert => None,
    }
}

const fn room_number(mark: &Mark) -> u8 {
    match mark {
        Mark::Number(number) | Mark::Reacting(ReactingMark { number, .. }) => *number,
        Mark::Door(_) | Mark::Slope(_) | Mark::Reach(_) => 0,
    }
}
