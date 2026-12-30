use actors::PopulationAnswer;
use camera::{
    Camera, CameraTime, Frame, LeadChanges, Motion, MotionOutputs, RememberedPosition, Samus,
};
use rooms::loader::{LoadCarry, ResolvedRoom};
use serde::Serialize;
use tilemap::{Meeting, OtherParts, Request, Run, ScreenChange, Touched};
use types::{Facing, InsidePoint, Parts, Position, px};

use super::{
    Area, BTreeMap, Beam, CellKind, CellPictures, DISCOVERY_PICTURE, Deserialize, DoorRule,
    DoorwayId, DoorwayPlan, Entrance, FIGHT_PICTURE, FIRST_RANDOM, FlashbackLoad,
    FlashbackLoadProgress, FlashbackRooms, HazeColour, Inventory, LoadPhase, LoadTurn,
    LoaderContent, LoaderPlans, Look, Mark, Pair, Palettes, Phase, Picture, Place, Placement,
    PopulationReply, Progress, RandomNumber, RandomSequence, RoomCell, RoomCells, RoomContent,
    RoomEntry, RoomId, RoomLoad, RoomLoadRequest, RoomPlan, RoomStart, RoomView, SHAFT_ENTRY_VIEW,
    ScreenKind, ScreensAtStart, ScreensSize, Set, StartPlace, VersionPlan, ViewPosition, Wrapping,
    calm, cell, faulty, heights, old_palette, owner_sets, owners, plans, set_of,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    preceding: Option<ScreenRun>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScreenRun {
    screens: Vec<String>,
    below: Option<String>,
}

impl ScreenRun {
    fn size(&self) -> ScreensSize {
        let down = u8::try_from(self.screens.len()).unwrap();
        let across =
            u8::try_from(self.screens.first().expect("a first row of screens").len()).unwrap();
        assert_eq!(
            self.screens
                .iter()
                .position(|row| row.len() != usize::from(across)),
            None
        );
        ScreensSize::new(across, down).unwrap()
    }

    fn own(&self) -> Vec<ScreenKind> {
        self.screens.iter().flat_map(|row| kinds(row)).collect()
    }

    fn starting(&self) -> ScreensAtStart {
        match &self.below {
            None => ScreensAtStart::Preset(self.own()),
            Some(below) => ScreensAtStart::Table(
                self.own()
                    .into_iter()
                    .chain(kinds(below))
                    .collect::<Vec<ScreenKind>>()
                    .try_into()
                    .unwrap(),
            ),
        }
    }
}

fn kinds(row: &str) -> Vec<ScreenKind> {
    row.chars().map(screen_kind).collect()
}

fn screen_kind(kind: char) -> ScreenKind {
    let found = match kind {
        'C' => Some(ScreenKind::Closed),
        'O' => Some(ScreenKind::Open),
        'S' => Some(ScreenKind::Short),
        _ => None,
    };
    assert_ne!(found, None, "unknown screen kind {kind}");
    found.expect("a known screen kind")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    flashback: Option<RoomStart>,
    mode: Option<ModeCut>,
    load: Option<Load>,
    placement: Option<ScrollPlacement>,
    camera: Option<CameraPlacement>,
    touch: Option<[u16; 2]>,
    blocks: Option<Run>,
    follow: Option<[u16; 2]>,
    save: Option<String>,
    restore: Option<String>,
    expect: Expected,
}

#[derive(Deserialize)]
enum ModeCut {
    FlightToCeres,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Start,
    Passage,
    ScopedStart,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Load {
    entry: Entry,
    screens: Vec<String>,
    below: Option<String>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ScrollPlacement {
    cell: [u16; 2],
    screen: [u16; 2],
    becomes: char,
}

impl ScrollPlacement {
    fn placement(&self) -> Placement {
        Placement::Scroll {
            cell: cell(self.cell),
            changes: Vec::from([ScreenChange {
                screen: cell(self.screen),
                becomes: screen_kind(self.becomes),
            }]),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraPlacement {
    corner: [u16; 2],
    seen: [u16; 2],
}

impl CameraPlacement {
    fn camera(&self) -> Camera {
        Camera::initialise(
            ViewPosition(position(self.corner)),
            RememberedPosition(position(self.seen)),
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    flashback: Option<RoomStart>,
    history: Option<History>,
    screens: Option<Vec<String>>,
    below: Option<String>,
    touched: Option<Touched>,
    held_place: Option<HeldPlace>,
    view: Option<[u16; 2]>,
    seen: Option<[u16; 2]>,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
enum History {
    Absent,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
enum HeldPlace {
    Free,
    HeldUntilRun,
}

#[derive(Serialize, Deserialize)]
struct Continuation {
    room: Option<PlayableRoom>,
    camera: Option<Camera>,
    view: RoomView,
    carry: LoadCarry,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct PlayableRoom {
    blocks: tilemap::State,
    content: RoomContent,
    geometry: camera::Room,
    scroll_cell: Option<types::Cell>,
}

const HISTORY_ROOM: RoomId = RoomId(1);
const HISTORY_DOORWAY: DoorwayId = DoorwayId(1);
const ABOVE: [u16; 2] = [104, 150];

fn history_plan(screens: &ScreenRun, placement: Option<&ScrollPlacement>) -> VersionPlan {
    let size = screens.size();
    let columns = size.across().strict_mul(16);
    let rows = usize::from(size.down()).strict_mul(16);
    let air = RoomCell {
        kind: CellKind::Air,
        look: Look::unflipped(Picture::new(0).unwrap()),
        mark: Mark::Number(0),
    };
    VersionPlan {
        cells: RoomCells::new(
            columns,
            std::iter::repeat_n(air, usize::from(columns).strict_mul(rows)).collect(),
        )
        .unwrap(),
        blocks: RoomContent::default(),
        screens: screens.starting(),
        placements: placement
            .into_iter()
            .map(ScrollPlacement::placement)
            .collect(),
        species: Vec::new(),
        population: Vec::new(),
        ..calm(CellPictures::CalmCells)
    }
}

fn layout(screens: &ScreenRun, placement: Option<&ScrollPlacement>) -> LoaderContent {
    let size = screens.size();
    let usual = history_plan(screens, placement);
    let base = plans();
    let rooms = BTreeMap::from([(
        HISTORY_ROOM,
        RoomPlan {
            size: Pair {
                x: size.across(),
                y: size.down(),
            },
            heights: heights(ABOVE),
            area: Area::Ceres,
            ..faulty(usual)
        },
    )]);
    let doorways = BTreeMap::from([(
        HISTORY_DOORWAY,
        DoorwayPlan {
            room: HISTORY_ROOM,
            rule: DoorRule::Nothing,
            items_dark: rooms::doors::ItemVisibility::Visible,
        },
    )]);
    LoaderPlans {
        rooms,
        doorways,
        ..base
    }
    .prepare()
}

fn history_load(entry: Entry) -> RoomLoad {
    match entry {
        Entry::Start | Entry::ScopedStart => RoomLoad::Start {
            request: RoomLoadRequest::Into {
                room: HISTORY_ROOM,
                entrance: Entrance::Place(StartPlace(0)),
            },
            preface: LoadPhase::Ready,
        },
        Entry::Passage => RoomLoad::Passage {
            doorway: HISTORY_DOORWAY,
            work_starts: Phase::POPULATION_WORK_STARTS,
        },
    }
}

fn wave_run() -> Progress {
    Progress {
        inventory: Inventory {
            beams_switched_on: set_of([Beam::Wave]),
            ..Inventory::default()
        },
        ..Progress::default()
    }
}

fn no_population(population: &actors::Population) -> PopulationAnswer<()> {
    assert_eq!(population.entries, Vec::<actors::PopulationEntry>::new());
    PopulationAnswer {
        placement: (),
        reply: PopulationReply {
            colours: Vec::new(),
            draws: 0,
            music: Vec::new(),
        },
    }
}

impl Continuation {
    const fn place_camera(&mut self, camera: Camera) {
        self.camera = Some(camera);
    }

    fn opening() -> Self {
        Self {
            room: None,
            camera: None,
            view: SHAFT_ENTRY_VIEW,
            carry: LoadCarry {
                palettes: Palettes {
                    current: old_palette(),
                    target: render::Palette::BLACK,
                },
                random: RandomSequence {
                    number: RandomNumber(FIRST_RANDOM),
                },
            },
        }
    }

    fn install(&mut self, entry: Entry, screens: &ScreenRun, placement: Option<&ScrollPlacement>) {
        let load = history_load(entry);
        let preceding = match entry {
            Entry::Start => {
                assert_eq!(self.room, None);
                None
            }
            Entry::Passage | Entry::ScopedStart => {
                Some(self.room.as_ref().expect("a carried room"))
            }
        };
        let plan = layout(screens, placement);
        let run = wave_run();
        let turn = LoadTurn {
            load,
            content: &plan,
            owner_sets: &owner_sets(),
            run: &run,
        };
        let ResolvedRoom { parts, placed: () } = turn
            .resolve(&self.carry, HazeColour::Blue, |population| {
                Some(no_population(population))
            })
            .unwrap()
            .unwrap();
        let built = RoomEntry::build(parts, preceding.map(|room| &room.blocks.screens), self.view);
        self.view = built.view;
        self.carry = LoadCarry {
            palettes: built.arrival.palettes,
            random: built.arrival.random,
        };
        self.room = Some(PlayableRoom {
            blocks: built.blocks,
            content: built.content,
            geometry: built.camera,
            scroll_cell: placement.map(|scroll| cell(scroll.cell)),
        });
    }

    fn blocks_turn(&mut self, run: Run, touch: Option<[u16; 2]>) {
        let room = self.room.as_mut().expect("a playable room");
        let requests: Vec<Request> = touch
            .into_iter()
            .map(|at| Request::Meets {
                cell: cell(at),
                meeting: Meeting::Inside(InsidePoint::Centre),
            })
            .collect();
        let view = self
            .camera
            .map(|camera| pixels(camera.position()))
            .unwrap_or_default();
        let _ = room
            .blocks
            .step(
                &tilemap::Rules::default(),
                &room.content,
                tilemap::Frame {
                    requests,
                    moving: Set::default(),
                    run,
                    view: tilemap::View(cell(view)),
                    others: OtherParts {
                        transfers_before: 0,
                        draws: Vec::new(),
                    },
                },
            )
            .unwrap();
    }

    fn follow(&mut self, centre: [u16; 2]) {
        let camera = self.camera.expect("a camera at its cut placement");
        let room = self.room.as_ref().expect("a playable room");
        self.camera = Some(camera.step(
            &camera::Rules::REFERENCE,
            &Frame {
                samus: Samus {
                    position: position(centre),
                    facing: Facing::Right,
                    motion: Motion::Runs(MotionOutputs {
                        placed: None,
                        turns: camera::TurnsRound::default(),
                        leap: camera::Travel::WithFacing,
                        ascent: camera::Ascent::NotRising,
                    }),
                },
                room: &room.geometry,
                screens: &room.blocks.screens.kinds,
                lead: LeadChanges::NONE,
                time: CameraTime::Running,
            },
        ));
    }
}

fn position([x, y]: [u16; 2]) -> Position {
    Pair {
        x: px(Wrapping(x)),
        y: px(Wrapping(y)),
    }
}

fn pixels(position: Position) -> [u16; 2] {
    assert_eq!([position.x.sub(), position.y.sub()], [0, 0]);
    let Wrapping(x) = position.x.pixel();
    let Wrapping(y) = position.y.pixel();
    [x, y]
}

fn flashback_load(start: RoomStart, rooms: &FlashbackRooms) -> RoomStart {
    #[derive(Debug, PartialEq, Eq)]
    struct OpenedRoom {
        start: RoomStart,
        centre: [u16; 2],
    }

    let mut load = FlashbackLoad::new(start);
    let mut samus = owners().intro_samus;
    let grid = load.turn(rooms, &mut samus).expect("the flashback opens");
    assert_eq!(load.done, FlashbackLoadProgress::Placed);
    assert_eq!(load.turn(rooms, &mut samus), None);
    let picture = grid
        .cells
        .first()
        .expect("the flashback room's first cell")
        .look
        .picture
        .index();
    let found = match picture {
        FIGHT_PICTURE => Some(OpenedRoom {
            start: RoomStart::Fight,
            centre: [155, 115],
        }),
        DISCOVERY_PICTURE => Some(OpenedRoom {
            start: RoomStart::Discovery,
            centre: [376, 147],
        }),
        _ => None,
    };
    assert_ne!(found, None, "unexpected flashback picture {picture}");
    let OpenedRoom {
        start: opened,
        centre,
    } = found.expect("a flashback picture");
    assert_eq!(pixels(samus.centre), centre);
    opened
}

impl Expected {
    fn check(&self, state: &Continuation, flashback: Option<RoomStart>, at: &str) {
        assert_eq!(self.flashback, flashback, "{at}: flashback");
        if self.history == Some(History::Absent) {
            assert_eq!(state.room, None, "{at}: screen history");
        }
        match &state.room {
            Some(room) => {
                self.check_blocks(room, at);
            }
            None => {
                assert_eq!(
                    self.screens.as_ref().map(Vec::len),
                    None,
                    "{at}: a playable room: screens"
                );
                assert_eq!(
                    self.below.as_ref().map(String::len),
                    None,
                    "{at}: a playable room: below"
                );
                assert_eq!(self.touched, None, "{at}: a playable room: touched");
                assert_eq!(self.held_place, None, "{at}: a playable room: held_place");
            }
        }
        if let Some(view) = self.view {
            assert_eq!(pixels(state.camera.unwrap().position()), view, "{at}: view");
        }
        if let Some(seen) = self.seen {
            assert_eq!(pixels(state.camera.unwrap().seen()), seen, "{at}: seen");
        }
    }

    fn check_blocks(&self, room: &PlayableRoom, at: &str) {
        let blocks = &room.blocks;
        let screens = &blocks.screens;
        let own = usize::from(screens.size.across()).strict_mul(usize::from(screens.size.down()));
        let (own_kinds, below_kinds) = screens.kinds.split_at_checked(own).expect("own screens");
        if let Some(rows) = &self.screens {
            let width = rows.first().expect("an expected screen row").len();
            assert_eq!(
                rows.iter().position(|row| row.len() != width),
                None,
                "{at}: expected row widths"
            );
            assert_eq!(usize::from(screens.size.across()), width, "{at}: width");
            assert_eq!(usize::from(screens.size.down()), rows.len(), "{at}: height");
            let kinds: Vec<ScreenKind> = rows.iter().flat_map(|row| kinds(row)).collect();
            assert_eq!(own_kinds, kinds, "{at}: own screens");
        }
        if let Some(below) = &self.below {
            assert_eq!(below_kinds, kinds(below), "{at}: below");
        }
        if let Some(touched) = self.touched {
            assert_eq!(scroll_touched(room), Some(touched), "{at}: touched");
        }
        if let Some(held) = &self.held_place {
            let expected = match held {
                HeldPlace::Free => 0,
                HeldPlace::HeldUntilRun => 1,
            };
            let reservations = blocks
                .places
                .iter()
                .filter(|place| matches!(place, Place::HeldUntilRun))
                .count();
            assert_eq!(reservations, expected, "{at}: held-until-run places");
        }
    }
}

const fn scroll_reaction(place: &Place) -> Option<&tilemap::ScrollReaction> {
    match place {
        Place::Scroll(reaction) => Some(reaction),
        Place::Free | Place::Running(_) | Place::OtherPart | Place::HeldUntilRun => None,
    }
}

fn scroll_touched(room: &PlayableRoom) -> Option<Touched> {
    let cell = room.scroll_cell?;
    let mut reactions = room
        .blocks
        .places
        .iter()
        .filter_map(scroll_reaction)
        .filter(|reaction| reaction.cell == cell)
        .map(|reaction| reaction.touched);
    let touched = reactions.next();
    assert_eq!(
        reactions.next(),
        None,
        "one scroll reaction per authored cell"
    );
    touched
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryCase {
    id: String,
    source: String,
    covers: Vec<String>,
    start: Seed,
    cut: Vec<Cut>,
}

#[test]
fn every_screen_history_cut_passes() {
    let flashbacks = plans().flashbacks;
    for case in super::load_cases().history {
        vector_file::check_source(&case.id, &case.source).expect("the case source is recognized");
        assert_ne!(case.covers.len(), 0, "{}: no covered entries", case.id);
        assert_ne!(case.cut.len(), 0, "{}: no cuts", case.id);
        check_continuation(&case.id, case.start, case.cut, &flashbacks);
    }
}

fn check_continuation(id: &str, start: Seed, cuts: Vec<Cut>, flashbacks: &FlashbackRooms) {
    let mut state = Continuation::opening();
    if let Some(preceding) = start.preceding {
        state.install(Entry::Start, &preceding, None);
    }
    let mut history = CutHistory {
        state,
        saved: BTreeMap::new(),
    };
    for (index, cut) in cuts.into_iter().enumerate() {
        let at = format!("{id} cut {}", index.strict_add(1));
        history.take(cut, flashbacks, &at);
    }
}

struct CutHistory {
    state: Continuation,
    saved: BTreeMap<String, String>,
}

impl CutHistory {
    fn take(&mut self, mut cut: Cut, flashbacks: &FlashbackRooms, at: &str) {
        if let Some(name) = &cut.restore {
            self.state = toml::from_str(self.saved.get(name).expect("a saved state")).unwrap();
        }
        let flashback = apply_cut(&mut self.state, &mut cut, flashbacks, at);
        if let Some(name) = cut.save {
            assert_eq!(
                self.saved
                    .insert(name, toml::to_string(&self.state).unwrap()),
                None,
                "{at}: unique save"
            );
        }
        cut.expect.check(&self.state, flashback, at);
    }
}

fn apply_cut(
    state: &mut Continuation,
    cut: &mut Cut,
    flashbacks: &FlashbackRooms,
    at: &str,
) -> Option<RoomStart> {
    if matches!(cut.mode, Some(ModeCut::FlightToCeres)) {
        assert_eq!(cut.load, None, "{at}: a mode cut");
        assert_eq!(cut.blocks, None, "{at}: a mode cut");
        assert_eq!(cut.follow, None, "{at}: a mode cut");
    }
    match cut.load.take() {
        Some(load) => {
            let screens = ScreenRun {
                screens: load.screens,
                below: load.below,
            };
            state.install(load.entry, &screens, cut.placement.as_ref());
        }
        None => assert_eq!(cut.placement, None, "{at}: placement needs a load"),
    }
    if let Some(placement) = &cut.camera {
        state.place_camera(placement.camera());
    }
    match cut.blocks {
        Some(run) => {
            state.blocks_turn(run, cut.touch);
        }
        None => {
            assert_eq!(cut.touch, None, "{at}: touch needs a block turn");
        }
    }
    if let Some(centre) = cut.follow {
        state.follow(centre);
    }
    cut.flashback.map(|start| flashback_load(start, flashbacks))
}
