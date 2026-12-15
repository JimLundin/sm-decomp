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
    fn as_view(&self) -> &ViewRecord {
        match self {
            Self::View(view) => view,
            Self::Door(_) => panic!("a view record"),
        }
    }

    fn as_door(&self) -> &DoorRecord {
        match self {
            Self::Door(door) => door,
            Self::View(_) => panic!("a door record"),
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
            Self::Count(lines) => ViewSplit::HudAbove(ScreenLines(*lines)),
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
    mirrors: Option<[bool; 2]>,
    scroll: Option<[u16; 2]>,
    rotation_sample: RotationSample,
    next_direction: RotationDirection,
    hold: u16,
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

    fn carried(&self) -> impl PartialEq + std::fmt::Debug {
        (
            self.hud_mode,
            self.outside.clone(),
            self.mirrors,
            self.scroll,
        )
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
    flips: [bool; 2],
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
        let flip = match self.flips {
            [false, false] => Flip::None,
            [true, false] => Flip::Across,
            [false, true] => Flip::Down,
            [true, true] => Flip::Both,
        };
        RoomCell {
            kind: self.kind,
            look: Look {
                picture: Picture::new(self.look).expect("a picture"),
                flip,
            },
            mark: match &self.mark {
                MarkRecord::Number(number) => Mark::Number(*number),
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
#[serde(from = "bool")]
enum PlacementPresence {
    Absent,
    Present,
}

impl From<bool> for PlacementPresence {
    fn from(placed: bool) -> Self {
        if placed { Self::Present } else { Self::Absent }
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

fn grid_of(records: &[CellRecord]) -> RoomCells {
    let mut cells = grid(|_| RoomCell {
        kind: CellKind::Air,
        look: Look::unflipped(Picture::new(0).expect("a picture")),
        mark: Mark::Number(0),
    });
    for record in records {
        *cells.get_mut(cell(record.at)).expect("a cell of the shaft") = record.cell();
    }
    cells
}

fn file() -> File {
    let text = vector_file::read("world-shaft-entry").expect("the vector file");
    toml::from_str(&text).expect("a vector file the test knows every key of")
}

fn passage_cut(lines_end: rooms::doors::PassageLineEffects) -> Report {
    Report {
        lines_end,
        ..Report::play()
    }
}

fn view_after(setup: Setup, view: RoomView) -> RoomView {
    match setup {
        Setup::ShaftView => after_door_setup(view, DoorRule::ToCeresElevatorShaft),
        Setup::LinesEnd => {
            after_passage_cut(view, &passage_cut(rooms::doors::PassageLineEffects::End))
        }
        Setup::LinesHeld => after_passage_cut(
            view,
            &passage_cut(rooms::doors::PassageLineEffects::Continue),
        ),
        Setup::StartLinesEnd => split_ended(view),
        Setup::RoomLoaded => affine_off(view),
        Setup::ShaftExit => after_door_setup(view, DoorRule::FromCeresElevatorShaft),
        Setup::SealEntrance | Setup::RunBlockScripts | Setup::OrdinaryVersion => {
            panic!("{setup:?} is not a view step")
        }
    }
}

fn run_view(vector: &Vector) {
    let (before, after) = (vector.before.as_view(), vector.after.as_view());
    assert!(vector.input.door_top.is_none() && vector.input.then.is_none());
    let view = view_after(vector.input.setup, before.view());
    assert_eq!(view, after.view(), "{}", vector.id);
    assert_eq!(before.carried(), after.carried(), "{}", vector.id);
}

fn run_door(vector: &Vector) {
    let (before, after) = (vector.before.as_door(), vector.after.as_door());
    let mut grid = grid_of(&before.cells);
    let mut placement = if before.placement == PlacementPresence::Present {
        DoorPlacement::Pending(cell(before.cells[0].at))
    } else {
        DoorPlacement::Absent
    };
    let mut haze = before.haze;
    let version = match vector.input.setup {
        Setup::SealEntrance => Some(ShaftVersion::Escape),
        Setup::OrdinaryVersion => Some(ShaftVersion::Ordinary),
        Setup::ShaftView
        | Setup::LinesEnd
        | Setup::LinesHeld
        | Setup::StartLinesEnd
        | Setup::RoomLoaded
        | Setup::ShaftExit
        | Setup::RunBlockScripts => None,
    };
    if let Some(version) = version {
        let top = cell(vector.input.door_top.expect("a door top"));
        match start_room_setup(version, top, &mut grid).expect("a door inside the shaft") {
            RoomSetup::Unchanged => {}
            RoomSetup::Sealed(next) => {
                placement = next;
                haze = Some(HazeRecord::Placed);
            }
        }
    } else {
        assert_eq!(vector.input.setup, Setup::RunBlockScripts);
    }
    match vector.input.then {
        None if version.is_some() => {}
        None | Some(Setup::RunBlockScripts) => placement = block_script_turn(placement),
        Some(other) => panic!("{other:?} can't follow a setup"),
    }
    assert_eq!(grid, grid_of(&after.cells), "{} cells", vector.id);
    assert_eq!(
        matches!(placement, DoorPlacement::Pending(_)),
        after.placement == PlacementPresence::Present,
        "{} placement",
        vector.id
    );
    assert_eq!(haze, after.haze, "{} haze", vector.id);
}

#[test]
fn every_vector_passes() {
    let file = file();
    assert!(!file.vector.is_empty());
    for vector in &file.vector {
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
    placement: Option<bool>,
    haze: Option<HazeRecord>,
}

struct ShaftInTheGetaway {
    grid: RoomCells,
}

impl ShaftInTheGetaway {
    fn new() -> Self {
        Self {
            grid: grid(|at| RoomCell {
                kind: Self::kind_in_column(at.x),
                look: Look::unflipped(Picture::new(at.y).expect("a picture")),
                mark: Mark::Number(0),
            }),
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

fn enter_shaft(view: RoomView, grid: &mut RoomCells) -> (RoomView, DoorPlacement) {
    let view = after_door_setup(
        affine_off(split_ended(view)),
        DoorRule::ToCeresElevatorShaft,
    );
    let setup = start_room_setup(ShaftVersion::Escape, CLOSING_PLACEMENT_TOP, grid);
    let Some(RoomSetup::Sealed(placement)) = setup else {
        panic!("the escape version seals the door");
    };
    (view, placement)
}

#[test]
fn every_observation_holds() {
    let file = file();
    let mut shaft = ShaftInTheGetaway::new();
    let mut view = RoomView {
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
    let mut placement = DoorPlacement::Absent;
    let mut haze = HazeRecord::None;
    assert_eq!(file.observation.len(), 5);
    for record in &file.observation {
        match record.id.as_str() {
            "R-entry-setup" => {
                (view, placement) = enter_shaft(view, &mut shaft.grid);
                haze = HazeRecord::Placed;
            }
            "R-placement-retired" => placement = block_script_turn(placement),
            "R-exit-split-ends" => view = split_ended(view),
            "R-exit-built" => {
                view = after_door_setup(affine_off(view), DoorRule::FromCeresElevatorShaft);
            }
            "R-exit-setup" => {}
            other => panic!("unknown observation {other}"),
        }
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
        if let Some(pending) = record.placement {
            assert_eq!(
                matches!(placement, DoorPlacement::Pending(_)),
                pending,
                "{id}"
            );
        }
        if let Some(expected) = record.haze {
            assert_eq!(haze, expected, "{id}");
        }
    }
}
