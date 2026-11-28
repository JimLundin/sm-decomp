//! Runs every vector and observation in the world-shaft-entry vector file through the model.

#[cfg(test)]
mod vectors {
    use std::collections::BTreeMap;
    use std::num::Wrapping;

    use serde::Deserialize;
    use types::Checked;
    use types::ceres_shaft::ShaftView;
    use types::shaft_entry::{
        AffineView, CellKind, CellMark, DoorPlacement, HoldTurns, RoomCell, RoomView,
        RotationDirection, RotationSample, RotationSeed, ScreenLines, ScreenMode, ViewSplit,
    };
    use types::{Cell, Flip, Look, Pair, Picture};
    use world_shaft_entry::catalogue::{BehaviourId, behaviour};
    use world_shaft_entry::door::{
        CLOSING_PLACEMENT_TOP, CellChange, FirstBlockScriptTurn, RoomGrid, RoomSetup, ShaftVersion,
        block_script_turn, start_room_setup,
    };
    use world_shaft_entry::view::ViewStep;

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
        #[expect(
            dead_code,
            reason = "where the vector came from, not something to check"
        )]
        source: String,
        entries: Vec<String>,
        before: toml::Value,
        input: Input,
        after: toml::Value,
    }

    #[derive(Clone, Copy, Deserialize, PartialEq, Eq, Debug)]
    enum Setup {
        ShaftView,
        LeaveRoom,
        BuildRoom,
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

    /// A count of lines, or the word "None" for no split.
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

    /// The view as a vector states it. The HUD's mode, the outside and mirror settings and the
    /// scroll are carried by the setup untouched, so the model never holds them: the test checks
    /// they come out as they went in.
    #[derive(Deserialize, Debug, Clone)]
    #[serde(deny_unknown_fields)]
    struct ViewRecord {
        hud_lines: Lines,
        enabled: bool,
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
                affine: affine(self.enabled),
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

    const fn affine(enabled: bool) -> AffineView {
        if enabled {
            AffineView::Enabled
        } else {
            AffineView::Disabled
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
        mark: u8,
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
                mark: CellMark(self.mark),
            }
        }
    }

    #[derive(Deserialize, Debug, Clone)]
    #[serde(deny_unknown_fields)]
    struct DoorRecord {
        placement: bool,
        haze: Option<HazeRecord>,
        cells: Vec<CellRecord>,
    }

    /// The room grid a vector lists; a cell it doesn't list is never read.
    struct Grid(BTreeMap<[u16; 2], RoomCell>);

    impl RoomGrid for Grid {
        fn cell(&self, at: Cell) -> RoomCell {
            self.0[&[at.x, at.y]]
        }
    }

    impl Grid {
        fn of(cells: &[CellRecord]) -> Self {
            Self(
                cells
                    .iter()
                    .map(|record| (record.at, record.cell()))
                    .collect(),
            )
        }

        fn change(&mut self, changes: &[CellChange]) {
            for change in changes {
                self.0.insert([change.at.x, change.at.y], change.cell);
            }
        }
    }

    fn file() -> File {
        let text = vector_file::read("world-shaft-entry").expect("the vector file");
        toml::from_str(&text).expect("a vector file the test knows every key of")
    }

    fn entry(name: &str) -> BehaviourId {
        BehaviourId::ALL
            .into_iter()
            .find(|id| format!("{id:?}") == name)
            .unwrap_or_else(|| panic!("unknown entry {name}"))
    }

    fn view_step(setup: Setup) -> ViewStep {
        match setup {
            Setup::ShaftView => ViewStep::ShaftEntrySetup,
            Setup::LeaveRoom => ViewStep::LineEffectsReleased,
            Setup::BuildRoom => ViewStep::RoomBuilt,
            Setup::ShaftExit => ViewStep::ShaftExitSetup,
            Setup::SealEntrance | Setup::RunBlockScripts | Setup::OrdinaryVersion => {
                panic!("{setup:?} is not a view step")
            }
        }
    }

    fn run_view(vector: &Vector) {
        let before: ViewRecord = vector.before.clone().try_into().expect("a view record");
        let after: ViewRecord = vector.after.clone().try_into().expect("a view record");
        assert!(vector.input.door_top.is_none() && vector.input.then.is_none());
        let view = view_step(vector.input.setup).apply(before.view());
        assert_eq!(view, after.view(), "{}", vector.id);
        assert_eq!(before.carried(), after.carried(), "{}", vector.id);
    }

    fn run_door(vector: &Vector) {
        let before: DoorRecord = vector.before.clone().try_into().expect("a door record");
        let after: DoorRecord = vector.after.clone().try_into().expect("a door record");
        let mut grid = Grid::of(&before.cells);
        let mut placement = if before.placement {
            // The vector doesn't name a pending placement's anchor; its first cell stands in.
            DoorPlacement::Pending(cell(before.cells[0].at))
        } else {
            DoorPlacement::Absent
        };
        let mut haze = before.haze;
        let first_block_turn = match vector.input.then {
            None => FirstBlockScriptTurn::Later,
            Some(Setup::RunBlockScripts) => FirstBlockScriptTurn::SameTurn,
            Some(other) => panic!("{other:?} can't follow a setup"),
        };
        let version = match vector.input.setup {
            Setup::SealEntrance => Some(ShaftVersion::Escape),
            Setup::OrdinaryVersion => Some(ShaftVersion::Ordinary),
            Setup::ShaftView
            | Setup::LeaveRoom
            | Setup::BuildRoom
            | Setup::ShaftExit
            | Setup::RunBlockScripts => None,
        };
        if let Some(version) = version {
            let top = cell(vector.input.door_top.expect("a door top"));
            match start_room_setup(version, top, &grid, first_block_turn) {
                RoomSetup::Unchanged => {}
                RoomSetup::Sealed {
                    cells,
                    placement: next,
                    haze: _,
                } => {
                    grid.change(&cells);
                    placement = next;
                    haze = Some(HazeRecord::Placed);
                }
            }
        } else {
            assert_eq!(vector.input.setup, Setup::RunBlockScripts);
            placement = block_script_turn(placement);
        }
        assert_eq!(grid.0, Grid::of(&after.cells).0, "{} cells", vector.id);
        assert_eq!(
            matches!(placement, DoorPlacement::Pending(_)),
            after.placement,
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
            for name in &vector.entries {
                entry(name);
            }
            match vector.input.setup {
                Setup::ShaftView | Setup::LeaveRoom | Setup::BuildRoom | Setup::ShaftExit => {
                    run_view(vector);
                }
                Setup::SealEntrance | Setup::RunBlockScripts | Setup::OrdinaryVersion => {
                    run_door(vector);
                }
            }
        }
    }

    /// An oracle record of what the room requests at a cut. The cut's kind and what the display
    /// shows (`ppu_mode`, `published_*`) belong to the display, which no entry here decides.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Observation {
        id: String,
        #[expect(
            dead_code,
            reason = "where the record came from, not something to check"
        )]
        source: String,
        entries: Vec<String>,
        #[expect(dead_code, reason = "the cut's kind is the display's")]
        cut: String,
        room_mode: ScreenMode,
        #[expect(dead_code, reason = "the screen's mode is the display's")]
        ppu_mode: ScreenMode,
        enabled: bool,
        hud_lines: Lines,
        requested_matrix: [i16; 4],
        requested_pivot: [u16; 2],
        #[expect(dead_code, reason = "the transform on screen is the display's")]
        published_matrix: [i16; 4],
        #[expect(dead_code, reason = "the transform on screen is the display's")]
        published_pivot: [u16; 2],
        rotation_sample: RotationSample,
        hold: u16,
        sealed_cells: Option<Vec<[u16; 2]>>,
        placement: Option<bool>,
        haze: Option<HazeRecord>,
    }

    /// The shaft during the escape as the observations meet it: 16 by 48 cells, the door's still a door.
    struct ShaftInTheGetaway {
        grid: Grid,
    }

    impl ShaftInTheGetaway {
        const COLUMNS: u16 = 16;
        const ROWS: u16 = 48;

        fn new() -> Self {
            let mut cells = BTreeMap::new();
            for x in 0..Self::COLUMNS {
                for y in 0..Self::ROWS {
                    let kind = Self::kind_in_column(x);
                    let look = Look::unflipped(Picture::new(y).expect("a picture"));
                    cells.insert(
                        [x, y],
                        RoomCell {
                            kind,
                            look,
                            mark: CellMark(0),
                        },
                    );
                }
            }
            Self { grid: Grid(cells) }
        }

        fn kind_in_column(x: u16) -> CellKind {
            if x == CLOSING_PLACEMENT_TOP.x {
                CellKind::Door
            } else {
                CellKind::Air
            }
        }

        fn solid(&self) -> Vec<[u16; 2]> {
            let mut solid: Vec<_> = self
                .grid
                .0
                .iter()
                .filter(|(_, cell)| cell.kind == CellKind::Solid)
                .map(|(&at, _)| at)
                .collect();
            solid.sort_unstable_by_key(|&[x, y]| (y, x));
            solid
        }
    }

    /// The oracle records follow one run: into the shaft during the escape, its first block-script turn,
    /// then out through the passage step by step.
    #[test]
    fn every_observation_holds() {
        let file = file();
        let mut shaft = ShaftInTheGetaway::new();
        // The hall she comes from: tiled, flat, its own transform.
        let mut view = RoomView {
            mode: ScreenMode::Tiled,
            affine: AffineView::Disabled,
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
            for name in &record.entries {
                entry(name);
            }
            match record.id.as_str() {
                "R-entry-setup" => {
                    for step in [
                        ViewStep::LineEffectsReleased,
                        ViewStep::RoomBuilt,
                        ViewStep::ShaftEntrySetup,
                    ] {
                        view = step.apply(view);
                    }
                    let setup = start_room_setup(
                        ShaftVersion::Escape,
                        CLOSING_PLACEMENT_TOP,
                        &shaft.grid,
                        FirstBlockScriptTurn::Later,
                    );
                    let RoomSetup::Sealed {
                        cells,
                        placement: next,
                        ..
                    } = setup
                    else {
                        panic!("the escape version seals the door");
                    };
                    shaft.grid.change(&cells);
                    placement = next;
                    haze = HazeRecord::Placed;
                }
                "R-placement-retired" => placement = block_script_turn(placement),
                "R-exit-split-ends" => view = ViewStep::LineEffectsReleased.apply(view),
                "R-exit-built" => view = ViewStep::RoomBuilt.apply(view),
                "R-exit-setup" => view = ViewStep::ShaftExitSetup.apply(view),
                other => panic!("unknown observation {other}"),
            }
            let id = &record.id;
            assert_eq!(view.mode, record.room_mode, "{id}");
            assert_eq!(view.affine, affine(record.enabled), "{id}");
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

    #[test]
    fn every_entry_checked_by_vectors_has_one() {
        let file = file();
        let named: Vec<BehaviourId> = file
            .vector
            .iter()
            .flat_map(|vector| &vector.entries)
            .chain(file.observation.iter().flat_map(|record| &record.entries))
            .map(|name| entry(name))
            .collect();
        for id in BehaviourId::ALL {
            let behaviour = behaviour(id);
            assert_eq!(behaviour.id, id);
            if behaviour.checked == Checked::ByVectors {
                assert!(named.contains(&id), "{id:?} has no vector");
            }
        }
    }

    #[test]
    fn the_catalogue_matches_the_spec() {
        let spec = include_str!("../../../../docs/behaviours/world-shaft-entry.md");
        let headings: Vec<&str> = spec
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .collect();
        let ids: Vec<String> = BehaviourId::ALL
            .iter()
            .map(|id| format!("{id:?}"))
            .collect();
        let mut sorted_headings: Vec<String> = headings.iter().map(ToString::to_string).collect();
        sorted_headings.sort();
        let mut sorted_ids = ids;
        sorted_ids.sort();
        assert_eq!(sorted_headings, sorted_ids);
    }
}
