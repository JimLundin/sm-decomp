#![cfg(test)]

mod countdown_append;

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cell<P, V> {
    at: P,
    value: V,
}

pub(crate) struct CellTable<P, V> {
    by_position: BTreeMap<P, V>,
}

impl<P, V> CellTable<P, V> {
    pub(crate) const fn ordered(&self) -> &BTreeMap<P, V> {
        &self.by_position
    }
}

impl<P, V> Default for CellTable<P, V> {
    fn default() -> Self {
        Self {
            by_position: BTreeMap::new(),
        }
    }
}

impl<'de, P: Deserialize<'de> + Ord, V: Deserialize<'de>> Deserialize<'de> for CellTable<P, V> {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        Vec::<Cell<P, V>>::deserialize(decoder)?
            .into_iter()
            .try_fold(
                BTreeMap::new(),
                |mut by_position, Cell { at, value }| match by_position.insert(at, value) {
                    None => Some(by_position),
                    Some(_) => None,
                },
            )
            .map(|by_position| Self { by_position })
            .ok_or_else(|| serde::de::Error::custom("duplicate grid position"))
    }
}

mod shape {
    use super::CellTable;

    use std::collections::HashMap;

    use hud::{
        AreaMap, CancelButton, ColourSet, HudEvent, ItemSwitchEligibility, Look, MiniMapPower,
        MiniMapTurn, MiniMapWake, MotherBrainFall, Pair, Place, SelectButton, Selectable,
        Selection, Tile,
    };
    use serde::Deserialize;
    use types::save_files::{Binding, Control};
    use types::supplies::ReserveMode;
    use types::{ControllerButton, Facing, WholeEnergy};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    pub(crate) enum UpperRow {
        Different,
        Equal,
    }

    #[derive(Clone, Copy, Deserialize)]
    pub(crate) enum Switch {
        Unchanged,
        Switched,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct VectorFile {
        pub countdown_append: vector_file::NonEmpty<crate::countdown_append::CountdownVector>,
        pub pictures: PicturesIn,
        pub vector: vector_file::NonEmpty<VectorIn>,
        pub countdown: vector_file::NonEmpty<CountdownIn>,
        pub countdown_figures: FiguresIn,
        pub countdown_layout: vector_file::NonEmpty<LayoutIn>,
        pub startup_observed: vector_file::NonEmpty<StartupObservedIn>,
        pub startup: vector_file::NonEmpty<StartupIn>,
        pub item_controls: vector_file::NonEmpty<ItemControlsIn>,
        pub bound_items: vector_file::NonEmpty<BoundItemsIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct BindingRow {
        pub control: Control,
        pub binding: Binding,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct BoundItemsIn {
        pub id: String,
        pub entries: Vec<String>,
        #[serde(default)]
        pub bindings: Vec<BindingRow>,
        pub held: Vec<ControllerButton>,
        pub pressed: Vec<ControllerButton>,
        pub select: Option<SelectButton>,
        pub cancel: Option<CancelButton>,
        pub refused: Option<Control>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct ItemControlsIn {
        pub id: String,
        pub entries: Vec<String>,
        pub decision: hud::ItemControls,
        pub moved_by: MovedByIn,
        pub facing: Facing,
        pub select: Option<SelectIn>,
        pub cancel: Option<CancelIn>,
        pub stock: HashMap<hud::Ammo, u16>,
        pub before: Selection,
        pub after: Selection,
        pub later_drop: Option<LaterDrop>,
        pub outcome: ItemOutcomeIn,
        pub switched: Switch,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct LaterDrop {
        pub what: DropWhatIn,
        pub end_selection: Selection,
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind", deny_unknown_fields)]
    pub(crate) enum ItemOutcomeIn {
        Skipped,
        Ran {
            eligibility: ItemSwitchEligibility,
            before: Option<ItemName>,
            after: Option<ItemName>,
        },
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct StartupIn {
        pub id: String,
        pub entries: Vec<String>,
        pub rules: Option<RulesIn>,
        pub frame: u8,
        pub energy: [WholeEnergy; 2],
        pub opening_fill: Tile,
        pub opening: CellTable<PlaceIn<32, 4>, Tile>,
        pub preview: CellTable<PlaceIn<5, 3>, Look>,
        pub after: StartupAfterIn,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct StartupAfterIn {
        pub upper_row: UpperRow,
        pub shown: ShownIn,
        pub selection: Selection,
        pub mini_map: MiniMapPower,
        pub explored: Vec<[i32; 2]>,
        pub countdown: CurrentCountdownIn,
        pub replaced: CellTable<PlaceIn<32, 3>, Tile>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct StartupObservedIn {
        pub id: String,
        pub before: u32,
        pub after: u32,
        pub held_through: Option<u32>,
        pub shown: ShownIn,
        pub selection: Selection,
        pub mini_map: MiniMapPower,
        pub explored: Vec<[i32; 2]>,
        pub countdown: CurrentCountdownIn,
        pub preview_colours: [[ColourSet; 5]; 3],
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    pub(crate) enum CurrentCountdownIn {
        Dormant(DormantIn),
        Begun(BegunIn),
    }

    #[derive(Deserialize)]
    pub(crate) enum DormantIn {
        Dormant,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct BegunIn {
        pub time: [u8; 3],
        pub age: u8,
        pub place: [[u8; 2]; 2],
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    pub(crate) enum CountdownPictureIn {
        Unshown(UnshownIn),
        Shown(ShownPictureIn),
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum UnshownIn {
        Absent,
        Kept,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct FiguresIn {
        pub time: u16,
        pub digits: [u16; hud::Digit::COUNT],
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct LayoutIn {
        pub id: String,
        pub entries: Vec<String>,
        pub picture: CountdownPictureIn,
        pub figure_pieces: Option<FiguresIn>,
        pub expected: Option<CountdownExpected>,
        pub colours: Option<u8>,
        pub draw: Option<DrawIn>,
        pub figures: Vec<PlacedFigureIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct DrawIn {
        pub placing: PlacingIn,
        pub count: u16,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum PlacingIn {
        Capped,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct PlacedFigureIn {
        pub figure: hud::Figure,
        pub at: [u16; 2],
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum CountdownStepIn {
        OutOfPlay,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum MovedByIn {
        Player,
        Demo,
        Held,
        Elevator,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct ShownPictureIn {
        pub place: [u16; 2],
        pub time: [u8; 3],
    }

    #[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum SceneIn {
        Unknown,
        #[serde(untagged)]
        Known(hud::CountdownRuns),
    }

    #[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum CountdownExpected {
        Pass,
        Unsupported,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct CountdownIn {
        pub id: String,
        pub entries: Vec<String>,
        pub before: CurrentCountdownIn,
        pub expected: CountdownExpected,
        pub after: CurrentCountdownIn,
        pub energy: Option<WholeEnergy>,
        pub frames: vector_file::NonEmpty<CountdownFrameIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct CountdownFrameIn {
        pub step: Option<CountdownStepIn>,
        pub scene: Option<SceneIn>,
        pub finished: Option<u16>,
        pub start: Option<[u8; 2]>,
        pub moved_by: Option<MovedByIn>,
        pub passage_draws: Option<hud::PassageDraws>,
        pub answer: Option<hud::CountdownExpiry>,
        pub picture: Option<CountdownPictureIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct PicturesIn {
        pub blank: Look,
        pub digits: [Look; hud::Digit::COUNT],
        pub full_tank: Look,
        pub empty_tank: Look,
        pub reserve_sign: [[Look; 2]; 3],
        pub icons: IconsIn,
        pub map_blank: Look,
        pub diagonal: Look,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "PascalCase")]
    pub(crate) struct IconsIn {
        pub missiles: [[Look; 3]; 2],
        pub super_missiles: [[Look; 2]; 2],
        pub power_bombs: [[Look; 2]; 2],
        pub grapple_beam: [[Look; 2]; 2],
        pub x_ray_scope: [[Look; 2]; 2],
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct VectorIn {
        pub id: String,
        pub entries: Vec<String>,
        pub rules: Option<RulesIn>,
        pub step: StepIn,
        pub frame: Option<u8>,
        #[serde(default)]
        pub before: BeforeIn,
        #[serde(default)]
        pub inputs: InputsIn,
        pub after: AfterIn,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum StepIn {
        Frame,
        BossEvent,
        OutOfPlay,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct RulesIn {
        pub one_shot_flash: Option<u8>,
        pub samus_blink: Option<u8>,
        pub boss_screens: Option<BossScreensIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "PascalCase")]
    pub(crate) struct BossScreensIn {
        pub kraid: Option<Vec<[u16; 2]>>,
        pub draygon: Option<Vec<[u16; 2]>>,
        pub crocomire: Option<Vec<[u16; 2]>>,
        pub phantoon: Option<Vec<[u16; 2]>>,
        pub mother_brain: Option<Vec<[u16; 2]>>,
        pub ridley_in_norfair: Option<Vec<[u16; 2]>>,
        pub ridley_in_ceres: Option<Vec<[u16; 2]>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct InitialGrid {
        pub fill: Tile,
        pub cells: CellTable<PlaceIn<32, 3>, Tile>,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct BeforeIn {
        pub hud: Option<InitialGrid>,
        #[serde(default)]
        pub shown: ShownIn,
        pub selection: Option<Selection>,
        pub mini_map: Option<MiniMapPower>,
        #[serde(default)]
        pub explored: Vec<[i32; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct AfterIn {
        #[serde(default)]
        pub changed: CellTable<PlaceIn<32, 3>, Tile>,
        pub shown: Option<ShownAfterIn>,
        pub selection: Option<Selection>,
        pub mini_map: Option<MiniMapPower>,
        pub explored: Option<Vec<[i32; 2]>>,
        #[serde(default)]
        pub events: Vec<HudEvent>,
        pub controls: Option<Selection>,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct ShownIn {
        #[serde(default)]
        pub energy: u16,
        #[serde(default)]
        pub missiles: u16,
        #[serde(default)]
        pub super_missiles: u16,
        #[serde(default)]
        pub power_bombs: u16,
        pub selection: Option<ItemName>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct ShownAfterIn {
        pub energy: Option<u16>,
        pub missiles: Option<u16>,
        pub super_missiles: Option<u16>,
        pub power_bombs: Option<u16>,
        pub selection: Option<ItemName>,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct InputsIn {
        pub energy: Option<[WholeEnergy; 2]>,
        pub reserve: Option<WholeEnergy>,
        pub reserve_mode: Option<ReserveMode>,
        pub missiles: Option<[u16; 2]>,
        pub super_missiles: Option<[u16; 2]>,
        pub power_bombs: Option<[u16; 2]>,
        pub equipped: Option<Vec<Equipment>>,
        pub at_start: Option<AtStartIn>,
        pub select: Option<SelectIn>,
        pub cancel: Option<CancelIn>,
        pub moved_by: Option<MovedByIn>,
        pub facing: Option<Facing>,
        pub muted_by: Option<MuteIn>,
        pub dropped: Option<DroppedIn>,
        pub new_area: Option<NewAreaIn>,
        pub collected: Option<ItemName>,
        pub mini_map: Option<MiniMapIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct AtStartIn {
        pub missiles: Option<[u16; 2]>,
        pub super_missiles: Option<[u16; 2]>,
        pub power_bombs: Option<[u16; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct DroppedIn {
        pub what: DropWhatIn,
        pub when: Option<DropWhenIn>,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum DropWhatIn {
        Selection,
        OneShot,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum DropWhenIn {
        BeforeStatusBar,
        AfterStatusBar,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct NewAreaIn {
        pub explored: Vec<[i32; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct MiniMapIn {
        pub runs: Option<MiniMapTurn>,
        pub turned_on: Option<MiniMapWake>,
        pub mother_brain_falls: Option<MotherBrainFall>,
        pub position: Option<[u16; 2]>,
        pub room: Option<RoomIn>,
        pub map: Option<MapIn>,
        pub boss: Option<BossName>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct RoomIn {
        pub cell: [i32; 2],
        pub blocks: Option<[u16; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct MapIn {
        pub collected: Option<AreaMap>,
        #[serde(default)]
        pub pictures: CellTable<PlaceIn<64, 32>, Look>,
        #[serde(default)]
        pub charted: Vec<[i32; 2]>,
        #[serde(default)]
        pub beyond: CellTable<PlaceIn<2, 32>, Look>,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum ItemName {
        None,
        Missiles,
        SuperMissiles,
        PowerBombs,
        GrappleBeam,
        XRayScope,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum Equipment {
        GrappleBeam,
        XRayScope,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum SelectIn {
        Pressed,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum CancelIn {
        Pressed,
        Held,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum MuteIn {
        None,
        Grapple,
        SpinJump,
        TimeStopped,
        WallJump,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub(crate) enum BossName {
        Kraid,
        Draygon,
        Crocomire,
        Phantoon,
        RidleyInNorfair,
        RidleyInCeres,
    }

    #[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    #[serde(try_from = "Coordinates")]
    pub(crate) struct PlaceIn<const COLUMNS: i32, const ROWS: i32> {
        column: i32,
        row: i32,
    }

    #[derive(Deserialize)]
    struct Coordinates {
        column: i32,
        row: i32,
    }

    impl<const COLUMNS: i32, const ROWS: i32> PlaceIn<COLUMNS, ROWS> {
        const BOUNDED: () = assert!(COLUMNS > 0 && ROWS > 0);

        pub(crate) const fn place(self) -> Place {
            Pair {
                x: self.column,
                y: self.row,
            }
        }
    }

    fn coordinate(value: i32, bound: i32) -> Result<i32, String> {
        if (0..bound).contains(&value) {
            Ok(value)
        } else {
            Err(format!("coordinate {value} outside 0..{bound}"))
        }
    }

    impl<const COLUMNS: i32, const ROWS: i32> TryFrom<Coordinates> for PlaceIn<COLUMNS, ROWS> {
        type Error = String;
        fn try_from(Coordinates { column, row }: Coordinates) -> Result<Self, String> {
            let () = Self::BOUNDED;
            Ok(Self {
                column: coordinate(column, COLUMNS)?,
                row: coordinate(row, ROWS)?,
            })
        }
    }

    impl ItemName {
        pub(crate) const fn item(self) -> Option<Selectable> {
            use hud::Ammo;
            match self {
                Self::None => None,
                Self::Missiles => Some(Selectable::Ammo(Ammo::Missiles)),
                Self::SuperMissiles => Some(Selectable::Ammo(Ammo::SuperMissiles)),
                Self::PowerBombs => Some(Selectable::Ammo(Ammo::PowerBombs)),
                Self::GrappleBeam => Some(Selectable::GrappleBeam),
                Self::XRayScope => Some(Selectable::XRayScope),
            }
        }
    }
}

fn at_frame(frame: u8, problems: Vec<String>) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("at frame {frame}: {problem}"))
        .collect()
}

mod convert {
    use super::CellTable;

    use enum_map::EnumMap;
    use hud::{
        Alternation, Ammo, BegunCountdown, Boss, CancelButton, ColourSet, Controls, Countdown,
        CountdownAge, CountdownExpiry, CountdownInputs, CountdownPicture, CountdownPlace,
        CountdownRuns, Draw, Dropped, FigurePieces, FinishedFrames, FrameCount, FrameInputs,
        FrameOutputs, HudEvent, HudGrid, HudPictures, HudState, Icons, Look, MapCellSet,
        MapPictures, MiniMapInputs, MiniMapPower, MovedBy, NewArea, NewFileHud, OpeningFrame,
        OpeningPreview, Pair, PassageInputs, PicturePlace, Pieces, Place, PlacedFigure,
        PreviewCell, Room, Rules, SamusMap, Screen, SelectButton, Selectable, Selection, Shown,
        StartTime, StockAtStart, Tile, TimeLeft,
    };
    use hud::{
        AreaMap, ItemControlAnswer, ItemControlInputs, ItemControlOutcome, MiniMapTurn,
        MiniMapWake, MotherBrainFall,
    };
    use types::supplies::{Reserve, ReserveMode, Stock, Supplies};
    use types::{Facing, WholeEnergy};

    use super::FixtureEdit;
    use super::shape::{ItemControlsIn, ItemOutcomeIn, Switch, UpperRow};

    use super::shape::{
        AfterIn, AtStartIn, BeforeIn, BegunIn, BossName, BossScreensIn, CancelIn,
        CountdownExpected, CountdownFrameIn, CountdownIn, CountdownPictureIn, CountdownStepIn,
        CurrentCountdownIn, DormantIn, DrawIn, DropWhatIn, DropWhenIn, DroppedIn, Equipment,
        FiguresIn, InputsIn, ItemName, LayoutIn, MapIn, MiniMapIn, MovedByIn, MuteIn, PicturesIn,
        PlaceIn, PlacedFigureIn, PlacingIn, RoomIn, RulesIn, SelectIn, ShownIn, ShownPictureIn,
        StartupIn, StartupObservedIn, StepIn, UnshownIn, VectorFile, VectorIn,
    };

    const HUD_ROWS: i32 = 3;
    const HUD_COLUMNS: i32 = 32;
    const MAP_COLUMNS: i32 = 64;
    const MAP_ROWS: i32 = 32;

    enum Step {
        FrameOfPlay(FrameInputs),
        OutOfPlay(PassageInputs),
        BossEncountered(Boss, Place),
    }

    #[derive(Default)]
    struct StepObservation {
        events: Vec<HudEvent>,
        selection_after_controls: Option<Selection>,
    }

    fn outside_step(state: &mut HudState, inputs: &PassageInputs) -> StepObservation {
        let _ = state.out_of_play(inputs);
        StepObservation::default()
    }

    fn boss_step(
        state: &mut HudState,
        look: hud::HudLook<'_>,
        boss: Boss,
        room: Place,
    ) -> StepObservation {
        state.blank_boss_map(look, boss, room);
        StepObservation::default()
    }

    fn play_frame_step(
        state: &mut HudState,
        content: hud::HudContent<'_>,
        inputs: &FrameInputs,
    ) -> Result<StepObservation, String> {
        let FrameOutputs {
            events,
            selection_after_controls,
            ..
        } = state
            .frame_of_play(content, inputs)
            .map_err(|refused| format!("frame refused: {refused:?}"))?;
        Ok(StepObservation {
            events,
            selection_after_controls: Some(selection_after_controls),
        })
    }

    impl Step {
        fn take(
            &self,
            state: &mut HudState,
            content: hud::HudContent<'_>,
        ) -> Result<StepObservation, String> {
            let look = content.look;
            match self {
                Self::FrameOfPlay(inputs) => play_frame_step(state, content, inputs),
                Self::OutOfPlay(inputs) => Ok(outside_step(state, inputs)),
                &Self::BossEncountered(boss, room) => Ok(boss_step(state, look, boss, room)),
            }
        }
    }

    pub(crate) fn load() -> Result<VectorFile, String> {
        load_text(&vector_file::read("interface-hud")?)
    }

    pub(crate) fn load_changed(edit: &FixtureEdit) -> Result<VectorFile, String> {
        let &FixtureEdit {
            original,
            replacement,
        } = edit;
        let text = vector_file::read("interface-hud")?;
        assert_ne!(text.find(original), None, "the file holds no {original}");
        load_text(&text.replacen(original, replacement, 1))
    }

    fn load_text(text: &str) -> Result<VectorFile, String> {
        toml::from_str(text).map_err(|error| error.to_string())
    }

    pub(crate) fn pictures(pictures: &PicturesIn) -> HudPictures {
        let icons = &pictures.icons;
        HudPictures {
            blank: pictures.blank.picture,
            digits: pictures.digits,
            full_tank: pictures.full_tank,
            empty_tank: pictures.empty_tank,
            reserve_sign: pictures.reserve_sign,
            icons: Icons {
                missiles: icons.missiles,
                super_missiles: icons.super_missiles,
                power_bombs: icons.power_bombs,
                grapple_beam: icons.grapple_beam,
                x_ray_scope: icons.x_ray_scope,
            },
            map_blank: pictures.map_blank,
            diagonal: pictures.diagonal.picture,
        }
    }

    impl VectorIn {
        pub(crate) fn run(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
            match (self.step, self.frame) {
                (StepIn::Frame, None) => self.check_frame_range(pictures),
                (_, frame) => self.run_at(frame.map(FrameCount), pictures),
            }
        }

        fn check_frame_range(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            let first_failing = (0..=u8::MAX).find_map(|frame| self.failing_at(frame, pictures));
            match first_failing {
                None => Ok(Vec::new()),
                Some(problems) => problems,
            }
        }

        fn failing_at(
            &self,
            frame: u8,
            pictures: &HudPictures,
        ) -> Option<Result<Vec<String>, String>> {
            match self.run_at(Some(FrameCount(frame)), pictures) {
                Ok(problems) => Some(problems)
                    .filter(|found| !found.is_empty())
                    .map(|found| Ok(super::at_frame(frame, found))),
                Err(fault) => Some(Err(fault)),
            }
        }

        fn run_at(
            &self,
            frame: Option<FrameCount>,
            pictures: &HudPictures,
        ) -> Result<Vec<String>, String> {
            let before = state(&self.before, pictures)?;
            let rules = rules(self.rules.as_ref());
            let map = samus_map(self.inputs.mini_map.as_ref(), pictures)?;
            let new_area = self
                .inputs
                .new_area
                .as_ref()
                .map(|area| cell_set(&area.explored))
                .transpose()?;
            let step = self.step(frame, new_area.as_ref())?;
            let mut after = before.clone();
            let StepObservation {
                events,
                selection_after_controls,
            } = step.take(
                &mut after,
                hud::HudContent {
                    look: hud::HudLook {
                        rules: &rules,
                        pictures,
                    },
                    map: &map,
                },
            )?;
            let expected = expected_state(&self.after, &before)?;
            let mut problems = differences(&expected, &after, &self.after.events, &events);
            problems.extend(controls_problem(
                selection_after_controls,
                self.after.controls,
                expected.selection,
            )?);
            Ok(problems)
        }

        fn step(
            &self,
            frame: Option<FrameCount>,
            new_area: Option<&MapCellSet>,
        ) -> Result<Step, String> {
            let inputs = &self.inputs;
            match (self.step, frame) {
                (StepIn::Frame, Some(at)) => frame_inputs(at, inputs).map(Step::FrameOfPlay),
                (StepIn::Frame, None) => Err("a Frame step has a frame".to_owned()),
                (StepIn::BossEvent, None) => boss_event(inputs),
                (StepIn::OutOfPlay, None) => out_of_play(inputs, new_area).map(Step::OutOfPlay),
                (_, Some(_)) => Err("only a Frame step has a frame".to_owned()),
            }
        }
    }

    fn controls_problem(
        observed: Option<Selection>,
        recorded: Option<Selection>,
        selection: Selection,
    ) -> Result<Option<String>, String> {
        let expected_controls = match (observed, recorded) {
            (None, Some(_)) => Err("only a Frame step has controls".to_owned()),
            (None, None) => Ok(None),
            (Some(_), None) => Ok(Some(selection)),
            (Some(_), Some(given)) => Ok(Some(given)),
        }?;
        Ok(if observed == expected_controls {
            None
        } else {
            Some(format!(
                "selection after the controls: expected {expected_controls:?}, got \
                 {observed:?}"
            ))
        })
    }

    impl CountdownIn {
        pub(crate) fn run(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            let fixture = countdown_fixture(pictures)?;
            let mut hud = HudState {
                countdown: current_countdown(&self.before)?,
                ..fixture
            };
            let mut problems = play_frames(self, &mut hud, pictures)?;
            let after = current_countdown(&self.after)?;
            problems.extend(countdown_after_problem(after, hud.countdown));
            Ok(problems)
        }
    }

    fn countdown_after_problem(after: Countdown, actual: Countdown) -> Option<String> {
        if actual == after {
            None
        } else {
            Some(format!(
                "countdown after: expected {after:?}, got {actual:?}"
            ))
        }
    }

    fn frame_problem(
        index: usize,
        expected: Option<&StepOutputs>,
        played: Option<&StepOutputs>,
    ) -> Option<String> {
        if played == expected {
            None
        } else {
            Some(format!(
                "frame {index}: expected {expected:?}, got {played:?}"
            ))
        }
    }

    fn require_next_frame(status: CountdownExpected, index: usize) -> Result<(), String> {
        match status {
            CountdownExpected::Unsupported => Err(format!("frame {index} follows a refused frame")),
            CountdownExpected::Pass => Ok(()),
        }
    }

    fn countdown_inputs(case: &CountdownIn) -> Result<FrameInputs, String> {
        assert_ne!(case.entries.len(), 0, "{}: cites no entry", case.id);
        let energy = case.energy.unwrap_or(WholeEnergy::ZERO);
        let capacity = WholeEnergy::new(COUNTDOWN_CAPACITY).ok_or("capacity out of range")?;
        let energy_inputs = InputsIn {
            energy: Some([energy, capacity]),
            facing: Some(Facing::Screen),
            ..InputsIn::default()
        };
        frame_inputs(FrameCount(0), &energy_inputs)
    }

    const fn status_after(played: Option<&StepOutputs>) -> CountdownExpected {
        match played {
            None => CountdownExpected::Unsupported,
            Some(_) => CountdownExpected::Pass,
        }
    }

    fn play_frames(
        case: &CountdownIn,
        hud: &mut HudState,
        pictures: &HudPictures,
    ) -> Result<Vec<String>, String> {
        let map = SamusMap {
            pictures: MapPictures::filled(pictures.map_blank),
            charted: MapCellSet::default(),
        };
        let content = hud::HudContent {
            look: hud::HudLook {
                rules: &Rules::reference(),
                pictures,
            },
            map: &map,
        };
        let common = countdown_inputs(case)?;
        let start = FramesPlayed {
            inputs: common,
            count: 0,
            status: CountdownExpected::Pass,
            problems: Vec::new(),
        };
        let FramesPlayed {
            status, problems, ..
        } = case
            .frames
            .iter()
            .try_fold(start, |done, frame| done.then(frame, hud, content))?;
        Ok(problems
            .into_iter()
            .chain(status_problem(case.expected, status))
            .collect())
    }

    struct FramesPlayed {
        inputs: FrameInputs,
        count: usize,
        status: CountdownExpected,
        problems: Vec<String>,
    }

    impl FramesPlayed {
        fn then(
            self,
            frame: &CountdownFrameIn,
            hud: &mut HudState,
            content: hud::HudContent<'_>,
        ) -> Result<Self, String> {
            let index = self.count;
            require_next_frame(self.status, index)?;
            let played = match frame.step {
                None => play_frame(hud, frame, self.inputs, content)?,
                Some(CountdownStepIn::OutOfPlay) => Some(passage_step(hud, frame)?),
            };
            let status = status_after(played.as_ref());
            let expected = frame_outputs(frame)?;
            let problems = self
                .problems
                .into_iter()
                .chain(frame_problem(index, expected.as_ref(), played.as_ref()))
                .collect();
            Ok(Self {
                inputs: self.inputs,
                count: index.strict_add(1),
                status,
                problems,
            })
        }
    }

    fn status_problem(expected: CountdownExpected, status: CountdownExpected) -> Option<String> {
        if status == expected {
            None
        } else {
            Some(format!("expected {expected:?}, got {status:?}"))
        }
    }

    impl StartupIn {
        pub(crate) fn run(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            let rules = rules(self.rules.as_ref());
            let opening = opening_frame(self.opening_fill, &self.opening)?;
            let preview = opening_preview(&self.preview)?;
            let [now, capacity] = self.energy;
            let NewFileHud { upper_row, state } = HudState::new_file(
                hud::HudLook {
                    rules: &rules,
                    pictures,
                },
                hud::OpeningHud {
                    opening,
                    preview,
                    frame: FrameCount(self.frame),
                },
                now,
                &fresh_supplies(capacity),
            );
            let after = &self.after;
            let expected = HudState {
                grid: with_cells(opening.lower_rows, &after.replaced),
                shown: shown(&after.shown),
                selection: after.selection,
                explored: cell_set(&after.explored)?,
                mini_map: after.mini_map,
                countdown: current_countdown(&after.countdown)?,
            };
            let mut problems = differences(&expected, &state, &[], &[]);
            problems.extend(upper_row_problem(
                &upper_row,
                &opening.upper_row,
                after.upper_row,
            ));
            Ok(problems)
        }
    }

    fn upper_row_problem(observed: &[Tile], expected: &[Tile], wanted: UpperRow) -> Option<String> {
        let row = if observed == expected {
            UpperRow::Equal
        } else {
            UpperRow::Different
        };
        if row == wanted {
            None
        } else {
            Some(format!(
                "upper row: expected {wanted:?}, got {row:?} ({observed:?})"
            ))
        }
    }

    pub(crate) struct StartupStates {
        pub setup: HudState,
        pub played: HudState,
    }

    pub(crate) fn startup_states(
        case: &StartupIn,
        pictures: &HudPictures,
    ) -> Result<StartupStates, String> {
        assert_ne!(case.entries.len(), 0, "{}: cites no entry", case.id);
        let opening = opening_frame(case.opening_fill, &case.opening)?;
        let preview = opening_preview(&case.preview)?;
        let [now, capacity] = case.energy;
        let rules = rules(case.rules.as_ref());
        let setup = HudState::new_file(
            hud::HudLook {
                rules: &rules,
                pictures,
            },
            hud::OpeningHud {
                opening,
                preview,
                frame: FrameCount(case.frame),
            },
            now,
            &fresh_supplies(capacity),
        )
        .state;
        let played = first_quiet_frame(case, &setup, &rules, pictures)?;
        Ok(StartupStates { setup, played })
    }

    fn first_quiet_frame(
        case: &StartupIn,
        setup: &HudState,
        rules: &Rules,
        pictures: &HudPictures,
    ) -> Result<HudState, String> {
        let map = SamusMap {
            pictures: MapPictures::filled(pictures.map_blank),
            charted: MapCellSet::default(),
        };
        let quiet = InputsIn {
            energy: Some(case.energy),
            ..InputsIn::default()
        };
        let mut played = setup.clone();
        let _ = played
            .frame_of_play(
                hud::HudContent {
                    look: hud::HudLook { rules, pictures },
                    map: &map,
                },
                &frame_inputs(FrameCount(0), &quiet)?,
            )
            .map_err(|refused| format!("frame refused: {refused:?}"))?;
        Ok(played)
    }

    fn filled_opening(tile: Tile) -> OpeningFrame {
        OpeningFrame {
            upper_row: std::array::repeat(tile),
            lower_rows: HudGrid::filled(tile),
        }
    }

    fn opening_frame(
        fill: Tile,
        cells: &CellTable<PlaceIn<32, 4>, Tile>,
    ) -> Result<OpeningFrame, String> {
        let mut opening = filled_opening(fill);
        for (place, &tile) in cells.ordered() {
            let Pair { x, y } = place.place();
            let column = usize::try_from(x).map_err(|_| format!("no column {x}"))?;
            match y {
                0 => opening
                    .upper_row
                    .get_mut(column)
                    .expect("the upper row holds the column")
                    .clone_from(&tile),
                row => opening.lower_rows.set(
                    Pair {
                        x,
                        y: row.saturating_sub(1),
                    },
                    tile,
                ),
            }
        }
        Ok(opening)
    }

    fn opening_preview(cells: &CellTable<PlaceIn<5, 3>, Look>) -> Result<OpeningPreview, String> {
        let mut preview: OpeningPreview =
            std::array::repeat(std::array::repeat(PreviewCell::Empty));
        for (place, &picture) in cells.ordered() {
            let Pair { x, y } = place.place();
            let index = |n: i32| usize::try_from(n).map_err(|_| format!("no preview cell {n}"));
            let row = index(y)?;
            let column = index(x)?;
            preview
                .get_mut(row)
                .and_then(|preview_row| preview_row.get_mut(column))
                .expect("the preview holds the cell")
                .clone_from(&PreviewCell::Shows(picture));
        }
        Ok(preview)
    }

    impl StartupObservedIn {
        fn recorded(&self, &grid: &HudGrid) -> Result<HudState, String> {
            Ok(HudState {
                grid,
                shown: shown(&self.shown),
                selection: self.selection,
                explored: cell_set(&self.explored)?,
                mini_map: self.mini_map,
                countdown: current_countdown(&self.countdown)?,
            })
        }

        fn window_colours(grid: &HudGrid) -> [[Option<ColourSet>; 5]; 3] {
            std::array::from_fn(|row| window_row(grid, row))
        }
    }

    fn window_row(grid: &HudGrid, row: usize) -> [Option<ColourSet>; 5] {
        std::array::from_fn(|column| {
            let x = i32::try_from(column).expect("a window column");
            let y = i32::try_from(row).expect("a window row");
            grid.get(Pair {
                x: x.saturating_add(WINDOW_LEFT),
                y,
            })
            .map(|tile| tile.colours)
        })
    }

    const WINDOW_LEFT: i32 = 26;
    const EXPLORED_COLOURS: u8 = 2;
    const CHARTED_COLOURS: u8 = 3;
    const BLINK_COLOURS: u8 = 7;

    fn is_misordered(record: &StartupObservedIn) -> bool {
        record.before >= record.after
            || matches!(record.held_through, Some(held) if held < record.after)
    }

    fn check_order(observed: &vector_file::NonEmpty<StartupObservedIn>) -> Result<(), String> {
        match observed.iter().find(|record| is_misordered(record)) {
            Some(record) => Err(format!("{}: its cuts are out of order", record.id)),
            None => Ok(()),
        }
    }

    pub(crate) fn check_startup_observed(
        observed: &vector_file::NonEmpty<StartupObservedIn>,
        pictures: &HudPictures,
    ) -> Result<Vec<String>, String> {
        let setup = observed
            .iter()
            .find(|record| record.held_through.is_some())
            .ok_or("no record of the setup")?;
        check_order(observed)?;
        let model = setup_from_record(setup, pictures)?;
        let recorded = setup.recorded(&model.grid)?;
        let setup_differences = if model == recorded {
            Vec::new()
        } else {
            differences(&recorded, &model, &[], &[])
                .into_iter()
                .map(|problem| format!("{}: {problem}", setup.id))
                .collect()
        };
        let colours = colours_problem(setup, &model.grid);
        let plays = observed
            .iter()
            .filter(|record| record.held_through.is_none())
            .map(|play| play_problems(setup, play, &model.grid))
            .collect::<Result<Vec<Vec<String>>, String>>()?;
        Ok(setup_differences
            .into_iter()
            .chain(colours)
            .chain(plays.into_iter().flatten())
            .collect())
    }

    fn play_problems(
        setup: &StartupObservedIn,
        play: &StartupObservedIn,
        grid: &HudGrid,
    ) -> Result<Vec<String>, String> {
        let held = held_problem(setup, play);
        let carried = carried_problem(setup, play, grid)?;
        Ok(held.into_iter().chain(carried).collect())
    }

    fn held_problem(setup: &StartupObservedIn, play: &StartupObservedIn) -> Option<String> {
        if setup.held_through == Some(play.before) {
            None
        } else {
            Some(format!(
                "{}: doesn't begin where the setup is held to",
                play.id
            ))
        }
    }

    fn colours_problem(setup: &StartupObservedIn, grid: &HudGrid) -> Option<String> {
        let colours = StartupObservedIn::window_colours(grid);
        let expected = setup.preview_colours.map(|row| row.map(Some));
        if colours == expected {
            None
        } else {
            Some(format!(
                "{}: window colours: expected {expected:?}, got {colours:?}",
                setup.id
            ))
        }
    }

    fn carried_problem(
        setup: &StartupObservedIn,
        play: &StartupObservedIn,
        grid: &HudGrid,
    ) -> Result<Option<String>, String> {
        let recorded = setup.recorded(grid)?;
        let carried = HudState {
            explored: cell_set(&play.explored)?,
            ..recorded
        };
        let played = play.recorded(grid)?;
        Ok(if played == carried {
            None
        } else {
            Some(format!(
                "{}: the setup's State isn't carried into play",
                play.id
            ))
        })
    }

    const fn preview_cell(colour: ColourSet, pictures: &HudPictures) -> PreviewCell {
        if colour.number() == EXPLORED_COLOURS {
            PreviewCell::Shows(pictures.map_blank)
        } else {
            PreviewCell::Empty
        }
    }

    fn setup_from_record(
        setup: &StartupObservedIn,
        pictures: &HudPictures,
    ) -> Result<HudState, String> {
        let rules = Rules::reference();
        let frame = setup.preview_colours.iter().flatten().try_fold(
            FrameCount(rules.samus_blink.frames_each_way),
            |frame, colour| match colour.number() {
                EXPLORED_COLOURS | CHARTED_COLOURS => Ok(frame),
                BLINK_COLOURS => Ok(FrameCount(0)),
                other => Err(format!("{}: no window colours {other}", setup.id)),
            },
        )?;
        let preview = setup
            .preview_colours
            .map(|row| row.map(|colour| preview_cell(colour, pictures)));
        let blank = pictures.blank_cell();
        let opening = filled_opening(blank);
        let energy = WholeEnergy::new(setup.shown.energy)
            .ok_or_else(|| format!("{}: energy out of range", setup.id))?;
        let hud = HudState::new_file(
            hud::HudLook {
                rules: &rules,
                pictures,
            },
            hud::OpeningHud {
                opening,
                preview,
                frame,
            },
            energy,
            &fresh_supplies(energy),
        );
        Ok(hud.state)
    }

    #[derive(Debug, PartialEq, Eq)]
    struct StepOutputs {
        expiry: Option<CountdownExpiry>,
        picture: CountdownPicture,
    }

    fn play_frame(
        hud: &mut HudState,
        frame: &CountdownFrameIn,
        common: FrameInputs,
        content: hud::HudContent<'_>,
    ) -> Result<Option<StepOutputs>, String> {
        let None = frame.passage_draws else {
            return Err("only a step outside play has passage_draws".to_owned());
        };
        let scene = frame.scene.ok_or("a frame of play has a scene")?;
        let moved_by = moved_by(frame.moved_by);
        let super::shape::SceneIn::Known(runs) = scene else {
            return Ok(None);
        };
        let inputs = FrameInputs {
            moved_by,
            countdown: CountdownInputs {
                runs,
                start: frame.start.map(start_time).transpose()?,
                finished: FinishedFrames(frame.finished.unwrap_or(0)),
            },
            ..common
        };
        let before = hud.clone();
        let result = hud.frame_of_play(content, &inputs);
        if result.is_err() && hud != &before {
            Err("a refused frame changed the State".to_owned())
        } else {
            Ok(result.ok().map(|outputs| StepOutputs {
                expiry: Some(outputs.countdown.expiry),
                picture: outputs.countdown.picture,
            }))
        }
    }

    fn start_time([minutes, seconds]: [u8; 2]) -> Result<StartTime, String> {
        StartTime::new(minutes, seconds).ok_or_else(|| format!("no start at {minutes}:{seconds}"))
    }

    fn passage_step(hud: &mut HudState, frame: &CountdownFrameIn) -> Result<StepOutputs, String> {
        let &CountdownFrameIn {
            step: Some(CountdownStepIn::OutOfPlay),
            scene: None,
            finished: None,
            start: None,
            moved_by: None,
            passage_draws: Some(draws),
            answer: None,
            picture: _,
        } = frame
        else {
            return Err(
                "a step outside play needs passage_draws and has no scene, finished, start, moved_by or answer".to_owned(),
            );
        };
        let before = hud.clone();
        let picture = hud.out_of_play(&PassageInputs {
            mini_map_wake: hud::MiniMapWake::Unchanged,
            new_area: NewArea::SameArea,
            dropped: Dropped::Nothing,
            doors_draw: draws,
        });
        if hud == &before {
            Ok(StepOutputs {
                expiry: None,
                picture,
            })
        } else {
            Err("a step outside play changed the State".to_owned())
        }
    }

    const fn moved_by(given: Option<MovedByIn>) -> MovedBy {
        match given {
            None | Some(MovedByIn::Player) => MovedBy::Player,
            Some(MovedByIn::Demo) => MovedBy::Demo,
            Some(MovedByIn::Held) => MovedBy::SomeoneElse,
            Some(MovedByIn::Elevator) => MovedBy::Elevator,
        }
    }

    fn frame_outputs(frame: &CountdownFrameIn) -> Result<Option<StepOutputs>, String> {
        match (frame.step, frame.answer, frame.picture.as_ref()) {
            (None, None, None) => Ok(None),
            (None, Some(expiry), Some(picture)) => Ok(Some(StepOutputs {
                expiry: Some(expiry),
                picture: countdown_picture(picture)?,
            })),
            (Some(CountdownStepIn::OutOfPlay), None, Some(picture)) => Ok(Some(StepOutputs {
                expiry: None,
                picture: countdown_picture(picture)?,
            })),
            (None, Some(_), None) | (None, None, Some(_)) => {
                Err("a frame gives both its answer and its picture, or neither".to_owned())
            }
            (Some(CountdownStepIn::OutOfPlay), _, _) => {
                Err("a step outside play gives its picture alone".to_owned())
            }
        }
    }

    fn countdown_picture(given: &CountdownPictureIn) -> Result<CountdownPicture, String> {
        picture_if_placed(given)?.ok_or_else(|| "a picture outside the countdown's places".into())
    }

    fn picture_if_placed(given: &CountdownPictureIn) -> Result<Option<CountdownPicture>, String> {
        match given {
            CountdownPictureIn::Unshown(UnshownIn::Absent) => Ok(Some(CountdownPicture::Absent)),
            CountdownPictureIn::Unshown(UnshownIn::Kept) => Ok(Some(CountdownPicture::Kept)),
            &CountdownPictureIn::Shown(ShownPictureIn {
                place: [x, y],
                time,
            }) => {
                let remaining = time_left(time)?;
                Ok(
                    PicturePlace::new(Pair { x, y }).map(|place| CountdownPicture::Shown {
                        place,
                        time: remaining,
                    }),
                )
            }
        }
    }

    pub(crate) fn figure_pieces(given: &FiguresIn) -> FigurePieces {
        FigurePieces {
            time: Pieces(given.time),
            digits: EnumMap::from_array(given.digits.map(Pieces)),
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Layout {
        figures: Vec<PlacedFigure>,
        colours: u8,
        draw: Draw,
    }

    const REFUSED_PICTURE: &str = "the picture was refused";

    fn check_layout(
        picture: Option<CountdownPicture>,
        status: CountdownExpected,
        expected: Option<&Layout>,
        pieces: &FigurePieces,
    ) -> Result<Vec<String>, String> {
        let Some(actual_picture) = picture else {
            return match (status, expected) {
                (_, Some(_)) => Err("a refused picture has no figures".into()),
                (CountdownExpected::Unsupported, None) => Ok(Vec::new()),
                (CountdownExpected::Pass, None) => Ok(Vec::from([REFUSED_PICTURE.into()])),
            };
        };
        let mut problems = match status {
            CountdownExpected::Unsupported => Vec::from(["expected the picture refused".into()]),
            CountdownExpected::Pass => Vec::new(),
        };
        let laid = actual_picture.layout(pieces).map(|laid| Layout {
            figures: laid.figures.to_vec(),
            colours: crate::countdown_append::REFERENCE_SETS
                .sprite(laid.colours)
                .expect("countdown colours have a sprite set")
                .get(),
            draw: laid.draw,
        });
        if laid.as_ref() != expected {
            problems.push(format!("expected {expected:?}, got {laid:?}"));
        }
        Ok(problems)
    }

    impl LayoutIn {
        pub(crate) fn run(&self, file_pieces: &FigurePieces) -> Result<Vec<String>, String> {
            assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
            let pieces = match (&self.figure_pieces, file_pieces) {
                (Some(given), _) => figure_pieces(given),
                (None, &recorded_pieces) => recorded_pieces,
            };
            let expected = self.expected_layout()?;
            let status = self.expected.unwrap_or(CountdownExpected::Pass);
            check_layout(
                picture_if_placed(&self.picture)?,
                status,
                expected.as_ref(),
                &pieces,
            )
        }

        fn expected_layout(&self) -> Result<Option<Layout>, String> {
            match (self.figures.as_slice(), self.colours, self.draw.as_ref()) {
                ([], None, None) => Ok(None),
                (
                    [_, ..],
                    Some(colours),
                    Some(&DrawIn {
                        placing: PlacingIn::Capped,
                        count,
                    }),
                ) => Ok(Some(Layout {
                    figures: self.figures.iter().map(placed_figure).collect(),
                    colours,
                    draw: Draw::Capped(Pieces(count)),
                })),
                _ => Err("a layout gives its figures, colours and draw, or none".into()),
            }
        }
    }

    const fn placed_figure(given: &PlacedFigureIn) -> PlacedFigure {
        let [x, y] = given.at;
        PlacedFigure {
            figure: given.figure,
            at: Pair { x, y },
        }
    }

    fn current_countdown(given: &CurrentCountdownIn) -> Result<Countdown, String> {
        match given {
            CurrentCountdownIn::Dormant(DormantIn::Dormant) => Ok(Countdown::Dormant),
            CurrentCountdownIn::Begun(begun) => begun_countdown(begun),
        }
    }

    fn begun_countdown(&BegunIn { time, age, place }: &BegunIn) -> Result<Countdown, String> {
        let [x, y] = place.map(u16::from_be_bytes);
        Ok(Countdown::Begun(BegunCountdown {
            time_left: time_left(time)?,
            age: CountdownAge::new(age).ok_or_else(|| format!("no countdown age {age}"))?,
            place: CountdownPlace::new(Pair { x, y })
                .ok_or_else(|| format!("no countdown place {place:?}"))?,
        }))
    }

    fn time_left([minutes, seconds, hundredths]: [u8; 3]) -> Result<TimeLeft, String> {
        TimeLeft::new(minutes, seconds, hundredths)
            .ok_or_else(|| format!("no time left {minutes}'{seconds}\"{hundredths}"))
    }

    const COUNTDOWN_CAPACITY: u16 = 1499;

    fn countdown_fixture(pictures: &HudPictures) -> Result<HudState, String> {
        let mut hud = state(&BeforeIn::default(), pictures)?;
        for at in hud_cells() {
            let number = u16::try_from(at.y.wrapping_mul(HUD_COLUMNS).wrapping_add(at.x))
                .expect("invented cell");
            hud.grid.set(
                at,
                hud::Tile::new(
                    Look {
                        picture: hud::Picture::new(number).expect("invented picture"),
                        flip: hud::Flip::Both,
                    },
                    hud::ColourSet::new(u8::try_from(number % 8).expect("palette"))
                        .expect("invented colours"),
                ),
            );
        }
        hud.explored.extend([
            Pair { x: 31, y: 30 },
            Pair { x: 32, y: 31 },
            Pair { x: 63, y: 31 },
        ]);
        Ok(HudState {
            shown: hud::Shown {
                energy: 299,
                ammo: EnumMap::from_array([5, 99, 7]),
                highlighted: Some(Selectable::XRayScope),
            },
            selection: Selection::OneShot(Selectable::GrappleBeam),
            mini_map: MiniMapPower::Off,
            ..hud
        })
    }

    fn rules(given: Option<&RulesIn>) -> Rules {
        let reference = Rules::reference();
        let Some(provided) = given else {
            return reference;
        };
        let boss_screens = match &provided.boss_screens {
            Some(authored) => authored.apply_to(reference.boss_screens),
            None => reference.boss_screens,
        };
        Rules {
            one_shot_flash: match provided.one_shot_flash {
                Some(frames_each_way) => Alternation { frames_each_way },
                None => reference.one_shot_flash,
            },
            samus_blink: match provided.samus_blink {
                Some(frames_each_way) => Alternation { frames_each_way },
                None => reference.samus_blink,
            },
            boss_screens,
        }
    }

    impl BossScreensIn {
        fn apply_to(&self, inherited: EnumMap<Boss, Vec<Screen>>) -> EnumMap<Boss, Vec<Screen>> {
            inherited.map(|boss, screens| match self.positions(boss) {
                Some(authored) => authored,
                None => screens,
            })
        }

        fn positions(&self, boss: Boss) -> Option<Vec<Screen>> {
            let given = match boss {
                Boss::Kraid => &self.kraid,
                Boss::Draygon => &self.draygon,
                Boss::Crocomire => &self.crocomire,
                Boss::Phantoon => &self.phantoon,
                Boss::MotherBrain => &self.mother_brain,
                Boss::RidleyInNorfair => &self.ridley_in_norfair,
                Boss::RidleyInCeres => &self.ridley_in_ceres,
            };
            given
                .as_ref()
                .map(|positions| positions.iter().map(|&[x, y]| Screen { x, y }).collect())
        }
    }

    fn check_event_inputs(inputs: &InputsIn, refusal: &str) -> Result<(), String> {
        if matches!(
            inputs,
            InputsIn {
                energy: None,
                reserve: None,
                reserve_mode: None,
                missiles: None,
                super_missiles: None,
                power_bombs: None,
                equipped: None,
                at_start: None,
                select: None,
                cancel: None,
                moved_by: None,
                facing: None,
                muted_by: None,
                collected: None,
                dropped: _,
                new_area: _,
                mini_map: _,
            }
        ) {
            Ok(())
        } else {
            Err(refusal.to_owned())
        }
    }

    fn boss_event(inputs: &InputsIn) -> Result<Step, String> {
        let refusal = "a BossEvent's only inputs are mini_map's room cell and boss";
        check_event_inputs(inputs, refusal)?;
        let &InputsIn {
            dropped: None,
            new_area: None,
            mini_map:
                Some(MiniMapIn {
                    runs: None,
                    turned_on: None,
                    mother_brain_falls: None,
                    position: None,
                    room: Some(RoomIn { cell, blocks: None }),
                    map: None,
                    boss: Some(boss),
                }),
            ..
        } = inputs
        else {
            return Err(refusal.to_owned());
        };
        let boss_state = match boss {
            BossName::Kraid => Boss::Kraid,
            BossName::Draygon => Boss::Draygon,
            BossName::Crocomire => Boss::Crocomire,
            BossName::Phantoon => Boss::Phantoon,
            BossName::RidleyInNorfair => Boss::RidleyInNorfair,
            BossName::RidleyInCeres => Boss::RidleyInCeres,
        };
        Ok(Step::BossEncountered(boss_state, point(cell)))
    }

    fn out_of_play(
        inputs: &InputsIn,
        new_area: Option<&MapCellSet>,
    ) -> Result<PassageInputs, String> {
        let refusal = "an OutOfPlay step's only inputs are mini_map's turned_on, new_area and dropped \
             without its when";
        check_event_inputs(inputs, refusal)?;
        let InputsIn {
            dropped, mini_map, ..
        } = inputs;
        let minimap_wake = match mini_map {
            None => Ok(MiniMapWake::Unchanged),
            Some(MiniMapIn {
                runs: None,
                turned_on,
                mother_brain_falls: None,
                position: None,
                room: None,
                map: None,
                boss: None,
            }) => Ok(turned_on.unwrap_or(MiniMapWake::Unchanged)),
            Some(_) => Err(refusal.to_owned()),
        }?;
        let dropped_state = match dropped {
            None => Ok(Dropped::Nothing),
            &Some(DroppedIn { what, when: None }) => Ok(drop_of(what)),
            Some(DroppedIn { when: Some(_), .. }) => Err(refusal.to_owned()),
        }?;
        Ok(PassageInputs {
            mini_map_wake: minimap_wake,
            new_area: new_area_of(new_area),
            dropped: dropped_state,
            doors_draw: hud::PassageDraws::Nothing,
        })
    }

    fn new_area_of(explored: Option<&MapCellSet>) -> NewArea {
        let Some(&visited) = explored else {
            return NewArea::SameArea;
        };
        NewArea::Entered(Box::new(visited))
    }

    const fn drop_of(what: DropWhatIn) -> Dropped {
        match what {
            DropWhatIn::Selection => Dropped::Selection,
            DropWhatIn::OneShot => Dropped::OneShotItem,
        }
    }

    struct FrameDrops {
        before_status_bar: Dropped,
        after_status_bar: Dropped,
    }

    fn frame_drops(dropped: Option<&DroppedIn>) -> FrameDrops {
        match dropped {
            None => FrameDrops {
                before_status_bar: Dropped::Nothing,
                after_status_bar: Dropped::Nothing,
            },
            Some(&DroppedIn {
                what,
                when: None | Some(DropWhenIn::BeforeStatusBar),
            }) => FrameDrops {
                before_status_bar: drop_of(what),
                after_status_bar: Dropped::Nothing,
            },
            Some(&DroppedIn {
                what,
                when: Some(DropWhenIn::AfterStatusBar),
            }) => FrameDrops {
                before_status_bar: Dropped::Nothing,
                after_status_bar: drop_of(what),
            },
        }
    }

    fn fresh_supplies(capacity: WholeEnergy) -> Supplies {
        Supplies {
            energy_capacity: capacity,
            reserve: Reserve {
                energy: WholeEnergy::ZERO,
                capacity: WholeEnergy::ZERO,
                mode: ReserveMode::NoTank,
            },
            ammunition: EnumMap::default(),
        }
    }

    fn frame_inputs(frame: FrameCount, inputs: &InputsIn) -> Result<FrameInputs, String> {
        let None = inputs.new_area else {
            return Err("only an OutOfPlay step has a new_area".to_owned());
        };
        let [now, capacity] = inputs.energy.ok_or("a Frame step has an energy")?;
        let supplies = frame_supplies(inputs, capacity);
        let MapFrameInputs {
            mini_map,
            mother_brain_falls,
        } = mini_map_inputs(inputs.mini_map.as_ref())?;
        let drops = frame_drops(inputs.dropped.as_ref());
        Ok(FrameInputs {
            frame,
            stock_at_start: stock_at_start(inputs, &supplies.ammunition),
            moved_by: moved_by(inputs.moved_by),
            controls: controls(inputs),
            mini_map,
            mother_brain_falls,
            energy: now,
            supplies,
            collected: inputs.collected.unwrap_or(ItemName::None).item(),
            click_context: click_context(inputs.muted_by.unwrap_or(MuteIn::None)),
            dropped_before_bar: drops.before_status_bar,
            dropped_after_bar: drops.after_status_bar,
            countdown: CountdownInputs {
                runs: CountdownRuns::MaintainCountdown,
                start: None,
                finished: FinishedFrames(0),
            },
        })
    }

    fn stock(stock: Option<[u16; 2]>) -> Stock {
        let [count, limit] = stock.unwrap_or_default();
        Stock {
            count,
            capacity: limit,
        }
    }

    fn frame_supplies(inputs: &InputsIn, capacity: WholeEnergy) -> Supplies {
        let reserve = inputs.reserve.unwrap_or(WholeEnergy::ZERO);
        Supplies {
            energy_capacity: capacity,
            reserve: Reserve {
                energy: reserve,
                capacity: reserve,
                mode: inputs.reserve_mode.unwrap_or(ReserveMode::NoTank),
            },
            ammunition: EnumMap::from_array([
                stock(inputs.missiles),
                stock(inputs.super_missiles),
                stock(inputs.power_bombs),
            ]),
        }
    }

    const fn click_context(muted_by: MuteIn) -> hud::ClickContext {
        match muted_by {
            MuteIn::None => hud::ClickContext::Unrestricted,
            MuteIn::Grapple => hud::ClickContext::Grapple,
            MuteIn::SpinJump => hud::ClickContext::Action(player::pose::Action::Spinning),
            MuteIn::TimeStopped => hud::ClickContext::TimeStopped,
            MuteIn::WallJump => hud::ClickContext::Action(player::pose::Action::WallJumping),
        }
    }

    fn stock_at_start(inputs: &InputsIn, at_end: &EnumMap<Ammo, Stock>) -> StockAtStart {
        let unchanged = AtStartIn {
            missiles: None,
            super_missiles: None,
            power_bombs: None,
        };
        let given = inputs.at_start.as_ref().unwrap_or(&unchanged);
        let count = |ammo: Ammo, at_start: Option<[u16; 2]>| match at_start {
            Some([count, _capacity]) => count,
            None => at_end[ammo].count,
        };
        let mut equipped = types::Set::default();
        for equipment in inputs.equipped.iter().flatten() {
            match equipment {
                Equipment::GrappleBeam => equipped.insert(types::Item::GrappleBeam),
                Equipment::XRayScope => equipped.insert(types::Item::XRayScope),
            }
        }
        StockAtStart {
            counts: EnumMap::from_array([
                count(Ammo::Missiles, given.missiles),
                count(Ammo::SuperMissiles, given.super_missiles),
                count(Ammo::PowerBombs, given.power_bombs),
            ]),
            equipped,
        }
    }

    fn controls(inputs: &InputsIn) -> Controls {
        let facing = inputs.facing.unwrap_or(Facing::Right);
        buttons_at_entry(inputs.select, inputs.cancel, facing)
    }

    const fn buttons_at_entry(
        select: Option<SelectIn>,
        cancel: Option<CancelIn>,
        facing: Facing,
    ) -> Controls {
        Controls {
            select: match select {
                None => SelectButton::NotPressed,
                Some(SelectIn::Pressed) => SelectButton::Pressed,
            },
            cancel: match cancel {
                None => CancelButton::NotPressed,
                Some(CancelIn::Pressed) => CancelButton::Pressed,
                Some(CancelIn::Held) => CancelButton::Held,
            },
            facing,
        }
    }

    struct MapFrameInputs {
        mini_map: MiniMapInputs,
        mother_brain_falls: MotherBrainFall,
    }

    const IDLE_MINI_MAP: MiniMapIn = MiniMapIn {
        runs: Some(MiniMapTurn::Held),
        turned_on: None,
        mother_brain_falls: None,
        position: None,
        room: None,
        map: None,
        boss: None,
    };

    fn mini_map_inputs(mini_map: Option<&MiniMapIn>) -> Result<MapFrameInputs, String> {
        let map_state = mini_map.unwrap_or(&IDLE_MINI_MAP);
        match map_state.boss {
            Some(_) => Err("a Frame step names no boss".to_owned()),
            None => Ok(()),
        }?;
        let runs = map_state.runs.unwrap_or(MiniMapTurn::Runs);
        let falls = map_state
            .mother_brain_falls
            .unwrap_or(MotherBrainFall::NoFall);
        let no_room = RoomIn {
            cell: [0, 0],
            blocks: None,
        };
        let room = map_state.room.as_ref();
        let &RoomIn { cell, blocks } = room.unwrap_or(&no_room);
        require_room(map_state, runs, falls, blocks)?;
        let [x, y] = map_state.position.unwrap_or_default();
        let [across, down] = blocks.unwrap_or_default();
        let inputs = MiniMapInputs {
            runs,
            turned_on: map_state.turned_on.unwrap_or(MiniMapWake::Unchanged),
            position: Pair { x, y },
            room: Room {
                cell: point(cell),
                blocks: Pair { x: across, y: down },
            },
            map_collected: map_state
                .map
                .as_ref()
                .and_then(|map| map.collected)
                .unwrap_or(AreaMap::Uncollected),
        };
        Ok(MapFrameInputs {
            mini_map: inputs,
            mother_brain_falls: falls,
        })
    }

    fn require_room(
        map_state: &MiniMapIn,
        runs: MiniMapTurn,
        falls: MotherBrainFall,
        blocks: Option<[u16; 2]>,
    ) -> Result<(), String> {
        if runs == MiniMapTurn::Runs && !matches!((map_state.position, blocks), (Some(_), Some(_)))
        {
            Err("a running mini-map has a position and a room's blocks".to_owned())
        } else {
            Ok(())
        }?;
        if falls == MotherBrainFall::Falls && map_state.room.is_none() {
            Err("Mother Brain's fall reads her room's cell".to_owned())
        } else {
            Ok(())
        }
    }

    fn samus_map(mini_map: Option<&MiniMapIn>, pictures: &HudPictures) -> Result<SamusMap, String> {
        let mut placed = MapPictures::filled(pictures.map_blank);
        let charted = match mini_map {
            Some(MiniMapIn {
                map:
                    Some(MapIn {
                        collected: _,
                        pictures: cells,
                        charted,
                        beyond,
                    }),
                ..
            }) => {
                lay_pictures(&mut placed, cells, 0);
                lay_pictures(&mut placed, beyond, MAP_COLUMNS);
                cell_set(charted)?
            }
            _ => MapCellSet::default(),
        };
        Ok(SamusMap {
            pictures: placed,
            charted,
        })
    }

    fn lay_pictures<const COLUMNS: i32, const ROWS: i32>(
        grid: &mut MapPictures,
        pictures: &CellTable<PlaceIn<COLUMNS, ROWS>, Look>,
        shift: i32,
    ) {
        for (key, &picture) in pictures.ordered() {
            let at = key.place();
            grid.set(
                Pair {
                    x: at.x.saturating_add(shift),
                    y: at.y,
                },
                picture,
            );
        }
    }

    fn initial_grid(before: &BeforeIn, pictures: &HudPictures) -> HudGrid {
        let Some(given) = &before.hud else {
            return HudGrid::filled(pictures.blank_cell());
        };
        with_cells(HudGrid::filled(given.fill), &given.cells)
    }

    fn state(before: &BeforeIn, pictures: &HudPictures) -> Result<HudState, String> {
        let grid = initial_grid(before, pictures);
        Ok(HudState {
            grid,
            shown: shown(&before.shown),
            selection: before.selection.unwrap_or(Selection::None),
            explored: cell_set(&before.explored)?,
            mini_map: before.mini_map.unwrap_or(MiniMapPower::On),
            countdown: hud::Countdown::Dormant,
        })
    }

    fn with_cells(mut grid: HudGrid, cells: &CellTable<PlaceIn<32, 3>, Tile>) -> HudGrid {
        for (place, &tile) in cells.ordered() {
            grid.set(place.place(), tile);
        }
        grid
    }

    fn expected_state(after: &AfterIn, before: &HudState) -> Result<HudState, String> {
        let grid = with_cells(before.grid, &after.changed);
        let shown = shown_after(after.shown.as_ref(), before.shown);
        let selection = after.selection.unwrap_or(before.selection);
        let explored = match &after.explored {
            Some(cells) => cell_set(cells)?,
            None => before.explored,
        };
        Ok(HudState {
            grid,
            shown,
            selection,
            explored,
            mini_map: after.mini_map.unwrap_or(before.mini_map),
            countdown: before.countdown,
        })
    }

    impl ItemControlsIn {
        fn control_inputs(&self) -> ItemControlInputs {
            ItemControlInputs {
                controls: buttons_at_entry(self.select, self.cancel, self.facing),
                moved_by: moved_by(Some(self.moved_by)),
                stock: StockAtStart {
                    counts: EnumMap::from_fn(|ammo| self.stock.get(&ammo).copied().unwrap_or(0)),
                    equipped: types::Set::default(),
                },
            }
        }

        pub(crate) fn check(&self) {
            let controlled = self
                .before
                .run_item_controls(self.decision, self.control_inputs());
            let after = self.after;
            let item = after.item();
            let expected_event = match self.switched {
                Switch::Switched => Some(HudEvent::Switched { item }),
                Switch::Unchanged => None,
            };
            assert_eq!(
                controlled.selection, after,
                "{}: selection after controls",
                self.id
            );
            assert_eq!(
                controlled.switched, expected_event,
                "{}: switch event",
                self.id
            );
            assert_eq!(
                controlled.outcome,
                self.outcome.expected(),
                "{}: outcome",
                self.id
            );
            check_drop(self, controlled.selection);
        }

        fn entering_hud(&self, pictures: &HudPictures) -> Result<HudState, String> {
            let initial = state(&BeforeIn::default(), pictures)?;
            Ok(HudState {
                selection: self.before,
                shown: Shown {
                    highlighted: self.before.item(),
                    ..initial.shown
                },
                ..initial
            })
        }
        fn later_inputs(&self) -> Result<hud::LaterInputs, String> {
            let frame = frame_inputs(
                FrameCount(0),
                &InputsIn {
                    energy: Some([WholeEnergy::ZERO; 2]),
                    ..InputsIn::default()
                },
            )?;
            Ok(hud::LaterInputs {
                dropped_before_bar: match &self.later_drop {
                    Some(later) => drop_of(later.what),
                    None => Dropped::Nothing,
                },
                ..hud::LaterInputs::from(&frame)
            })
        }
        pub(crate) fn check_finish(&self, pictures: &HudPictures) -> Result<(), String> {
            let mut hud = self.entering_hud(pictures)?;
            let visit = hud.begin_play_frame(self.decision, self.control_inputs());
            assert_eq!(visit.selection(), self.after, "{}", self.id);
            let map = samus_map(None, pictures)?;
            let content = hud::HudContent {
                look: hud::HudLook {
                    rules: &Rules::reference(),
                    pictures,
                },
                map: &map,
            };
            let outputs = visit
                .finish(content, self.later_inputs()?)
                .map_err(|error| format!("{}: {error:?}", self.id))?;
            self.check_finished(&outputs, &hud);
            Ok(())
        }
        fn check_finished(&self, outputs: &hud::FrameOutputs, hud: &HudState) {
            assert_eq!(outputs.selection_after_controls, self.after, "{}", self.id);
            assert_eq!(
                outputs.item_control_outcome,
                self.outcome.expected(),
                "{}",
                self.id
            );
            let expected_selection = match &self.later_drop {
                Some(later) => later.end_selection,
                None => self.after,
            };
            let switched = match self.switched {
                Switch::Switched => Some(HudEvent::Switched {
                    item: self.after.item(),
                }),
                Switch::Unchanged => None,
            };
            let expected_events: Vec<_> = switched
                .into_iter()
                .chain(switch_click(self.before, expected_selection))
                .collect();
            assert_eq!(outputs.events, expected_events, "{}", self.id);
            assert_eq!(hud.selection, expected_selection, "{}", self.id);
        }
    }

    fn switch_click(before: Selection, after: Selection) -> Option<HudEvent> {
        if before.item() == after.item() {
            None
        } else {
            Some(HudEvent::Click(sound::EffectOffer::usual(
                sound::CueId::ItemSwitchClick,
            )))
        }
    }

    fn check_drop(case: &ItemControlsIn, selected: Selection) {
        assert_ne!(case.entries.len(), 0, "{}: cites no entry", case.id);
        if let Some(drop) = &case.later_drop {
            assert_eq!(
                selected.dropped(drop_of(drop.what)),
                drop.end_selection,
                "{}: selection after drop",
                case.id
            );
        }
    }

    impl ItemOutcomeIn {
        fn expected(&self) -> ItemControlOutcome {
            match self {
                Self::Skipped => ItemControlOutcome::Skipped,
                &Self::Ran {
                    eligibility,
                    before,
                    after,
                } => ItemControlOutcome::Ran(ItemControlAnswer {
                    eligibility,
                    before: before.unwrap_or(ItemName::None).item(),
                    after: after.unwrap_or(ItemName::None).item(),
                }),
            }
        }
    }

    fn shown(shown: &ShownIn) -> Shown {
        Shown {
            energy: shown.energy,
            ammo: EnumMap::from_array([shown.missiles, shown.super_missiles, shown.power_bombs]),
            highlighted: shown.selection.unwrap_or(ItemName::None).item(),
        }
    }

    fn shown_after(given: Option<&super::shape::ShownAfterIn>, before: Shown) -> Shown {
        let Some(provided) = given else {
            return before;
        };
        let [missiles, super_missiles, power_bombs] = before.ammo.into_array();
        Shown {
            energy: provided.energy.unwrap_or(before.energy),
            ammo: EnumMap::from_array([
                provided.missiles.unwrap_or(missiles),
                provided.super_missiles.unwrap_or(super_missiles),
                provided.power_bombs.unwrap_or(power_bombs),
            ]),
            highlighted: item_after(provided.selection, before.highlighted),
        }
    }

    fn item_after(given: Option<ItemName>, before: Option<Selectable>) -> Option<Selectable> {
        let Some(name) = given else {
            return before;
        };
        name.item()
    }

    fn cell_set(cells: &[[i32; 2]]) -> Result<MapCellSet, String> {
        cells
            .iter()
            .copied()
            .try_fold(MapCellSet::default(), with_cell)
    }

    fn with_cell(mut set: MapCellSet, cell: [i32; 2]) -> Result<MapCellSet, String> {
        let at = point(cell);
        match set.get(at) {
            Some(_) => {
                set.insert(at);
                Ok(set)
            }
            None => Err(format!("no map cell {cell:?}")),
        }
    }

    const fn point([x, y]: [i32; 2]) -> Place {
        Pair { x, y }
    }

    fn differences(
        expected: &HudState,
        actual: &HudState,
        expected_events: &[HudEvent],
        actual_events: &[HudEvent],
    ) -> Vec<String> {
        let mut problems = grid_differences(&expected.grid, &actual.grid);
        push_state_differences(&mut problems, expected, actual);
        if expected.explored != actual.explored {
            problems.push(format!(
                "explored: expected {:?}, got {:?}",
                cell_list(&expected.explored),
                cell_list(&actual.explored)
            ));
        }
        if expected_events != actual_events {
            problems.push(format!(
                "events: expected {expected_events:?}, got {actual_events:?}"
            ));
        }
        problems
    }

    fn push_state_differences(problems: &mut Vec<String>, expected: &HudState, actual: &HudState) {
        if expected.countdown != actual.countdown {
            problems.push(format!(
                "countdown: expected {:?}, got {:?}",
                expected.countdown, actual.countdown
            ));
        }
        if expected.shown != actual.shown {
            problems.push(format!(
                "shown: expected {:?}, got {:?}",
                expected.shown, actual.shown
            ));
        }
        if expected.selection != actual.selection {
            problems.push(format!(
                "selection: expected {:?}, got {:?}",
                expected.selection, actual.selection
            ));
        }
        if expected.mini_map != actual.mini_map {
            problems.push(format!(
                "mini-map: expected {:?}, got {:?}",
                expected.mini_map, actual.mini_map
            ));
        }
    }

    fn grid_differences(expected: &HudGrid, actual: &HudGrid) -> Vec<String> {
        hud_cells()
            .filter(|&at| expected.get(at) != actual.get(at))
            .map(|at| cell_difference(at, expected, actual))
            .collect()
    }

    fn cell_difference(at: Place, expected: &HudGrid, actual: &HudGrid) -> String {
        format!(
            "cell {},{}: expected {:?}, got {:?}",
            at.x,
            at.y,
            expected.get(at),
            actual.get(at)
        )
    }

    fn hud_cells() -> impl Iterator<Item = Place> {
        (0..HUD_ROWS).flat_map(|y| (0..HUD_COLUMNS).map(move |x| Pair { x, y }))
    }

    fn cell_list(cells: &MapCellSet) -> Vec<[i32; 2]> {
        (0..MAP_ROWS)
            .flat_map(|y| (0..MAP_COLUMNS).map(move |x| [x, y]))
            .filter(|&cell| cells.has_place(point(cell)))
            .collect()
    }
}

use hud::{ItemButtons, bound_item_controls};
use player::controls::ControllerSample;
use types::save_files::default_controls;

use crate::convert::{
    check_startup_observed, figure_pieces, load, load_changed, pictures, startup_states,
};

fn case_result(id: &str, run: Result<Vec<String>, String>) -> Result<(), String> {
    let differences = run.map_err(|error| format!("{id}: unreadable: {error}"))?;
    vector_file::case_result(id, &differences)
}

#[test]
fn every_startup_passes() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    let _ = vector_file::check_cases(
        file.startup
            .iter()
            .map(|case| case_result(&case.id, case.run(&pictures))),
    )
    .expect("every vector case passes");
}

#[test]
fn the_recorded_startup_agrees_with_the_model() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    let problems = check_startup_observed(&file.startup_observed, &pictures).unwrap();
    assert_eq!(problems.len(), 0, "{}", problems.join("\n"));
}

#[test]
fn the_setup_state_carries_into_play() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    for case in &file.startup {
        let states = startup_states(case, &pictures).unwrap();
        assert_eq!(states.played, states.setup, "{}", case.id);
    }
}

struct FixtureEdit {
    original: &'static str,
    replacement: &'static str,
}

const UNKNOWN: &[FixtureEdit] = &[
    FixtureEdit {
        original: "changed = [{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }]",
        replacement: "changed = [{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }, { at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 4 } }]",
    },
    FixtureEdit {
        original: "id = \"C-new-file-energy\"",
        replacement: "id = \"C-new-file-energy\"\nspeed = 1",
    },
    FixtureEdit {
        original: "[startup.after]\nupper_row = \"Equal\"\nshown = { energy = 237",
        replacement: "[startup.after]\nspeed = 1\nupper_row = \"Equal\"\nshown = { energy = 237",
    },
    FixtureEdit {
        original: "id = \"R-new-file-hud\"",
        replacement: "id = \"R-new-file-hud\"\nspeed = 1",
    },
    FixtureEdit {
        original: "{ at = [31, 3], value = { look = { picture = 0x302, flip = \"None\" }, colours = 0 } }",
        replacement: "{ at = [31, 4], value = { look = { picture = 0x302, flip = \"None\" }, colours = 0 } }",
    },
    FixtureEdit {
        original: "{ at = [4, 2], value = { picture = 0x202, flip = \"Both\" } }",
        replacement: "{ at = [5, 2], value = { picture = 0x202, flip = \"Both\" } }",
    },
    FixtureEdit {
        original: "{ at = [30, 2], value = { look = { picture = 0x202, flip = \"Both\" }, colours = 2 } }",
        replacement: "{ at = [30, 3], value = { look = { picture = 0x202, flip = \"Both\" }, colours = 2 } }",
    },
    FixtureEdit {
        original: "preview_colours = [[2, 3, 3, 3, 2]",
        replacement: "preview_colours = [[2, 3, 3, 3, 8]",
    },
    FixtureEdit {
        original: "opening_fill = { look = { picture = 0x300, flip = \"Down\" }, colours = 6 }",
        replacement: "opening_fill = { look = { picture = 0x300, flip = \"Unknown\" }, colours = 6 }",
    },
    FixtureEdit {
        original: "[pictures]",
        replacement: "speed = 1\n[pictures]",
    },
    FixtureEdit {
        original: "[vector.inputs.at_start]\nmissiles = [2, 10]",
        replacement: "[vector.inputs.at_start]\nmissiles = [2, 10]\nspeed = 1",
    },
    FixtureEdit {
        original: "controls = { Item = { Ammo = \"SuperMissiles\" } }",
        replacement: "controls = { Item = { Ammo = \"SuperMissiles\" }, speed = 1 }",
    },
    FixtureEdit {
        original: "controls = { Item = { Ammo = \"SuperMissiles\" } }",
        replacement: "controls = { Item = { Ammo = \"Bombs\" } }",
    },
    FixtureEdit {
        original: "rules = { one_shot_flash = 4 }",
        replacement: "rules = { one_shot_flash = 4, speed = 1 }",
    },
    FixtureEdit {
        original: "{ Kraid = [[2, 0], [0, 2]] }",
        replacement: "{ Kraid = [[2, 0], [0, 2]], speed = [] }",
    },
    FixtureEdit {
        original: "[vector.inputs.new_area]",
        replacement: "[vector.inputs.new_area]\nspeed = 1",
    },
    FixtureEdit {
        original: "dropped = { what = \"OneShot\" }",
        replacement: "dropped = { what = \"OneShot\", speed = 1 }",
    },
    FixtureEdit {
        original: "diagonal = { picture = 0x2E4, flip = \"None\" }",
        replacement: "diagonal = { picture = 0x2E4, flip = \"None\" }\nspeed = \"000\"",
    },
    FixtureEdit {
        original: "[pictures.icons]",
        replacement: "[pictures.icons]\nSpeedBooster = []",
    },
    FixtureEdit {
        original: "id = \"C-R1\"",
        replacement: "id = \"C-R1\"\nspeed = 1",
    },
    FixtureEdit {
        original: "[vector.before]",
        replacement: "[vector.before]\nspeed = 1",
    },
    FixtureEdit {
        original: "shown = { energy = 333,",
        replacement: "shown = { speed = 1, energy = 333,",
    },
    FixtureEdit {
        original: "facing = \"Screen\"",
        replacement: "facing = \"Screen\"\nspeed = 1",
    },
    FixtureEdit {
        original: "facing = \"Screen\"",
        replacement: "facing = \"Screen\"\nshot_cancels = \"Cancels\"",
    },
    FixtureEdit {
        original: "facing = \"Screen\"",
        replacement: "can_switch = \"Ready\"",
    },
    FixtureEdit {
        original: "facing = \"Left\"",
        replacement: "facing = \"Away\"",
    },
    FixtureEdit {
        original: "reserve_mode = \"Manual\"",
        replacement: "reserve_mode = \"Auto\"",
    },
    FixtureEdit {
        original: "runs = \"Runs\"",
        replacement: "runs = \"Runs\"\nspeed = 1",
    },
    FixtureEdit {
        original: "blocks = [128, 32] }",
        replacement: "blocks = [128, 32], speed = 1 }",
    },
    FixtureEdit {
        original: "collected = \"Uncollected\"",
        replacement: "collected = \"Uncollected\"\nspeed = 1",
    },
    FixtureEdit {
        original: "changed = [{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }]",
        replacement: "changed = [{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }]\nspeed = 1",
    },
    FixtureEdit {
        original: "shown = { energy = 338,",
        replacement: "shown = { speed = 1, energy = 338,",
    },
    FixtureEdit {
        original: "{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }",
        replacement: "{ at = [2, 7], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }",
    },
    FixtureEdit {
        original: "{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }",
        replacement: "{ at = \"speed\", value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }",
    },
    FixtureEdit {
        original: "{ at = [30, 20], value = { picture = 0x06A, flip = \"Down\" } }",
        replacement: "{ at = [64, 20], value = { picture = 0x06A, flip = \"Down\" } }",
    },
    FixtureEdit {
        original: "{ at = [30, 20], value = { picture = 0x06A, flip = \"Down\" } }",
        replacement: "{ at = [30], value = { picture = 0x06A, flip = \"Down\" } }",
    },
    FixtureEdit {
        original: "beyond = [\n    { at = [0, 9]",
        replacement: "beyond = [\n    { at = [2, 9]",
    },
    FixtureEdit {
        original: "boss = \"Kraid\"",
        replacement: "boss = \"Mario\"",
    },
    FixtureEdit {
        original: "muted_by = \"SpinJump\"",
        replacement: "muted_by = \"Somersault\"",
    },
    FixtureEdit {
        original: "step = \"BossEvent\"",
        replacement: "step = \"Pause\"",
    },
    FixtureEdit {
        original: "{ Switched = { item = { Ammo = \"Missiles\" } } }, { Click = { cue = \"ItemSwitchClick\", occasion = \"Usual\" } }",
        replacement: "{ Switched = { item = { Ammo = \"Missiles\" } } }, { Clack = { cue = \"ItemSwitchClick\", occasion = \"Usual\" } }",
    },
    FixtureEdit {
        original: "selection = \"None\"",
        replacement: "selection = \"Nothing\"",
    },
    FixtureEdit {
        original: "equipped = [\"XRayScope\"]",
        replacement: "equipped = [\"SpeedBooster\"]",
    },
    FixtureEdit {
        original: "select = \"Pressed\"",
        replacement: "select = \"Held\"",
    },
    FixtureEdit {
        original: "moved_by = \"Demo\"",
        replacement: "moved_by = \"Ghost\"",
    },
    FixtureEdit {
        original: "cancel = \"Pressed\"",
        replacement: "cancel = \"Released\"",
    },
    FixtureEdit {
        original: "collected = \"Missiles\"",
        replacement: "collected = \"Bombs\"",
    },
    FixtureEdit {
        original: "what = \"OneShot\"",
        replacement: "what = \"Everything\"",
    },
    FixtureEdit {
        original: "when = \"AfterStatusBar\"",
        replacement: "when = \"Later\"",
    },
    FixtureEdit {
        original: "full_tank = { picture = 0x0A1, flip = \"None\" }",
        replacement: "full_tank = { picture = 0x4A1, flip = \"None\" }",
    },
    FixtureEdit {
        original: "full_tank = { picture = 0x0A1, flip = \"None\" }",
        replacement: "full_tank = { picture = 0x0A1, flip = \"Unknown\" }",
    },
    FixtureEdit {
        original: "{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 3 } }",
        replacement: "{ at = [7, 2], value = { look = { picture = 0x055, flip = \"None\" }, colours = 8 } }",
    },
];

#[test]
fn an_unknown_key_or_name_fails_the_file() {
    for edit in UNKNOWN {
        assert_ne!(
            load_changed(edit).err(),
            None,
            "{} was read",
            edit.replacement
        );
    }
}

const MISPLACED: &[FixtureEdit] = &[
    FixtureEdit {
        original: "[vector.inputs]\ndropped = { what = \"Selection\" }",
        replacement: "[vector.inputs]\ndropped = { what = \"Selection\" }\nat_start = { missiles = [1, 1] }",
    },
    FixtureEdit {
        original: "[vector.inputs]\ndropped = { what = \"Selection\" }\n[vector.after]",
        replacement: "[vector.inputs]\ndropped = { what = \"Selection\" }\n[vector.after]\n\
             controls = \"None\"",
    },
    FixtureEdit {
        original: "[vector.inputs]\ndropped = { what = \"Selection\" }",
        replacement: "[vector.inputs]\ndropped = { what = \"Selection\", when = \"AfterStatusBar\" }",
    },
    FixtureEdit {
        original: "[vector.inputs]\ndropped = { what = \"Selection\" }",
        replacement: "[vector.inputs]\nenergy = [1, 1]\ndropped = { what = \"Selection\" }",
    },
    FixtureEdit {
        original: "[vector.inputs.mini_map]\nturned_on = \"TurnOn\"\n[vector.after]",
        replacement: "[vector.inputs.mini_map]\nturned_on = \"TurnOn\"\nruns = \"Runs\"\n[vector.after]",
    },
    FixtureEdit {
        original: "muted_by = \"SpinJump\"\n[vector.inputs.mini_map]",
        replacement: "muted_by = \"SpinJump\"\nnew_area = { explored = [] }\n[vector.inputs.mini_map]",
    },
];

#[test]
fn an_input_outside_its_step_fails_a_vector() {
    for edit in MISPLACED {
        let file = load_changed(edit).unwrap();
        let pictures = pictures(&file.pictures);
        assert_ne!(
            file.vector.iter().position(|v| v.run(&pictures).is_err()),
            None,
            "{} was run",
            edit.replacement
        );
    }
}

#[test]
fn every_vector_passes() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    let _ = vector_file::check_cases(
        file.vector
            .iter()
            .map(|case| case_result(&case.id, case.run(&pictures))),
    )
    .expect("every vector case passes");
}

#[test]
fn every_countdown_case_passes() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    let _ = vector_file::check_cases(
        file.countdown
            .iter()
            .map(|case| case_result(&case.id, case.run(&pictures))),
    )
    .expect("every vector case passes");
}

const COUNTDOWN_UNKNOWN: &[FixtureEdit] = &[
    FixtureEdit {
        original: "id = \"R-countdown-dormant\"",
        replacement: "id = \"R-countdown-dormant\"\nspeed = 1",
    },
    FixtureEdit {
        original: "before = \"Dormant\"",
        replacement: "before = \"Other\"",
    },
    FixtureEdit {
        original: "after = { time = [1, 0, 0], age = 0,",
        replacement: "after = { time = [1, 0, 0], speed = 0, age = 0,",
    },
    FixtureEdit {
        original: "after = { time = [1, 0, 0], age = 0,",
        replacement: "after = { time = [1, 0], age = 0,",
    },
    FixtureEdit {
        original: "scene = \"MaintainCountdown\"",
        replacement: "scene = \"InventedChoice\"",
    },
    FixtureEdit {
        original: "finished = 10764",
        replacement: "finished = 10764\nspeed = 1",
    },
    FixtureEdit {
        original: "finished = 10764",
        replacement: "finished = \"one\"",
    },
    FixtureEdit {
        original: "start = [1, 0]",
        replacement: "start = [1]",
    },
    FixtureEdit {
        original: "expected = \"Pass\"",
        replacement: "expected = \"Maybe\"",
    },
    FixtureEdit {
        original: "answer = \"NoExpiry\"",
        replacement: "answer = \"Expiry\"",
    },
    FixtureEdit {
        original: "picture = \"Absent\"",
        replacement: "picture = \"Digits\"",
    },
    FixtureEdit {
        original: "picture = { place = [128, 128], time = [1, 0, 0] }",
        replacement: "picture = { place = [128, 128], time = [1, 0, 0], speed = 1 }",
    },
    FixtureEdit {
        original: "moved_by = \"Elevator\"",
        replacement: "moved_by = \"Gunship\"",
    },
    FixtureEdit {
        original: "step = \"OutOfPlay\"",
        replacement: "step = \"Pause\"",
    },
    FixtureEdit {
        original: "picture = \"Kept\"",
        replacement: "picture = \"Held\"",
    },
    FixtureEdit {
        original: "passage_draws = \"Nothing\"",
        replacement: "passage_draws = \"Kept\"",
    },
    FixtureEdit {
        original: "passage_draws = \"Countdown\"",
        replacement: "drawn = \"Drawn\"",
    },
    FixtureEdit {
        original: "[countdown_figures]",
        replacement: "[countdown_figures]\nspeed = 1",
    },
    FixtureEdit {
        original: "id = \"R-layout-start\"",
        replacement: "id = \"R-layout-start\"\nspeed = 1",
    },
    FixtureEdit {
        original: "{ figure = \"Time\", at = [128, 128] }",
        replacement: "{ figure = \"Time\", at = [128, 128], speed = 1 }",
    },
    FixtureEdit {
        original: "{ figure = \"Time\", at = [128, 128] }",
        replacement: "{ figure = \"Word\", at = [128, 128] }",
    },
    FixtureEdit {
        original: "{ figure = { Digit = 1 }, at = [108, 128] }",
        replacement: "{ figure = { Digit = 10 }, at = [108, 128] }",
    },
    FixtureEdit {
        original: "draw = { placing = \"Capped\", count = 15 }",
        replacement: "draw = { placing = \"Wrapping\", count = 15 }",
    },
    FixtureEdit {
        original: "draw = { placing = \"Capped\", count = 15 }",
        replacement: "draw = { placing = \"Capped\", count = 15, speed = 1 }",
    },
    FixtureEdit {
        original: "figure_pieces = { time = 6,",
        replacement: "figure_pieces = { speed = 1, time = 6,",
    },
    FixtureEdit {
        original: "digits = [2, 1, 2, 2, 3, 2, 2, 1, 2, 3]",
        replacement: "digits = [2, 1, 2]",
    },
];

#[test]
fn countdown_unknown_fields_and_names_are_rejected() {
    for edit in COUNTDOWN_UNKNOWN {
        assert_ne!(
            load_changed(edit).err(),
            None,
            "accepted {}",
            edit.replacement
        );
    }
}

const OUT_OF_RANGE: &[FixtureEdit] = &[
    FixtureEdit {
        original: "age = 4,",
        replacement: "age = 97,",
    },
    FixtureEdit {
        original: "time = [1, 0, 0], age = 4",
        replacement: "time = [1, 60, 0], age = 4",
    },
    FixtureEdit {
        original: "place = [[220, 0], [48, 0]]",
        replacement: "place = [[220, 1], [48, 0]]",
    },
    FixtureEdit {
        original: "start = [1, 0]",
        replacement: "start = [1, 60]",
    },
    FixtureEdit {
        original: "scene = \"Unknown\"",
        replacement: "scene = \"Unknown\"\nanswer = \"NoExpiry\"",
    },
    FixtureEdit {
        original: "step = \"OutOfPlay\"\npassage_draws = \"Countdown\"",
        replacement: "step = \"OutOfPlay\"\nscene = \"MaintainCountdown\"\npassage_draws = \"Countdown\"",
    },
    FixtureEdit {
        original: "step = \"OutOfPlay\"\npassage_draws = \"Countdown\"",
        replacement: "step = \"OutOfPlay\"\nanswer = \"NoExpiry\"\npassage_draws = \"Countdown\"",
    },
    FixtureEdit {
        original: "step = \"OutOfPlay\"\npassage_draws = \"Countdown\"",
        replacement: "step = \"OutOfPlay\"\nmoved_by = \"Elevator\"\npassage_draws = \"Countdown\"",
    },
    FixtureEdit {
        original: "scene = \"PresentationOnly\"\nmoved_by = \"Elevator\"",
        replacement: "scene = \"PresentationOnly\"\npassage_draws = \"Countdown\"\nmoved_by = \"Elevator\"",
    },
];

#[test]
fn a_countdown_value_out_of_range_fails_its_case() {
    for edit in OUT_OF_RANGE {
        let file = load_changed(edit).unwrap();
        let pictures = pictures(&file.pictures);
        assert_ne!(
            file.countdown.iter().position(
                |case| !matches!(case.run(&pictures), Ok(problems) if problems.is_empty())
            ),
            None,
            "{} passed",
            edit.replacement
        );
    }
}

#[test]
fn every_countdown_layout_case_passes() {
    let file = load().unwrap();
    let pieces = figure_pieces(&file.countdown_figures);
    let _ = vector_file::check_cases(
        file.countdown_layout
            .iter()
            .map(|case| case_result(&case.id, case.run(&pieces))),
    )
    .expect("every vector case passes");
}

const WRONG_LAYOUT: &[FixtureEdit] = &[
    FixtureEdit {
        original: "{ figure = { Digit = 1 }, at = [108, 128] }",
        replacement: "{ figure = { Digit = 1 }, at = [109, 128] }",
    },
    FixtureEdit {
        original: "picture = { place = [250, 48], time = [0, 30, 0] }\nexpected = \"Unsupported\"",
        replacement: "picture = { place = [250, 48], time = [0, 30, 0] }",
    },
    FixtureEdit {
        original: "draw = { placing = \"Capped\", count = 15 }",
        replacement: "draw = { placing = \"Capped\", count = 16 }",
    },
    FixtureEdit {
        original: "picture = { place = [128, 128], time = [1, 0, 0] }\ncolours = 5",
        replacement: "picture = { place = [128, 128], time = [1, 0, 0] }\ncolours = 4",
    },
];

#[test]
fn a_wrong_layout_fails_its_case() {
    for edit in WRONG_LAYOUT {
        let file = load_changed(edit).unwrap();
        let pieces = figure_pieces(&file.countdown_figures);
        assert_ne!(
            file.countdown_layout
                .iter()
                .position(|case| !matches!(case.run(&pieces), Ok(problems) if problems.is_empty())),
            None,
            "{} passed",
            edit.replacement
        );
    }
}

#[test]
fn every_item_controls_case_passes() {
    let file = load().unwrap();
    assert_eq!(file.item_controls.len(), 6);
    let pictures = pictures(&file.pictures);
    for case in &file.item_controls {
        case.check_finish(&pictures).unwrap();
    }
    let _ = vector_file::for_each_case(&file.item_controls, shape::ItemControlsIn::check)
        .expect("the vector suite contains cases");
}

#[test]
fn every_bound_item_controls_case_passes() {
    let file = load().unwrap();
    let _ = vector_file::for_each_case(file.bound_items, check_bound_items)
        .expect("the vector suite contains cases");
}

fn check_bound_items(case: shape::BoundItemsIn) {
    assert_ne!(case.entries.len(), 0, "{}: cites no entry", case.id);
    let sample = ControllerSample {
        held: case.held.into_iter().collect(),
        pressed: case.pressed.into_iter().collect(),
    };
    let mut bindings = default_controls();
    bindings.extend(
        case.bindings
            .into_iter()
            .map(|row| (row.control, row.binding)),
    );
    let expected = match (case.select, case.cancel, case.refused) {
        (Some(select), Some(cancel), None) => Some(Ok(ItemButtons { select, cancel })),
        (None, None, Some(control)) => Some(Err(control)),
        _ => None,
    };
    assert_ne!(
        expected, None,
        "{}: give both item requests or a refusal",
        case.id
    );
    assert_eq!(
        Some(bound_item_controls(&sample, &bindings)),
        expected,
        "{}",
        case.id
    );
}

#[test]
fn ids_are_unique() {
    let file = load().unwrap();
    let ids: Vec<&String> = file
        .startup_observed
        .iter()
        .map(|record| &record.id)
        .chain(file.vector.iter().map(|v| &v.id))
        .chain(file.countdown.iter().map(|v| &v.id))
        .chain(file.countdown_layout.iter().map(|v| &v.id))
        .chain(file.startup.iter().map(|v| &v.id))
        .chain(file.item_controls.iter().map(|v| &v.id))
        .chain(file.bound_items.iter().map(|v| &v.id))
        .collect();
    let repeated: Vec<&String> = ids
        .iter()
        .copied()
        .filter(|&id| ids.iter().filter(|&&other| other == id).count() > 1)
        .collect();
    assert_eq!(repeated, Vec::<&String>::new(), "these ids appear twice");
}
