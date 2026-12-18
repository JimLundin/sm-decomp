#![cfg(test)]

use enum_map::{EnumMap, enum_map};
use render::Colour;
use render::light::{Level, ScreenLight};
use rooms::NamedStart;
use rooms::landing_load::{
    BackgroundMode, Bg3Placement, Bytes, CellPriority, ColourBlending, ColourRow, Colours, Display,
    DisplaySettings, ExploredMap, FillTile, LandingContent, LandingLoadState, LandingView, Layer,
    LoadPhase, MapAvailability, MapCell, MapSquare, Mosaic, MosaicSize, ObjectSizes, Opening,
    PreparedMap, RoomEntrance, Rules, Scanning, Selection, TileSize, Unsupported, Upload,
    UploadContent, WindowMask, accept, drain, open,
};
use serde::Deserialize;
use types::{Area, Picture};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    after: After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    opens: Option<bool>,
    target: Option<String>,
    queued_colour: Option<[u16; 3]>,
    readable: Option<u32>,
    accepts: Option<u32>,
    drains: Option<bool>,
    restores: Option<bool>,
    reopens: Option<bool>,
    continues: Option<u32>,
    redrains: Option<bool>,
    area: Option<String>,
    entrance: Option<String>,
    room: Option<String>,
    stored: Option<StoredRecord>,
    count: Option<u16>,
    energy: Option<u16>,
    random: Option<u16>,
    display: Option<DisplayRecord>,
    hud_length: Option<u32>,
    sprite_length: Option<u32>,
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
    blank: ScreenBlanking,
    brightness: u8,
    mode: u8,
    #[serde(deserialize_with = "bg3_placement")]
    bg3_priority: Bg3Placement,
    tiles: String,
    object_sizes: [u8; 2],
    primary: Vec<String>,
    secondary: Vec<String>,
    windows: WindowMask,
    blending: ColourBlending,
    #[serde(deserialize_with = "scanning")]
    interlace: Scanning,
    mosaic: (u8, Vec<String>),
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "bool")]
enum ScreenBlanking {
    Lit,
    Blanked,
}

impl From<bool> for ScreenBlanking {
    fn from(blanked: bool) -> Self {
        if blanked { Self::Blanked } else { Self::Lit }
    }
}

fn bg3_placement<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Bg3Placement, D::Error> {
    Ok(if bool::deserialize(de)? {
        Bg3Placement::Front
    } else {
        Bg3Placement::Usual
    })
}

fn scanning<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Scanning, D::Error> {
    Ok(if bool::deserialize(de)? {
        Scanning::Interlaced
    } else {
        Scanning::Noninterlaced
    })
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

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum RunRecord {
    Kept(usize, KeptWord),
    Cells(usize, Tile, u8, String),
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum Tile {
    Named(String),
    Index(u16),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum KeptWord {
    Kept,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct After {
    area: Option<String>,
    entrance: Option<String>,
    room: Option<String>,
    phase: Option<String>,
    visited: Option<Vec<u16>>,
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
    result: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Surroundings {
    room: String,
    count: u16,
    energy: u16,
    random: u16,
    random_draws: u32,
    camera: [i32; 2],
    samus: [i32; 2],
    affine: String,
    published: String,
    objects: Vec<[i32; 2]>,
    queued_sprites: u16,
    palette: Vec<u16>,
    refused: u32,
    hud_uploads_carried_out: u32,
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

fn tile_name(tile: &Tile) -> Picture {
    match tile {
        Tile::Named(name) => match name.as_str() {
            "TopBand" => picture(TOP_BAND_TILE),
            "FirstBlank" => picture(FIRST_BLANK_TILE),
            "SecondBlank" => picture(SECOND_BLANK_TILE),
            other => panic!("unknown tile {other}"),
        },
        Tile::Index(index) => picture(*index),
    }
}

fn area(name: &str) -> Area {
    match name {
        "Ceres" => Area::Ceres,
        "Crateria" => Area::Crateria,
        other => panic!("unknown area {other}"),
    }
}

fn entrance(name: &str) -> RoomEntrance {
    match name {
        "Shaft" => RoomEntrance::CeresShaft,
        "LandingSite" => RoomEntrance::LandingSite,
        other => panic!("unknown entrance {other}"),
    }
}

fn destination(name: &str) -> NamedStart {
    match name {
        "LandingSite" => NamedStart::LandingSite,
        "Other" => NamedStart::Elsewhere,
        other => panic!("unknown target {other}"),
    }
}

fn layer(name: &str) -> Layer {
    match name {
        "BG1" => Layer::Bg1,
        "BG2" => Layer::Bg2,
        "BG3" => Layer::Bg3,
        "Objects" => Layer::Objects,
        other => panic!("unknown layer {other}"),
    }
}

fn layer_name(member: Layer) -> &'static str {
    match member {
        Layer::Bg1 => "BG1",
        Layer::Bg2 => "BG2",
        Layer::Bg3 => "BG3",
        Layer::Objects => "Objects",
    }
}

fn layers(names: &[String]) -> EnumMap<Layer, bool> {
    names.iter().map(|name| (layer(name), true)).collect()
}

fn layer_names(set: EnumMap<Layer, bool>) -> Vec<String> {
    set.iter()
        .filter(|&(_, &shown)| shown)
        .map(|(member, _)| layer_name(member).to_owned())
        .collect()
}

fn settings(record: &DisplayRecord) -> DisplaySettings {
    DisplaySettings {
        brightness: if record.blank == ScreenBlanking::Blanked {
            ScreenLight::Blank(Level::new(record.brightness).unwrap())
        } else {
            ScreenLight::Lit(Level::new(record.brightness).unwrap())
        },
        mode: BackgroundMode(record.mode),
        bg3: record.bg3_priority,
        tiles: match record.tiles.as_str() {
            "Small" => TileSize::Small,
            "Large" => TileSize::Large,
            other => panic!("unknown tile size {other}"),
        },
        object_sizes: ObjectSizes {
            small: record.object_sizes[0],
            large: record.object_sizes[1],
        },
        primary: layers(&record.primary),
        secondary: layers(&record.secondary),
        windows: record.windows,
        blending: record.blending,
        scanning: record.interlace,
        mosaic: Mosaic {
            size: MosaicSize::new(record.mosaic.0).unwrap(),
            layers: layers(&record.mosaic.1),
        },
    }
}

fn record_of(settings: &DisplaySettings) -> DisplayRecord {
    DisplayRecord {
        blank: matches!(settings.brightness, ScreenLight::Blank(_)).into(),
        brightness: settings.brightness.level().get(),
        mode: settings.mode.0,
        bg3_priority: settings.bg3,
        tiles: format!("{:?}", settings.tiles),
        object_sizes: [settings.object_sizes.small, settings.object_sizes.large],
        primary: layer_names(settings.primary),
        secondary: layer_names(settings.secondary),
        windows: settings.windows,
        blending: settings.blending,
        interlace: settings.scanning,
        mosaic: (
            settings.mosaic.size.get(),
            layer_names(settings.mosaic.layers),
        ),
    }
}

fn starting_display(record: Option<&DisplayRecord>) -> DisplaySettings {
    let Some(record) = record else {
        return settings(&base_display());
    };
    settings(record)
}

fn base_display() -> DisplayRecord {
    DisplayRecord {
        blank: ScreenBlanking::Blanked,
        brightness: 0,
        mode: 7,
        bg3_priority: Bg3Placement::Usual,
        tiles: "Large".to_owned(),
        object_sizes: [16, 32],
        primary: Vec::from(["BG1".to_owned(), "Objects".to_owned()]),
        secondary: Vec::from(["BG1".to_owned()]),
        windows: WindowMask::Applied,
        blending: ColourBlending::On,
        interlace: Scanning::Interlaced,
        mosaic: (3, Vec::from(["BG1".to_owned()])),
    }
}

fn loading_display(view: LandingView) -> DisplaySettings {
    match view {
        LandingView::Loading => settings(&DisplayRecord {
            blank: ScreenBlanking::Blanked,
            brightness: 0,
            mode: 1,
            bg3_priority: Bg3Placement::Front,
            tiles: "Small".to_owned(),
            object_sizes: [8, 16],
            primary: ["BG1", "BG2", "BG3", "Objects"].map(str::to_owned).to_vec(),
            secondary: Vec::new(),
            windows: WindowMask::Clear,
            blending: ColourBlending::Off,
            interlace: Scanning::Noninterlaced,
            mosaic: (0, Vec::new()),
        }),
    }
}

fn explored(visited: &[u16], mapped: MapAvailability) -> ExploredMap {
    ExploredMap {
        explored: visited.iter().copied().map(MapSquare).collect(),
        available: mapped,
    }
}

fn crateria_map(stored: Option<&StoredRecord>) -> ExploredMap {
    let Some(stored) = stored else {
        return explored(&[3, 7], MapAvailability::Unmapped);
    };
    explored(&stored.visited, stored.mapped)
}

fn map_of(tile: u16, row: u8, priority: CellPriority) -> PreparedMap {
    PreparedMap::filled(MapCell {
        tile: picture(tile),
        row: ColourRow::new(row).unwrap(),
        priority,
    })
}

fn queued_colour(colour: Option<Colour>) -> Maybe<[u16; 3]> {
    let Some(colour) = colour else {
        return Maybe::None(NoneWord::None);
    };
    Maybe::Some(colour.channels())
}

fn colour([red, green, blue]: [u16; 3]) -> Colour {
    Colour::from_channels([red, green, blue])
}

impl Run {
    fn from_base(before: &Before) -> Self {
        let display = starting_display(before.display.as_ref());
        let state = LandingLoadState {
            destination: destination(before.target.as_deref().unwrap_or("LandingSite")),
            phase: LoadPhase::Pending,
            selection: Selection {
                area: area(before.area.as_deref().unwrap_or("Ceres")),
                entrance: entrance(before.entrance.as_deref().unwrap_or("Shaft")),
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
        };
        let crateria = crateria_map(before.stored.as_ref());
        Self {
            first_before: state.first_map.clone(),
            second_before: state.second_map.clone(),
            state,
            around: Surroundings {
                room: before.room.as_deref().unwrap_or("Shaft").to_owned(),
                count: before.count.unwrap_or(12),
                energy: before.energy.unwrap_or(37),
                random: before.random.unwrap_or(19),
                random_draws: 0,
                camera: [0, 256],
                samus: [100, 200],
                affine: "Cleared".to_owned(),
                published: "Prior".to_owned(),
                objects: Vec::from([[61, 62], [63, 64]]),
                queued_sprites: 5,
                palette: Vec::from([51, 52, 53, 54]),
                refused: 0,
                hud_uploads_carried_out: 0,
            },
            content: LandingContent {
                lengths: enum_map! {
                    UploadContent::HudGraphics => Bytes(before.hud_length.unwrap_or(6)),
                    UploadContent::SpriteGraphics => Bytes(before.sprite_length.unwrap_or(4)),
                },
                readable_sprites: Bytes(before.readable.unwrap_or(6)),
                fills: enum_map! {
                    FillTile::TopBand => picture(TOP_BAND_TILE),
                    FillTile::FirstBlank => picture(FIRST_BLANK_TILE),
                    FillTile::SecondBlank => picture(SECOND_BLANK_TILE),
                },
            },
            stored: enum_map! {
                Area::Crateria => crateria.clone(),
                _ => explored(&[], MapAvailability::Unmapped),
            },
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
                self.around.random_draws = self.around.random_draws.wrapping_add(1);
                self.around.queued_sprites = 0;
                self.around.hud_uploads_carried_out =
                    self.around.hud_uploads_carried_out.wrapping_add(1);
            }
            Opening::OtherLoad => {}
            Opening::Refused => self.around.refused = self.around.refused.wrapping_add(1),
        }
    }

    fn accepting(&mut self, bytes: u32) {
        if self.unsupported.is_some() {
            return;
        }
        match accept(&mut self.state, &self.content, Bytes(bytes)) {
            Ok(rooms::landing_load::Progress::Refused) => {
                self.around.refused = self.around.refused.wrapping_add(1);
            }
            Ok(_) => {}
            Err(unsupported) => self.unsupported = Some(unsupported),
        }
    }

    fn draining(&mut self) {
        if drain(&mut self.state) == rooms::landing_load::Progress::Refused {
            self.around.refused = self.around.refused.wrapping_add(1);
        }
    }

    fn restoring(&mut self) {
        let saved = toml::to_string(&self.state).unwrap();
        self.state = toml::from_str(&saved).unwrap();
    }

    fn apply(&mut self, before: &Before) {
        if before.opens == Some(true) {
            self.opening();
        }
        if let Some(bytes) = before.accepts {
            self.accepting(bytes);
        }
        if before.drains == Some(true) {
            self.draining();
        }
        if before.restores == Some(true) {
            self.restoring();
        }
        if before.reopens == Some(true) {
            self.opening();
        }
        if let Some(bytes) = before.continues {
            self.accepting(bytes);
        }
        if before.redrains == Some(true) {
            self.draining();
        }
    }
}

fn upload_record(upload: &Upload) -> UploadRecord {
    UploadRecord {
        content: format!("{:?}", upload.content),
        destination: format!("{:?}", upload.destination),
        length: upload.length.0,
        accepted: upload.accepted.0,
    }
}

fn expand(runs: &[RunRecord], before: &PreparedMap) -> Vec<MapCell> {
    let mut cells = Vec::new();
    for run in runs {
        match run {
            RunRecord::Kept(count, KeptWord::Kept) => {
                let from = cells.len();
                cells.extend_from_slice(&before.cells()[from..][..*count]);
            }
            RunRecord::Cells(count, tile, row, priority) => {
                let cell = MapCell {
                    tile: tile_name(tile),
                    row: ColourRow::new(*row).unwrap(),
                    priority: match priority.as_str() {
                        "Front" => CellPriority::Front,
                        "Behind" => CellPriority::Behind,
                        other => panic!("unknown priority {other}"),
                    },
                };
                cells.extend(std::iter::repeat_n(cell, *count));
            }
        }
    }
    cells
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "each field's value is built for its one comparison"
)]
fn check<T: PartialEq + std::fmt::Debug>(id: &str, field: &str, expected: Option<T>, actual: T) {
    if let Some(expected) = expected {
        assert_eq!(actual, expected, "{id}: {field}");
    }
}

fn check_load(id: &str, after: &After, run: &Run) {
    let state = &run.state;
    check(
        id,
        "area",
        after.area.as_deref().map(area),
        state.selection.area,
    );
    check(
        id,
        "entrance",
        after.entrance.as_deref().map(entrance),
        state.selection.entrance,
    );
    let visited: Vec<u16> = state.explored.explored.iter().map(|cell| cell.0).collect();
    check(id, "visited", after.visited.clone(), visited);
    let mapped = state.explored.available;
    check(id, "mapped", after.mapped, mapped);
    let (phase, upload) = match &state.phase {
        LoadPhase::Pending => ("Pending", Maybe::None(NoneWord::None)),
        LoadPhase::Sprites(upload) => ("Sprites", Maybe::Some(upload_record(upload))),
        LoadPhase::Ready => ("Ready", Maybe::None(NoneWord::None)),
    };
    check(id, "phase", after.phase.as_deref(), phase);
    check(id, "upload", after.upload.as_ref(), &upload);
    let uploaded: Vec<String> = state.finished.iter().map(|c| format!("{c:?}")).collect();
    check(id, "uploaded", after.uploaded.clone(), uploaded);
    check(id, "refused", after.refused, run.around.refused);
}

fn check_view(id: &str, after: &After, run: &Run) {
    let state = &run.state;
    check(
        id,
        "display",
        after.display.clone(),
        record_of(&state.display.live),
    );
    check(
        id,
        "next_display",
        after.next_display.clone(),
        record_of(&state.display.next),
    );
    check(
        id,
        "live_colour",
        after.live_colour,
        state.colours.backdrop.channels(),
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

fn check_surroundings(id: &str, after: &After, before: &Surroundings, run: &Run) {
    let around = &run.around;
    check(id, "room", after.room.clone(), around.room.clone());
    check(id, "count", after.count, around.count);
    check(id, "energy", after.energy, around.energy);
    check(id, "camera", after.camera, around.camera);
    check(id, "samus", after.samus, around.samus);
    check(id, "affine", after.affine.clone(), around.affine.clone());
    check(
        id,
        "published",
        after.published.clone(),
        around.published.clone(),
    );
    check(id, "objects", after.objects.clone(), around.objects.clone());
    check(
        id,
        "queued_sprites",
        after.queued_sprites,
        around.queued_sprites,
    );
    check(id, "palette", after.palette.clone(), around.palette.clone());
    check_random_draws(id, after.random, before.random, around.random_draws);
}

fn check_random_draws(id: &str, expected: Option<u16>, before: u16, draws: u32) {
    if let Some(expected) = expected {
        let expected_draws = u32::from(expected != before);
        assert_eq!(draws, expected_draws, "{id}: random draws");
    }
}

fn run_vector(vector: &Vector) {
    let mut run = Run::from_base(&vector.before);
    let start = run.around.clone();
    run.apply(&vector.before);
    let after = &vector.after;
    if let Some(result) = &after.result {
        assert_eq!(result, "Unsupported", "{}: result", vector.id);
        assert!(run.unsupported.is_some(), "{}: result", vector.id);
        return;
    }
    assert!(
        run.unsupported.is_none(),
        "{}: went outside the model",
        vector.id
    );
    check_load(&vector.id, after, &run);
    check_view(&vector.id, after, &run);
    check_surroundings(&vector.id, after, &start, &run);
    let began = run.state.phase != LoadPhase::Pending;
    assert_eq!(
        run.around.hud_uploads_carried_out,
        u32::from(began),
        "{}",
        vector.id
    );
}

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("world-landing-load").unwrap();
    let file: VectorFile = toml::from_str(&text).unwrap();
    file.vector
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    for vector in &vectors {
        assert!(
            ["constructed", "recorded"].contains(&vector.source.as_str()),
            "{}",
            vector.id
        );
        run_vector(vector);
    }
}
