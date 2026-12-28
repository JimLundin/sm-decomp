#![cfg(test)]

use std::num::Wrapping;

use rooms::doors::{DoorRule, Report};
use rooms::shaft_entry::door::{
    CLOSING_PLACEMENT_TOP, RoomSetup, ShaftVersion, block_script_turn, start_room_setup,
};
use rooms::shaft_entry::state::{
    DoorPlacement, HoldTurns, RoomView, RotationDirection, RotationSample, RotationSeed,
    ScreenLines, ScreenMode, ViewSplit,
};
use rooms::shaft_entry::view::{affine_off, after_door_setup, after_passage_cut, split_ended};
use serde::Deserialize;
use tilemap::RoomCells;
use types::ceres_shaft::ShaftView;
use types::room_cell::{CellKind, Mark, RoomCell};
use types::{Cell, Flip, Look, Pair, Picture};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    vector: Vec<Vector>,
    observation: Vec<Observation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Record,
    input: Input,
    after: Record,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Record {
    View(ViewRecord),
    Door(DoorRecord),
}

impl Record {
    const fn as_view(&self) -> Option<&ViewRecord> {
        match self {
            Self::View(view) => Some(view),
            Self::Door(_) => None,
        }
    }

    const fn as_door(&self) -> Option<&DoorRecord> {
        match self {
            Self::Door(door) => Some(door),
            Self::View(_) => None,
        }
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Debug)]
enum Setup {
    ShaftView,
    LinesEnd,
    LinesHeld,
    StartLinesEnd,
    RoomLoaded,
    ShaftExit,
    SealEntrance,
    RunBlockScripts,
    OrdinaryVersion,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    setup: Setup,
    door_top: Option<[u16; 2]>,
    then: Option<Setup>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(untagged)]
enum Lines {
    Count(u16),
    Word(String),
}

impl Lines {
    fn split(&self) -> ViewSplit {
        match self {
            &Self::Count(lines) => ViewSplit::HudAbove(ScreenLines(lines)),
            Self::Word(word) => {
                assert_eq!(word, "None", "unknown split");
                ViewSplit::Unsplit
            }
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
struct ViewRecord {
    hud_lines: Lines,
    enabled: rooms::shaft_entry::state::AffineView,
    room_mode: ScreenMode,
    hud_mode: ScreenMode,
    matrix: [i16; 4],
    pivot: [u16; 2],
    outside: Option<String>,
    mirrors: Option<Flip>,
    scroll: Option<[u16; 2]>,
    rotation_sample: RotationSample,
    next_direction: RotationDirection,
    hold: u16,
}

#[derive(Debug, PartialEq)]
struct CarriedView {
    hud_mode: ScreenMode,
    outside: Option<String>,
    mirrors: Option<Flip>,
    scroll: Option<[u16; 2]>,
}

impl ViewRecord {
    fn view(&self) -> RoomView {
        RoomView {
            mode: self.room_mode,
            affine: self.enabled,
            transform: ShaftView {
                pivot: pivot(self.pivot),
                matrix: self.matrix,
            },
            split: self.hud_lines.split(),
            rotation: RotationSeed {
                sample: self.rotation_sample,
                next: self.next_direction,
                hold: HoldTurns(self.hold),
            },
        }
    }

    fn carried(&self) -> CarriedView {
        CarriedView {
            hud_mode: self.hud_mode,
            outside: self.outside.clone(),
            mirrors: self.mirrors,
            scroll: self.scroll,
        }
    }
}

const fn pivot([x, y]: [u16; 2]) -> Pair<types::Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

const fn cell([x, y]: [u16; 2]) -> Cell {
    Pair { x, y }
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum HazeRecord {
    None,
    Placed,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
struct CellRecord {
    at: [u16; 2],
    kind: CellKind,
    look: u16,
    flip: Flip,
    mark: MarkRecord,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
enum MarkRecord {
    Number(u8),
    Typed(Mark),
}

impl CellRecord {
    fn cell(&self) -> RoomCell {
        RoomCell {
            kind: self.kind,
            look: Look {
                picture: Picture::new(self.look).expect("a picture"),
                flip: self.flip,
            },
            mark: match &self.mark {
                &MarkRecord::Number(number) => Mark::Number(number),
                MarkRecord::Typed(mark) => mark.clone(),
            },
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
struct DoorRecord {
    placement: PlacementPresence,
    haze: Option<HazeRecord>,
    cells: Vec<CellRecord>,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
enum PlacementPresence {
    Absent,
    Pending,
}

impl PlacementPresence {
    const fn of(placement: DoorPlacement) -> Self {
        match placement {
            DoorPlacement::Absent => Self::Absent,
            DoorPlacement::Pending(_) => Self::Pending,
        }
    }
}

const COLUMNS: u8 = 16;
const ROWS: u16 = 48;

fn grid(cell_at: impl Fn(Cell) -> RoomCell) -> RoomCells {
    let cells = (0..ROWS)
        .flat_map(|y| (0..u16::from(COLUMNS)).map(move |x| Pair { x, y }))
        .map(cell_at)
        .collect();
    RoomCells::new(COLUMNS, cells).expect("a shaft's cells")
}

fn air_cell(_at: Cell) -> RoomCell {
    RoomCell {
        kind: CellKind::Air,
        look: Look::unflipped(Picture::new(0).expect("a picture")),
        mark: Mark::Number(0),
    }
}

fn grid_of(records: &[CellRecord]) -> RoomCells {
    let mut cells = grid(air_cell);
    for record in records {
        cells
            .get_mut(cell(record.at))
            .expect("a cell of the shaft")
            .clone_from(&record.cell());
    }
    cells
}

fn file() -> File {
    vector_file::load("world-shaft-entry").expect("the vector file reads")
}

fn passage_cut(lines_end: rooms::doors::PassageLineEffects) -> Report {
    Report {
        lines_end,
        ..Report::play()
    }
}

fn view_after(setup: Setup, view: RoomView) -> Option<RoomView> {
    match setup {
        Setup::ShaftView => Some(after_door_setup(view, DoorRule::ToCeresElevatorShaft)),
        Setup::LinesEnd => Some(after_passage_cut(
            view,
            &passage_cut(rooms::doors::PassageLineEffects::End),
        )),
        Setup::LinesHeld => Some(after_passage_cut(
            view,
            &passage_cut(rooms::doors::PassageLineEffects::Continue),
        )),
        Setup::StartLinesEnd => Some(split_ended(view)),
        Setup::RoomLoaded => Some(affine_off(view)),
        Setup::ShaftExit => Some(after_door_setup(view, DoorRule::FromCeresElevatorShaft)),
        Setup::SealEntrance | Setup::RunBlockScripts | Setup::OrdinaryVersion => None,
    }
}

fn run_view(vector: &Vector) {
    let before = vector.before.as_view().expect("a view record");
    let after = vector.after.as_view().expect("a view record");
    assert_eq!(vector.input.door_top, None);
    assert_eq!(vector.input.then, None);
    let setup = vector.input.setup;
    let view = view_after(setup, before.view());
    assert_ne!(view, None, "{setup:?} is not a view step");
    assert_eq!(view, Some(after.view()), "{}", vector.id);
    assert_eq!(before.carried(), after.carried(), "{}", vector.id);
}

fn carried_placement(before: &DoorRecord) -> DoorPlacement {
    if before.placement == PlacementPresence::Pending {
        DoorPlacement::Pending(cell(
            before
                .cells
                .first()
                .expect("a cell before the shaft opens")
                .at,
        ))
    } else {
        DoorPlacement::Absent
    }
}

const fn version_of(setup: Setup) -> Option<ShaftVersion> {
    match setup {
        Setup::SealEntrance => Some(ShaftVersion::Escape),
        Setup::OrdinaryVersion => Some(ShaftVersion::Ordinary),
        Setup::ShaftView
        | Setup::LinesEnd
        | Setup::LinesHeld
        | Setup::StartLinesEnd
        | Setup::RoomLoaded
        | Setup::ShaftExit
        | Setup::RunBlockScripts => None,
    }
}

fn run_door(vector: &Vector) {
    let before = vector.before.as_door().expect("a door record");
    let after = vector.after.as_door().expect("a door record");
    let mut grid = grid_of(&before.cells);
    let carried_placement = carried_placement(before);
    let version = version_of(vector.input.setup);
    let sealed = match version {
        Some(selected) => {
            let top = cell(vector.input.door_top.expect("a door top"));
            match start_room_setup(selected, top, &mut grid).expect("a door inside the shaft") {
                RoomSetup::Unchanged => None,
                RoomSetup::Sealed(next) => Some(next),
            }
        }
        None => {
            assert_eq!(vector.input.setup, Setup::RunBlockScripts);
            None
        }
    };
    let placement_before_scripts = sealed.unwrap_or(carried_placement);
    let haze = match sealed {
        Some(_) => Some(HazeRecord::Placed),
        None => before.haze,
    };
    let placement = after_scripts(vector.input.then, version, placement_before_scripts);
    assert_eq!(grid, grid_of(&after.cells), "{} cells", vector.id);
    assert_eq!(
        PlacementPresence::of(placement),
        after.placement,
        "{} placement",
        vector.id
    );
    assert_eq!(haze, after.haze, "{} haze", vector.id);
}

fn after_scripts(
    then: Option<Setup>,
    version: Option<ShaftVersion>,
    placement: DoorPlacement,
) -> DoorPlacement {
    let followed = match (then, version) {
        (None, Some(_)) => Some(placement),
        (None, None) | (Some(Setup::RunBlockScripts), _) => Some(block_script_turn(placement)),
        (Some(_), _) => None,
    };
    assert_ne!(followed, None, "{then:?} can't follow a setup");
    followed.expect("a setup that can follow")
}

#[test]
fn every_vector_passes() {
    let file = file();
    let _ = vector_file::for_each_case(&file.vector, run_vector)
        .expect("the vector suite contains cases");
}

fn run_vector(vector: &Vector) {
    match vector.input.setup {
        Setup::ShaftView
        | Setup::LinesEnd
        | Setup::LinesHeld
        | Setup::StartLinesEnd
        | Setup::RoomLoaded
        | Setup::ShaftExit => {
            run_view(vector);
        }
        Setup::SealEntrance | Setup::RunBlockScripts | Setup::OrdinaryVersion => {
            run_door(vector);
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "cut")]
    _cut: String,
    room_mode: Option<ScreenMode>,
    #[serde(rename = "ppu_mode")]
    _ppu_mode: ScreenMode,
    enabled: rooms::shaft_entry::state::AffineView,
    hud_lines: Lines,
    requested_matrix: [i16; 4],
    requested_pivot: [u16; 2],
    #[serde(rename = "published_matrix")]
    _published_matrix: [i16; 4],
    #[serde(rename = "published_pivot")]
    _published_pivot: [u16; 2],
    rotation_sample: RotationSample,
    hold: u16,
    sealed_cells: Option<Vec<[u16; 2]>>,
    placement: Option<PlacementPresence>,
    haze: Option<HazeRecord>,
}

struct GetawayShaft {
    grid: RoomCells,
}

impl GetawayShaft {
    fn cell_at(at: Cell) -> RoomCell {
        RoomCell {
            kind: Self::kind_in_column(at.x),
            look: Look::unflipped(Picture::new(at.y).expect("a picture")),
            mark: Mark::Number(0),
        }
    }

    fn new() -> Self {
        Self {
            grid: grid(Self::cell_at),
        }
    }

    fn kind_in_column(x: u16) -> CellKind {
        if x == CLOSING_PLACEMENT_TOP.x {
            CellKind::Door
        } else {
            CellKind::Air
        }
    }

    fn solid(&self) -> Vec<[u16; 2]> {
        (0..ROWS)
            .flat_map(|y| (0..u16::from(COLUMNS)).map(move |x| [x, y]))
            .filter(|&at| self.grid.get(cell(at)).expect("a cell").kind == CellKind::Solid)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShaftObservation {
    view: RoomView,
    placement: DoorPlacement,
    haze: HazeRecord,
}

fn enter_shaft(view: RoomView, grid: &mut RoomCells) -> ShaftObservation {
    let updated_view = after_door_setup(
        affine_off(split_ended(view)),
        DoorRule::ToCeresElevatorShaft,
    );
    let setup = start_room_setup(ShaftVersion::Escape, CLOSING_PLACEMENT_TOP, grid);
    let sealed = match setup {
        Some(RoomSetup::Sealed(placement)) => Some(placement),
        Some(RoomSetup::Unchanged) | None => None,
    };
    let placement = sealed.expect("the escape version seals the door");
    ShaftObservation {
        view: updated_view,
        placement,
        haze: HazeRecord::Placed,
    }
}

impl ShaftObservation {
    fn observe(self, record: &Observation, shaft: &mut GetawayShaft) -> Self {
        let next = self.advance(&record.id, &mut shaft.grid);
        next.check(record, shaft);
        next
    }

    fn advance(self, id: &str, grid: &mut RoomCells) -> Self {
        let next = match id {
            "R-entry-setup" => Some(enter_shaft(self.view, grid)),
            "R-placement-retired" => Some(Self {
                placement: block_script_turn(self.placement),
                ..self
            }),
            "R-exit-split-ends" => Some(Self {
                view: split_ended(self.view),
                ..self
            }),
            "R-exit-built" => Some(Self {
                view: after_door_setup(affine_off(self.view), DoorRule::FromCeresElevatorShaft),
                ..self
            }),
            "R-exit-setup" => Some(self),
            _ => None,
        };
        assert_ne!(next, None, "unknown observation {id}");
        next.expect("a known observation")
    }

    fn check(self, record: &Observation, shaft: &GetawayShaft) {
        let Self {
            view,
            placement,
            haze,
        } = self;
        let id = &record.id;
        if let Some(mode) = record.room_mode {
            assert_eq!(view.mode, mode, "{id}");
        }
        assert_eq!(view.affine, record.enabled, "{id}");
        assert_eq!(view.split, record.hud_lines.split(), "{id}");
        assert_eq!(view.transform.matrix, record.requested_matrix, "{id}");
        assert_eq!(view.transform.pivot, pivot(record.requested_pivot), "{id}");
        assert_eq!(view.rotation.sample, record.rotation_sample, "{id}");
        assert_eq!(view.rotation.hold, HoldTurns(record.hold), "{id}");
        if let Some(sealed) = &record.sealed_cells {
            assert_eq!(&shaft.solid(), sealed, "{id}");
        }
        if let Some(expected) = record.placement {
            assert_eq!(PlacementPresence::of(placement), expected, "{id}");
        }
        if let Some(expected) = record.haze {
            assert_eq!(haze, expected, "{id}");
        }
    }
}

#[test]
fn every_observation_holds() {
    let file = file();
    let mut shaft = GetawayShaft::new();
    let view = RoomView {
        mode: ScreenMode::Tiled,
        affine: rooms::shaft_entry::state::AffineView::Off,
        transform: ShaftView {
            pivot: pivot([0, 0]),
            matrix: [7, 7, 7, 7],
        },
        split: ViewSplit::HudAbove(ScreenLines(31)),
        rotation: RotationSeed {
            sample: RotationSample::OffCentre,
            next: RotationDirection::Counterclockwise,
            hold: HoldTurns(3),
        },
    };
    let first = ShaftObservation {
        view,
        placement: DoorPlacement::Absent,
        haze: HazeRecord::None,
    };
    assert_eq!(file.observation.len(), 5);
    let _ = file
        .observation
        .iter()
        .fold(first, |carried, record| carried.observe(record, &mut shaft));
}
