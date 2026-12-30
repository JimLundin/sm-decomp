use serde::{Deserialize, Serialize};
use types::room_cell::{
    CellKind, Inside, Mark, MarkMeaning, OtherMetAs, ReactingBody, ReactingKind, ReactingMark,
    ReactionName, ReactsTo, RoomCell,
};
use types::{Cell, InsidePoint, MetAs, Picture, Set};

use crate::block_program::Reaction;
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
use crate::rules::{Change, MarkedNothing, ReactionContact, Rules, Start};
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
    pub fn hold_cells(&mut self, cells: RoomCells) {
        self.cells = cells;
    }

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
        frame: Frame,
    ) -> Result<Report, Refused> {
        let mut report = Report::default();
        for request in frame.requests {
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
                &frame.others,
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
            .find_map(|(count, cell)| self.unsupported_scroll_count(count, cell));
        match unsupported {
            Some(refusal) => Err(refusal),
            None => Ok(()),
        }
    }

    pub fn step_scroll(
        &mut self,
        rules: &Rules,
        content: &RoomContent,
        frame: Frame,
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
        frame: &Frame,
    ) -> Result<(), ScrollRefusal> {
        admit_scroll_parts(frame).map_err(ScrollRefusal::Unsupported)?;
        self.admit_scroll_state(content)
            .map_err(ScrollRefusal::Unsupported)?;
        for &request in &frame.requests {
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

    fn unsupported_scroll_count(&self, count: usize, cell: &RoomCell) -> Option<ScrollUnsupported> {
        self.unsupported_scroll_cell(self.cells.cell_at(count)?, cell)
    }

    fn unsupported_scroll_cell(&self, at: Cell, cell: &RoomCell) -> Option<ScrollUnsupported> {
        if is_scroll(cell) && self.has_mounted_scroll(at) {
            None
        } else {
            Some(ScrollUnsupported::Cell(at))
        }
    }

    fn has_mounted_scroll(&self, at: Cell) -> bool {
        self.places
            .iter()
            .any(|place| matches!(place, Place::Scroll(scroll) if scroll.cell == at))
    }

    fn unsupported_scroll_place(&self) -> Option<ScrollUnsupported> {
        let unsupported = self
            .places
            .iter()
            .position(|place| is_unsupported_place(&self.cells, place))?;
        PlaceNumber::new(unsupported).map(ScrollUnsupported::Place)
    }
}

fn is_unsupported_place(cells: &RoomCells, place: &Place) -> bool {
    match mounted_scroll(place) {
        Some(scroll) => !matches!(cells.get(scroll.cell), Some(cell) if is_scroll(cell)),
        None => matches!(place, Place::OtherPart | Place::Running(_)),
    }
}

fn admit_scroll_parts(frame: &Frame) -> Result<(), ScrollUnsupported> {
    admit_scroll_stillness(frame)?;
    if frame.others.transfers_before != 0 || !frame.others.draws.is_empty() {
        Err(ScrollUnsupported::OtherTransfers)
    } else {
        Ok(())
    }
}

fn admit_scroll_stillness(frame: &Frame) -> Result<(), ScrollUnsupported> {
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
    let unvisited = std::iter::repeat_n(None, cells.cells().len()).collect();
    let mut stand_ins = cells
        .cells()
        .iter()
        .enumerate()
        .filter(|(_, tile)| matches!(tile.kind, CellKind::StandIn(_)));
    let _visited = stand_ins.try_fold(unvisited, |seen, (at, _)| visit_from(cells, at, seen))?;
    Ok(())
}

fn visit_from(
    cells: &RoomCells,
    origin: usize,
    mut visited: Vec<Option<usize>>,
) -> Result<Vec<Option<usize>>, ScrollUnsupported> {
    match stand_in_refusal(cells, origin, &mut visited) {
        Some(unsupported) => Err(unsupported),
        None => Ok(visited),
    }
}

fn stand_in_refusal(
    cells: &RoomCells,
    origin: usize,
    visited: &mut [Option<usize>],
) -> Option<ScrollUnsupported> {
    let mut count = origin;
    loop {
        match stand_in_step(cells, origin, visited, count) {
            Some(StandInStep::Continue(next)) => count = next,
            Some(StandInStep::Refused(refusal)) => break Some(refusal),
            None => break None,
        }
    }
}

enum StandInStep {
    Continue(usize),
    Refused(ScrollUnsupported),
}

fn stand_in_step(
    cells: &RoomCells,
    origin: usize,
    visited: &mut [Option<usize>],
    count: usize,
) -> Option<StandInStep> {
    let visit = visited.get_mut(count)?;
    if *visit == Some(origin) {
        return Some(StandInStep::Refused(ScrollUnsupported::StandInCycle(
            cells.cell_at(count)?,
        )));
    }
    match *visit {
        Some(_) => None,
        None => {
            *visit = Some(origin);
            let tile = cells.cells().get(count)?;
            let CellKind::StandIn(way) = tile.kind else {
                return None;
            };
            match cells.stands_for(count, way, &tile.mark) {
                Some(target) if target.y >= ROWS_COUNTED => {
                    Some(StandInStep::Refused(ScrollUnsupported::StandIn(target)))
                }
                Some(target) => cells.count_of(target).map(StandInStep::Continue),
                None if matches!(tile.mark, Mark::Reach(reach) if reach != 0) => Some(
                    StandInStep::Refused(ScrollUnsupported::StandInOutside(cells.cell_at(count)?)),
                ),
                None => None,
            }
        }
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
    match request {
        Request::Meets { cell, meeting } => {
            let meets = Meets {
                cell,
                meeting,
                moving,
            };
            let answer = answer_meeting(state, rules, content, meets)?;
            Ok(published(meeting, answer))
        }
        Request::OtherPart => {
            let _ = state.places.take(Place::OtherPart);
            Ok(None)
        }
    }
}

#[derive(Clone, Copy)]
struct Meets {
    cell: Cell,
    meeting: Meeting,
    moving: Set<Motion>,
}

#[derive(Clone, Copy)]
struct Touching {
    cell: Cell,
    reacting: ReactingKind,
    contact: ReactionContact,
}

impl Touching {
    fn new(meets: Meets, reacting: ReactingKind, places: &Places) -> Self {
        Self {
            cell: meets.cell,
            reacting,
            contact: reaction_contact(meets.meeting, meets.moving, places),
        }
    }

    const fn target(self) -> ReactingCell {
        ReactingCell {
            at: self.cell,
            kind: self.reacting,
        }
    }
}

fn answer_meeting(
    state: &mut State,
    rules: &Rules,
    content: &RoomContent,
    meets: Meets,
) -> Result<Answer, Refused> {
    let State { cells, places, .. } = state;
    let outside = Refused::OutsideTheRoom(meets.cell);
    let by_motion = cells.met_at(content, meets.cell).ok_or(outside)?;
    let tile = cells.get_mut(meets.cell).ok_or(outside)?;
    let CellKind::Reacting(reacting) = tile.kind else {
        return Ok(Answer::by_motion(by_motion.block));
    };
    let Mark::Reacting(ReactingMark { means, inside, .. }) = &tile.mark else {
        return Ok(Answer::by_motion(by_motion.block));
    };
    let touching = Touching::new(meets, reacting, places);
    let body = reacting.body;
    if is_held_aloft(meets.meeting, body, *inside) {
        return Ok(held_in_place(places, body));
    }
    Ok(match (meets.meeting, means) {
        (Meeting::Inside(InsidePoint::Centre) | Meeting::Touch(_), MarkMeaning::Scroll) => {
            places.touch_scroll(meets.cell);
            Answer::by_body(body)
        }
        (Meeting::Touch(_), MarkMeaning::Other(_)) => Answer::Other,
        (_, MarkMeaning::Reaction(name)) => match content.reactions.get_key_value(name) {
            Some((key, reaction)) => rules.families[reaction.family]
                .response(touching.contact, body)
                .answer(body, |start| {
                    ReactionStart::new(key, reaction, touching, body).begin(places, tile, start)
                }),
            None => Answer::by_body(body),
        },
        (_, other) => marked_nothing(places, rules, other, touching),
    })
}

struct ReactionStart<'content> {
    name: &'content ReactionName,
    reaction: &'content Reaction,
    target: ReactingCell,
    body: ReactingBody,
}

impl<'content> ReactionStart<'content> {
    const fn new(
        name: &'content ReactionName,
        reaction: &'content Reaction,
        touching: Touching,
        body: ReactingBody,
    ) -> Self {
        Self {
            name,
            reaction,
            target: touching.target(),
            body,
        }
    }

    fn begin(self, places: &mut Places, tile: &mut RoomCell, start: Start) -> Answer {
        let running = Running::started(self.name, self.reaction, start, self.target);
        let change = places.start_running(running, start.change);
        restyled(change, tile, self.body, self.reaction.whole_look)
    }
}

const fn restyled(
    change: Change,
    tile: &mut RoomCell,
    body: ReactingBody,
    whole_look: Option<Picture>,
) -> Answer {
    change.apply(tile, body, whole_look);
    Answer::by_motion(by_kind(tile.kind))
}

fn is_held_aloft(meeting: Meeting, body: ReactingBody, inside: Inside) -> bool {
    matches!(meeting, Meeting::Inside(_))
        && body == ReactingBody::Air
        && inside == Inside::HoldsPlace
}

fn held_in_place(places: &mut Places, body: ReactingBody) -> Answer {
    let _ = places.hold_until_run();
    Answer::by_body(body)
}

fn marked_nothing(
    places: &mut Places,
    rules: &Rules,
    means: &MarkMeaning,
    touching: Touching,
) -> Answer {
    let body = touching.reacting.body;
    match marked_nothing_row(means) {
        Some(met_as) => {
            let row = &rules.marked_nothing[met_as];
            row.response(touching.contact, body)
                .answer(body, |MarkedNothing::HoldUntilRun| held_until_run(places))
        }
        None => Answer::by_body(body),
    }
}

fn held_until_run(places: &mut Places) -> Answer {
    let _ = places.hold_until_run();
    Answer::Air
}

impl RoomCells {
    fn place_scroll(&mut self, cell: Cell) {
        if let Some(number) = self.get(cell).map(|tile| room_number(&tile.mark)) {
            let mark = Mark::Reacting(ReactingMark {
                number,
                means: SCROLL_CELL.means,
                inside: SCROLL_CELL.inside,
            });
            self.remark(cell, SCROLL_CELL.kind, mark);
        }
    }

    fn place_stand_in(&mut self, cell: Cell, way: types::room_cell::StandInWay, reach: i8) {
        self.remark(cell, CellKind::StandIn(way), Mark::Reach(reach));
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
