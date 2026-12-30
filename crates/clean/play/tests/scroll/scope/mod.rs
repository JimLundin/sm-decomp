use core::num::Wrapping;
use play::{ScrollPlayerUnsupported, admit_scroll_player};
use player::appearance::BoostStage;
use player::movement::{Question, Refused, Samus};
use player::pose::{Action, Sprite};
use player::{PlayerFrame, PlayerReport, Unplayed};
use serde::Deserialize;
use tilemap::{MotionRefusal, Place, Placement, RoomWorld, Run, ScrollUnsupported, Touched};
use types::room_cell::{CellKind, StandInWay};
use types::{
    Buttons, Cell, GridCell, InsidePoint, Item, Pair, Parity, Parts, ScreenKind, Set, Span,
    SpanCell, Way, World, button,
};
use vector_file::NonEmpty;

use super::{
    BodySize, Candidate, Carried, CheckpointName, Contact, FixtureName, InitialRoom, Installed,
    PlacementRow, PlayerVisit, Receivers, ScreenGrid, check_contacts, complete, movement_report,
    no_reactions, player_inputs, position, reserved_places, screen_index, start_running, vector,
    xy,
};

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum Vector {
    Player(Scope<PlayerCase>),
    Geometry(Scope<GeometryCase>),
    Places(Scope<PlacesCase>),
    Inside(Scope<InsideCase>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scope<T> {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: super::Source,
    fixture: FixtureName,
    cases: NonEmpty<T>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayerCase {
    fixture: Option<FixtureName>,
    player: PlayerVisit,
    pose: Option<Action>,
    #[serde(default)]
    pad: Vec<Pad>,
    #[serde(default)]
    switched_on: Vec<Item>,
    boost: Option<BoostStage>,
    figure: Option<Sprite>,
    restore: Option<CheckpointName>,
    blocks: Option<Run>,
    expect: Expect,
}

#[derive(Deserialize)]
enum Pad {
    Right,
    Run,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GeometryCase {
    fixture: Option<FixtureName>,
    origins: NonEmpty<Origin>,
    stand_ins: Vec<StandIn>,
    #[serde(default)]
    solid: Vec<[u16; 2]>,
    scroll_cell: Option<[u16; 2]>,
    expect: Expect,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum Origin {
    Installed,
    Restored,
}

impl Origin {
    fn carry(self, carried: Carried) -> Carried {
        match self {
            Self::Installed => carried,
            Self::Restored => toml::from_str(&toml::to_string(&carried).unwrap()).unwrap(),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct StandIn {
    cell: [u16; 2],
    way: StandInWay,
    reach: i8,
}

fn mount_stand_ins(blocks: &mut tilemap::State, stand_ins: &[StandIn]) {
    let placements = Vec::from_iter(stand_ins.iter().copied().map(stand_in_placement));
    blocks.start_placements(&placements).unwrap();
}

fn stand_in_placement(value: StandIn) -> Placement {
    Placement::StandIn {
        cell: xy(value.cell),
        way: value.way,
        reach: value.reach,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlacesCase {
    origins: NonEmpty<Origin>,
    player: Option<PlayerVisit>,
    blocks: Option<Run>,
    scrolls: NonEmpty<Scroll>,
    reserved: usize,
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scroll {
    cell: [u16; 2],
    state: Pending,
    change: ScreenKind,
}

#[derive(Clone, Copy, Deserialize)]
enum Pending {
    Touched,
    Untouched,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InsideCase {
    fixture: Option<FixtureName>,
    screens: Option<ScreenGrid>,
    player_at: [u16; 2],
    scroll_cell: Option<[u16; 2]>,
    scroll_screen: Option<[u16; 2]>,
    #[serde(default)]
    stand_ins: Vec<StandIn>,
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    result: ResultKind,
    requests: Option<Vec<Contact>>,
    motion: Option<Vec<tilemap::Motion>>,
    third_kind: Option<ScreenKind>,
    changed_kind: Option<ScreenKind>,
    retained_kind: Option<ScreenKind>,
    reserved: Option<usize>,
    target: Option<[u16; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ResultKind {
    Visits,
    Movement,
    StandIn,
    StandInCycle,
    DuplicatePlacement,
    PendingPlacement,
    Inside,
}

impl Vector {
    pub(crate) fn check(&self) {
        match self {
            Self::Player(row) => row.check(check_player),
            Self::Geometry(row) => row.check(check_geometry),
            Self::Places(row) => row.check(check_places),
            Self::Inside(row) => row.check(check_inside),
        }
    }
}

impl<T> Scope<T> {
    fn check(&self, check: impl Fn(&str, &FixtureName, &T)) {
        for (number, case) in self.cases.iter().enumerate() {
            let label = format!("{} case {}", self.id, number.saturating_add(1));
            check(&label, &self.fixture, case);
        }
    }
}

fn room_world<'a>(carried: &'a Carried, content: &'a tilemap::RoomContent) -> RoomWorld<'a> {
    RoomWorld {
        cells: &carried.blocks.cells,
        content,
        enemies: &[],
    }
}

struct SelectedWorld<'a>(&'a RoomWorld<'a>);

impl World for SelectedWorld<'_> {
    type Reason = MotionRefusal;

    fn span_cell(&self, span: Span, number: usize) -> Result<SpanCell, MotionRefusal> {
        self.0.span_cell(span, number)
    }

    fn inside_sample(&self, cell: GridCell) -> Result<SpanCell, MotionRefusal> {
        tilemap::admit_scroll_inside(cell)?;
        self.0.inside_sample(cell)
    }

    fn lets_through(&self, cell: Cell, way: Way) -> Result<types::TouchPassage, MotionRefusal> {
        self.0.lets_through(cell, way)
    }

    fn solid_enemies(&self) -> &[types::Hitbox] {
        self.0.solid_enemies()
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum VisitRefusal {
    Player(ScrollPlayerUnsupported),
    Motion(Unplayed<MotionRefusal>),
}

pub(super) fn report(
    carried: &Carried,
    body: &BodySize,
    inputs: Option<&PlayerFrame>,
) -> Result<PlayerReport, VisitRefusal> {
    let Some(supplied) = inputs else {
        return Ok(carried.player.held());
    };
    admit_scroll_player(&carried.player, &supplied.items).map_err(VisitRefusal::Player)?;
    let content = no_reactions();
    let world = room_world(carried, &content);
    let room = SelectedWorld(&world);
    movement_report(&carried.player, body, supplied, &room).map_err(VisitRefusal::Motion)
}

fn visit(
    receivers: &mut Receivers,
    carried: Carried,
    report: PlayerReport,
    label: &str,
) -> Carried {
    let completed = complete(receivers, Candidate { carried, report }).expect(label);
    assert_eq!(
        receivers.visits,
        [
            super::super::Visit::Pad,
            super::super::Visit::Blocks,
            super::super::Visit::Camera
        ],
        "{label}"
    );
    assert_eq!(
        completed.camera.seen(),
        completed.player.movement.position,
        "{label}"
    );
    completed
}

fn changed_kind(installed: &Installed, carried: &Carried) -> ScreenKind {
    let change = installed.scroll.unwrap().change;
    let index = screen_index(&carried.blocks.screens, change.screen);
    carried
        .blocks
        .screens
        .kinds
        .get(index)
        .copied()
        .expect("the changed screen is in the room")
}

impl Expect {
    fn completed(&self, label: &str, carried: &Carried, receivers: &Receivers) {
        assert_eq!(self.result, ResultKind::Visits, "{label}");
        if let Some(requests) = &self.requests {
            check_contacts(label, requests, &receivers.requests);
        }
        if let Some(moving) = &self.motion {
            assert_eq!(
                receivers.moving,
                moving.iter().copied().collect::<Set<_>>(),
                "{label}"
            );
        }
        if let Some(kind) = self.third_kind {
            assert_eq!(carried.blocks.screens.kinds[2], kind, "{label}");
        }
        if let Some(kind) = self.changed_kind {
            assert_eq!(changed_kind(&receivers.installed, carried), kind, "{label}");
        }
        if let Some(count) = self.reserved {
            assert_eq!(reserved_places(carried), count, "{label}");
        }
    }

    fn retained(&self, label: &str, installed: &Installed, carried: &Carried) {
        if let Some(kind) = self.retained_kind {
            assert_eq!(changed_kind(installed, carried), kind, "{label}");
        }
    }
}

impl FixtureName {
    fn scroll_fixture(&self, selected: Option<&Self>) -> super::Vector {
        let Self(name) = selected.unwrap_or(self);
        vector(name)
    }
}

fn check_player(label: &str, default: &FixtureName, case: &PlayerCase) {
    let fixture = default.scroll_fixture(case.fixture.as_ref());
    let initial = fixture.start();
    let InitialRoom {
        installed,
        carried: installed_state,
        body,
    } = match &case.restore {
        Some(waiting) => waiting_checkpoint(&fixture, initial, waiting),
        None => initial,
    };
    let started = match case.pose {
        Some(pose) => {
            assert_eq!(pose, Action::Running, "{label}");
            start_running(installed_state)
        }
        None => installed_state,
    };
    let carried = dressed(case, started);
    let prepared_inputs = case
        .player
        .inputs(&carried)
        .map(|frame| pressed(case, frame));
    let mut receivers =
        Receivers::new(&installed, carried.camera, case.blocks.unwrap_or(Run::Runs));
    let prepared = report(&carried, &body, prepared_inputs.as_ref());
    if case.expect.result == ResultKind::Visits {
        let completed = visit(&mut receivers, carried, prepared.expect(label), label);
        case.expect.completed(label, &completed, &receivers);
    } else {
        assert_player_refusal(label, case, &prepared);
        assert_eq!(receivers.visits, [], "{label}");
        assert_eq!(
            carried.blocks.screens.kinds[2],
            ScreenKind::Closed,
            "{label}"
        );
    }
}

fn dressed(case: &PlayerCase, started: Carried) -> Carried {
    let Carried {
        player,
        blocks,
        camera,
    } = started;
    let appearance = player.appearance;
    let animation = appearance.animation;
    let figure = player.figure;
    Carried {
        player: player::State {
            appearance: player::appearance::Appearance {
                animation: player::appearance::Animation {
                    stage: case.boost.unwrap_or(BoostStage::Stage0),
                    ..animation
                },
                ..appearance
            },
            figure: player::appearance::Figure {
                sprite: case.figure.unwrap_or(Sprite::Plain),
                ..figure
            },
            ..player
        },
        blocks,
        camera,
    }
}

fn pressed(case: &PlayerCase, frame: PlayerFrame) -> PlayerFrame {
    PlayerFrame {
        held: case
            .pad
            .iter()
            .map(pad_button)
            .fold(Buttons(0), Buttons::union),
        items: case
            .switched_on
            .iter()
            .copied()
            .collect::<Set<Item>>()
            .into(),
        ..frame
    }
}

fn pad_button(pad: &Pad) -> Buttons {
    match pad {
        Pad::Right => button::RIGHT,
        Pad::Run => button::RUN,
    }
}

fn assert_player_refusal(
    label: &str,
    case: &PlayerCase,
    report: &Result<PlayerReport, VisitRefusal>,
) {
    assert_eq!(case.expect.result, ResultKind::Movement, "{label}");
    let expected = match (case.switched_on.as_slice(), case.boost, case.figure) {
        ([Item::SpeedBooster], _, _) => Some(ScrollPlayerUnsupported::SpeedBooster),
        ([Item::ScrewAttack], _, _) => Some(ScrollPlayerUnsupported::ScrewAttack),
        ([], Some(BoostStage::Boosting), _) => Some(ScrollPlayerUnsupported::Boosting),
        ([], _, Some(Sprite::ScrewAttack)) => Some(ScrollPlayerUnsupported::ScrewAttackFigure),
        _ => None,
    };
    assert_ne!(
        expected, None,
        "{label}: missing expected player restriction"
    );
    assert_eq!(
        report.as_ref().err(),
        expected.map(VisitRefusal::Player).as_ref(),
        "{label}: {report:?}"
    );
}

fn waiting_checkpoint(
    fixture: &super::Vector,
    room: InitialRoom,
    name: &CheckpointName,
) -> InitialRoom {
    let InitialRoom {
        installed,
        carried,
        body,
    } = room;
    let cut = fixture.cut.first();
    assert_eq!(cut.save.as_ref(), Some(name));
    let inputs = cut
        .player
        .inputs(&carried)
        .expect("waiting begins with a player visit");
    let moved = report(&carried, &body, Some(&inputs)).unwrap();
    let mut receivers = Receivers::new(&installed, carried.camera, cut.blocks);
    let CheckpointName(checkpoint) = name;
    let waiting = visit(&mut receivers, carried, moved, checkpoint);
    let restored = Origin::Restored.carry(waiting);
    restored.blocks.admit_scroll(&no_reactions()).unwrap();
    assert_eq!(reserved_places(&restored), 1);
    InitialRoom {
        installed,
        carried: restored,
        body,
    }
}

fn check_geometry(label: &str, default: &FixtureName, case: &GeometryCase) {
    let mut fixture = default.scroll_fixture(case.fixture.as_ref());
    if let Some(cell) = case.scroll_cell {
        fixture.room.scroll.as_mut().unwrap().place_at(cell);
    }
    for &origin in &case.origins {
        check_geometry_origin(&format!("{label} {origin:?}"), &fixture, case, origin);
    }
}

impl PlacementRow {
    const fn place_at(&mut self, cell: [u16; 2]) {
        self.cell = cell;
    }

    const fn change_screen(&mut self, screen: [u16; 2]) {
        self.screen = screen;
    }
}

fn make_solid(blocks: &mut tilemap::State, cells: &[[u16; 2]]) {
    for &at in cells {
        let open = blocks.cells.get(xy(at)).cloned().unwrap();
        let solid = types::room_cell::RoomCell {
            kind: CellKind::Solid,
            ..open
        };
        assert_ne!(blocks.cells.replace(xy(at), solid), None);
    }
}

fn check_geometry_origin(
    label: &str,
    fixture: &super::Vector,
    case: &GeometryCase,
    origin: Origin,
) {
    let super::InitialRoom {
        installed,
        mut carried,
        body,
    } = fixture.start();
    mount_stand_ins(&mut carried.blocks, &case.stand_ins);
    make_solid(&mut carried.blocks, &case.solid);
    let at_origin = origin.carry(carried);
    let admitted = at_origin.blocks.admit_scroll(&no_reactions());
    match case.expect.result {
        ResultKind::Visits => {
            admitted.expect(label);
            let admitted_room = InitialRoom {
                installed,
                carried: at_origin,
                body,
            };
            complete_geometry(label, case, admitted_room);
        }
        ResultKind::StandIn => {
            assert_redirect_refusal(label, case, admitted, &at_origin);
            case.expect.retained(label, &installed, &at_origin);
        }
        other @ (ResultKind::StandInCycle
        | ResultKind::Movement
        | ResultKind::DuplicatePlacement
        | ResultKind::PendingPlacement
        | ResultKind::Inside) => assert_cycle_refusal(label, case, other, admitted),
    }
}

fn assert_cycle_refusal(
    label: &str,
    case: &GeometryCase,
    result: ResultKind,
    admitted: Result<(), ScrollUnsupported>,
) {
    assert_eq!(
        result,
        ResultKind::StandInCycle,
        "{label}: unexpected geometry result {result:?}"
    );
    assert_eq!(
        admitted,
        Err(ScrollUnsupported::StandInCycle(xy(first_stand_in(case)))),
        "{label}"
    );
}

fn complete_geometry(label: &str, case: &GeometryCase, admitted: InitialRoom) {
    let InitialRoom {
        installed,
        carried,
        body,
    } = admitted;
    if let Some(target) = case.expect.target {
        check_redirect_target(label, &carried, first_stand_in(case), target);
    }
    let inputs = player_inputs(&carried, Parity::Even);
    let report = report(&carried, &body, Some(&inputs)).expect(label);
    let mut receivers = Receivers::new(&installed, carried.camera, Run::Runs);
    let completed = visit(&mut receivers, carried, report, label);
    case.expect.completed(label, &completed, &receivers);
}

fn first_stand_in(case: &GeometryCase) -> [u16; 2] {
    case.stand_ins
        .first()
        .expect("a redirect case mounts a stand-in")
        .cell
}

fn assert_redirect_refusal(
    label: &str,
    case: &GeometryCase,
    admitted: Result<(), ScrollUnsupported>,
    carried: &Carried,
) {
    let target = case.expect.target.unwrap();
    assert_eq!(
        admitted,
        Err(ScrollUnsupported::StandIn(xy(target))),
        "{label}"
    );
    check_redirect_target(label, carried, first_stand_in(case), target);
}

fn check_redirect_target(label: &str, carried: &Carried, from: [u16; 2], target: [u16; 2]) {
    let [_, from_row] = from;
    if from_row < 256 {
        let content = no_reactions();
        let room = room_world(carried, &content);
        let first = GridCell::try_from(xy(from)).unwrap();
        let answer = room.span_cell(Span::one(first), 0).unwrap();
        assert_eq!(
            answer.block,
            types::Block::StandsFor(Some(GridCell::try_from(xy(target)).unwrap())),
            "{label}"
        );
    }
}

struct UnmountedScroll {
    fixture: super::Vector,
    placement: PlacementRow,
}

fn check_places(label: &str, default: &FixtureName, case: &PlacesCase) {
    let mut fixture = default.scroll_fixture(None);
    let placement = fixture.room.scroll.take().unwrap();
    let unmounted = UnmountedScroll { fixture, placement };
    for &origin in &case.origins {
        check_places_origin(&format!("{label} {origin:?}"), &unmounted, case, origin);
    }
}

fn check_places_origin(
    label: &str,
    unmounted: &UnmountedScroll,
    case: &PlacesCase,
    origin: Origin,
) {
    let InitialRoom {
        installed: base_installation,
        mut carried,
        body,
    } = unmounted.fixture.start();
    let placement = &unmounted.placement;
    install_scroll_places(&mut carried, case, placement);
    let installed = Installed {
        scroll: Some(super::InstalledScroll {
            cell: xy(placement.cell),
            change: tilemap::ScreenChange {
                screen: xy(placement.screen),
                becomes: placement.becomes,
            },
        }),
        ..base_installation
    };
    let restored_state = origin.carry(carried);
    let admitted = restored_state.blocks.admit_scroll(&no_reactions());
    if case.expect.result == ResultKind::Visits {
        admitted.expect(label);
        let admitted_room = InitialRoom {
            installed,
            carried: restored_state,
            body,
        };
        complete_places(label, case, admitted_room);
    } else {
        assert_places_refusal(label, case, admitted);
        case.expect.retained(label, &installed, &restored_state);
    }
}

fn complete_places(label: &str, case: &PlacesCase, admitted: InitialRoom) {
    let InitialRoom {
        installed,
        carried: restored_state,
        body,
    } = admitted;
    let inputs = case
        .player
        .unwrap_or(ADMITTED_ON_EVEN)
        .inputs(&restored_state);
    let report = report(&restored_state, &body, inputs.as_ref()).expect(label);
    let mut receivers = Receivers::new(
        &installed,
        restored_state.camera,
        case.blocks.unwrap_or(Run::Runs),
    );
    let completed = visit(&mut receivers, restored_state, report, label);
    case.expect.completed(label, &completed, &receivers);
}

const ADMITTED_ON_EVEN: PlayerVisit = PlayerVisit::Admitted(Parity::Even);

fn install_scroll_places(carried: &mut Carried, case: &PlacesCase, placement: &PlacementRow) {
    for row in &case.scrolls {
        let slot = carried
            .blocks
            .places
            .iter()
            .rposition(|place| place == &Place::Free)
            .expect("each authored scroll needs a place");
        let scroll = Placement::Scroll {
            cell: xy(row.cell),
            changes: Vec::from([tilemap::ScreenChange {
                screen: xy(placement.screen),
                becomes: row.change,
            }]),
        };
        carried.blocks.start_placements(&[scroll]).unwrap();
        let tilemap::Places(places) = &mut carried.blocks.places;
        let mounted = places
            .get_mut(slot)
            .and_then(|place| match place {
                Place::Scroll(mounted) => Some(mounted),
                Place::Free | Place::Running(_) | Place::OtherPart | Place::HeldUntilRun => None,
            })
            .expect("the scroll did not take the highest free place");
        match row.state {
            Pending::Touched => mounted.touch(),
            Pending::Untouched => assert_eq!(mounted.touched, Touched::No),
        }
    }
    let tilemap::Places(places) = &mut carried.blocks.places;
    for place in places
        .iter_mut()
        .rev()
        .filter(|place| matches!(place, Place::Free))
        .take(case.reserved)
    {
        *place = Place::HeldUntilRun;
    }
}

fn assert_places_refusal(label: &str, case: &PlacesCase, actual: Result<(), ScrollUnsupported>) {
    let expected = match case.expect.result {
        ResultKind::DuplicatePlacement => {
            ScrollUnsupported::DuplicatePlacement(xy(case.scrolls.first().cell))
        }
        other @ (ResultKind::PendingPlacement
        | ResultKind::Visits
        | ResultKind::Movement
        | ResultKind::StandIn
        | ResultKind::StandInCycle
        | ResultKind::Inside) => {
            assert_eq!(
                other,
                ResultKind::PendingPlacement,
                "{label}: unexpected place result {other:?}"
            );
            ScrollUnsupported::PendingPlacement
        }
    };
    assert_eq!(actual, Err(expected), "{label}");
}

fn placed_inside(fixture: &super::Vector, case: &InsideCase) -> InitialRoom {
    let super::InitialRoom {
        installed,
        carried: started,
        body,
    } = fixture.start();
    let Carried {
        player, mut blocks, ..
    } = started;
    mount_stand_ins(&mut blocks, &case.stand_ins);
    let movement = player.movement;
    let carried = Carried {
        player: player::State {
            movement: Samus {
                position: position(case.player_at),
                ..movement
            },
            ..player
        },
        blocks,
        camera: super::viewport(fixture.before.camera, case.player_at),
    };
    InitialRoom {
        installed,
        carried,
        body,
    }
}

fn check_inside(label: &str, default: &FixtureName, case: &InsideCase) {
    let mut fixture = default.scroll_fixture(case.fixture.as_ref());
    if let Some(screens) = &case.screens {
        fixture.room.screens.clone_from(screens);
    }
    if let Some(cell) = case.scroll_cell {
        fixture.room.scroll.as_mut().unwrap().place_at(cell);
    }
    if let Some(screen) = case.scroll_screen {
        fixture.room.scroll.as_mut().unwrap().change_screen(screen);
    }
    let InitialRoom {
        installed,
        carried,
        body,
    } = placed_inside(&fixture, case);
    carried.blocks.admit_scroll(&no_reactions()).unwrap();
    let inputs = player_inputs(&carried, Parity::Even);
    check_interior_sample(label, &carried, case.expect.target);
    let guarded = report(&carried, &body, Some(&inputs));
    if case.expect.result == ResultKind::Inside {
        assert_inside_refusal(label, &carried, &body, &guarded);
        case.expect.retained(label, &installed, &carried);
    } else {
        let report = guarded.expect(label);
        complete_inside(label, case, &installed, Candidate { carried, report });
    }
}

fn complete_inside(label: &str, case: &InsideCase, installed: &Installed, candidate: Candidate) {
    let Candidate { carried, report } = candidate;
    let mut receivers = Receivers::new(installed, carried.camera, Run::Runs);
    let completed = visit(&mut receivers, carried, report, label);
    case.expect.completed(label, &completed, &receivers);
    let target = xy(case.expect.target.unwrap());
    let meets = tilemap::Request::Meets {
        cell: target,
        meeting: tilemap::Meeting::Inside(InsidePoint::Centre),
    };
    assert_ne!(
        receivers
            .requests
            .iter()
            .position(|request| request == &meets),
        None,
        "{label}"
    );
}

fn followed_stand_ins(
    world: &RoomWorld<'_>,
    answer: Result<SpanCell, MotionRefusal>,
) -> Result<SpanCell, MotionRefusal> {
    match answer {
        Ok(SpanCell {
            block: types::Block::StandsFor(Some(next)),
            ..
        }) => followed_stand_ins(world, world.span_cell(Span::one(next), 0)),
        settled => settled,
    }
}

fn check_interior_sample(label: &str, carried: &Carried, expected: Option<[u16; 2]>) {
    let position = carried.player.movement.position;
    let original = GridCell::holding(Pair {
        x: position.x.pixel(),
        y: position.y.pixel(),
    });
    let content = no_reactions();
    let world = room_world(carried, &content);
    let answer = followed_stand_ins(&world, world.inside_sample(original));
    assert_eq!(
        answer.ok().map(|response| response.cell),
        expected.map(xy),
        "{label}: movement-only centre answer"
    );
}

fn assert_inside_refusal(
    label: &str,
    carried: &Carried,
    body: &BodySize,
    actual: &Result<PlayerReport, VisitRefusal>,
) {
    let bottom = carried.player.movement.position.y.pixel() + body.radius.y - Wrapping(1);
    let first = GridCell::holding(Pair {
        x: carried.player.movement.position.x.pixel(),
        y: bottom,
    });
    let refused = Refused {
        question: Question::Span {
            span: Span::one(first),
            cell: first,
        },
        reason: MotionRefusal::OutsideInsidePoint(first),
    };
    assert_eq!(
        actual.as_ref().err(),
        Some(&VisitRefusal::Motion(Unplayed::Refused(refused))),
        "{label}: first outside sample before any lookup"
    );
}
