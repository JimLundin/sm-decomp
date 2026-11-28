//! What the model remembers from frame to frame (spec §1.2): the cells, the places and the
//! screens, and the two entry points that change them: the room's start and the frame's step.

use types::room_cell::{
    CellKind, Inside, Mark, MarkMeaning, OtherMetAs, ReactingBody, ReactingKind, ReactingMark,
    ReactsTo, RoomCell,
};
use types::serde::{Deserialize, Serialize};
use types::{Cell, MetAs, Motion, Point, Set};

use crate::cells::RoomCells;
use crate::content::RoomContent;
use crate::drawing::Drawing;
use crate::frame::{Frame, Refused};
use crate::inputs::{Meeting, Placement, Request, Run};
use crate::motion::by_kind;
use crate::places::{Place, Places, Running, ScrollReaction, Touched};
use crate::report::{Answer, Report};
use crate::rules::{HoldUntilRun, Rules};
use crate::screens::{Screens, ScreensAtStart};

/// The blocks' state: everything a later frame needs, and nothing else. A caller builds each part
/// at any value the spec allows and reads each part back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct State {
    /// The room's cells: their kinds, marks and looks.
    pub cells: RoomCells,
    /// The places, each free or with what it holds.
    pub places: Places,
    /// The room's screens, which the camera reads.
    pub screens: Screens,
}

/// The kind a scroll cell placed by the room becomes: `TouchAir`, reacting air her touches act on.
const SCROLL_AIR: CellKind = CellKind::Reacting(ReactingKind {
    reacts_to: ReactsTo::Touches,
    body: ReactingBody::Air,
});

impl State {
    /// `RoomStart`: when a room starts, its screens take their kinds (`Screens::start`), and each
    /// placement takes the highest free place in the room's order, as any start does (`Places`);
    /// with every place taken it doesn't start and its cell is left as it was. A scroll cell's
    /// reaction keeps its place, and its cell becomes `TouchAir` marked `Scroll`, keeping its look
    /// and the room's number for its mark, its mark holding no place when she is inside it
    /// whatever it held before; a stand-in's cell becomes the stand-in, marked with its reach, and
    /// its place is free again at once; another part's holds its place.
    ///
    /// # Errors
    /// `Refused::OutsideTheRoom`, for the first placement whose cell is past the room's edge,
    /// which the room's loading rules out (R2); nothing then changes.
    pub fn start_room(
        &mut self,
        screens: &ScreensAtStart,
        placements: &[Placement],
    ) -> Result<(), Refused> {
        let outside = placements
            .iter()
            .filter_map(Placement::cell)
            .find(|&cell| self.cells.get(cell).is_none());
        if let Some(cell) = outside {
            return Err(Refused::OutsideTheRoom(cell));
        }
        self.screens.start(screens);
        for placement in placements {
            self.place(placement);
        }
        Ok(())
    }

    /// `RoomStart`: one placement, in the room's order.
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
            // Its place is free again at once.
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

    /// One frame (spec §7): the requests answered one at a time in the frame's order, each meeting
    /// the cells as the earlier ones left them; then the run, unless the frame says it is paused.
    /// The run draws against the frame's view, after the transfers the frame's other parts queue
    /// before it, and takes their draws at their places (`DrawsByPlace`). Leaves the state as the
    /// frame leaves it, its screens the camera's to read, and returns what the frame reports.
    ///
    /// # Errors
    /// `Refused`, for a frame whose request names a cell past the room's edge (which the spec
    /// makes the caller's to rule out, §1.3, §8), or whose other parts' draws name a place that
    /// holds no other part's reaction, or one place twice (`DrawsByPlace`). Nothing of a refused
    /// frame changes.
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
            match request {
                Request::Meets { cell, meeting } => {
                    let answer = self.meet(rules, content, cell, meeting, frame.moving)?;
                    if let Meeting::Touch(_) = meeting {
                        report.answers.push(answer);
                    }
                }
                Request::OtherPart => {
                    self.places.take(Place::OtherPart);
                }
            }
        }
        if frame.run == Run::Runs {
            let drawing = Drawing::new(rules.limits, frame.view, frame.others.transfers_before);
            self.places.run(
                &mut self.cells,
                content,
                &mut self.screens,
                &mut report,
                drawing,
                frame.others,
            );
        }
        Ok(report)
    }

    /// Spec §5, `AnswersToHerMotion`: a request of `cell`, met as `meeting`, as she moves; returns
    /// how she meets the cell after it, which the report keeps for a touch. A cell that isn't a
    /// reacting kind with a reacting cell's mark meets her as her motion meets it
    /// (`Answer::by_motion`). Of a reacting cell, in this order:
    /// - `BlocksMarkedNothing`: she inside reacting air whose mark holds a place when she is
    ///   inside it, whatever else it says, holds one until the run at each point;
    /// - `ScrollCells`: a scroll cell is touched by any touch and by her centre inside it;
    /// - a touch of a cell marked `Other` is its part's to answer;
    /// - a reaction's cell is met by its family's row, whose act starts its reaction (`Places`):
    ///   it takes the highest free place, and then the cell changes at once; with every place
    ///   taken it doesn't start, and the cell is left as it was;
    /// - a cell marked `Nothing`, or one marked `Other` and met as crumble blocks, is met by the
    ///   row for the cells marked `Nothing` of the family it is met as (`marked_nothing_row`),
    ///   whose act holds a place until the run;
    /// - any other request meets it by its body.
    fn meet(
        &mut self,
        rules: &Rules,
        content: &RoomContent,
        cell: Cell,
        meeting: Meeting,
        moving: Set<Motion>,
    ) -> Result<Answer, Refused> {
        let outside = Refused::OutsideTheRoom(cell);
        let count = self.cells.count_of(cell).ok_or(outside)?;
        let by_motion = self.cells.met(content, count).ok_or(outside)?;
        let Self { cells, places, .. } = self;
        let RoomCell { kind, mark, look } = cells.get_mut(cell).ok_or(outside)?;
        let (CellKind::Reacting(reacting), Mark::Reacting(ReactingMark { means, inside, .. })) =
            (*kind, &*mark)
        else {
            return Ok(Answer::by_motion(by_motion));
        };
        let body = reacting.body;
        let full = places.full();
        Ok(match (meeting, means) {
            (Meeting::Inside(_), _)
                if body == ReactingBody::Air && *inside == Inside::HoldsPlace =>
            {
                places.hold_until_run();
                Answer::by_body(body)
            }
            (Meeting::Inside(Point::Centre) | Meeting::Touch(_), MarkMeaning::Scroll) => {
                places.touch_scroll(cell);
                Answer::by_body(body)
            }
            (Meeting::Touch(_), MarkMeaning::Other(_)) => Answer::Other,
            (_, MarkMeaning::Reaction(name)) => {
                let Some((name, reaction)) = content.reactions.get_key_value(name) else {
                    return Ok(Answer::by_body(body));
                };
                let row = &rules.families[reaction.family];
                row.answer(meeting, moving, full, body, |start| {
                    let running = Running::started(name, reaction, start, cell, reacting);
                    if places.take(Place::Running(running)) {
                        start.change.apply(kind, look, body, reaction.whole_look);
                    }
                    Answer::by_motion(by_kind(*kind))
                })
            }
            (_, other) => marked_nothing_row(other).map_or_else(
                || Answer::by_body(body),
                |met_as| {
                    let row = &rules.marked_nothing[met_as];
                    row.answer(meeting, moving, full, body, |HoldUntilRun| {
                        places.hold_until_run();
                        Answer::Air
                    })
                },
            ),
        })
    }
}

/// `BlocksMarkedNothing`: the family whose row of the rules for cells marked `Nothing` a request
/// of a cell with this mark meets: a cell marked `Nothing`'s own, and crumble blocks' for a cell
/// marked `Other` met as them (whose touches its part answers before this is asked); none for any
/// other mark.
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

/// `RoomStart`: the room's number for a mark, which a scroll cell placed over it keeps: a reacting
/// mark's number, or the number of a plain cell's mark; 0 for a mark without one.
const fn room_number(mark: &Mark) -> u8 {
    match mark {
        Mark::Number(number) | Mark::Reacting(ReactingMark { number, .. }) => *number,
        Mark::Door(_) | Mark::Slope(_) | Mark::Reach(_) => 0,
    }
}
