use crate::replay::cartridge::pages::CartridgePages;
use crate::replay::compare::Observation;
use crate::replay::data_failure;
use crate::replay::played::tests::flip_word;
use crate::replay::{compared, result::Outcome, zebes};
use game::production::played::explosion::Pages;
use game::production::{Production, SceneFrame, escape_departure::Output};
use import::reader::Reader;
use import::rom::Rom;
use scenes::explosion::MapRegion;
use std::ops::BitXorAssign;

const STATION_SETUP: u64 = 283;
const STATION_FLASH: u64 = 733;
const ZEBES_SEED: u64 = 1004;
const ZEBES_SETUP: u64 = 1014;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn station_and_zebes_art_encoders_round_trip_the_cartridge() {
    use super::super::super::{open_rows, read_lock, tests::sources};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0011-DF45";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let source = CartridgePages::read(Reader::new(rom.lorom(), "departure art sources"));
    let seed = rows.record(241).unwrap();
    let mut replay = DepartureReplay {
        departure: super::super::admit_seed(&sources.rom, &seed).unwrap(),
        reference: super::super::StationWitness::default(),
        source,
        extra: rows.extra_finished().unwrap(),
        previous: seed,
    };
    for cut in 242..=ZEBES_SETUP {
        replay.play(rows.record(cut).unwrap(), cut);
    }
    let DepartureReplay {
        departure,
        previous,
        ..
    } = replay;

    let standalone = standalone_pages(&sources.rom, &mut rows);
    check_handoff_vram(&standalone, &departure);
    let mut pages = StandalonePages {
        production: standalone,
        previous,
    };
    for cut in ZEBES_SETUP + 1..=1985 {
        pages.clear_view_cut(&mut rows, cut);
    }
}

struct StandalonePages {
    production: Production,
    previous: oracle_record::FrameRecord,
}

impl StandalonePages {
    fn clear_view_cut(&mut self, rows: &mut super::super::Rows, cut: u64) {
        let current = rows.record(cut).unwrap();
        zebes::play_cut(&mut self.production, &self.previous, &current, cut).unwrap();
        if matches!(cut, 1016 | 1046 | 1500 | 1985) {
            check_clear_view(&self.production, &current, cut);
        }
        self.previous = current;
    }

    fn compared_cut(&mut self, rows: &mut super::super::Rows, cut: u64) {
        let current = rows.record(cut).unwrap();
        let input = SceneFrame::Zebes(zebes::cadence(&current));
        let output = replayed_cut(&mut self.production, input);
        let found = zebes_output(output.escape());
        assert_ne!(found, None, "standalone Zebes cut {cut}");
        let zebes = found.expect("a standalone Zebes output");
        compared(
            cut,
            &zebes::expected(&self.previous, &current).unwrap().fields,
            &zebes::actual(&self.production, zebes).unwrap(),
        )
        .unwrap();
        self.previous = current;
    }
}

fn zebes_output(output: Option<&Output>) -> Option<&game::production::played::zebes::Output> {
    match output {
        Some(Output::Zebes(zebes)) => Some(zebes),
        Some(Output::Blackout(_) | Output::Explosion(_) | Output::LandingSite) | None => None,
    }
}

fn check_handoff_vram(standalone: &Production, departure: &Production) {
    let setup = standalone.video().unwrap().memory.vram.as_slice();
    assert!(
        setup == departure.video().unwrap().memory.vram.as_slice(),
        "the standalone seed and Station handoff publish the same Zebes VRAM"
    );
}

struct DepartureReplay {
    departure: Production,
    reference: super::super::StationWitness,
    source: CartridgePages,
    extra: Vec<u64>,
    previous: oracle_record::FrameRecord,
}

impl DepartureReplay {
    fn play(&mut self, current: oracle_record::FrameRecord, cut: u64) {
        let expected = crate::replay::explosion::timing(&self.previous, &current).unwrap();
        let observed = crate::replay::departure::ReceivingCut {
            previous: &self.previous,
            current: &current,
            cut,
        };
        let input = super::super::departure_input(&self.departure, observed, &self.extra).unwrap();
        assert_eq!(
            input,
            game::production::played::departure::Input::Scene(expected),
            "departure timing {cut}"
        );
        let output = match cut {
            STATION_SETUP | STATION_FLASH | ZEBES_SETUP => {
                replayed_cut(&mut self.departure, SceneFrame::Departure(&input))
            }
            _ => self
                .departure
                .advance(SceneFrame::Departure(&input).into())
                .unwrap(),
        };
        self.reference
            .check_outputs(&self.departure, &output, observed)
            .unwrap();

        if let Some(page) = DeparturePage::at(cut) {
            check_departure_page(
                PageCut { page, cut },
                &self.source,
                &self.departure,
                &output,
            );
        }
        if matches!(cut, STATION_SETUP | STATION_FLASH | ZEBES_SETUP) {
            check_departure_art(&self.departure, &current, cut);
        }
        self.previous = current;
    }
}

fn check_departure_art(played: &Production, record: &oracle_record::FrameRecord, cut: u64) {
    let mut video = played.video().unwrap().clone();
    let check = |trial: &game::state::video::Video| {
        crate::replay::played::cinematic::departure(record, trial, cut)
    };
    check(&video).unwrap();
    flip_word(&mut video.memory.vram, 0x3fff, 1);
    check(&video).unwrap();
    flip_word(&mut video.memory.vram, 0, 1);
    if cut == STATION_FLASH {
        assert_eq!(
            check(&video),
            Err(Outcome::Difference {
                cut,
                field: "cinematic.background".into(),
            })
        );
    } else {
        check(&video).unwrap();
    }
}

fn check_clear_view(played: &Production, record: &oracle_record::FrameRecord, cut: u64) {
    let video = played.video().unwrap();
    check_clear_layers(record, video, cut);
    check_clear_tiles(record, video, cut);
    if matches!(cut, 1046 | 1500) {
        check_clear_mosaic(record, video, cut);
    }
    if cut == 1985 {
        check_clear_objects(record, video, cut);
    }
}

fn zebes_with(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    registers: game::state::video::Registers,
    cut: u64,
) -> Result<(), Outcome> {
    let changed = game::state::video::Video {
        committed: registers,
        ..video.clone()
    };
    crate::replay::played::cinematic::zebes(record, &changed, cut)
}

fn difference(cut: u64, field: &str) -> Result<(), Outcome> {
    Err(Outcome::Difference {
        cut,
        field: field.into(),
    })
}

fn check_clear_layers(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) {
    use game::state::video::{ColourMath, ColourMathSelect, DisplaySettings, Registers};

    let published = video.committed;
    let colour_math = published.colour_math;
    let DisplaySettings(settings) = published.settings;
    let visibility = Registers {
        settings: DisplaySettings(settings ^ 2),
        ..published
    };
    if cut == 1016 {
        zebes_with(record, video, visibility, cut).unwrap();
    } else {
        assert_eq!(
            zebes_with(record, video, visibility, cut),
            difference(cut, "cinematic.visibility")
        );
    }
    let math = Registers {
        colour_math: ColourMath {
            select: ColourMathSelect(0xc0),
            ..colour_math
        },
        ..published
    };
    assert_eq!(
        zebes_with(record, video, math, cut),
        difference(cut, "cinematic.visibility")
    );
}

fn check_clear_tiles(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) {
    use game::state::video::{BgMode, Registers};

    let published = video.committed;
    let BgMode(mode) = published.mode;
    let tile_size = Registers {
        mode: BgMode(mode ^ 0x10),
        ..published
    };
    if cut == 1016 {
        assert_eq!(
            zebes_with(record, video, tile_size, cut),
            difference(cut, "cinematic.plane.tile-side")
        );
    } else {
        zebes_with(record, video, tile_size, cut).unwrap();
    }
}

fn check_clear_mosaic(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) {
    use game::state::video::{ColourMath, ColourMathSelect, Mosaic, Registers};

    let published = video.committed;
    let colour_math = published.colour_math;
    let ColourMathSelect(math_select) = colour_math.select;
    let wanted = if cut == 1500 {
        difference(cut, "cinematic.visibility")
    } else {
        Ok(())
    };
    let mosaic = Registers {
        mosaic: Mosaic(0x71),
        ..published
    };
    assert_eq!(zebes_with(record, video, mosaic, cut), wanted);
    let math_layers = Registers {
        colour_math: ColourMath {
            select: ColourMathSelect(math_select | 1),
            ..colour_math
        },
        ..published
    };
    assert_eq!(zebes_with(record, video, math_layers, cut), wanted);
}

fn object_window(published: game::state::video::Registers) -> game::state::video::Registers {
    use game::state::video::{Layer, Registers, WindowSettings, Windows};

    let windows = published.windows;
    let mut main_window_mask = published.main_window_mask;
    main_window_mask.insert(Layer::Objects);
    let [first, second, _] = published.windows.select;
    Registers {
        main_window_mask,
        windows: Windows {
            select: [first, second, WindowSettings(2)],
            edges: [0, 0, 0, 0],
            ..windows
        },
        ..published
    }
}

fn check_clear_objects(
    record: &oracle_record::FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) {
    use game::state::video::{
        ColourMath, ColourMathLayers, ColourMathSelect, DisplaySettings, Registers,
    };

    let published = video.committed;
    let colour_math = published.colour_math;
    let DisplaySettings(settings) = published.settings;
    let objects = Registers {
        settings: DisplaySettings(settings ^ 8),
        ..published
    };
    assert_eq!(
        zebes_with(record, video, objects, cut),
        difference(cut, "cinematic.visibility")
    );
    zebes_with(record, video, object_window(published), cut).unwrap();
    let hidden_math = Registers {
        colour_math: ColourMath {
            select: ColourMathSelect(2),
            layers: ColourMathLayers(0x60),
            ..colour_math
        },
        ..published
    };
    zebes_with(record, video, hidden_math, cut).unwrap();
}

struct PageCut {
    page: DeparturePage,
    cut: u64,
}

fn check_departure_page(
    PageCut { page, cut }: PageCut,
    source: &CartridgePages,
    departure: &Production,
    output: &game::production::ProductionOutputs,
) {
    if matches!(page, DeparturePage::StationFlash) {
        let vram = departure.video().unwrap().memory.vram.as_slice();
        let [_, plane_tiles, _] = &source.station;
        assert!(
            vram.iter()
                .take(0x4000)
                .map(|word| word.to_le_bytes()[1])
                .collect::<Vec<_>>()
                == plane_tiles.bytes,
            "the flash keeps the original affine pixels"
        );
    }
    let controls = page.controls();
    let expected = page.expected(source);
    compared(cut, expected, &project_page(departure, output, cut)).unwrap();
    for change in controls {
        let changed = change.applied(departure, cut);
        let actual = project_page(&changed, output, cut);
        change.check(expected, &actual, cut);
    }
}

#[derive(Clone, Copy)]
enum DeparturePage {
    StationSetup,
    StationFlash,
    ZebesSetup,
}

impl DeparturePage {
    fn at(cut: u64) -> Option<Self> {
        match cut {
            STATION_SETUP => Some(Self::StationSetup),
            STATION_FLASH => Some(Self::StationFlash),
            ZEBES_SETUP => Some(Self::ZebesSetup),
            _ => None,
        }
    }

    fn expected(self, source: &CartridgePages) -> &[Observation] {
        match self {
            Self::StationSetup => &source.station,
            Self::StationFlash => &source.flash,
            Self::ZebesSetup => &source.zebes,
        }
    }

    fn controls(&self) -> &[PageChange] {
        match self {
            Self::StationSetup => STATION_SETUP_CHANGES,
            Self::StationFlash => STATION_FLASH_CHANGES,
            Self::ZebesSetup => ZEBES_SETUP_CHANGES,
        }
    }
}

fn project_page(
    played: &Production,
    output: &game::production::ProductionOutputs,
    cut: u64,
) -> Vec<Observation> {
    let projected = projected_page(played, output.escape());
    assert_ne!(projected, None, "departure art cut {cut}");
    projected.expect("a departure art page")
}

fn projected_page(played: &Production, output: Option<&Output>) -> Option<Vec<Observation>> {
    match output {
        Some(Output::Explosion(out)) => Some(page_writes(played, &out.pages).unwrap()),
        Some(Output::Zebes(_)) => Some(
            page_observations(played.video().unwrap().memory.vram.as_slice())
                .unwrap()
                .to_vec(),
        ),
        Some(Output::Blackout(_) | Output::LandingSite) | None => None,
    }
}

fn standalone_pages(rom: &std::path::Path, rows: &mut super::super::Rows) -> Production {
    let previous = rows.record(ZEBES_SEED).unwrap();
    let mut pages = StandalonePages {
        production: zebes::admit_seed(rom, &previous).unwrap(),
        previous,
    };
    for cut in ZEBES_SEED + 1..=ZEBES_SETUP {
        pages.compared_cut(rows, cut);
    }
    pages.production
}

fn replayed_cut(
    live: &mut Production,
    input: SceneFrame<'_>,
) -> game::production::ProductionOutputs {
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    let output = live.advance(input.into()).unwrap();
    let replayed = restored.advance(input.into()).unwrap();
    assert!(
        replayed == output && &restored == live,
        "restored page publication differs"
    );
    output
}

struct PageChange {
    word: usize,
    mask: u16,
    field: &'static str,
}

impl PageChange {
    fn check(&self, expected: &[Observation], actual: &[Observation], cut: u64) {
        let field = self.field;
        assert_eq!(
            compared(cut, expected, actual),
            Err(Outcome::Difference {
                cut,
                field: field.into()
            }),
        );
        let other = Vec::from_iter(
            expected
                .iter()
                .filter(|sample| sample.field != field)
                .cloned(),
        );
        compared(cut, &other, actual).unwrap();
    }

    fn applied(&self, production: &Production, cut: u64) -> Production {
        let &Self { word, mask, field } = self;
        let mut world = production.world().clone();
        let found = super::platform_video(&mut world.video);
        assert_ne!(found, None, "departure video at cut {cut}");
        let video = found.expect("a departure platform video");
        let vram = video.memory.vram.as_mut_slice();
        assert_ne!(
            vram.get(word),
            None,
            "departure control {field} at cut {cut}: VRAM word {word:#x}"
        );
        vram.get_mut(word)
            .expect("the departure control word")
            .bitxor_assign(mask);
        Production::admit_scene_state(
            world,
            production.content().scene.clone().unwrap(),
            game::production::Rules::default(),
        )
        .unwrap()
    }
}

const STATION_SETUP_CHANGES: &[PageChange] = &[
    PageChange {
        word: 0,
        mask: 1,
        field: "explosion.map",
    },
    PageChange {
        word: 0,
        mask: 0x0100,
        field: "explosion.plane-tiles",
    },
    PageChange {
        word: 0x6000,
        mask: 1,
        field: "explosion.sprite-tiles",
    },
];

const STATION_FLASH_CHANGES: &[PageChange] = &[
    PageChange {
        word: 0,
        mask: 1,
        field: "explosion.ship-front",
    },
    PageChange {
        word: 0x300,
        mask: 1,
        field: "explosion.empty-lower",
    },
];

const ZEBES_SETUP_CHANGES: &[PageChange] = &[
    PageChange {
        word: 0,
        mask: 1,
        field: "zebes.pages.ship",
    },
    PageChange {
        word: 0x5c00,
        mask: 0x4000,
        field: "zebes.pages.flat",
    },
    PageChange {
        word: 0x6000,
        mask: 1,
        field: "zebes.pages.tiles",
    },
];

fn low_bytes(words: &[u16]) -> Vec<u8> {
    words
        .iter()
        .copied()
        .map(u16::to_le_bytes)
        .map(|[low, _]| low)
        .collect()
}

fn high_bytes(words: &[u16]) -> Vec<u8> {
    words
        .iter()
        .copied()
        .map(u16::to_le_bytes)
        .map(|[_, high]| high)
        .collect()
}

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().copied().flat_map(u16::to_le_bytes).collect()
}

fn page_writes(production: &Production, pages: &[Pages]) -> Result<Vec<Observation>, Outcome> {
    pages
        .iter()
        .map(|page| production_page(production, page))
        .collect::<Result<Vec<Vec<Observation>>, Outcome>>()
        .map(|written| written.concat())
}

fn production_page(production: &Production, page: &Pages) -> Result<Vec<Observation>, Outcome> {
    let vram = production
        .video()
        .ok_or_else(|| data_failure(None, "station published video"))?
        .memory
        .vram
        .as_slice();
    published_page(vram, page)
}

fn published_page(vram: &[u16], page: &Pages) -> Result<Vec<Observation>, Outcome> {
    let bytes = |name: &str, bytes: Vec<u8>| Observation {
        field: format!("explosion.{name}"),
        bytes,
    };
    let read = |range| {
        vram.get(range)
            .ok_or_else(|| data_failure(None, "station published drawing page"))
    };
    Ok(match page {
        Pages::Station { .. } => {
            let affine = read(0..0x4000)?;
            Vec::from([
                bytes("map", low_bytes(affine)),
                bytes("plane-tiles", high_bytes(affine)),
                bytes("sprite-tiles", words(read(0x6000..0x8000)?)),
            ])
        }
        Pages::Ship(region, _) => Vec::from([match region {
            MapRegion::Upper => bytes("ship-front", low_bytes(read(0..0x300)?)),
            MapRegion::Lower => bytes("empty-lower", low_bytes(read(0x300..0x600)?)),
        }]),
    })
}

fn page_observations(vram: &[u16]) -> Result<[Observation; 4], Outcome> {
    let bytes = |name: &str, bytes: Vec<u8>| Observation {
        field: format!("zebes.{name}"),
        bytes,
    };
    let read = |range| {
        vram.get(range)
            .ok_or_else(|| data_failure(None, "flight drawing pages"))
    };
    Ok([
        bytes("pages.ship", low_bytes(read(0..0x300)?)),
        bytes("pages.ship-tiles", high_bytes(read(0..0x4000)?)),
        bytes("pages.flat", words(read(0x5c00..0x6000)?)),
        bytes("pages.tiles", words(read(0x6000..0x8000)?)),
    ])
}
