use crate::replay::compare::Observation;
use crate::replay::{compared, result::Outcome, zebes};
use game::production::{Production, SceneFrame, escape_departure::Output};
use import::reader::{Place, Reader};
use import::rom::Rom;

const STATION_SETUP: u64 = 283;
const STATION_FLASH: u64 = 733;
const ZEBES_SEED: u64 = 1004;
const ZEBES_SETUP: u64 = 1014;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn station_and_zebes_published_pages_match_cartridge_and_native_vram() {
    use super::super::super::{open_rows, read_lock, tests::sources};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0011-DF45";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let objects = super::super::object_rom(rom.lorom()).unwrap();
    let source = CartridgePages::read(Reader::new(rom.lorom(), "departure art sources"));
    let mut previous = rows.record(241).unwrap();
    let (mut departure, content) = super::super::admit_seed(&sources.rom, &previous).unwrap();
    let mut reference = super::super::StationWitness::default();

    for cut in 242..=ZEBES_SETUP {
        let current = rows.record(cut).unwrap();
        let timing = crate::replay::explosion::timing(&previous, &current).unwrap();
        let input =
            super::super::departure_input(&departure, (&previous, &current), timing).unwrap();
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
                (&content, &mut rows, objects),
            )
            .unwrap();

        check_departure_page(&source, (&departure, &output), &content.station, cut);
        previous = current;
    }

    let standalone = standalone_pages(&sources.rom, &mut rows);
    let setup = &standalone.video().unwrap().memory.vram;
    assert!(
        setup == &departure.video().unwrap().memory.vram,
        "the standalone seed and Station handoff publish the same Zebes VRAM"
    );
    retained_pixel_difference(&sources.rom, &mut rows);
}

fn check_departure_page(
    source: &CartridgePages,
    (departure, output): (&Production, &game::production::ProductionOutputs),
    station: &data::assets::explosion::Station,
    cut: u64,
) {
    let (expected, controls): (&[Observation], &[(usize, u16, &str)]) = match cut {
        STATION_SETUP => (
            &source.station,
            &[
                (0, 1, "explosion.map"),
                (0, 0x0100, "explosion.plane-tiles"),
                (0x6000, 1, "explosion.sprite-tiles"),
            ],
        ),
        STATION_FLASH => {
            let vram = &departure.video().unwrap().memory.vram;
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
                    (0, 1, "explosion.ship-front"),
                    (0x300, 1, "explosion.empty-lower"),
                ],
            )
        }
        ZEBES_SETUP => (
            &source.zebes,
            &[
                (0, 1, "zebes.pages.ship"),
                (0x5c00, 0x4000, "zebes.pages.flat"),
                (0x6000, 1, "zebes.pages.tiles"),
            ],
        ),
        _ => return,
    };
    let project = |played: &Production| match output.escape() {
        Some(Output::Explosion(out)) => crate::replay::explosion::actual(
            played,
            Some(out),
            &mut crate::replay::explosion::HeldPlane::default(),
            station,
        )
        .unwrap(),
        Some(Output::Zebes(out)) => zebes::actual(played, out).unwrap(),
        _ => panic!("departure art cut {cut}"),
    };
    compared(cut, expected, &project(departure)).unwrap();
    detects_written_byte_changes(departure, (cut, expected), controls, project);
}

fn standalone_pages(rom: &std::path::Path, rows: &mut super::super::Rows<'_>) -> Production {
    let mut previous = rows.record(ZEBES_SEED).unwrap();
    let mut standalone = zebes::admit_seed(rom, &previous).unwrap();
    for cut in ZEBES_SEED + 1..=ZEBES_SETUP {
        let current = rows.record(cut).unwrap();
        let input = SceneFrame::Zebes(zebes::cadence(&current));
        let output = replayed_cut(&mut standalone, input);
        let Some(Output::Zebes(output)) = output.escape() else {
            panic!("standalone Zebes cut {cut}");
        };
        compared(
            cut,
            &zebes::expected(&previous, &current).unwrap().fields,
            &zebes::actual(&standalone, output).unwrap(),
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

struct CartridgePages {
    station: [Observation; 3],
    flash: [Observation; 2],
    zebes: [Observation; 4],
}

impl CartridgePages {
    fn read(read: Reader<'_>) -> Self {
        let decompress = |bank, address| read.decompressed(Place::new(bank, address)).unwrap();
        let field = |name: &str, bytes| Observation {
            field: name.into(),
            bytes,
        };
        let maps = decompress(0x96, 0xfe69);
        let mut station = maps[0x600..0xc00].to_vec();
        let outside = read.byte(Place::new(0x8b, 0xc1b8)).unwrap();
        station.resize(0x4000, outside);
        let shared_pixels = &decompress(0x95, 0xa82f)[..0x4000];
        let common = read.bytes(Place::new(0x9a, 0xd200), 0x1a00).unwrap();
        let space = decompress(0x96, 0xd10a);
        let sprites = [common, &space[0x1a00..0x4000]].concat();
        let flat = decompress(0x97, 0x8adb);
        let graphics = decompress(0x96, 0xec76);
        Self {
            station: [
                field("explosion.map", station),
                field("explosion.plane-tiles", shared_pixels.to_vec()),
                field("explosion.sprite-tiles", sprites),
            ],
            flash: [
                field("explosion.ship-front", maps[..0x300].to_vec()),
                field("explosion.empty-lower", maps[0xc00..0xf00].to_vec()),
            ],
            zebes: [
                field("zebes.pages.ship", maps[0x300..0x600].to_vec()),
                field("zebes.pages.ship-tiles", shared_pixels.to_vec()),
                field("zebes.pages.flat", flat[..0x800].to_vec()),
                field("zebes.pages.tiles", graphics[..0x4000].to_vec()),
            ],
        }
    }
}

fn detects_written_byte_changes(
    production: &Production,
    (cut, expected): (u64, &[Observation]),
    controls: &[(usize, u16, &str)],
    project: impl Fn(&Production) -> Vec<Observation>,
) {
    use game::production::Rules;

    for &(at, mask, field) in controls {
        let mut world = production.world().clone();
        let Some(game::VideoState::Platform(video)) = world.video.as_mut() else {
            panic!("departure video at cut {cut}");
        };
        video.memory.vram[at] ^= mask;
        let changed = Production::admit_scene_state(
            world,
            production.content().scene.clone().unwrap(),
            Rules::default(),
        )
        .unwrap();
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

fn retained_pixel_difference(rom: &std::path::Path, rows: &mut super::super::Rows<'_>) {
    use game::production::{Rules, SceneContent};

    let seed = rows.record(ZEBES_SEED).unwrap();
    let (mut world, content) = zebes::seed_state(rom, &seed).unwrap();
    let Some(game::VideoState::Platform(video)) = world.video.as_mut() else {
        panic!("Zebes carries the admitted video");
    };
    video.memory.vram[0] ^= 0x0100;
    let mut standalone = Production::admit_scene_state(
        world,
        SceneContent::Zebes(Box::new(content)),
        Rules::default(),
    )
    .unwrap();
    let mut previous = seed;
    for cut in ZEBES_SEED + 1..ZEBES_SETUP {
        let current = rows.record(cut).unwrap();
        zebes::play_cut(&mut standalone, &previous, &current, cut).unwrap();
        previous = current;
    }
    let current = rows.record(ZEBES_SETUP).unwrap();
    assert_eq!(
        zebes::play_cut(&mut standalone, &previous, &current, ZEBES_SETUP),
        Err(Outcome::Difference {
            cut: ZEBES_SETUP,
            field: "zebes.pages.ship-tiles".into(),
        })
    );
}
