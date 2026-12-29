#![cfg(test)]

use enum_map::EnumMap;
use render::Colour;
use render::light::ScreenLight;
use rooms::landing_load::{
    Acceptance, BackgroundMode, Bg3Placement, Bytes, CellPriority, ColourBlending, ColourRow,
    Colours, Display, DisplaySettings, Drain, ExploredMap, FillTile, LandingContent,
    LandingLoadState, LandingView, Layer, LoadPhase, MapAvailability, MapCell, MapSquare, Mosaic,
    MosaicSize, ObjectSizes, Opening, PreparedMap, RoomEntrance, Rules, Scanning, Selection,
    SpriteProgress, TileSize, Unsupported, Upload, WindowMask, accept, drain, open,
};
use serde::Deserialize;
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::NamedStart;
use types::{Area, Picture};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    after: Expected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    #[serde(default)]
    work: Vec<LoadWork>,
    target: Option<TargetName>,
    queued_colour: Option<[u16; 3]>,
    readable: Option<u32>,
    area: Option<Area>,
    entrance: Option<EntranceName>,
    room: Option<String>,
    stored: Option<StoredRecord>,
    count: Option<u16>,
    energy: Option<u16>,
    random: Option<u16>,
    display: Option<DisplayRecord>,
    hud_length: Option<u32>,
    sprite_length: Option<u32>,
}

#[derive(Clone, Copy, Deserialize)]
enum LoadWork {
    Open,
    LeavePending,
    Accept(u32),
    Drain,
    Restore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredRecord {
    visited: Vec<u16>,
    mapped: MapAvailability,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DisplayRecord {
    light: ScreenLight,
    mode: BackgroundMode,
    bg3: Bg3Placement,
    tiles: TileSize,
    object_sizes: [u8; 2],
    primary: Vec<LayerName>,
    secondary: Vec<LayerName>,
    windows: WindowMask,
    blending: ColourBlending,
    scanning: Scanning,
    mosaic: MosaicRecord,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct MosaicRecord {
    size: u8,
    layers: Vec<LayerName>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct UploadRecord {
    content: String,
    destination: String,
    length: u32,
    accepted: u32,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum Maybe<T> {
    Some(T),
    None(NoneWord),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum NoneWord {
    None,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum RunRecord {
    Kept(usize, KeptWord),
    Cells(usize, Tile, u8, CellPriority),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum Tile {
    Named(TileName),
    Index(u16),
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum TileName {
    TopBand,
    FirstBlank,
    SecondBlank,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum EntranceName {
    Shaft,
    LandingSite,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum TargetName {
    LandingSite,
    Other,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum LayerName {
    #[serde(rename = "BG1")]
    Bg1,
    #[serde(rename = "BG2")]
    Bg2,
    #[serde(rename = "BG3")]
    Bg3,
    Objects,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum KeptWord {
    Kept,
}

#[derive(Deserialize, Default, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct After {
    area: Option<Area>,
    entrance: Option<EntranceName>,
    room: Option<String>,
    phase: Option<String>,
    visited: Option<Vec<MapSquare>>,
    mapped: Option<MapAvailability>,
    count: Option<u16>,
    energy: Option<u16>,
    random: Option<u16>,
    camera: Option<[i32; 2]>,
    samus: Option<[i32; 2]>,
    affine: Option<String>,
    published: Option<String>,
    uploaded: Option<Vec<String>>,
    upload: Option<Maybe<UploadRecord>>,
    refused: Option<u32>,
    display: Option<DisplayRecord>,
    next_display: Option<DisplayRecord>,
    live_colour: Option<[u16; 3]>,
    next_colour: Option<Maybe<[u16; 3]>>,
    objects: Option<Vec<[i32; 2]>>,
    queued_sprites: Option<u16>,
    palette: Option<Vec<u16>>,
    first_map: Option<Vec<RunRecord>>,
    second_map: Option<Vec<RunRecord>>,
}

#[derive(Debug, PartialEq, Eq)]
enum Expected {
    Observed(Box<After>),
    Unsupported,
}

impl<'de> Deserialize<'de> for Expected {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum ResultWord {
            Unsupported,
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Refusal {
            result: ResultWord,
        }

        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Record {
            Observed(Box<After>),
            Refused(Refusal),
        }

        match Record::deserialize(deserializer)? {
            Record::Observed(after) if after.as_ref() == &After::default() => Err(
                serde::de::Error::custom("after requires an explicit expectation"),
            ),
            Record::Observed(after) => Ok(Self::Observed(after)),
            Record::Refused(Refusal {
                result: ResultWord::Unsupported,
            }) => Ok(Self::Unsupported),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Surroundings {
    room: String,
    count: u16,
    energy: u16,
    random: RandomSequence,
    camera: [i32; 2],
    samus: [i32; 2],
    affine: String,
    published: String,
    objects: Vec<[i32; 2]>,
    queued_sprites: u16,
    palette: Vec<u16>,
    refused: u32,
    uploaded_huds: u32,
}

impl Surroundings {
    fn count_refusal(&mut self) {
        self.refused = self.refused.wrapping_add(1);
    }

    fn upload_hud(&mut self) {
        let _ = advance_random(&mut self.random);
        self.queued_sprites = 0;
        self.uploaded_huds = self.uploaded_huds.wrapping_add(1);
    }
}

struct Run {
    state: LandingLoadState,
    first_before: PreparedMap,
    second_before: PreparedMap,
    around: Surroundings,
    content: LandingContent,
    stored: EnumMap<Area, ExploredMap>,
    unsupported: Option<Unsupported>,
}

const TOP_BAND_TILE: u16 = 0x0F0;
const FIRST_BLANK_TILE: u16 = 0x0F1;
const SECOND_BLANK_TILE: u16 = 0x0F2;

fn picture(index: u16) -> Picture {
    Picture::new(index).unwrap()
}

fn fill_picture(fill: FillTile) -> Picture {
    match fill {
        FillTile::TopBand => picture(TOP_BAND_TILE),
        FillTile::FirstBlank => picture(FIRST_BLANK_TILE),
        FillTile::SecondBlank => picture(SECOND_BLANK_TILE),
    }
}

fn tile_name(tile: &Tile) -> Picture {
    match tile {
        Tile::Named(TileName::TopBand) => picture(TOP_BAND_TILE),
        Tile::Named(TileName::FirstBlank) => picture(FIRST_BLANK_TILE),
        Tile::Named(TileName::SecondBlank) => picture(SECOND_BLANK_TILE),
        &Tile::Index(index) => picture(index),
    }
}

const fn entrance(name: EntranceName) -> RoomEntrance {
    match name {
        EntranceName::Shaft => RoomEntrance::CeresShaft,
        EntranceName::LandingSite => RoomEntrance::LandingSite,
    }
}

const fn destination(name: TargetName) -> NamedStart {
    match name {
        TargetName::LandingSite => NamedStart::LandingSite,
        TargetName::Other => NamedStart::Elsewhere,
    }
}

const fn layer(name: LayerName) -> Layer {
    match name {
        LayerName::Bg1 => Layer::Bg1,
        LayerName::Bg2 => Layer::Bg2,
        LayerName::Bg3 => Layer::Bg3,
        LayerName::Objects => Layer::Objects,
    }
}

const fn layer_name(member: Layer) -> LayerName {
    match member {
        Layer::Bg1 => LayerName::Bg1,
        Layer::Bg2 => LayerName::Bg2,
        Layer::Bg3 => LayerName::Bg3,
        Layer::Objects => LayerName::Objects,
    }
}

fn layers(names: &[LayerName]) -> types::Set<Layer> {
    names.iter().copied().map(layer).collect()
}

fn layer_names(set: types::Set<Layer>) -> Vec<LayerName> {
    set.members().into_iter().map(layer_name).collect()
}

fn settings(record: &DisplayRecord) -> DisplaySettings {
    let [small, large] = record.object_sizes;
    DisplaySettings {
        brightness: record.light,
        mode: record.mode,
        bg3: record.bg3,
        tiles: record.tiles,
        object_sizes: ObjectSizes { small, large },
        primary: layers(&record.primary),
        secondary: layers(&record.secondary),
        windows: record.windows,
        blending: record.blending,
        scanning: record.scanning,
        mosaic: Mosaic {
            size: MosaicSize::new(record.mosaic.size).unwrap(),
            layers: layers(&record.mosaic.layers),
        },
    }
}

fn record_of(settings: &DisplaySettings) -> DisplayRecord {
    DisplayRecord {
        light: settings.brightness,
        mode: settings.mode,
        bg3: settings.bg3,
        tiles: settings.tiles,
        object_sizes: [settings.object_sizes.small, settings.object_sizes.large],
        primary: layer_names(settings.primary),
        secondary: layer_names(settings.secondary),
        windows: settings.windows,
        blending: settings.blending,
        scanning: settings.scanning,
        mosaic: MosaicRecord {
            size: settings.mosaic.size.get(),
            layers: layer_names(settings.mosaic.layers),
        },
    }
}

fn starting_display(record: Option<&DisplayRecord>) -> DisplaySettings {
    match record {
        Some(recorded) => settings(recorded),
        None => DisplaySettings {
            brightness: ScreenLight::BLACK,
            mode: BackgroundMode(7),
            bg3: Bg3Placement::Usual,
            tiles: TileSize::Large,
            object_sizes: ObjectSizes {
                small: 16,
                large: 32,
            },
            primary: types::set_of([Layer::Bg1, Layer::Objects]),
            secondary: types::set_of([Layer::Bg1]),
            windows: WindowMask::Applied,
            blending: ColourBlending::On,
            scanning: Scanning::Interlaced,
            mosaic: Mosaic {
                size: MosaicSize::new(3).unwrap(),
                layers: types::set_of([Layer::Bg1]),
            },
        },
    }
}

fn loading_display(view: LandingView) -> DisplaySettings {
    match view {
        LandingView::Loading => DisplaySettings {
            brightness: ScreenLight::BLACK,
            mode: BackgroundMode(1),
            bg3: Bg3Placement::Front,
            tiles: TileSize::Small,
            object_sizes: ObjectSizes {
                small: 8,
                large: 16,
            },
            primary: types::set_of([Layer::Bg1, Layer::Bg2, Layer::Bg3, Layer::Objects]),
            secondary: types::Set::default(),
            windows: WindowMask::Clear,
            blending: ColourBlending::Off,
            scanning: Scanning::Noninterlaced,
            mosaic: Mosaic {
                size: MosaicSize::new(0).unwrap(),
                layers: types::Set::default(),
            },
        },
    }
}

fn explored(visited: &[u16], mapped: MapAvailability) -> ExploredMap {
    ExploredMap {
        explored: visited.iter().copied().map(MapSquare).collect(),
        available: mapped,
    }
}

fn crateria_map(stored: Option<&StoredRecord>) -> ExploredMap {
    let Some(saved) = stored else {
        return explored(&[3, 7], MapAvailability::Unmapped);
    };
    explored(&saved.visited, saved.mapped)
}

fn map_of(tile: u16, row: u8, priority: CellPriority) -> PreparedMap {
    PreparedMap::filled(MapCell {
        tile: picture(tile),
        row: ColourRow::new(row).unwrap(),
        priority,
    })
}

fn queued_colour(colour: Option<Colour>) -> Maybe<[u16; 3]> {
    let Some(value) = colour else {
        return Maybe::None(NoneWord::None);
    };
    Maybe::Some(value.channels())
}

fn colour([red, green, blue]: [u16; 3]) -> Colour {
    Colour::from_channels([red, green, blue])
}

fn base_state(before: &Before) -> LandingLoadState {
    let display = starting_display(before.display.as_ref());
    LandingLoadState {
        destination: destination(before.target.unwrap_or(TargetName::LandingSite)),
        phase: LoadPhase::Pending,
        selection: Selection {
            area: before.area.unwrap_or(Area::Ceres),
            entrance: entrance(before.entrance.unwrap_or(EntranceName::Shaft)),
        },
        explored: explored(&[1, 2], MapAvailability::Mapped),
        finished: Vec::new(),
        first_map: map_of(9, 1, CellPriority::Behind),
        second_map: map_of(8, 2, CellPriority::Front),
        display: Display {
            live: display,
            next: display,
        },
        colours: Colours {
            backdrop: colour([2, 3, 4]),
            queued: before.queued_colour.map(colour),
        },
    }
}

fn surroundings(before: &Before) -> Surroundings {
    Surroundings {
        room: before.room.as_deref().unwrap_or("Shaft").to_owned(),
        count: before.count.unwrap_or(12),
        energy: before.energy.unwrap_or(37),
        random: RandomSequence {
            number: RandomNumber(before.random.unwrap_or(19)),
        },
        camera: [0, 256],
        samus: [100, 200],
        affine: "Cleared".to_owned(),
        published: "Prior".to_owned(),
        objects: Vec::from([[61, 62], [63, 64]]),
        queued_sprites: 5,
        palette: Vec::from([51, 52, 53, 54]),
        refused: 0,
        uploaded_huds: 0,
    }
}

impl Run {
    fn from_base(before: &Before) -> Self {
        let state = base_state(before);
        let crateria = crateria_map(before.stored.as_ref());
        Self {
            first_before: state.first_map.clone(),
            second_before: state.second_map.clone(),
            state,
            around: surroundings(before),
            content: LandingContent {
                lengths: EnumMap::from_array([
                    Bytes(before.hud_length.unwrap_or(6)),
                    Bytes(before.sprite_length.unwrap_or(4)),
                ]),
                readable_sprites: Bytes(before.readable.unwrap_or(6)),
                fills: EnumMap::from_fn(fill_picture),
            },
            stored: EnumMap::from_fn(|area| match area {
                Area::Crateria => crateria.clone(),
                Area::Brinstar
                | Area::Ceres
                | Area::Maridia
                | Area::Norfair
                | Area::Tourian
                | Area::WreckedShip => explored(&[], MapAvailability::Unmapped),
            }),
            unsupported: None,
        }
    }

    fn opening(&mut self) {
        let carried_display = self.state.display;
        let opening = open(
            &mut self.state,
            &Rules::reference(),
            &self.content,
            &self.stored,
        );
        assert_eq!(self.state.display, carried_display);
        match opening {
            Opening::Began { hud, view } => {
                assert_eq!(view, LandingView::Loading);
                let settings = loading_display(view);
                self.state.display = Display {
                    live: settings,
                    next: settings,
                };
                assert_eq!(hud.accepted, hud.length, "the HUD upload is whole");
                self.around.upload_hud();
            }
            Opening::OtherLoad => {}
            Opening::Refused => self.around.count_refusal(),
        }
    }

    fn accepting(&mut self, bytes: u32) {
        if self.unsupported.is_none() {
            self.accept_bytes(bytes);
        }
    }

    fn accept_bytes(&mut self, bytes: u32) {
        match accept(&mut self.state, &self.content, Bytes(bytes)) {
            Ok(Acceptance::Refused) => self.around.count_refusal(),
            Ok(Acceptance::Accepted) => {}
            Err(unsupported) => self.unsupported = Some(unsupported),
        }
    }

    fn draining(&mut self) {
        if drain(&mut self.state) == Drain::Refused {
            self.around.count_refusal();
        }
    }

    fn restoring(&mut self) {
        let saved = toml::to_string(&self.state).unwrap();
        self.state = toml::from_str(&saved).unwrap();
    }

    fn apply(&mut self, before: &Before) {
        for &step in &before.work {
            match step {
                LoadWork::Open => self.opening(),
                LoadWork::Accept(bytes) => self.accepting(bytes),
                LoadWork::Drain => self.draining(),
                LoadWork::Restore => self.restoring(),
                LoadWork::LeavePending => (),
            }
        }
    }
}

fn upload_record(upload: Upload) -> UploadRecord {
    let Upload {
        content,
        destination,
        length: Bytes(length),
        accepted: Bytes(accepted),
    } = upload;
    UploadRecord {
        content: format!("{content:?}"),
        destination: format!("{destination:?}"),
        length,
        accepted,
    }
}

fn expand(runs: &[RunRecord], before: &PreparedMap) -> Vec<MapCell> {
    runs.iter()
        .fold(Vec::new(), |cells, run| expand_run(cells, run, before))
}

fn expand_run(mut cells: Vec<MapCell>, run: &RunRecord, before: &PreparedMap) -> Vec<MapCell> {
    match run {
        &RunRecord::Kept(count, KeptWord::Kept) => {
            let kept = before
                .cells()
                .get(cells.len()..)
                .and_then(|rest| rest.get(..count))
                .expect("the kept cells are in the earlier map");
            cells.extend_from_slice(kept);
        }
        RunRecord::Cells(count, tile, row, priority) => {
            let cell = MapCell {
                tile: tile_name(tile),
                row: ColourRow::new(row.to_owned()).unwrap(),
                priority: priority.to_owned(),
            };
            cells.extend(std::iter::repeat_n(cell, count.to_owned()));
        }
    }
    cells
}

fn check<T: PartialEq + std::fmt::Debug + ?Sized>(
    id: &str,
    field: &str,
    expected: Option<&T>,
    actual: &T,
) {
    if let Some(wanted) = expected {
        assert_eq!(actual, wanted, "{id}: {field}");
    }
}

fn check_load(id: &str, after: &After, run: &Run) {
    let state = &run.state;
    check(id, "area", after.area.as_ref(), &state.selection.area);
    check(
        id,
        "entrance",
        after.entrance.map(entrance).as_ref(),
        &state.selection.entrance,
    );
    let visited: Vec<MapSquare> = state.explored.explored.iter().copied().collect();
    check(id, "visited", after.visited.as_ref(), &visited);
    let mapped = state.explored.available;
    check(id, "mapped", after.mapped.as_ref(), &mapped);
    let phase = match state.phase {
        LoadPhase::Pending => "Pending",
        LoadPhase::Sprites(_) => "Sprites",
        LoadPhase::Ready => "Ready",
    };
    let upload = match state.phase {
        LoadPhase::Sprites(progress) => Maybe::Some(upload_record(progress.upload())),
        LoadPhase::Pending | LoadPhase::Ready => Maybe::None(NoneWord::None),
    };
    check(id, "phase", after.phase.as_deref(), phase);
    check(id, "upload", after.upload.as_ref(), &upload);
    let uploaded: Vec<String> = state.finished.iter().map(|c| format!("{c:?}")).collect();
    check(id, "uploaded", after.uploaded.as_ref(), &uploaded);
    check(id, "refused", after.refused.as_ref(), &run.around.refused);
}

fn check_view(id: &str, after: &After, run: &Run) {
    let state = &run.state;
    check(
        id,
        "display",
        after.display.as_ref(),
        &record_of(&state.display.live),
    );
    check(
        id,
        "next_display",
        after.next_display.as_ref(),
        &record_of(&state.display.next),
    );
    check(
        id,
        "live_colour",
        after.live_colour.as_ref(),
        &state.colours.backdrop.channels(),
    );
    let queued = queued_colour(state.colours.queued);
    check(id, "next_colour", after.next_colour.as_ref(), &queued);
    let first = after
        .first_map
        .as_ref()
        .map(|runs| expand(runs, &run.first_before));
    check(id, "first_map", first.as_deref(), state.first_map.cells());
    let second = after
        .second_map
        .as_ref()
        .map(|runs| expand(runs, &run.second_before));
    check(
        id,
        "second_map",
        second.as_deref(),
        state.second_map.cells(),
    );
}

fn check_surroundings(id: &str, after: &After, run: &Run) {
    let around = &run.around;
    check(id, "room", after.room.as_ref(), &around.room);
    check(id, "count", after.count.as_ref(), &around.count);
    check(id, "energy", after.energy.as_ref(), &around.energy);
    check(id, "camera", after.camera.as_ref(), &around.camera);
    check(id, "samus", after.samus.as_ref(), &around.samus);
    check(id, "affine", after.affine.as_ref(), &around.affine);
    check(id, "published", after.published.as_ref(), &around.published);
    check(id, "objects", after.objects.as_ref(), &around.objects);
    check(
        id,
        "queued_sprites",
        after.queued_sprites.as_ref(),
        &around.queued_sprites,
    );
    check(id, "palette", after.palette.as_ref(), &around.palette);
    check(
        id,
        "random",
        after.random.as_ref(),
        &around.random.number.word(),
    );
}

fn run_vector(vector: &Vector) {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    let mut run = Run::from_base(&vector.before);
    run.apply(&vector.before);
    match &vector.after {
        Expected::Observed(after) => check_observed(vector, after, &run),
        Expected::Unsupported => {
            assert_eq!(
                run.unsupported,
                Some(Unsupported::UnreadableSprites),
                "{}: result",
                vector.id
            );
        }
    }
}

fn check_observed(vector: &Vector, after: &After, run: &Run) {
    assert_eq!(
        run.unsupported, None,
        "{}: went outside the model",
        vector.id
    );
    check_load(&vector.id, after, run);
    check_view(&vector.id, after, run);
    check_surroundings(&vector.id, after, run);
    let hud_uploads = match run.state.phase {
        LoadPhase::Pending => 0,
        LoadPhase::Sprites(_) | LoadPhase::Ready => 1,
    };
    assert_eq!(run.around.uploaded_huds, hud_uploads, "{}", vector.id);
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("world-landing-load").expect("the vector file reads")
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let _ = vector_file::for_each_case(&vectors, run_vector).expect("every vector case passes");
}

#[test]
fn vectors_require_an_observation_or_only_a_refusal() {
    assert_ne!(
        toml::from_str::<Expected>("").err(),
        None,
        "empty expectation"
    );
    assert_ne!(
        toml::from_str::<Expected>("result = 'Unsupported'\nphase = 'Ready'").err(),
        None,
        "refusal and phase together"
    );
    assert_eq!(
        toml::from_str::<Expected>("uploaded = []").unwrap(),
        Expected::Observed(Box::new(After {
            uploaded: Some(Vec::new()),
            ..After::default()
        }))
    );
    assert_eq!(
        toml::from_str::<Expected>("result = 'Unsupported'").unwrap(),
        Expected::Unsupported
    );
}

#[test]
fn sprite_progress_requires_current_bounded_fields() {
    let length = Bytes(6);
    assert_eq!(SpriteProgress::new(length, Bytes(7)), None);
    let progress = SpriteProgress::new(length, length).unwrap();
    let upload = progress.upload();
    assert_eq!(upload.length, length);
    assert_eq!(upload.accepted, length);
    let full = LoadPhase::Sprites(progress);
    assert_ne!(full, LoadPhase::Ready);
    let saved = toml::to_string(&full).unwrap();
    assert_eq!(toml::from_str::<LoadPhase>(&saved).unwrap(), full);

    for invalid in [
        "length = 6\naccepted = 7",
        "length = 6",
        "accepted = 6",
        "length = 6\naccepted = 6\ncontent = 'SpriteGraphics'",
        "length = 6\naccepted = 6\ndestination = 'SpritePage'",
    ] {
        assert_ne!(
            toml::from_str::<LoadPhase>(&format!("[Sprites]\n{invalid}")).err(),
            None,
            "invalid sprite progress"
        );
    }
}
