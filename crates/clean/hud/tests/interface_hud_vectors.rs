#![cfg(test)]

mod shape {

    use std::collections::BTreeMap;

    use hud::{ColourSet, Flip, HudEvent, Look, Pair, Picture, Place, Selectable, Tile};
    use serde::Deserialize;
    use types::supplies::ReserveMode;
    use types::{Facing, WholeEnergy};

    pub type HudPlaceIn = PlaceIn<32, 3>;
    pub type MapPlaceIn = PlaceIn<64, 32>;
    pub type BeyondPlaceIn = PlaceIn<2, 32>;

    #[derive(Clone, Copy, Debug, Default, Deserialize)]
    #[serde(from = "bool")]
    pub enum Shot {
        #[default]
        Ordinary,
        OneShot,
    }
    types::stored_choice!(Shot, false => Ordinary, true => OneShot);

    #[derive(Clone, Copy, Debug, Default, Deserialize)]
    #[serde(from = "bool")]
    pub enum Power {
        #[default]
        On,
        Off,
    }
    types::stored_choice!(Power, false => On, true => Off);

    #[derive(Clone, Copy, Debug, Deserialize)]
    #[serde(from = "bool")]
    pub enum UpperRow {
        Different,
        Equal,
    }
    types::stored_choice!(UpperRow, false => Different, true => Equal);

    #[derive(Clone, Copy, Deserialize)]
    #[serde(from = "bool")]
    pub enum Switch {
        Unchanged,
        Switched,
    }
    types::stored_choice!(Switch, false => Unchanged, true => Switched);

    #[derive(Clone, Copy, Default, Deserialize)]
    #[serde(from = "bool")]
    pub enum MapPossession {
        #[default]
        Uncollected,
        Collected,
    }
    types::stored_choice!(MapPossession, false => Uncollected, true => Collected);

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct VectorFile {
        #[serde(rename = "countdown_append")]
        _countdown_appends: serde::de::IgnoredAny,
        pub pictures: PicturesIn,
        pub vector: Vec<VectorIn>,
        pub countdown: Vec<CountdownIn>,
        pub countdown_figures: FiguresIn,
        pub countdown_layout: Vec<LayoutIn>,
        pub startup_observed: Vec<StartupObservedIn>,
        pub startup: Vec<StartupIn>,
        pub item_controls: Vec<ItemControlsIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ItemControlsIn {
        pub id: String,
        #[serde(rename = "source")]
        pub _source: Source,
        #[serde(rename = "entries")]
        pub _entries: Vec<String>,
        pub decision: hud::ItemControls,
        pub moved_by: MovedByIn,
        pub facing: Facing,
        pub select: Option<SelectIn>,
        pub cancel: Option<CancelIn>,
        pub stock: BTreeMap<hud::Ammo, u16>,
        pub before: SelectionIn,
        pub after: SelectionIn,
        pub later_drop: Option<DropWhatIn>,
        pub end_selection: Option<SelectionIn>,
        pub outcome: ItemOutcomeIn,
        pub switched: Switch,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct SelectionIn {
        pub item: Option<ItemName>,
        pub mode: Option<SelectionModeIn>,
    }

    #[derive(Deserialize)]
    pub enum SelectionModeIn {
        Ordinary,
        OneShot,
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind", deny_unknown_fields)]
    pub enum ItemOutcomeIn {
        Skipped,
        Ran {
            eligible: bool,
            before: Option<ItemName>,
            after: Option<ItemName>,
        },
    }

    pub type OpeningPlaceIn = PlaceIn<32, 4>;
    pub type PreviewPlaceIn = PlaceIn<5, 3>;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct StartupIn {
        pub id: String,
        #[serde(rename = "source")]
        pub _source: Source,
        #[serde(rename = "entries")]
        pub _entries: Vec<String>,
        pub rules: Option<RulesIn>,
        pub frame: u8,
        pub energy: [WholeEnergy; 2],
        pub opening_fill: TileIn,
        pub opening: BTreeMap<OpeningPlaceIn, TileIn>,
        pub preview: BTreeMap<PreviewPlaceIn, PictureIn>,
        pub after: StartupAfterIn,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct StartupAfterIn {
        pub upper_row_equal: UpperRow,
        pub shown: ShownIn,
        pub selection: ItemName,
        pub one_shot: Shot,
        pub mini_map_off: Power,
        pub explored: Vec<[i32; 2]>,
        pub countdown: CurrentCountdownIn,
        pub replaced: BTreeMap<HudPlaceIn, TileIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct StartupObservedIn {
        pub id: String,
        #[serde(rename = "row")]
        pub _row: String,
        pub before: u32,
        pub after: u32,
        pub held_through: Option<u32>,
        pub shown: ShownIn,
        pub selection: ItemName,
        pub one_shot: Shot,
        pub mini_map_off: Power,
        pub explored: Vec<[i32; 2]>,
        pub countdown: CurrentCountdownIn,
        pub preview_colours: [[ColourSet; 5]; 3],
    }

    #[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub enum CountdownScope {
        Model,
        IntegrationAdmission,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    pub enum CurrentCountdownIn {
        Dormant(DormantIn),
        Begun(BegunIn),
    }

    #[derive(Deserialize)]
    pub enum DormantIn {
        Dormant,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct BegunIn {
        pub time: [u8; 3],
        pub age: u8,
        pub place: [[u8; 2]; 2],
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    pub enum CountdownPictureIn {
        Unshown(UnshownIn),
        Shown(ShownPictureIn),
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum UnshownIn {
        Absent,
        Kept,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct FiguresIn {
        pub time: u16,
        pub digits: [u16; 10],
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct LayoutIn {
        pub id: String,
        #[serde(rename = "source")]
        pub _source: CountdownSource,
        #[serde(rename = "entries")]
        pub _entries: Vec<String>,
        pub picture: CountdownPictureIn,
        pub figure_pieces: Option<FiguresIn>,
        pub expected: Option<CountdownExpected>,
        pub colours: Option<u8>,
        pub draw: Option<DrawIn>,
        pub figures: Vec<PlacedFigureIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct DrawIn {
        pub placing: PlacingIn,
        pub count: u16,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum PlacingIn {
        Capped,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct PlacedFigureIn {
        pub figure: FigureName,
        pub at: [u16; 2],
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum FigureName {
        Time,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum CountdownStepIn {
        OutOfPlay,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum MovedByIn {
        Player,
        Demo,
        Held,
        Elevator,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ShownPictureIn {
        pub place: [u16; 2],
        pub time: [u8; 3],
    }

    #[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SceneIn {
        MaintainCountdown,
        PresentationOnly,
        Unknown,
    }

    #[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub enum CountdownExpected {
        Pass,
        Unsupported,
    }

    #[derive(Deserialize)]
    pub enum CountdownSource {
        #[serde(rename = "recorded")]
        Recorded,
        #[serde(rename = "constructed")]
        Constructed,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct CountdownIn {
        pub id: String,
        #[serde(rename = "scope")]
        pub _scope: CountdownScope,
        #[serde(rename = "source")]
        pub _source: CountdownSource,
        #[serde(rename = "entries")]
        pub _entries: Vec<String>,
        pub before: CurrentCountdownIn,
        pub expected: CountdownExpected,
        pub after: CurrentCountdownIn,
        pub energy: Option<WholeEnergy>,
        #[serde(rename = "protection_frames")]
        pub _protection_frames: Option<u16>,
        pub frames: Vec<CountdownFrameIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct CountdownFrameIn {
        pub step: Option<CountdownStepIn>,
        pub scene: Option<SceneIn>,
        pub finished: Option<u16>,
        pub start: Option<[u8; 2]>,
        pub moved_by: Option<MovedByIn>,
        pub sprites: Option<bool>,
        pub drawn: Option<bool>,
        pub answer: Option<hud::CountdownExpiry>,
        pub picture: Option<CountdownPictureIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct PicturesIn {
        pub blank: PictureIn,
        pub digits: [PictureIn; 10],
        pub full_tank: PictureIn,
        pub empty_tank: PictureIn,
        pub reserve_sign: [[PictureIn; 2]; 3],
        pub icons: IconsIn,
        pub map_blank: PictureIn,
        pub diagonal: PictureIn,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "PascalCase")]
    pub struct IconsIn {
        pub missiles: [[PictureIn; 3]; 2],
        pub super_missiles: [[PictureIn; 2]; 2],
        pub power_bombs: [[PictureIn; 2]; 2],
        pub grapple_beam: [[PictureIn; 2]; 2],
        pub x_ray_scope: [[PictureIn; 2]; 2],
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct VectorIn {
        pub id: String,
        #[serde(rename = "source")]
        pub _source: Source,
        #[serde(rename = "entries")]
        pub _entries: Vec<String>,
        pub rules: Option<RulesIn>,
        #[serde(default)]
        pub step: StepIn,
        pub frame: Option<u8>,
        #[serde(default)]
        pub before: BeforeIn,
        #[serde(default)]
        pub inputs: InputsIn,
        pub after: AfterIn,
    }

    #[derive(Deserialize)]
    pub enum Source {
        #[serde(rename = "constructed")]
        Constructed,
    }

    #[derive(Deserialize, Default, Clone, Copy)]
    pub enum StepIn {
        #[default]
        Frame,
        BossEvent,
        OutOfPlay,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct RulesIn {
        pub one_shot_flash: Option<u8>,
        pub her_blink: Option<u8>,
        pub boss_screens: Option<BossScreensIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "PascalCase")]
    pub struct BossScreensIn {
        pub kraid: Option<Vec<[u16; 2]>>,
        pub draygon: Option<Vec<[u16; 2]>>,
        pub crocomire: Option<Vec<[u16; 2]>>,
        pub phantoon: Option<Vec<[u16; 2]>>,
        pub mother_brain: Option<Vec<[u16; 2]>>,
        pub ridley_in_norfair: Option<Vec<[u16; 2]>>,
        pub ridley_in_ceres: Option<Vec<[u16; 2]>>,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    pub struct BeforeIn {
        pub hud: Option<[HudRowIn; 3]>,
        #[serde(default)]
        pub shown: ShownIn,
        #[serde(default)]
        pub selection: ItemName,
        #[serde(default)]
        pub one_shot: Shot,
        #[serde(default)]
        pub mini_map_off: Power,
        #[serde(default)]
        pub explored: Vec<[i32; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct AfterIn {
        #[serde(default)]
        pub changed: BTreeMap<HudPlaceIn, TileIn>,
        pub shown: Option<ShownAfterIn>,
        pub selection: Option<ItemName>,
        pub one_shot: Option<Shot>,
        pub mini_map_off: Option<Power>,
        pub explored: Option<Vec<[i32; 2]>>,
        #[serde(default)]
        pub events: Vec<EventIn>,
        pub controls: Option<ControlsAfterIn>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ControlsAfterIn {
        pub selection: ItemName,
        pub one_shot: Shot,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields, default)]
    pub struct ShownIn {
        pub energy: u16,
        pub missiles: u16,
        pub super_missiles: u16,
        pub power_bombs: u16,
        pub selection: ItemName,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ShownAfterIn {
        pub energy: Option<u16>,
        pub missiles: Option<u16>,
        pub super_missiles: Option<u16>,
        pub power_bombs: Option<u16>,
        pub selection: Option<ItemName>,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    pub struct InputsIn {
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
    pub struct AtStartIn {
        pub missiles: Option<[u16; 2]>,
        pub super_missiles: Option<[u16; 2]>,
        pub power_bombs: Option<[u16; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct DroppedIn {
        pub what: DropWhatIn,
        pub when: Option<DropWhenIn>,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum DropWhatIn {
        Selection,
        OneShot,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum DropWhenIn {
        BeforeStatusBar,
        AfterStatusBar,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct NewAreaIn {
        pub explored: Vec<[i32; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct MiniMapIn {
        pub runs: Option<bool>,
        pub turned_on: Option<bool>,
        pub mother_brain_falls: Option<bool>,
        pub position: Option<[u16; 2]>,
        pub room: Option<RoomIn>,
        pub map: Option<MapIn>,
        pub boss: Option<BossName>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct RoomIn {
        pub cell: [i32; 2],
        pub blocks: Option<[u16; 2]>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct MapIn {
        #[serde(default)]
        pub collected: MapPossession,
        #[serde(default)]
        pub pictures: BTreeMap<MapPlaceIn, PictureIn>,
        #[serde(default)]
        pub charted: Vec<[i32; 2]>,
        #[serde(default)]
        pub beyond: BTreeMap<BeyondPlaceIn, PictureIn>,
    }

    #[derive(Deserialize, Default, Clone, Copy)]
    pub enum ItemName {
        #[default]
        None,
        Missiles,
        SuperMissiles,
        PowerBombs,
        GrappleBeam,
        XRayScope,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum Equipment {
        GrappleBeam,
        XRayScope,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum SelectIn {
        Pressed,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum CancelIn {
        Pressed,
        Held,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum MuteIn {
        None,
        Grapple,
        SpinJump,
        TimeStopped,
        WallJump,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub enum BossName {
        Kraid,
        Draygon,
        Crocomire,
        Phantoon,
        RidleyInNorfair,
        RidleyInCeres,
    }

    #[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    #[serde(try_from = "String")]
    pub struct PlaceIn<const COLUMNS: i32, const ROWS: i32> {
        column: i32,
        row: i32,
    }

    impl<const COLUMNS: i32, const ROWS: i32> PlaceIn<COLUMNS, ROWS> {
        pub const fn place(self) -> Place {
            Pair {
                x: self.column,
                y: self.row,
            }
        }
    }

    impl<const COLUMNS: i32, const ROWS: i32> TryFrom<String> for PlaceIn<COLUMNS, ROWS> {
        type Error = String;
        fn try_from(text: String) -> Result<Self, String> {
            let bad = || format!("no place {text} on a grid of {COLUMNS} columns by {ROWS} rows");
            let (column, row) = text.split_once(',').ok_or_else(bad)?;
            let column: i32 = column.trim().parse().map_err(|_| bad())?;
            let row: i32 = row.trim().parse().map_err(|_| bad())?;
            match ((0..COLUMNS).contains(&column), (0..ROWS).contains(&row)) {
                (true, true) => Ok(Self { column, row }),
                _ => Err(bad()),
            }
        }
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(try_from = "String")]
    pub struct PictureIn(pub Look);

    impl TryFrom<String> for PictureIn {
        type Error = String;
        fn try_from(text: String) -> Result<Self, String> {
            let split = text
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(text.len());
            let (number, flips) = text
                .split_at_checked(split)
                .ok_or_else(|| format!("no picture {text}"))?;
            Ok(Self(look(number, flips)?))
        }
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(try_from = "String")]
    pub struct TileIn(pub Tile);

    impl TryFrom<String> for TileIn {
        type Error = String;
        fn try_from(text: String) -> Result<Self, String> {
            let bad = || format!("bad cell {text}");
            let (number, rest) = text.split_once(':').ok_or_else(bad)?;
            let (colours, flips) = rest.split_at_checked(1).ok_or_else(bad)?;
            let colours = colours.parse().map_err(|_| bad())?;
            let colours = ColourSet::new(colours).ok_or_else(bad)?;
            Ok(Self(Tile::new(look(number, flips)?, colours)))
        }
    }

    fn look(number: &str, flips: &str) -> Result<Look, String> {
        let no_picture = || format!("no picture {number}");
        let picture = u16::from_str_radix(number, 16).map_err(|_| no_picture())?;
        let picture = Picture::new(picture).ok_or_else(no_picture)?;
        Ok(Look {
            picture,
            flip: flip(flips)?,
        })
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(try_from = "String")]
    pub struct HudRowIn(pub [Tile; 32]);

    impl TryFrom<String> for HudRowIn {
        type Error = String;
        fn try_from(text: String) -> Result<Self, String> {
            let cells = text
                .split_whitespace()
                .map(|cell| TileIn::try_from(cell.to_owned()).map(|tile| tile.0))
                .collect::<Result<Vec<_>, _>>()?;
            let count = cells.len();
            cells
                .try_into()
                .map(Self)
                .map_err(|_| format!("a HUD row of {count} cells"))
        }
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(try_from = "String")]
    pub struct EventIn(pub HudEvent);

    impl TryFrom<String> for EventIn {
        type Error = String;
        fn try_from(text: String) -> Result<Self, String> {
            let item = match text.strip_prefix("Switched:") {
                Some(item) => item,
                None if text == "Click" => return Ok(Self(HudEvent::Click)),
                None => return Err(format!("unknown event {text}")),
            };
            let item = ItemName::deserialize(
                serde::de::IntoDeserializer::<serde::de::value::Error>::into_deserializer(item),
            )
            .map_err(|_| format!("unknown item in {text}"))?;
            Ok(Self(HudEvent::Switched { item: item.item() }))
        }
    }

    impl ItemName {
        pub const fn item(self) -> Option<Selectable> {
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

    fn flip(letters: &str) -> Result<Flip, String> {
        match letters {
            "" => Ok(Flip::None),
            "h" => Ok(Flip::Across),
            "v" => Ok(Flip::Down),
            "hv" => Ok(Flip::Both),
            other => Err(format!("bad flips {other}")),
        }
    }
}

mod convert {

    use std::collections::BTreeMap;

    use enum_map::{EnumMap, enum_map};
    use hud::{
        Alternation, Ammo, BegunCountdown, Boss, CancelButton, ColourSet, Controls, Countdown,
        CountdownAge, CountdownExpiry, CountdownInputs, CountdownPicture, CountdownPlace,
        CountdownRuns, Digit, Draw, Dropped, Figure, FigurePieces, FinishedFrames, FrameCount,
        FrameInputs, FrameOutputs, HerMap, HudEvent, HudGrid, HudPictures, HudState, Icons, Look,
        MapCellSet, MapPictures, MiniMapInputs, MiniMapPower, MovedBy, NewArea, NewFileHud,
        OpeningFrame, OpeningPreview, OutOfPlayInputs, Pair, PassageDraws, PicturePlace, Pieces,
        Place, PlacedFigure, PreviewCell, Room, Rules, Screen, SelectButton, Selectable, Selection,
        Shown, StartTime, StockAtStart, Tile, TimeLeft,
    };
    use hud::{ItemControlAnswer, ItemControlOutcome};
    use serde::de::DeserializeOwned;
    use types::supplies::{Reserve, ReserveMode, Stock, Supplies};
    use types::{Facing, WholeEnergy};

    use super::shape::{
        ItemControlsIn, ItemOutcomeIn, MapPossession, Power, SelectionIn, SelectionModeIn, Shot,
        Switch,
    };

    use super::shape::{
        AfterIn, AtStartIn, BeforeIn, BegunIn, BossName, BossScreensIn, CancelIn,
        CountdownExpected, CountdownFrameIn, CountdownIn, CountdownPictureIn, CountdownStepIn,
        CurrentCountdownIn, DormantIn, DrawIn, DropWhatIn, DropWhenIn, DroppedIn, Equipment,
        FigureName, FiguresIn, HudPlaceIn, IconsIn, InputsIn, ItemName, LayoutIn, MapIn, MiniMapIn,
        MovedByIn, MuteIn, OpeningPlaceIn, PictureIn, PicturesIn, PlaceIn, PlacedFigureIn,
        PlacingIn, PreviewPlaceIn, RoomIn, RulesIn, SelectIn, ShownIn, ShownPictureIn, StartupIn,
        StartupObservedIn, StepIn, TileIn, UnshownIn, VectorFile, VectorIn,
    };

    const HUD_ROWS: i32 = 3;
    const HUD_COLUMNS: i32 = 32;
    const MAP_COLUMNS: i32 = 64;
    const MAP_ROWS: i32 = 32;

    enum Step<'a> {
        FrameOfPlay(FrameInputs),
        OutOfPlay(OutOfPlayInputs<'a>),
        BossEncountered(Boss, Place),
    }

    impl Step<'_> {
        fn take(
            &self,
            state: &mut HudState,
            content: hud::HudContent<'_>,
        ) -> Result<(Vec<HudEvent>, Option<Selection>), String> {
            let mut blank_the_map =
                |boss, room| state.boss_blanks_the_map(content.look, boss, room);
            let mut frame = None;
            match self {
                Self::FrameOfPlay(inputs) => frame = Some(inputs),
                Self::OutOfPlay(inputs) => _ = state.out_of_play(inputs),
                &Self::BossEncountered(boss, room) => blank_the_map(boss, room),
            }
            let played = frame
                .map(|inputs| state.frame_of_play(content, inputs))
                .transpose()
                .map_err(|refused| format!("frame refused: {refused:?}"))?;
            match played {
                Some(FrameOutputs {
                    selection_after_controls,
                    events,
                    ..
                }) => Ok((events, Some(selection_after_controls))),
                None => Ok((Vec::new(), None)),
            }
        }
    }

    pub fn load() -> Result<VectorFile, String> {
        load_text(&vector_file::read("interface-hud")?)
    }

    pub fn load_changed(from: &str, to: &str) -> Result<VectorFile, String> {
        let text = vector_file::read("interface-hud")?;
        assert!(text.contains(from), "the file holds no {from}");
        load_text(&text.replacen(from, to, 1))
    }

    fn load_text(text: &str) -> Result<VectorFile, String> {
        toml::from_str(text).map_err(|error| error.to_string())
    }

    pub fn pictures(pictures: &PicturesIn) -> HudPictures {
        let IconsIn {
            missiles,
            super_missiles,
            power_bombs,
            grapple_beam,
            x_ray_scope,
        } = &pictures.icons;
        HudPictures {
            blank: pictures.blank.0.picture,
            digits: pictures.digits.map(|digit| digit.0),
            full_tank: pictures.full_tank.0,
            empty_tank: pictures.empty_tank.0,
            reserve_sign: rows(&pictures.reserve_sign),
            icons: Icons {
                missiles: rows(missiles),
                super_missiles: rows(super_missiles),
                power_bombs: rows(power_bombs),
                grapple_beam: rows(grapple_beam),
                x_ray_scope: rows(x_ray_scope),
            },
            map_blank: pictures.map_blank.0,
            diagonal: pictures.diagonal.0.picture,
        }
    }

    fn rows<const ACROSS: usize, const DOWN: usize>(
        rows: &[[PictureIn; ACROSS]; DOWN],
    ) -> [[Look; ACROSS]; DOWN] {
        rows.map(|row| row.map(|picture| picture.0))
    }

    impl VectorIn {
        pub fn run(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            match (self.step, self.frame) {
                (StepIn::Frame, None) => self.run_at_every_frame(pictures),
                (_, frame) => self.run_at(frame.map(FrameCount), pictures),
            }
        }

        fn run_at_every_frame(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            let first_failing = (0..=u8::MAX)
                .map(|frame| (frame, self.run_at(Some(FrameCount(frame)), pictures)))
                .find(|(_, run)| !matches!(run, Ok(problems) if problems.is_empty()));
            match first_failing {
                None => Ok(Vec::new()),
                Some((frame, run)) => Ok(run?
                    .into_iter()
                    .map(|problem| format!("at frame {frame}: {problem}"))
                    .collect()),
            }
        }

        fn run_at(
            &self,
            frame: Option<FrameCount>,
            pictures: &HudPictures,
        ) -> Result<Vec<String>, String> {
            let before = state(&self.before, pictures)?;
            let rules = rules(self.rules.as_ref());
            let map = her_map(self.inputs.mini_map.as_ref(), pictures)?;
            let new_area = self
                .inputs
                .new_area
                .as_ref()
                .map(|area| cell_set(&area.explored))
                .transpose()?;
            let step = self.step(frame, new_area.as_ref())?;
            let mut after = before.clone();
            let (events, after_controls) = step.take(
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
            let expected_events: Vec<HudEvent> = self.after.events.iter().map(|e| e.0).collect();
            let mut problems = differences(&expected, &after, &expected_events, &events);
            let expected_controls = match (after_controls, self.after.controls.as_ref()) {
                (None, Some(_)) => return Err("only a Frame step has controls".to_owned()),
                (None, None) => None,
                (Some(_), None) => Some(expected.selection),
                (Some(_), Some(given)) => Some(selection(given.selection.item(), given.one_shot)?),
            };
            match after_controls {
                same if same == expected_controls => (),
                different => problems.push(format!(
                    "selection after the controls: expected {expected_controls:?}, got \
                     {different:?}"
                )),
            }
            Ok(problems)
        }

        fn step<'a>(
            &self,
            frame: Option<FrameCount>,
            new_area: Option<&'a MapCellSet>,
        ) -> Result<Step<'a>, String> {
            let inputs = &self.inputs;
            match (self.step, frame) {
                (StepIn::Frame, Some(frame)) => frame_inputs(frame, inputs).map(Step::FrameOfPlay),
                (StepIn::Frame, None) => Err("a Frame step has a frame".to_owned()),
                (StepIn::BossEvent, None) => boss_event(inputs),
                (StepIn::OutOfPlay, None) => out_of_play(inputs, new_area).map(Step::OutOfPlay),
                (_, Some(_)) => Err("only a Frame step has a frame".to_owned()),
            }
        }
    }

    impl CountdownIn {
        pub fn run(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            let mut hud = countdown_fixture(pictures)?;
            hud.countdown = current_countdown(&self.before)?;
            let mut problems = play_frames(self, &mut hud, pictures)?;
            let after = current_countdown(&self.after)?;
            match hud.countdown {
                same if same == after => (),
                different => problems.push(format!(
                    "countdown after: expected {after:?}, got {different:?}"
                )),
            }
            Ok(problems)
        }
    }

    fn play_frames(
        case: &CountdownIn,
        hud: &mut HudState,
        pictures: &HudPictures,
    ) -> Result<Vec<String>, String> {
        let map = HerMap {
            pictures: MapPictures::filled(pictures.map_blank),
            charted: MapCellSet::default(),
        };
        let energy = case.energy.unwrap_or(WholeEnergy::ZERO);
        let capacity = WholeEnergy::new(COUNTDOWN_CAPACITY).ok_or("capacity out of range")?;
        let energy_inputs = InputsIn {
            energy: Some([energy, capacity]),
            facing: Some(Facing::Screen),
            ..InputsIn::default()
        };
        let mut inputs = frame_inputs(FrameCount(0), &energy_inputs)?;
        let mut problems = Vec::new();
        let mut refused = false;
        for (index, frame) in case.frames.iter().enumerate() {
            let played = match (refused, frame.step) {
                (true, _) => return Err(format!("frame {index} follows a refused frame")),
                (false, None) => play_frame(hud, frame, &mut inputs, (pictures, &map))?,
                (false, Some(CountdownStepIn::OutOfPlay)) => Some(passage_step(hud, frame)?),
            };
            refused = played.is_none();
            let expected = frame_outputs(frame)?;
            match played {
                same if same == expected => (),
                different => problems.push(format!(
                    "frame {index}: expected {expected:?}, got {different:?}"
                )),
            }
        }
        if refused != (case.expected == CountdownExpected::Unsupported) {
            problems.push(format!("expected {:?}, refused: {refused}", case.expected));
        }
        Ok(problems)
    }

    impl StartupIn {
        pub fn run(&self, pictures: &HudPictures) -> Result<Vec<String>, String> {
            let rules = rules(self.rules.as_ref());
            let opening = opening_frame(self.opening_fill.0, &self.opening)?;
            let preview = opening_preview(&self.preview)?;
            let [now, capacity] = self.energy;
            let NewFileHud { upper_row, state } = HudState::new_file(
                hud::HudLook {
                    rules: &rules,
                    pictures,
                },
                hud::OpeningHud {
                    opening: &opening,
                    preview: &preview,
                    frame: FrameCount(self.frame),
                },
                now,
                &fresh_supplies(capacity),
            );
            let after = &self.after;
            let expected = HudState {
                grid: with_cells(opening.lower_rows, &after.replaced),
                shown: shown(&after.shown),
                selection: selection(after.selection.item(), after.one_shot)?,
                explored: cell_set(&after.explored)?,
                mini_map: power(after.mini_map_off),
                countdown: current_countdown(&after.countdown)?,
            };
            let mut problems = differences(&expected, &state, &[], &[]);
            match upper_row {
                row if (row == opening.upper_row) == bool::from(after.upper_row_equal) => (),
                row => problems.push(format!(
                    "upper row: expected equal {}, got {row:?}",
                    bool::from(after.upper_row_equal)
                )),
            }
            Ok(problems)
        }
    }

    pub fn setup_then_quiet_frame(
        case: &StartupIn,
        pictures: &HudPictures,
    ) -> Result<(HudState, HudState), String> {
        let opening = opening_frame(case.opening_fill.0, &case.opening)?;
        let preview = opening_preview(&case.preview)?;
        let [now, capacity] = case.energy;
        let rules = rules(case.rules.as_ref());
        let setup = HudState::new_file(
            hud::HudLook {
                rules: &rules,
                pictures,
            },
            hud::OpeningHud {
                opening: &opening,
                preview: &preview,
                frame: FrameCount(case.frame),
            },
            now,
            &fresh_supplies(capacity),
        )
        .state;
        let map = HerMap {
            pictures: MapPictures::filled(pictures.map_blank),
            charted: MapCellSet::default(),
        };
        let quiet = InputsIn {
            energy: Some(case.energy),
            ..InputsIn::default()
        };
        let mut played = setup.clone();
        played
            .frame_of_play(
                hud::HudContent {
                    look: hud::HudLook {
                        rules: &rules,
                        pictures,
                    },
                    map: &map,
                },
                &frame_inputs(FrameCount(0), &quiet)?,
            )
            .map_err(|refused| format!("frame refused: {refused:?}"))?;
        Ok((setup, played))
    }

    fn opening_frame(
        fill: Tile,
        cells: &BTreeMap<OpeningPlaceIn, TileIn>,
    ) -> Result<OpeningFrame, String> {
        let mut opening = OpeningFrame {
            upper_row: [fill; 32],
            lower_rows: HudGrid::filled(fill),
        };
        for (place, tile) in cells {
            let Pair { x, y } = place.place();
            let column = usize::try_from(x).map_err(|_| format!("no column {x}"))?;
            match y {
                0 => opening.upper_row[column] = tile.0,
                row => opening.lower_rows.set(
                    Pair {
                        x,
                        y: row.saturating_sub(1),
                    },
                    tile.0,
                ),
            }
        }
        Ok(opening)
    }

    fn opening_preview(
        cells: &BTreeMap<PreviewPlaceIn, PictureIn>,
    ) -> Result<OpeningPreview, String> {
        let mut preview = [[PreviewCell::Empty; 5]; 3];
        for (place, picture) in cells {
            let Pair { x, y } = place.place();
            let index = |n: i32| usize::try_from(n).map_err(|_| format!("no preview cell {n}"));
            preview[index(y)?][index(x)?] = PreviewCell::Shows(picture.0);
        }
        Ok(preview)
    }

    impl StartupObservedIn {
        fn recorded(&self, grid: &HudGrid) -> Result<HudState, String> {
            Ok(HudState {
                grid: *grid,
                shown: shown(&self.shown),
                selection: selection(self.selection.item(), self.one_shot)?,
                explored: cell_set(&self.explored)?,
                mini_map: power(self.mini_map_off),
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

    pub fn check_startup_observed(
        observed: &[StartupObservedIn],
        pictures: &HudPictures,
    ) -> Result<Vec<String>, String> {
        let mut problems = Vec::new();
        let setup = observed
            .iter()
            .find(|record| record.held_through.is_some())
            .ok_or("no record of the setup")?;
        if let Some(record) = observed.iter().find(|record| {
            record.before >= record.after
                || matches!(record.held_through, Some(held) if held < record.after)
        }) {
            return Err(format!("{}: its cuts are out of order", record.id));
        }
        let model = setup_from_record(setup, pictures)?;
        let recorded = setup.recorded(&model.grid)?;
        if model != recorded {
            problems.extend(
                differences(&recorded, &model, &[], &[])
                    .into_iter()
                    .map(|problem| format!("{}: {problem}", setup.id)),
            );
        }
        let colours = StartupObservedIn::window_colours(&model.grid);
        let expected = setup.preview_colours.map(|row| row.map(Some));
        if colours != expected {
            problems.push(format!(
                "{}: window colours: expected {expected:?}, got {colours:?}",
                setup.id
            ));
        }
        for play in observed
            .iter()
            .filter(|record| record.held_through.is_none())
        {
            match setup.held_through {
                Some(held) if held == play.before => (),
                Some(_) | None => problems.push(format!(
                    "{}: doesn't begin where the setup is held to",
                    play.id
                )),
            }
            let mut carried = setup.recorded(&model.grid)?;
            carried.explored = cell_set(&play.explored)?;
            match play.recorded(&model.grid)? {
                recorded if recorded == carried => (),
                _ => problems.push(format!(
                    "{}: the setup's State isn't carried into play",
                    play.id
                )),
            }
        }
        Ok(problems)
    }

    fn setup_from_record(
        setup: &StartupObservedIn,
        pictures: &HudPictures,
    ) -> Result<HudState, String> {
        let rules = Rules::reference();
        let mut preview = [[PreviewCell::Empty; 5]; 3];
        let mut lit = false;
        let cells = preview
            .iter_mut()
            .zip(&setup.preview_colours)
            .flat_map(|(row, colours)| row.iter_mut().zip(colours));
        for (cell, colour) in cells {
            match colour.number() {
                EXPLORED_COLOURS => *cell = PreviewCell::Shows(pictures.map_blank),
                CHARTED_COLOURS => (),
                BLINK_COLOURS => lit = true,
                other => return Err(format!("{}: no window colours {other}", setup.id)),
            }
        }
        let frame = if lit {
            FrameCount(0)
        } else {
            FrameCount(rules.her_blink.frames_each_way)
        };
        let blank = pictures.blank_cell();
        let opening = OpeningFrame {
            upper_row: [blank; 32],
            lower_rows: HudGrid::filled(blank),
        };
        let energy = WholeEnergy::new(setup.shown.energy)
            .ok_or_else(|| format!("{}: energy out of range", setup.id))?;
        let hud = HudState::new_file(
            hud::HudLook {
                rules: &rules,
                pictures,
            },
            hud::OpeningHud {
                opening: &opening,
                preview: &preview,
                frame,
            },
            energy,
            &fresh_supplies(energy),
        );
        Ok(hud.state)
    }

    type StepOutputs = (Option<CountdownExpiry>, CountdownPicture);

    fn play_frame(
        hud: &mut HudState,
        frame: &CountdownFrameIn,
        inputs: &mut FrameInputs,
        (pictures, map): (&HudPictures, &HerMap),
    ) -> Result<Option<StepOutputs>, String> {
        if frame.sprites.is_some() || frame.drawn.is_some() {
            return Err("only a step outside play has sprites or drawn".to_owned());
        }
        let scene = frame.scene.ok_or("a frame of play has a scene")?;
        inputs.moved_by = moved_by(frame.moved_by);
        let Some(runs) = model_value::<CountdownRuns>(&format!("{scene:?}")) else {
            return Ok(None);
        };
        let start = frame
            .start
            .map(|[minutes, seconds]| {
                StartTime::new(minutes, seconds)
                    .ok_or_else(|| format!("no start at {minutes}:{seconds}"))
            })
            .transpose()?;
        inputs.countdown = CountdownInputs {
            runs,
            start,
            finished: FinishedFrames(frame.finished.unwrap_or(0)),
        };
        let before = hud.clone();
        let result = hud.frame_of_play(
            hud::HudContent {
                look: hud::HudLook {
                    rules: &Rules::reference(),
                    pictures,
                },
                map,
            },
            inputs,
        );
        if result.is_err() && *hud != before {
            return Err("a refused frame changed the State".to_owned());
        }
        Ok(result
            .ok()
            .map(|outputs| (Some(outputs.countdown.expiry), outputs.countdown.picture)))
    }

    fn passage_step(hud: &mut HudState, frame: &CountdownFrameIn) -> Result<StepOutputs, String> {
        let CountdownFrameIn {
            step: Some(CountdownStepIn::OutOfPlay),
            scene: None,
            finished: None,
            start: None,
            moved_by: None,
            sprites,
            drawn,
            answer: None,
            picture: _,
        } = frame
        else {
            return Err(
                "a step outside play has no scene, finished, start, moved_by or answer".to_owned(),
            );
        };
        let before = hud.clone();
        let picture = hud.out_of_play(&OutOfPlayInputs {
            mini_map_turned_on: hud::MiniMapWake::Unchanged,
            new_area: NewArea::SameArea,
            dropped: Dropped::Nothing,
            doors_draw: doors_draw(*sprites, *drawn),
        });
        if *hud != before {
            return Err("a step outside play changed the State".to_owned());
        }
        Ok((None, picture))
    }

    fn doors_draw(sprites: Option<bool>, drawn: Option<bool>) -> PassageDraws {
        PassageDraws::from_publications((drawn.unwrap_or(false), sprites.unwrap_or(true)))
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
            (None, Some(expiry), Some(picture)) => {
                Ok(Some((Some(expiry), countdown_picture(picture)?)))
            }
            (Some(CountdownStepIn::OutOfPlay), None, Some(picture)) => {
                Ok(Some((None, countdown_picture(picture)?)))
            }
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
            CountdownPictureIn::Shown(ShownPictureIn {
                place: [x, y],
                time,
            }) => {
                let time = time_left(*time)?;
                Ok(PicturePlace::new(Pair { x: *x, y: *y })
                    .map(|place| CountdownPicture::Shown { place, time }))
            }
        }
    }

    pub fn figure_pieces(given: &FiguresIn) -> FigurePieces {
        FigurePieces {
            time: Pieces(given.time),
            digits: EnumMap::from_array(given.digits.map(Pieces)),
        }
    }

    fn figure(name: FigureName) -> Result<Figure, String> {
        let digit = match name {
            FigureName::Time => return Ok(Figure::Time),
            FigureName::Digit0 => 0,
            FigureName::Digit1 => 1,
            FigureName::Digit2 => 2,
            FigureName::Digit3 => 3,
            FigureName::Digit4 => 4,
            FigureName::Digit5 => 5,
            FigureName::Digit6 => 6,
            FigureName::Digit7 => 7,
            FigureName::Digit8 => 8,
            FigureName::Digit9 => 9,
        };
        Digit::new(digit)
            .map(Figure::Digit)
            .ok_or_else(|| format!("no digit {digit}"))
    }

    type Laid = Option<(Vec<PlacedFigure>, u8, Draw)>;

    impl LayoutIn {
        pub fn run(&self, file_pieces: &FigurePieces) -> Result<Vec<String>, String> {
            let pieces = match (&self.figure_pieces, file_pieces) {
                (Some(given), _) => figure_pieces(given),
                (None, &file_pieces) => file_pieces,
            };
            let expected = self.expected_layout()?;
            let refusal_expected = self.expected == Some(CountdownExpected::Unsupported);
            let picture = picture_if_placed(&self.picture)?;
            let (picture, mut problems) = match (picture, refusal_expected, &expected) {
                (None, _, Some(_)) => return Err("a refused picture has no figures".into()),
                (None, true, None) => return Ok(Vec::new()),
                (None, false, None) => return Ok(vec!["the picture was refused".to_owned()]),
                (Some(picture), true, _) => (picture, vec!["expected the picture refused".into()]),
                (Some(picture), false, _) => (picture, Vec::new()),
            };
            let laid: Laid = picture
                .layout(&pieces)
                .map(|laid| (laid.figures.to_vec(), laid.colours.number(), laid.draw));
            match laid {
                same if same == expected => (),
                different => problems.push(format!("expected {expected:?}, got {different:?}")),
            }
            Ok(problems)
        }

        fn expected_layout(&self) -> Result<Laid, String> {
            let given = (self.figures.as_slice(), self.colours, self.draw.as_ref());
            let (colours, count) = match given {
                ([], None, None) => return Ok(None),
                (
                    [_, ..],
                    Some(colours),
                    Some(DrawIn {
                        placing: PlacingIn::Capped,
                        count,
                    }),
                ) => (colours, *count),
                _ => return Err("a layout gives its figures, colours and draw, or none".into()),
            };
            let figures = self
                .figures
                .iter()
                .map(placed_figure)
                .collect::<Result<_, String>>()?;
            Ok(Some((figures, colours, Draw::Capped(Pieces(count)))))
        }
    }

    fn placed_figure(given: &PlacedFigureIn) -> Result<PlacedFigure, String> {
        let PlacedFigureIn {
            figure: name,
            at: [x, y],
        } = given;
        Ok(PlacedFigure {
            figure: figure(*name)?,
            at: Pair { x: *x, y: *y },
        })
    }

    fn current_countdown(given: &CurrentCountdownIn) -> Result<Countdown, String> {
        let BegunIn { time, age, place } = match given {
            CurrentCountdownIn::Dormant(DormantIn::Dormant) => return Ok(Countdown::Dormant),
            CurrentCountdownIn::Begun(begun) => begun,
        };
        let [x, y] = place.map(u16::from_be_bytes);
        Ok(Countdown::Begun(BegunCountdown {
            time_left: time_left(*time)?,
            age: CountdownAge::new(*age).ok_or_else(|| format!("no countdown age {age}"))?,
            place: CountdownPlace::new(Pair { x, y })
                .ok_or_else(|| format!("no countdown place {place:?}"))?,
        }))
    }

    fn time_left([minutes, seconds, hundredths]: [u8; 3]) -> Result<TimeLeft, String> {
        TimeLeft::new(minutes, seconds, hundredths)
            .ok_or_else(|| format!("no time left {minutes}'{seconds}\"{hundredths}"))
    }

    const COUNTDOWN_CAPACITY: u16 = 1499;

    fn model_value<T: DeserializeOwned>(name: &str) -> Option<T> {
        T::deserialize(
            serde::de::IntoDeserializer::<serde::de::value::Error>::into_deserializer(name),
        )
        .ok()
    }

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
        hud.shown.energy = 299;
        hud.shown.ammo =
            enum_map! { Ammo::Missiles => 5, Ammo::SuperMissiles => 99, Ammo::PowerBombs => 7 };
        hud.shown.highlighted = Some(Selectable::XRayScope);
        hud.selection = Selection::OneShot(Selectable::GrappleBeam);
        for cell in [
            Pair { x: 31, y: 30 },
            Pair { x: 32, y: 31 },
            Pair { x: 63, y: 31 },
        ] {
            hud.explored.set(cell, true);
        }
        hud.mini_map = MiniMapPower::Off;
        Ok(hud)
    }

    fn rules(given: Option<&RulesIn>) -> Rules {
        let mut rules = Rules::reference();
        let Some(given) = given else {
            return rules;
        };
        if let Some(frames_each_way) = given.one_shot_flash {
            rules.one_shot_flash = Alternation { frames_each_way };
        }
        if let Some(frames_each_way) = given.her_blink {
            rules.her_blink = Alternation { frames_each_way };
        }
        for (boss, screens) in given.boss_screens.iter().flat_map(boss_screens) {
            rules.boss_screens[boss] = screens;
        }
        rules
    }

    fn boss_screens(given: &BossScreensIn) -> impl Iterator<Item = (Boss, Vec<Screen>)> + '_ {
        let BossScreensIn {
            kraid,
            draygon,
            crocomire,
            phantoon,
            mother_brain,
            ridley_in_norfair,
            ridley_in_ceres,
        } = given;
        [
            (Boss::Kraid, kraid),
            (Boss::Draygon, draygon),
            (Boss::Crocomire, crocomire),
            (Boss::Phantoon, phantoon),
            (Boss::MotherBrain, mother_brain),
            (Boss::RidleyInNorfair, ridley_in_norfair),
            (Boss::RidleyInCeres, ridley_in_ceres),
        ]
        .into_iter()
        .filter_map(|(boss, screens)| {
            let screens = screens.as_ref()?.iter().map(|&[x, y]| Screen { x, y });
            Some((boss, screens.collect()))
        })
    }

    fn boss_event(inputs: &InputsIn) -> Result<Step<'static>, String> {
        let InputsIn {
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
            dropped: None,
            new_area: None,
            collected: None,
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
        } = inputs
        else {
            return Err("a BossEvent's only inputs are mini_map's room cell and boss".to_owned());
        };
        let boss = match boss {
            BossName::Kraid => Boss::Kraid,
            BossName::Draygon => Boss::Draygon,
            BossName::Crocomire => Boss::Crocomire,
            BossName::Phantoon => Boss::Phantoon,
            BossName::RidleyInNorfair => Boss::RidleyInNorfair,
            BossName::RidleyInCeres => Boss::RidleyInCeres,
        };
        Ok(Step::BossEncountered(boss, point(*cell)))
    }

    fn out_of_play<'a>(
        inputs: &InputsIn,
        new_area: Option<&'a MapCellSet>,
    ) -> Result<OutOfPlayInputs<'a>, String> {
        let refused = || {
            "an OutOfPlay step's only inputs are mini_map's turned_on, new_area and dropped \
             without its when"
                .to_owned()
        };
        let InputsIn {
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
            dropped,
            new_area: _,
            collected: None,
            mini_map,
        } = inputs
        else {
            return Err(refused());
        };
        let mini_map_turned_on = match mini_map {
            None => false,
            Some(MiniMapIn {
                runs: None,
                turned_on,
                mother_brain_falls: None,
                position: None,
                room: None,
                map: None,
                boss: None,
            }) => turned_on.unwrap_or(false),
            Some(_) => return Err(refused()),
        };
        let dropped = match dropped {
            None => Dropped::Nothing,
            Some(DroppedIn { what, when: None }) => drop_of(*what),
            Some(DroppedIn { when: Some(_), .. }) => return Err(refused()),
        };
        Ok(OutOfPlayInputs {
            mini_map_turned_on: mini_map_turned_on.into(),
            new_area: new_area_of(new_area),
            dropped,
            doors_draw: doors_draw(None, None),
        })
    }

    fn new_area_of(explored: Option<&MapCellSet>) -> NewArea<'_> {
        let Some(explored) = explored else {
            return NewArea::SameArea;
        };
        NewArea::Entered(explored)
    }

    const fn drop_of(what: DropWhatIn) -> Dropped {
        match what {
            DropWhatIn::Selection => Dropped::Selection,
            DropWhatIn::OneShot => Dropped::OneShotItemAlone,
        }
    }

    fn frame_drops(dropped: Option<&DroppedIn>) -> (Dropped, Dropped) {
        match dropped {
            None => (Dropped::Nothing, Dropped::Nothing),
            Some(DroppedIn {
                what,
                when: None | Some(DropWhenIn::BeforeStatusBar),
            }) => (drop_of(*what), Dropped::Nothing),
            Some(DroppedIn {
                what,
                when: Some(DropWhenIn::AfterStatusBar),
            }) => (Dropped::Nothing, drop_of(*what)),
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
            ammunition: enum_map! { _ => Stock::EMPTY },
        }
    }

    fn frame_inputs(frame: FrameCount, inputs: &InputsIn) -> Result<FrameInputs, String> {
        if inputs.new_area.is_some() {
            return Err("only an OutOfPlay step has a new_area".to_owned());
        }
        let [now, capacity] = inputs.energy.ok_or("a Frame step has an energy")?;
        let stock = |stock: Option<[u16; 2]>| {
            let [count, capacity] = stock.unwrap_or([0, 0]);
            Stock { count, capacity }
        };
        let reserve = inputs.reserve.unwrap_or(WholeEnergy::ZERO);
        let supplies = Supplies {
            energy_capacity: capacity,
            reserve: Reserve {
                energy: reserve,
                capacity: reserve,
                mode: inputs.reserve_mode.unwrap_or(ReserveMode::NoTank),
            },
            ammunition: enum_map! {
                Ammo::Missiles => stock(inputs.missiles),
                Ammo::SuperMissiles => stock(inputs.super_missiles),
                Ammo::PowerBombs => stock(inputs.power_bombs),
            },
        };
        let (mini_map, mother_brain_falls) = mini_map_inputs(inputs.mini_map.as_ref())?;
        let (dropped_before_status_bar, dropped_after_status_bar) =
            frame_drops(inputs.dropped.as_ref());
        Ok(FrameInputs {
            frame,
            stock_at_start: stock_at_start(inputs, &supplies.ammunition),
            moved_by: moved_by(inputs.moved_by),
            controls: controls(inputs),
            mini_map,
            mother_brain_falls: mother_brain_falls.into(),
            energy: now,
            supplies,
            collected: inputs.collected.unwrap_or(ItemName::None).item(),
            click_context: match inputs.muted_by.unwrap_or(MuteIn::None) {
                MuteIn::None => hud::ClickContext::Unrestricted,
                MuteIn::Grapple => hud::ClickContext::Grapple,
                MuteIn::SpinJump => hud::ClickContext::Action(player::pose::Action::Spinning),
                MuteIn::TimeStopped => hud::ClickContext::TimeStopped,
                MuteIn::WallJump => hud::ClickContext::Action(player::pose::Action::WallJumping),
            },
            dropped_before_status_bar,
            dropped_after_status_bar,
            countdown: CountdownInputs {
                runs: CountdownRuns::MaintainCountdown,
                start: None,
                finished: FinishedFrames(0),
            },
        })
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
                Equipment::GrappleBeam => equipped[types::Item::GrappleBeam] = true,
                Equipment::XRayScope => equipped[types::Item::XRayScope] = true,
            }
        }
        StockAtStart {
            counts: enum_map! {
                Ammo::Missiles => count(Ammo::Missiles, given.missiles),
                Ammo::SuperMissiles => count(Ammo::SuperMissiles, given.super_missiles),
                Ammo::PowerBombs => count(Ammo::PowerBombs, given.power_bombs),
            },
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

    fn mini_map_inputs(mini_map: Option<&MiniMapIn>) -> Result<(MiniMapInputs, bool), String> {
        let idle = MiniMapIn {
            runs: Some(false),
            turned_on: None,
            mother_brain_falls: None,
            position: None,
            room: None,
            map: None,
            boss: None,
        };
        let mini_map = mini_map.unwrap_or(&idle);
        if mini_map.boss.is_some() {
            return Err("a Frame step names no boss".to_owned());
        }
        let runs = mini_map.runs.unwrap_or(true);
        let falls = mini_map.mother_brain_falls.unwrap_or(false);
        let no_room = RoomIn {
            cell: [0, 0],
            blocks: None,
        };
        let room = mini_map.room.as_ref();
        let &RoomIn { cell, blocks } = room.unwrap_or(&no_room);
        if runs && (!matches!((mini_map.position, blocks), (Some(_), Some(_)))) {
            return Err("a running mini-map has a position and a room's blocks".to_owned());
        }
        if falls && room.is_none() {
            return Err("Mother Brain's fall reads her room's cell".to_owned());
        }
        let [x, y] = mini_map.position.unwrap_or([0, 0]);
        let [across, down] = blocks.unwrap_or([0, 0]);
        let inputs = MiniMapInputs {
            runs: runs.into(),
            turned_on: mini_map.turned_on.unwrap_or(false).into(),
            position: Pair { x, y },
            room: Room {
                cell: point(cell),
                blocks: Pair { x: across, y: down },
            },
            map_collected: matches!(
                mini_map.map,
                Some(MapIn {
                    collected: MapPossession::Collected,
                    ..
                })
            )
            .into(),
        };
        Ok((inputs, falls))
    }

    fn her_map(mini_map: Option<&MiniMapIn>, pictures: &HudPictures) -> Result<HerMap, String> {
        let mut map = HerMap {
            pictures: MapPictures::filled(pictures.map_blank),
            charted: MapCellSet::default(),
        };
        let Some(MiniMapIn {
            map:
                Some(MapIn {
                    collected: _,
                    pictures: cells,
                    charted,
                    beyond,
                }),
            ..
        }) = mini_map
        else {
            return Ok(map);
        };
        lay_pictures(&mut map.pictures, cells, 0);
        lay_pictures(&mut map.pictures, beyond, MAP_COLUMNS);
        map.charted = cell_set(charted)?;
        Ok(map)
    }

    fn lay_pictures<const COLUMNS: i32, const ROWS: i32>(
        grid: &mut MapPictures,
        pictures: &BTreeMap<PlaceIn<COLUMNS, ROWS>, PictureIn>,
        shift: i32,
    ) {
        for (key, picture) in pictures {
            let at = key.place();
            grid.set(
                Pair {
                    x: at.x.saturating_add(shift),
                    y: at.y,
                },
                picture.0,
            );
        }
    }

    fn state(before: &BeforeIn, pictures: &HudPictures) -> Result<HudState, String> {
        let mut grid = HudGrid::filled(pictures.blank_cell());
        let cells = (0..)
            .zip(before.hud.iter().flatten())
            .flat_map(|(y, row)| (0..).zip(row.0).map(move |(x, tile)| (Pair { x, y }, tile)));
        for (at, tile) in cells {
            grid.set(at, tile);
        }
        Ok(HudState {
            grid,
            shown: shown(&before.shown),
            selection: selection(before.selection.item(), before.one_shot)?,
            explored: cell_set(&before.explored)?,
            mini_map: power(before.mini_map_off),
            countdown: hud::Countdown::Dormant,
        })
    }

    fn with_cells(mut grid: HudGrid, cells: &BTreeMap<HudPlaceIn, TileIn>) -> HudGrid {
        for (place, tile) in cells {
            grid.set(place.place(), tile.0);
        }
        grid
    }

    fn expected_state(after: &AfterIn, before: &HudState) -> Result<HudState, String> {
        let grid = with_cells(before.grid, &after.changed);
        let item = item_after(after.selection, before.selection.item());
        let one_shot_before = before.selection.one_shot().is_some().into();
        let one_shot = after.one_shot.unwrap_or(one_shot_before);
        let shown = shown_after(after.shown.as_ref(), before.shown);
        let selection = selection(item, one_shot)?;
        let explored = match &after.explored {
            Some(cells) => cell_set(cells)?,
            None => before.explored,
        };
        let mini_map_before = (before.mini_map == MiniMapPower::Off).into();
        let mini_map_off = after.mini_map_off.unwrap_or(mini_map_before);
        Ok(HudState {
            grid,
            shown,
            selection,
            explored,
            mini_map: power(mini_map_off),
            countdown: before.countdown,
        })
    }

    impl ItemControlsIn {
        pub fn check(&self) -> Result<(), String> {
            let mut selected = self.before.selection()?;
            let stock = StockAtStart {
                counts: EnumMap::from_fn(|ammo| match self.stock.get(&ammo) {
                    Some(&count) => count,
                    None => 0,
                }),
                equipped: types::Set::default(),
            };
            let (outcome, event) = selected.run_item_controls(
                self.decision,
                (
                    buttons_at_entry(self.select, self.cancel, self.facing),
                    moved_by(Some(self.moved_by)),
                ),
                stock,
            );
            let after = self.after.selection()?;
            let item = after.item();
            let expected_event = match self.switched {
                Switch::Switched => Some(HudEvent::Switched { item }),
                Switch::Unchanged => None,
            };
            assert_eq!(selected, after, "{}: selection after controls", self.id);
            assert_eq!(event, expected_event, "{}: switch event", self.id);
            self.check_later_drop(&mut selected)?;
            assert_eq!(outcome, self.outcome.expected(), "{}: outcome", self.id);
            Ok(())
        }

        fn check_later_drop(&self, selected: &mut Selection) -> Result<(), String> {
            let (drop, end) = match (self.later_drop, &self.end_selection) {
                (Some(drop), Some(end)) => (drop, end),
                (None, None) => return Ok(()),
                _ => return Err("a later drop and its end selection must be given together".into()),
            };
            selected.apply_drop(drop_of(drop));
            assert_eq!(
                *selected,
                end.selection()?,
                "{}: selection after drop",
                self.id
            );
            Ok(())
        }
    }

    impl SelectionIn {
        fn selection(&self) -> Result<Selection, String> {
            selection(
                self.item.unwrap_or(ItemName::None).item(),
                matches!(self.mode, Some(SelectionModeIn::OneShot)).into(),
            )
        }
    }

    impl ItemOutcomeIn {
        fn expected(&self) -> ItemControlOutcome {
            match *self {
                Self::Skipped => ItemControlOutcome::Skipped,
                Self::Ran {
                    eligible,
                    before,
                    after,
                } => ItemControlOutcome::Ran(ItemControlAnswer {
                    eligibility: eligible.into(),
                    before: before.unwrap_or(ItemName::None).item(),
                    after: after.unwrap_or(ItemName::None).item(),
                }),
            }
        }
    }

    fn selection(item: Option<Selectable>, one_shot: Shot) -> Result<Selection, String> {
        match (item, one_shot) {
            (None, Shot::Ordinary) => Ok(Selection::None),
            (None, Shot::OneShot) => Err("one_shot with none selected".to_owned()),
            (Some(item), Shot::Ordinary) => Ok(Selection::Item(item)),
            (Some(item), Shot::OneShot) => Ok(Selection::OneShot(item)),
        }
    }

    const fn power(off: Power) -> MiniMapPower {
        if matches!(off, Power::Off) {
            MiniMapPower::Off
        } else {
            MiniMapPower::On
        }
    }

    fn shown(shown: &ShownIn) -> Shown {
        Shown {
            energy: shown.energy,
            ammo: enum_map! {
                Ammo::Missiles => shown.missiles,
                Ammo::SuperMissiles => shown.super_missiles,
                Ammo::PowerBombs => shown.power_bombs,
            },
            highlighted: shown.selection.item(),
        }
    }

    fn shown_after(given: Option<&super::shape::ShownAfterIn>, before: Shown) -> Shown {
        let Some(given) = given else {
            return before;
        };
        Shown {
            energy: given.energy.unwrap_or(before.energy),
            ammo: enum_map! {
                Ammo::Missiles => given.missiles.unwrap_or(before.ammo[Ammo::Missiles]),
                Ammo::SuperMissiles =>
                    given.super_missiles.unwrap_or(before.ammo[Ammo::SuperMissiles]),
                Ammo::PowerBombs => given.power_bombs.unwrap_or(before.ammo[Ammo::PowerBombs]),
            },
            highlighted: item_after(given.selection, before.highlighted),
        }
    }

    fn item_after(given: Option<ItemName>, before: Option<Selectable>) -> Option<Selectable> {
        let Some(name) = given else {
            return before;
        };
        name.item()
    }

    fn cell_set(cells: &[[i32; 2]]) -> Result<MapCellSet, String> {
        let mut set = MapCellSet::default();
        for &cell in cells {
            let at = point(cell);
            match set.get(at) {
                Some(_) => set.insert(at),
                None => return Err(format!("no map cell {cell:?}")),
            }
        }
        Ok(set)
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

    fn grid_differences(expected: &HudGrid, actual: &HudGrid) -> Vec<String> {
        hud_cells()
            .filter(|&at| expected.get(at) != actual.get(at))
            .map(|at| {
                format!(
                    "cell {},{}: expected {:?}, got {:?}",
                    at.x,
                    at.y,
                    expected.get(at),
                    actual.get(at)
                )
            })
            .collect()
    }

    fn hud_cells() -> impl Iterator<Item = Place> {
        (0..HUD_ROWS).flat_map(|y| (0..HUD_COLUMNS).map(move |x| Pair { x, y }))
    }

    fn cell_list(cells: &MapCellSet) -> Vec<[i32; 2]> {
        (0..MAP_ROWS)
            .flat_map(|y| (0..MAP_COLUMNS).map(move |x| [x, y]))
            .filter(|&cell| cells.contains(point(cell)))
            .collect()
    }
}

use crate::convert::{
    check_startup_observed, figure_pieces, load, load_changed, pictures, setup_then_quiet_frame,
};

#[test]
fn every_startup_passes() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    assert!(!file.startup.is_empty(), "the file holds no startups");
    let failures: Vec<String> = file
        .startup
        .iter()
        .filter_map(|case| match case.run(&pictures) {
            Ok(problems) if problems.is_empty() => None,
            Ok(problems) => Some(format!("{}: {}", case.id, problems.join("; "))),
            Err(error) => Some(format!("{}: unreadable: {error}", case.id)),
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} startups fail:\n{}",
        failures.len(),
        file.startup.len(),
        failures.join("\n")
    );
}

#[test]
fn the_recorded_startup_agrees_with_the_model() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    let problems = check_startup_observed(&file.startup_observed, &pictures).unwrap();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_setup_state_carries_into_play() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    for case in &file.startup {
        let (setup, played) = setup_then_quiet_frame(case, &pictures).unwrap();
        assert_eq!(played, setup, "{}", case.id);
    }
}

const UNKNOWN: [(&str, &str); 52] = [
    (
        "id = \"C-new-file-energy\"",
        "id = \"C-new-file-energy\"\nspeed = 1",
    ),
    (
        "[startup.after]\nupper_row_equal = true\nshown = { energy = 237",
        "[startup.after]\nspeed = 1\nupper_row_equal = true\nshown = { energy = 237",
    ),
    (
        "id = \"R-new-file-hud\"",
        "id = \"R-new-file-hud\"\nspeed = 1",
    ),
    ("\"31,3\" = \"302:0\"", "\"31,4\" = \"302:0\""),
    ("\"4,2\" = \"202hv\"", "\"5,2\" = \"202hv\""),
    ("\"30,2\" = \"202:2hv\"", "\"30,3\" = \"202:2hv\""),
    (
        "preview_colours = [[2, 3, 3, 3, 2]",
        "preview_colours = [[2, 3, 3, 3, 8]",
    ),
    ("opening_fill = \"300:6v\"", "opening_fill = \"300:6x\""),
    ("[pictures]", "speed = 1\n[pictures]"),
    (
        "[vector.inputs.at_start]\nmissiles = [2, 10]",
        "[vector.inputs.at_start]\nmissiles = [2, 10]\nspeed = 1",
    ),
    (
        "controls = { selection = \"SuperMissiles\", one_shot = false }",
        "controls = { selection = \"SuperMissiles\", one_shot = false, speed = 1 }",
    ),
    (
        "controls = { selection = \"SuperMissiles\", one_shot = false }",
        "controls = { selection = \"Bombs\", one_shot = false }",
    ),
    (
        "rules = { one_shot_flash = 4 }",
        "rules = { one_shot_flash = 4, speed = 1 }",
    ),
    (
        "{ Kraid = [[2, 0], [0, 2]] }",
        "{ Kraid = [[2, 0], [0, 2]], speed = [] }",
    ),
    (
        "[vector.inputs.new_area]",
        "[vector.inputs.new_area]\nspeed = 1",
    ),
    (
        "dropped = { what = \"OneShot\" }",
        "dropped = { what = \"OneShot\", speed = 1 }",
    ),
    ("diagonal = \"2E4\"", "diagonal = \"2E4\"\nspeed = \"000\""),
    ("[pictures.icons]", "[pictures.icons]\nSpeedBooster = []"),
    ("id = \"C-R1\"", "id = \"C-R1\"\nspeed = 1"),
    ("[vector.before]", "[vector.before]\nspeed = 1"),
    (
        "shown = { energy = 333,",
        "shown = { speed = 1, energy = 333,",
    ),
    ("facing = \"Screen\"", "facing = \"Screen\"\nspeed = 1"),
    (
        "facing = \"Screen\"",
        "facing = \"Screen\"\nshot_cancels = true",
    ),
    ("facing = \"Screen\"", "can_switch = true"),
    ("facing = \"Left\"", "facing = \"Away\""),
    ("reserve_mode = \"Manual\"", "reserve_mode = \"Auto\""),
    ("runs = true", "runs = true\nspeed = 1"),
    ("blocks = [128, 32] }", "blocks = [128, 32], speed = 1 }"),
    ("collected = false", "collected = false\nspeed = 1"),
    (
        "changed = { \"7,2\" = \"055:3\" }",
        "changed = { \"7,2\" = \"055:3\" }\nspeed = 1",
    ),
    (
        "shown = { energy = 338,",
        "shown = { speed = 1, energy = 338,",
    ),
    ("\"7,2\" = \"055:3\"", "\"2,7\" = \"055:3\""),
    ("\"7,2\" = \"055:3\"", "\"speed\" = \"055:3\""),
    ("\"30,20\" = \"06Av\"", "\"64,20\" = \"06Av\""),
    ("\"30,20\" = \"06Av\"", "\"30\" = \"06Av\""),
    ("beyond = { \"0,9\"", "beyond = { \"2,9\""),
    ("boss = \"Kraid\"", "boss = \"Mario\""),
    ("muted_by = \"SpinJump\"", "muted_by = \"Somersault\""),
    ("source = \"constructed\"", "source = \"recorded\""),
    ("step = \"BossEvent\"", "step = \"Pause\""),
    (
        "\"Switched:Missiles\", \"Click\"",
        "\"Switched:Missiles\", \"Clack\"",
    ),
    ("selection = \"None\"", "selection = \"Nothing\""),
    (
        "equipped = [\"XRayScope\"]",
        "equipped = [\"SpeedBooster\"]",
    ),
    ("select = \"Pressed\"", "select = \"Held\""),
    ("moved_by = \"Demo\"", "moved_by = \"Ghost\""),
    ("cancel = \"Pressed\"", "cancel = \"Released\""),
    ("collected = \"Missiles\"", "collected = \"Bombs\""),
    ("what = \"OneShot\"", "what = \"Everything\""),
    ("when = \"AfterStatusBar\"", "when = \"Later\""),
    ("full_tank = \"0A1\"", "full_tank = \"4A1\""),
    ("full_tank = \"0A1\"", "full_tank = \"0A1x\""),
    ("\"7,2\" = \"055:3\"", "\"7,2\" = \"055:8\""),
];

#[test]
fn an_unknown_key_or_name_fails_the_file() {
    for (from, to) in UNKNOWN {
        assert!(load_changed(from, to).is_err(), "{to} was read");
    }
}

const MISPLACED: [(&str, &str); 6] = [
    (
        "[vector.inputs]\ndropped = { what = \"Selection\" }",
        "[vector.inputs]\ndropped = { what = \"Selection\" }\nat_start = { missiles = [1, 1] }",
    ),
    (
        "[vector.inputs]\ndropped = { what = \"Selection\" }\n[vector.after]",
        "[vector.inputs]\ndropped = { what = \"Selection\" }\n[vector.after]\n\
             controls = { selection = \"None\", one_shot = false }",
    ),
    (
        "[vector.inputs]\ndropped = { what = \"Selection\" }",
        "[vector.inputs]\ndropped = { what = \"Selection\", when = \"AfterStatusBar\" }",
    ),
    (
        "[vector.inputs]\ndropped = { what = \"Selection\" }",
        "[vector.inputs]\nenergy = [1, 1]\ndropped = { what = \"Selection\" }",
    ),
    (
        "[vector.inputs.mini_map]\nturned_on = true\n[vector.after]",
        "[vector.inputs.mini_map]\nturned_on = true\nruns = true\n[vector.after]",
    ),
    (
        "muted_by = \"SpinJump\"\n[vector.inputs.mini_map]",
        "muted_by = \"SpinJump\"\nnew_area = { explored = [] }\n[vector.inputs.mini_map]",
    ),
];

#[test]
fn an_input_outside_its_step_fails_a_vector() {
    for (from, to) in MISPLACED {
        let file = load_changed(from, to).unwrap();
        let pictures = pictures(&file.pictures);
        assert!(
            file.vector.iter().any(|v| v.run(&pictures).is_err()),
            "{to} was run"
        );
    }
}

#[test]
fn every_vector_passes() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    assert!(!file.vector.is_empty(), "the vector file holds no vectors");
    let failures: Vec<String> = file
        .vector
        .iter()
        .filter_map(|vector| match vector.run(&pictures) {
            Ok(problems) if problems.is_empty() => None,
            Ok(problems) => Some(format!("{}: {}", vector.id, problems.join("; "))),
            Err(error) => Some(format!("{}: unreadable: {error}", vector.id)),
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} vectors fail:\n{}",
        failures.len(),
        file.vector.len(),
        failures.join("\n")
    );
}

#[test]
fn every_countdown_case_passes() {
    let file = load().unwrap();
    let pictures = pictures(&file.pictures);
    assert!(
        !file.countdown.is_empty(),
        "the file holds no countdown cases"
    );
    let failures: Vec<String> = file
        .countdown
        .iter()
        .filter_map(|case| match case.run(&pictures) {
            Ok(problems) if problems.is_empty() => None,
            Ok(problems) => Some(format!("{}: {}", case.id, problems.join("; "))),
            Err(error) => Some(format!("{}: unreadable: {error}", case.id)),
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} countdown cases fail:\n{}",
        failures.len(),
        file.countdown.len(),
        failures.join("\n")
    );
}

#[test]
fn countdown_unknown_fields_and_names_are_rejected() {
    for (from, to) in [
        (
            "id = \"R-countdown-dormant\"",
            "id = \"R-countdown-dormant\"\nspeed = 1",
        ),
        ("scope = \"Model\"\nsource", "scope = \"Anything\"\nsource"),
        ("before = \"Dormant\"", "before = \"Other\""),
        (
            "after = { time = [1, 0, 0], age = 0,",
            "after = { time = [1, 0, 0], speed = 0, age = 0,",
        ),
        (
            "after = { time = [1, 0, 0], age = 0,",
            "after = { time = [1, 0], age = 0,",
        ),
        (
            "scene = \"MaintainCountdown\"",
            "scene = \"InventedChoice\"",
        ),
        ("finished = 10764", "finished = 10764\nspeed = 1"),
        ("finished = 10764", "finished = \"one\""),
        ("start = [1, 0]", "start = [1]"),
        ("expected = \"Pass\"", "expected = \"Maybe\""),
        ("answer = \"NoExpiry\"", "answer = \"Expiry\""),
        ("picture = \"Absent\"", "picture = \"Digits\""),
        (
            "picture = { place = [128, 128], time = [1, 0, 0] }",
            "picture = { place = [128, 128], time = [1, 0, 0], speed = 1 }",
        ),
        ("moved_by = \"Elevator\"", "moved_by = \"Gunship\""),
        ("step = \"OutOfPlay\"", "step = \"Pause\""),
        ("picture = \"Kept\"", "picture = \"Held\""),
        ("sprites = false", "sprites = \"no\""),
        ("[countdown_figures]", "[countdown_figures]\nspeed = 1"),
        (
            "id = \"R-layout-start\"",
            "id = \"R-layout-start\"\nspeed = 1",
        ),
        (
            "{ figure = \"Time\", at = [128, 128] }",
            "{ figure = \"Time\", at = [128, 128], speed = 1 }",
        ),
        (
            "{ figure = \"Time\", at = [128, 128] }",
            "{ figure = \"Word\", at = [128, 128] }",
        ),
        (
            "{ figure = \"Digit1\", at = [108, 128] }",
            "{ figure = \"Digit10\", at = [108, 128] }",
        ),
        (
            "draw = { placing = \"Capped\", count = 15 }",
            "draw = { placing = \"Wrapping\", count = 15 }",
        ),
        (
            "draw = { placing = \"Capped\", count = 15 }",
            "draw = { placing = \"Capped\", count = 15, speed = 1 }",
        ),
        (
            "figure_pieces = { time = 6,",
            "figure_pieces = { speed = 1, time = 6,",
        ),
        (
            "digits = [2, 1, 2, 2, 3, 2, 2, 1, 2, 3]",
            "digits = [2, 1, 2]",
        ),
    ] {
        assert!(load_changed(from, to).is_err(), "accepted {to}");
    }
}

const OUT_OF_RANGE: [(&str, &str); 9] = [
    ("age = 4,", "age = 97,"),
    ("time = [1, 0, 0], age = 4", "time = [1, 60, 0], age = 4"),
    ("place = [[220, 0], [48, 0]]", "place = [[220, 1], [48, 0]]"),
    ("start = [1, 0]", "start = [1, 60]"),
    (
        "scene = \"Unknown\"",
        "scene = \"Unknown\"\nanswer = \"NoExpiry\"",
    ),
    (
        "step = \"OutOfPlay\"\ndrawn = true",
        "step = \"OutOfPlay\"\nscene = \"MaintainCountdown\"\ndrawn = true",
    ),
    (
        "step = \"OutOfPlay\"\ndrawn = true",
        "step = \"OutOfPlay\"\nanswer = \"NoExpiry\"\ndrawn = true",
    ),
    (
        "step = \"OutOfPlay\"\ndrawn = true",
        "step = \"OutOfPlay\"\nmoved_by = \"Elevator\"\ndrawn = true",
    ),
    (
        "scene = \"PresentationOnly\"\nmoved_by = \"Elevator\"",
        "scene = \"PresentationOnly\"\ndrawn = true\nmoved_by = \"Elevator\"",
    ),
];

#[test]
fn a_countdown_value_out_of_range_fails_its_case() {
    for (from, to) in OUT_OF_RANGE {
        let file = load_changed(from, to).unwrap();
        let pictures = pictures(&file.pictures);
        assert!(
            file.countdown
                .iter()
                .any(|case| !matches!(case.run(&pictures), Ok(problems) if problems.is_empty())),
            "{to} passed"
        );
    }
}

#[test]
fn every_countdown_layout_case_passes() {
    let file = load().unwrap();
    let pieces = figure_pieces(&file.countdown_figures);
    assert!(
        !file.countdown_layout.is_empty(),
        "the file holds no layout cases"
    );
    let failures: Vec<String> = file
        .countdown_layout
        .iter()
        .filter_map(|case| match case.run(&pieces) {
            Ok(problems) if problems.is_empty() => None,
            Ok(problems) => Some(format!("{}: {}", case.id, problems.join("; "))),
            Err(error) => Some(format!("{}: unreadable: {error}", case.id)),
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} layout cases fail:\n{}",
        failures.len(),
        file.countdown_layout.len(),
        failures.join("\n")
    );
}

const WRONG_LAYOUT: [(&str, &str); 4] = [
    (
        "{ figure = \"Digit1\", at = [108, 128] }",
        "{ figure = \"Digit1\", at = [109, 128] }",
    ),
    (
        "picture = { place = [250, 48], time = [0, 30, 0] }\nexpected = \"Unsupported\"",
        "picture = { place = [250, 48], time = [0, 30, 0] }",
    ),
    (
        "draw = { placing = \"Capped\", count = 15 }",
        "draw = { placing = \"Capped\", count = 16 }",
    ),
    (
        "picture = { place = [128, 128], time = [1, 0, 0] }\ncolours = 5",
        "picture = { place = [128, 128], time = [1, 0, 0] }\ncolours = 4",
    ),
];

#[test]
fn a_wrong_layout_fails_its_case() {
    for (from, to) in WRONG_LAYOUT {
        let file = load_changed(from, to).unwrap();
        let pieces = figure_pieces(&file.countdown_figures);
        assert!(
            file.countdown_layout
                .iter()
                .any(|case| !matches!(case.run(&pieces), Ok(problems) if problems.is_empty())),
            "{to} passed"
        );
    }
}

#[test]
fn every_item_controls_case_passes() {
    let file = load().unwrap();
    assert_eq!(file.item_controls.len(), 6);
    for case in &file.item_controls {
        assert_eq!(case.check(), Ok(()), "{}", case.id);
    }
}

#[test]
fn ids_are_unique() {
    let file = load().unwrap();
    let mut ids = std::collections::BTreeSet::new();
    let rows = file
        .vector
        .iter()
        .map(|v| &v.id)
        .chain(file.countdown.iter().map(|v| &v.id))
        .chain(file.countdown_layout.iter().map(|v| &v.id))
        .chain(file.startup.iter().map(|v| &v.id))
        .chain(file.item_controls.iter().map(|v| &v.id));
    for record in &file.startup_observed {
        assert!(ids.insert(&record.id), "{} appears twice", record.id);
    }
    for id in rows {
        assert!(ids.insert(id), "{id} appears twice");
    }
}
