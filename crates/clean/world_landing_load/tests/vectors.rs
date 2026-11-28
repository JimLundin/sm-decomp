//! Runs every vector of `scenarios/vectors/world-landing-load.toml` through the model, and
//! checks the catalogue against the vectors' entries.

#[cfg(test)]
mod vectors {
    use std::collections::BTreeSet;

    use enum_map::{Enum, EnumMap, enum_map};
    use serde::Deserialize;
    use types::brightness::{Blanking, Brightness, Level};
    use types::landing_load::{
        BackgroundMode, Bg3Placement, Bytes, CellPriority, ColourRow, Colours, Destination,
        Display, DisplaySettings, ExploredMap, LandingLoadState, Layer, LoadPhase, MapAvailability,
        MapCell, MapSquare, Mosaic, MosaicSize, ObjectSizes, PreparedMap, RoomEntrance, Scanning,
        Selection, TileSize, Upload, UploadContent, Use,
    };
    use types::{Area, Checked, Colour, Picture};
    use world_landing_load::catalogue::{BehaviourId, behaviour};
    use world_landing_load::{
        FillTile, LandingContent, Opening, Rules, Unsupported, accept, drain, open,
    };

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
        entries: Vec<String>,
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
        mapped: bool,
    }

    #[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
    #[serde(deny_unknown_fields)]
    #[expect(
        clippy::struct_excessive_bools,
        reason = "the vector file's display record names each setting as a bool"
    )]
    struct DisplayRecord {
        blank: bool,
        brightness: u8,
        mode: u8,
        bg3_priority: bool,
        tiles: String,
        object_sizes: [u8; 2],
        primary: Vec<String>,
        secondary: Vec<String>,
        windows: bool,
        blending: bool,
        interlace: bool,
        mosaic: (u8, Vec<String>),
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
        Cells(usize, toml::Value, u8, String),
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
        mapped: Option<bool>,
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

    /// What lies around the load and the load leaves to its caller: the scheduler's, health's and
    /// the flight's quantities, and the caller's side of each reply.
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

    /// The run of one vector: the model's state, what it was before, and the caller's side.
    struct Run {
        state: LandingLoadState,
        first_before: PreparedMap,
        second_before: PreparedMap,
        around: Surroundings,
        content: LandingContent,
        stored: EnumMap<Area, ExploredMap>,
        unsupported: bool,
    }

    const TOP_BAND_TILE: u16 = 0x0F0;
    const FIRST_BLANK_TILE: u16 = 0x0F1;
    const SECOND_BLANK_TILE: u16 = 0x0F2;

    fn picture(index: u16) -> Picture {
        Picture::new(index).unwrap()
    }

    fn tile_name(tile: &toml::Value) -> Picture {
        match tile.as_str() {
            Some("TopBand") => picture(TOP_BAND_TILE),
            Some("FirstBlank") => picture(FIRST_BLANK_TILE),
            Some("SecondBlank") => picture(SECOND_BLANK_TILE),
            Some(other) => panic!("unknown tile {other}"),
            None => picture(u16::try_from(tile.as_integer().unwrap()).unwrap()),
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

    fn destination(name: &str) -> Destination {
        match name {
            "LandingSite" => Destination::LandingSite,
            "Other" => Destination::Elsewhere,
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

    const fn use_of(on: bool) -> Use {
        if on { Use::On } else { Use::Off }
    }

    fn settings(record: &DisplayRecord) -> DisplaySettings {
        DisplaySettings {
            brightness: Brightness {
                level: Level::new(record.brightness).unwrap(),
                blanking: if record.blank {
                    Blanking::Blanked
                } else {
                    Blanking::Shown
                },
            },
            mode: BackgroundMode(record.mode),
            bg3: if record.bg3_priority {
                Bg3Placement::Front
            } else {
                Bg3Placement::Usual
            },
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
            windows: use_of(record.windows),
            blending: use_of(record.blending),
            scanning: if record.interlace {
                Scanning::Interlaced
            } else {
                Scanning::Noninterlaced
            },
            mosaic: Mosaic {
                size: MosaicSize::new(record.mosaic.0).unwrap(),
                layers: layers(&record.mosaic.1),
            },
        }
    }

    fn record_of(settings: &DisplaySettings) -> DisplayRecord {
        DisplayRecord {
            blank: settings.brightness.blanking == Blanking::Blanked,
            brightness: settings.brightness.level.get(),
            mode: settings.mode.0,
            bg3_priority: settings.bg3 == Bg3Placement::Front,
            tiles: format!("{:?}", settings.tiles),
            object_sizes: [settings.object_sizes.small, settings.object_sizes.large],
            primary: layer_names(settings.primary),
            secondary: layer_names(settings.secondary),
            windows: settings.windows == Use::On,
            blending: settings.blending == Use::On,
            interlace: settings.scanning == Scanning::Interlaced,
            mosaic: (
                settings.mosaic.size.get(),
                layer_names(settings.mosaic.layers),
            ),
        }
    }

    fn base_display() -> DisplayRecord {
        DisplayRecord {
            blank: true,
            brightness: 0,
            mode: 7,
            bg3_priority: false,
            tiles: "Large".to_owned(),
            object_sizes: [16, 32],
            primary: vec!["BG1".to_owned(), "Objects".to_owned()],
            secondary: vec!["BG1".to_owned()],
            windows: true,
            blending: true,
            interlace: true,
            mosaic: (3, vec!["BG1".to_owned()]),
        }
    }

    fn explored(visited: &[u16], mapped: bool) -> ExploredMap {
        ExploredMap {
            explored: visited.iter().copied().map(MapSquare).collect(),
            availability: if mapped {
                MapAvailability::Available
            } else {
                MapAvailability::Unavailable
            },
        }
    }

    fn map_of(tile: u16, row: u8, priority: CellPriority) -> PreparedMap {
        PreparedMap::filled(MapCell {
            tile: picture(tile),
            row: ColourRow::new(row).unwrap(),
            priority,
        })
    }

    fn colour([red, green, blue]: [u16; 3]) -> Colour {
        Colour::from_channels([red, green, blue])
    }

    impl Run {
        /// The base state, with the vector's overrides of it.
        fn from_base(before: &Before) -> Self {
            let display = settings(&before.display.clone().unwrap_or_else(base_display));
            let state = LandingLoadState {
                destination: destination(before.target.as_deref().unwrap_or("LandingSite")),
                phase: LoadPhase::Pending,
                selection: Selection {
                    area: area(before.area.as_deref().unwrap_or("Ceres")),
                    entrance: entrance(before.entrance.as_deref().unwrap_or("Shaft")),
                },
                explored: explored(&[1, 2], true),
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
            let crateria = before.stored.as_ref().map_or_else(
                || explored(&[3, 7], false),
                |s| explored(&s.visited, s.mapped),
            );
            Self {
                first_before: state.first_map.clone(),
                second_before: state.second_map.clone(),
                state,
                around: Surroundings {
                    room: before.room.clone().unwrap_or_else(|| "Shaft".to_owned()),
                    count: before.count.unwrap_or(12),
                    energy: before.energy.unwrap_or(37),
                    random: before.random.unwrap_or(19),
                    random_draws: 0,
                    camera: [0, 256],
                    samus: [100, 200],
                    affine: "Cleared".to_owned(),
                    published: "Prior".to_owned(),
                    objects: vec![[61, 62], [63, 64]],
                    queued_sprites: 5,
                    palette: vec![51, 52, 53, 54],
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
                    _ => explored(&[], false),
                },
                unsupported: false,
            }
        }

        /// A work opening, and the caller's side of the reply.
        fn opening(&mut self) {
            match open(
                &mut self.state,
                &Rules::reference(),
                &self.content,
                &self.stored,
            ) {
                Opening::Began { hud } => {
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
            if self.unsupported {
                return;
            }
            match accept(&mut self.state, &self.content, Bytes(bytes)) {
                Ok(world_landing_load::Progress::Refused) => {
                    self.around.refused = self.around.refused.wrapping_add(1);
                }
                Ok(_) => {}
                Err(Unsupported) => self.unsupported = true,
            }
        }

        fn draining(&mut self) {
            if drain(&mut self.state) == world_landing_load::Progress::Refused {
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
    fn check<T: PartialEq + std::fmt::Debug>(
        id: &str,
        field: &str,
        expected: Option<T>,
        actual: T,
    ) {
        if let Some(expected) = expected {
            assert_eq!(actual, expected, "{id}: {field}");
        }
    }

    /// The selection, the explored map, the phase and the uploads.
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
        let mapped = state.explored.availability == MapAvailability::Available;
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

    /// The display settings, the colours and the prepared maps.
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
        let queued = state
            .colours
            .queued
            .map_or(Maybe::None(NoneWord::None), |c| Maybe::Some(c.channels()));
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

    /// What lies around the load: left as the flight left it, or as the caller's side of a reply
    /// made it.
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

    /// The vectors' `random` is the shared sequence's number after the load. The spec says the load
    /// draws once, but not the sequence's arithmetic, so the test checks the draws: none where the
    /// number is unchanged, one where it moved. The value itself is a gap (see the report).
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
            assert!(run.unsupported, "{}: result", vector.id);
            return;
        }
        assert!(!run.unsupported, "{}: went outside the model", vector.id);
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

    fn behaviour_id(name: &str) -> BehaviourId {
        (0..enum_map::enum_len::<BehaviourId>())
            .map(BehaviourId::from_usize)
            .find(|&id| format!("{id:?}") == name)
            .unwrap_or_else(|| panic!("no catalogue entry {name}"))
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

    #[test]
    fn every_entry_checked_by_vectors_has_one() {
        let exercised: BTreeSet<usize> = vectors()
            .iter()
            .flat_map(|vector| {
                vector
                    .entries
                    .iter()
                    .map(|name| behaviour_id(name).into_usize())
            })
            .collect();
        for id in (0..enum_map::enum_len::<BehaviourId>()).map(BehaviourId::from_usize) {
            let entry = behaviour(id);
            assert_eq!(entry.id, id);
            if entry.checked == Checked::ByVectors {
                assert!(exercised.contains(&id.into_usize()), "{id:?} has no vector");
            }
        }
    }
}
