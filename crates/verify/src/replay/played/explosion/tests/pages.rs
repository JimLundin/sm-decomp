use crate::replay::cartridge::pages::CartridgePages;
use crate::replay::compare::Observation;
use crate::replay::data_failure;
use crate::replay::{compared, result::Outcome, zebes};
use game::production::played::explosion::Pages;
use game::production::{Production, SceneFrame, escape_departure::Output};
use import::reader::Reader;
use import::rom::Rom;
use scenes::explosion::MapRegion;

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
    let mut previous = rows.record(241).unwrap();
    let mut departure = super::super::admit_seed(&sources.rom, &previous).unwrap();
    let mut reference = super::super::StationWitness::default();

    let extra = rows.extra_finished().unwrap();
    for cut in 242..=ZEBES_SETUP {
        let current = rows.record(cut).unwrap();
        let expected = crate::replay::explosion::timing(&previous, &current).unwrap();
        let input =
            super::super::departure_input(&departure, (&previous, &current), &extra).unwrap();
        assert_eq!(
            input,
            game::production::played::departure::Input::Scene(expected),
            "departure timing {cut}"
        );
        let output = match cut {
            STATION_SETUP | STATION_FLASH | ZEBES_SETUP => {
                replayed_cut(&mut departure, SceneFrame::Departure(&input))
            }
            _ => departure
                .advance(SceneFrame::Departure(&input).into())
                .unwrap(),
        };
        reference
            .check_outputs(
                (&departure, &output),
                crate::replay::departure::ReceivingCut {
                    previous: &previous,
                    current: &current,
                    cut,
                },
            )
            .unwrap();

        check_departure_page(&source, (&departure, &output), cut);
        if matches!(cut, STATION_SETUP | STATION_FLASH | ZEBES_SETUP) {
            check_departure_art(&departure, &current, cut);
        }
        previous = current;
    }

    let mut standalone = standalone_pages(&sources.rom, &mut rows);
    let setup = standalone.video().unwrap().memory.vram.as_slice();
    assert!(
        setup == departure.video().unwrap().memory.vram.as_slice(),
        "the standalone seed and Station handoff publish the same Zebes VRAM"
    );
    for cut in ZEBES_SETUP + 1..=1985 {
        let current = rows.record(cut).unwrap();
        zebes::play_cut(&mut standalone, &previous, &current, cut).unwrap();
        if matches!(cut, 1016 | 1046 | 1500 | 1985) {
            check_clear_view(&standalone, &current, cut);
        }
        previous = current;
    }
}

fn check_departure_art(played: &Production, record: &oracle_record::FrameRecord, cut: u64) {
    let mut video = played.video().unwrap().clone();
    let check = |trial: &game::state::video::Video| {
        crate::replay::played::cinematic::departure(record, trial, cut)
    };
    check(&video).unwrap();
    video.memory.vram.as_mut_slice()[0x3fff] ^= 1;
    check(&video).unwrap();
    video.memory.vram.as_mut_slice()[0] ^= 1;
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
    use game::state::video::{
        BgMode, ColourMath, ColourMathLayers, ColourMathSelect, DisplaySettings, Layer, Mosaic,
        Registers, WindowSettings, Windows,
    };

    let video = played.video().unwrap();
    let published = video.committed;
    let colour_math = published.colour_math;
    let windows = published.windows;
    let mut changed = video.clone();
    let check = |trial: &game::state::video::Video| {
        crate::replay::played::cinematic::zebes(record, trial, cut)
    };
    let difference = |field: &str| {
        Err(Outcome::Difference {
            cut,
            field: field.into(),
        })
    };
    changed.committed = Registers {
        settings: DisplaySettings(published.settings.0 ^ 2),
        ..published
    };
    if cut == 1016 {
        check(&changed).unwrap();
    } else {
        assert_eq!(check(&changed), difference("cinematic.visibility"));
    }
    changed.committed = Registers {
        colour_math: ColourMath {
            select: ColourMathSelect(0xc0),
            ..colour_math
        },
        ..published
    };
    assert_eq!(check(&changed), difference("cinematic.visibility"));
    changed.committed = Registers {
        mode: BgMode(published.mode.0 ^ 0x10),
        ..published
    };
    if cut == 1016 {
        assert_eq!(check(&changed), difference("cinematic.plane.tile-side"));
    } else {
        check(&changed).unwrap();
    }
    if matches!(cut, 1046 | 1500) {
        let wanted = if cut == 1500 {
            difference("cinematic.visibility")
        } else {
            Ok(())
        };
        changed.committed = Registers {
            mosaic: Mosaic(0x71),
            ..published
        };
        assert_eq!(check(&changed), wanted);
        changed.committed = Registers {
            colour_math: ColourMath {
                select: ColourMathSelect(published.colour_math.select.0 | 1),
                ..colour_math
            },
            ..published
        };
        assert_eq!(check(&changed), wanted);
    }
    if cut == 1985 {
        changed.committed = Registers {
            settings: DisplaySettings(published.settings.0 ^ 8),
            ..published
        };
        assert_eq!(check(&changed), difference("cinematic.visibility"));
        let mut main_window_mask = published.main_window_mask;
        main_window_mask.insert(Layer::Objects);
        let [first, second, _] = published.windows.select;
        changed.committed = Registers {
            main_window_mask,
            windows: Windows {
                select: [first, second, WindowSettings(2)],
                edges: [0, 0, 0, 0],
                ..windows
            },
            ..published
        };
        check(&changed).unwrap();
        changed.committed = Registers {
            colour_math: ColourMath {
                select: ColourMathSelect(2),
                layers: ColourMathLayers(0x60),
                ..colour_math
            },
            ..published
        };
        check(&changed).unwrap();
    }
}

fn check_departure_page(
    source: &CartridgePages,
    (departure, output): (&Production, &game::production::ProductionOutputs),
    cut: u64,
) {
    let (expected, controls): (&[Observation], &[PageChange]) = match cut {
        STATION_SETUP => (
            &source.station,
            &[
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
            ],
        ),
        STATION_FLASH => {
            let vram = departure.video().unwrap().memory.vram.as_slice();
            assert!(
                vram[..0x4000]
                    .iter()
                    .map(|word| word.to_le_bytes()[1])
                    .eq(source.station[1].bytes.iter().copied()),
                "the flash keeps the original affine pixels"
            );
            (
                &source.flash,
                &[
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
                ],
            )
        }
        ZEBES_SETUP => (
            &source.zebes,
            &[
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
            ],
        ),
        _ => return,
    };
    let project = |played: &Production| match output.escape() {
        Some(Output::Explosion(out)) => page_writes(played, &out.pages).unwrap(),
        Some(Output::Zebes(_)) => page_observations(played.video().unwrap().memory.vram.as_slice())
            .unwrap()
            .to_vec(),
        _ => panic!("departure art cut {cut}"),
    };
    compared(cut, expected, &project(departure)).unwrap();
    PageControls {
        cut,
        expected,
        controls,
    }
    .detect_changes(departure, project);
}

fn standalone_pages(rom: &std::path::Path, rows: &mut super::super::Rows<'_>) -> Production {
    let mut previous = rows.record(ZEBES_SEED).unwrap();
    let mut standalone = zebes::admit_seed(rom, &previous).unwrap();
    for cut in ZEBES_SEED + 1..=ZEBES_SETUP {
        let current = rows.record(cut).unwrap();
        let input = SceneFrame::Zebes(zebes::cadence(&current));
        let output = replayed_cut(&mut standalone, input);
        let Some(Output::Zebes(zebes)) = output.escape() else {
            panic!("standalone Zebes cut {cut}");
        };
        compared(
            cut,
            &zebes::expected(&previous, &current).unwrap().fields,
            &zebes::actual(&standalone, zebes).unwrap(),
        )
        .unwrap();
        previous = current;
    }
    standalone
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
    fn applied(&self, production: &Production, cut: u64) -> Production {
        let &Self { word, mask, field } = self;
        let mut world = production.world().clone();
        let Some(game::VideoState::Platform(video)) = world.video.as_mut() else {
            panic!("departure video at cut {cut}");
        };
        let Some(cell) = video.memory.vram.as_mut_slice().get_mut(word) else {
            panic!("departure control {field} at cut {cut}: VRAM word {word:#x}");
        };
        *cell ^= mask;
        Production::admit_scene_state(
            world,
            production.content().scene.clone().unwrap(),
            game::production::Rules::default(),
        )
        .unwrap()
    }
}

struct PageControls<'a> {
    cut: u64,
    expected: &'a [Observation],
    controls: &'a [PageChange],
}

impl PageControls<'_> {
    fn detect_changes(
        &self,
        production: &Production,
        project: impl Fn(&Production) -> Vec<Observation>,
    ) {
        let &Self {
            cut,
            expected,
            controls,
        } = self;
        for change in controls {
            let field = change.field;
            let changed = change.applied(production, cut);
            let actual = project(&changed);
            assert_eq!(
                compared(cut, expected, &actual),
                Err(Outcome::Difference {
                    cut,
                    field: field.into()
                }),
            );
            let other: Vec<_> = expected
                .iter()
                .filter(|sample| sample.field != field)
                .cloned()
                .collect();
            compared(cut, &other, &actual).unwrap();
        }
    }
}

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().copied().flat_map(u16::to_le_bytes).collect()
}

fn page_writes(production: &Production, pages: &[Pages]) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::new();
    for page in pages {
        let vram = production
            .video()
            .ok_or_else(|| data_failure(None, "station published video"))?
            .memory
            .vram
            .as_slice();
        fields.extend(published_page(vram, page)?);
    }
    Ok(fields)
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
            vec![
                bytes(
                    "map",
                    affine.iter().map(|&word| word.to_le_bytes()[0]).collect(),
                ),
                bytes(
                    "plane-tiles",
                    affine.iter().map(|&word| word.to_le_bytes()[1]).collect(),
                ),
                bytes("sprite-tiles", words(read(0x6000..0x8000)?)),
            ]
        }
        Pages::Ship(region, _) => {
            let (field, span) = match region {
                MapRegion::Upper => ("ship-front", 0..0x300),
                MapRegion::Lower => ("empty-lower", 0x300..0x600),
            };
            vec![bytes(
                field,
                read(span)?
                    .iter()
                    .map(|&word| word.to_le_bytes()[0])
                    .collect(),
            )]
        }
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
        bytes(
            "pages.ship",
            read(0..0x300)?
                .iter()
                .map(|&word| word.to_le_bytes()[0])
                .collect(),
        ),
        bytes(
            "pages.ship-tiles",
            read(0..0x4000)?
                .iter()
                .map(|&word| word.to_le_bytes()[1])
                .collect(),
        ),
        bytes("pages.flat", words(read(0x5c00..0x6000)?)),
        bytes("pages.tiles", words(read(0x6000..0x8000)?)),
    ])
}
