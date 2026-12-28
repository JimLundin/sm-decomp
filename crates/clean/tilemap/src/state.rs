use serde::{Deserialize, Serialize};
use types::room_cell::{
    CellKind, Inside, Mark, MarkMeaning, OtherMetAs, ReactingBody, ReactingKind, ReactingMark,
    ReactsTo, RoomCell,
};
use types::{Cell, InsidePoint, MetAs, Set};

use crate::cells::RoomCells;
use crate::content::RoomContent;
use crate::drawing::Drawing;
use crate::frame::{Frame, Refused};
use crate::inputs::{Meeting, Motion, Placement, Request, Run};
use crate::motion::{ROWS_COUNTED, by_kind};
use crate::places::{
    Acquisition, Place, PlaceNumber, Places, ReactingCell, Room, Running, ScrollReaction, Touched,
};
use crate::report::{Answer, Report};
use crate::rules::{HoldUntilRun, ReactionContact, Rules};
use crate::screens::{Screens, ScreensAtStart, ScreensSize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub cells: RoomCells,
    pub places: Places,
    pub screens: Screens,
}

struct ScrollCellLayout {
    kind: CellKind,
    means: MarkMeaning,
    inside: Inside,
}

const SCROLL_CELL: ScrollCellLayout = ScrollCellLayout {
    kind: CellKind::Reacting(ReactingKind {
        reacts_to: ReactsTo::Touches,
        body: ReactingBody::Air,
    }),
    means: MarkMeaning::Scroll,
    inside: Inside::HoldsNoPlace,
};

impl State {
    pub fn start_screens(&mut self, size: ScreensSize, screens: &ScreensAtStart) {
        self.screens = Screens::at_room_start(size, screens, Some(&self.screens));
    }

    pub fn start_placements(&mut self, placements: &[Placement]) -> Result<(), Refused> {
        self.cells.hold_placements(placements)?;
        for placement in placements {
            self.place(placement);
        }
        Ok(())
    }

    fn place(&mut self, placement: &Placement) {
        match placement {
            Placement::OtherPart => {
                let _ = self.places.take(Place::OtherPart);
            }
            Placement::Scroll { cell, changes } => self.mount_scroll(cell.to_owned(), changes),
            &Placement::StandIn { cell, way, reach } => self.mount_stand_in(cell, way, reach),
        }
    }

    fn mount_scroll(&mut self, cell: Cell, changes: &[crate::inputs::ScreenChange]) {
        let occupant = Place::Scroll(ScrollReaction {
            cell,
            changes: changes.to_vec(),
            touched: Touched::No,
        });
        if self.places.take(occupant) == Acquisition::FoundFreeSlot {
            self.cells.place_scroll(cell);
        }
    }

    fn mount_stand_in(&mut self, cell: Cell, way: types::room_cell::StandInWay, reach: i8) {
        if self.places.take(Place::Free) == Acquisition::FoundFreeSlot {
            self.cells.place_stand_in(cell, way, reach);
        }
    }

    pub fn step(
        &mut self,
        rules: &Rules,
        content: &RoomContent,
        frame: Frame,
    ) -> Result<Report, Refused> {
        match frame.refusal(&self.cells, &self.places) {
            Some(refused) => Err(refused),
            None => self.apply_frame(rules, content, frame),
        }
    }

    fn apply_frame(
        &mut self,
        rules: &Rules,
        content: &RoomContent,
        frame: Frame<'_>,
    ) -> Result<Report, Refused> {
        let mut report = Report::default();
        for &request in frame.requests {
            let ask = Ask {
                request,
                moving: frame.moving,
            };
            report
                .answers
                .extend(answer_request(self, rules, content, ask)?);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollRefusal {
    Refused(Refused),
    Unsupported(ScrollUnsupported),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollUnsupported {
    Movement,
    Request(Request),
    OtherTransfers,
    ReactionContent,
    Cell(Cell),
    Place(PlaceNumber),
    StandIn(Cell),
    StandInCycle(Cell),
    StandInOutside(Cell),
    DuplicatePlacement(Cell),
    PendingPlacement,
}

impl State {
    pub fn admit_scroll(&self, content: &RoomContent) -> Result<(), ScrollUnsupported> {
        self.admit_scroll_state(content)?;
        admit_scroll_places(&self.places)?;
        check_stand_ins(&self.cells)?;
        let unsupported = self
            .cells
            .cells()
            .iter()
            .enumerate()
            .filter(|(_, cell)| is_reacting(cell))
            .find_map(|(count, cell)| {
                let at = self.cells.cell_at(count)?;
                self.unsupported_scroll_cell(at, cell)
            });
        match unsupported {
            Some(refusal) => Err(refusal),
            None => Ok(()),
        }
    }

    pub fn step_scroll(
        &mut self,
        rules: &Rules,
        content: &RoomContent,
        frame: Frame<'_>,
    ) -> Result<&Screens, ScrollRefusal> {
        self.admit_scroll_frame(content, &frame)?;
        let _ = self
            .apply_frame(rules, content, frame)
            .map_err(ScrollRefusal::Refused)?;
        Ok(&self.screens)
    }

    fn admit_scroll_frame(
        &self,
        content: &RoomContent,
        frame: &Frame<'_>,
    ) -> Result<(), ScrollRefusal> {
        admit_scroll_parts(frame).map_err(ScrollRefusal::Unsupported)?;
        self.admit_scroll_state(content)
            .map_err(ScrollRefusal::Unsupported)?;
        for &request in frame.requests {
            self.admit_scroll_request(request)?;
        }
        Ok(())
    }

    fn admit_scroll_request(&self, request: Request) -> Result<(), ScrollRefusal> {
        let Request::Meets {
            cell,
            meeting: Meeting::Inside(_) | Meeting::Touch(_),
        } = request
        else {
            return Err(ScrollRefusal::Unsupported(ScrollUnsupported::Request(
                request,
            )));
        };
        let tile = self
            .cells
            .get(cell)
            .ok_or(ScrollRefusal::Refused(Refused::OutsideTheRoom(cell)))?;
        let unsupported = Some(tile)
            .filter(|reacting| is_reacting(reacting))
            .and_then(|reacting| self.unsupported_scroll_cell(cell, reacting));
        match unsupported {
            Some(refusal) => Err(ScrollRefusal::Unsupported(refusal)),
            None => Ok(()),
        }
    }

    fn admit_scroll_state(&self, content: &RoomContent) -> Result<(), ScrollUnsupported> {
        if content.reactions.is_empty() {
            match self.unsupported_scroll_place() {
                Some(unsupported) => Err(unsupported),
                None => Ok(()),
            }
        } else {
            Err(ScrollUnsupported::ReactionContent)
        }
    }

    fn unsupported_scroll_cell(&self, at: Cell, cell: &RoomCell) -> Option<ScrollUnsupported> {
        let mounted = self
            .places
            .iter()
            .any(|place| matches!(place, Place::Scroll(scroll) if scroll.cell == at));
        if is_scroll(cell) && mounted {
            None
        } else {
            Some(ScrollUnsupported::Cell(at))
        }
    }

    fn unsupported_scroll_place(&self) -> Option<ScrollUnsupported> {
        let unsupported = self.places.iter().position(|place| match place {
            Place::Free | Place::HeldUntilRun => false,
            Place::Scroll(scroll) => {
                !matches!(self.cells.get(scroll.cell), Some(cell) if is_scroll(cell))
            }
            Place::OtherPart | Place::Running(_) => true,
        })?;
        PlaceNumber::new(unsupported).map(ScrollUnsupported::Place)
    }
}

fn admit_scroll_parts(frame: &Frame<'_>) -> Result<(), ScrollUnsupported> {
    admit_scroll_stillness(frame)?;
    if frame.others.transfers_before != 0 || !frame.others.draws.is_empty() {
        Err(ScrollUnsupported::OtherTransfers)
    } else {
        Ok(())
    }
}

fn admit_scroll_stillness(frame: &Frame<'_>) -> Result<(), ScrollUnsupported> {
    if frame.moving.is_empty() {
        Ok(())
    } else {
        Err(ScrollUnsupported::Movement)
    }
}

fn admit_scroll_places(places: &Places) -> Result<(), ScrollUnsupported> {
    let scrolls: Vec<&ScrollReaction> = places.iter().filter_map(mounted_scroll).collect();
    let duplicate = scrolls
        .iter()
        .enumerate()
        .find(|&(count, scroll)| is_mounted_before(&scrolls, count, scroll));
    let reserved = places
        .iter()
        .filter(|place| matches!(place, Place::HeldUntilRun))
        .count();
    let pending = scrolls
        .iter()
        .filter(|scroll| scroll.touched == Touched::Yes)
        .count();
    match duplicate {
        Some((_, scroll)) => Err(ScrollUnsupported::DuplicatePlacement(scroll.cell)),
        None => {
            if pending > reserved || pending == 0 && reserved != 0 {
                Err(ScrollUnsupported::PendingPlacement)
            } else {
                Ok(())
            }
        }
    }
}

fn is_mounted_before(scrolls: &[&ScrollReaction], count: usize, scroll: &ScrollReaction) -> bool {
    scrolls
        .iter()
        .take(count)
        .any(|earlier| earlier.cell == scroll.cell)
}

const fn mounted_scroll(place: &Place) -> Option<&ScrollReaction> {
    match place {
        Place::Scroll(scroll) => Some(scroll),
        Place::Free | Place::OtherPart | Place::HeldUntilRun | Place::Running(_) => None,
    }
}

fn check_stand_ins(cells: &RoomCells) -> Result<(), ScrollUnsupported> {
    let mut visited: Vec<Option<usize>> = std::iter::repeat_n(None, cells.cells().len()).collect();
    let refusal = cells
        .cells()
        .iter()
        .enumerate()
        .filter(|(_, tile)| matches!(tile.kind, CellKind::StandIn(_)))
        .find_map(|(origin, _)| stand_in_refusal(cells, origin, &mut visited));
    match refusal {
        Some(unsupported) => Err(unsupported),
        None => Ok(()),
    }
}

fn stand_in_refusal(
    cells: &RoomCells,
    origin: usize,
    visited: &mut [Option<usize>],
) -> Option<ScrollUnsupported> {
    let mut count = origin;
    loop {
        let visit = visited.get_mut(count)?;
        if visit.as_ref() == Some(&origin) {
            return Some(ScrollUnsupported::StandInCycle(cells.cell_at(count)?));
        }
        if visit.is_some() {
            return None;
        }
        *visit = Some(origin);
        let tile = cells.cells().get(count)?;
        let CellKind::StandIn(way) = tile.kind else {
            return None;
        };
        let target = match cells.stands_for(count, way, &tile.mark) {
            Some(target) => target,
            None if matches!(tile.mark, Mark::Reach(reach) if reach != 0) => {
                return Some(ScrollUnsupported::StandInOutside(cells.cell_at(count)?));
            }
            None => return None,
        };
        if target.y >= ROWS_COUNTED {
            return Some(ScrollUnsupported::StandIn(target));
        }
        count = cells.count_of(target)?;
    }
}

const fn is_reacting(cell: &RoomCell) -> bool {
    matches!(cell.kind, CellKind::Reacting(_)) || matches!(cell.mark, Mark::Reacting(_))
}

fn is_scroll(cell: &RoomCell) -> bool {
    cell.kind == SCROLL_CELL.kind
        && matches!(
            cell.mark,
            Mark::Reacting(ReactingMark { ref means, inside, .. })
                if *means == SCROLL_CELL.means && inside == SCROLL_CELL.inside
        )
}

#[derive(Clone, Copy)]
struct Ask {
    request: Request,
    moving: Set<Motion>,
}

const fn published(meeting: Meeting, answer: Answer) -> Option<Answer> {
    match meeting {
        Meeting::Touch(_) => Some(answer),
        Meeting::Inside(_) | Meeting::Hit(_) => None,
    }
}

fn reaction_contact(meeting: Meeting, moving: Set<Motion>, places: &Places) -> ReactionContact {
    match meeting {
        Meeting::Touch(way) => ReactionContact::Touch {
            way,
            moving,
            capacity: places.capacity(),
        },
        Meeting::Hit(by) => ReactionContact::Hit(by),
        Meeting::Inside(_) => ReactionContact::Inside,
    }
}

fn answer_request(
    state: &mut State,
    rules: &Rules,
    content: &RoomContent,
    Ask { request, moving }: Ask,
) -> Result<Option<Answer>, Refused> {
    let State { cells, places, .. } = state;
    let Request::Meets { cell, meeting } = request else {
        let _ = places.take(Place::OtherPart);
        return Ok(None);
    };
    let outside = Refused::OutsideTheRoom(cell);
    let count = cells.count_of(cell).ok_or(outside)?;
    let by_motion = cells.met(content, count).ok_or(outside)?;
    let tile = cells.get_mut(cell).ok_or(outside)?;
    let (CellKind::Reacting(reacting), Mark::Reacting(ReactingMark { means, inside, .. })) =
        (tile.kind, &tile.mark)
    else {
        return Ok(published(meeting, Answer::by_motion(by_motion.block)));
    };
    let contact = reaction_contact(meeting, moving, places);
    let body = reacting.body;
    Ok(published(
        meeting,
        match (meeting, means) {
            (Meeting::Inside(_), _)
                if body == ReactingBody::Air && inside == &Inside::HoldsPlace =>
            {
                let _ = places.hold_until_run();
                Answer::by_body(body)
            }
            (Meeting::Inside(InsidePoint::Centre) | Meeting::Touch(_), MarkMeaning::Scroll) => {
                places.touch_scroll(cell);
                Answer::by_body(body)
            }
            (Meeting::Touch(_), MarkMeaning::Other(_)) => Answer::Other,
            (_, MarkMeaning::Reaction(name)) => {
                let Some((key, reaction)) = content.reactions.get_key_value(name) else {
                    return Ok(published(meeting, Answer::by_body(body)));
                };
                let row = &rules.families[reaction.family];
                row.response(contact, body).answer(body, |start| {
                    let target = ReactingCell {
                        at: cell,
                        kind: reacting,
                    };
                    let running = Running::started(key, reaction, start, target);
                    let change = places.start_running(running, start.change);
                    change.apply(tile, body, reaction.whole_look);
                    Answer::by_motion(by_kind(tile.kind))
                })
            }
            (_, other) => match marked_nothing_row(other) {
                Some(met_as) => {
                    let row = &rules.marked_nothing[met_as];
                    row.response(contact, body)
                        .answer(body, |HoldUntilRun| held_until_run(places))
                }
                None => Answer::by_body(body),
            },
        },
    ))
}

fn held_until_run(places: &mut Places) -> Answer {
    let _ = places.hold_until_run();
    Answer::Air
}

impl RoomCells {
    fn place_scroll(&mut self, cell: Cell) {
        if let Some(tile) = self.get_mut(cell) {
            tile.mark = Mark::Reacting(ReactingMark {
                number: room_number(&tile.mark),
                means: SCROLL_CELL.means,
                inside: SCROLL_CELL.inside,
            });
            tile.kind = SCROLL_CELL.kind;
        }
    }

    fn place_stand_in(&mut self, cell: Cell, way: types::room_cell::StandInWay, reach: i8) {
        if let Some(tile) = self.get_mut(cell) {
            tile.mark = Mark::Reach(reach);
            tile.kind = CellKind::StandIn(way);
        }
    }

    fn hold_placements(&self, placements: &[Placement]) -> Result<(), Refused> {
        for cell in placements.iter().filter_map(Placement::cell) {
            let _ = self.get(cell).ok_or(Refused::OutsideTheRoom(cell))?;
        }
        Ok(())
    }
}

const fn marked_nothing_row(means: &MarkMeaning) -> Option<MetAs> {
    match means {
        &MarkMeaning::Nothing(met_as) => Some(met_as),
        MarkMeaning::Other(OtherMetAs::Crumble) => Some(MetAs::Crumble),
        MarkMeaning::Other(OtherMetAs::NoFamily)
        | MarkMeaning::Reaction(_)
        | MarkMeaning::Scroll
        | MarkMeaning::Inert => None,
    }
}

const fn room_number(mark: &Mark) -> u8 {
    match mark {
        &Mark::Number(number) | &Mark::Reacting(ReactingMark { number, .. }) => number,
        Mark::Door(_) | Mark::Slope(_) | Mark::Reach(_) => 0,
    }
}
