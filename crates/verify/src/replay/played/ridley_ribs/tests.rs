use crate::replay::played::rows::Playback;

const LAST_FIGHT_CUT: u64 = 1614;
const FIGHT: &str = "chain-any-0006-E0B5";
const FIRST_REVEAL: u64 = 577;
use super::super::{open_rows, read_lock, tests};
use super::*;
use crate::source::VRAM_WRITE_QUEUE_TAIL;
use actors::bosses::ridley::fight::RibLook;
use data::dma::Graphics;
use game::exact::encode::ridley::queue_ribs;
use import::rom::Rom;

use super::super::{Run, Stop, appearance, movement, ordinary, seed_controller};

fn content(sources: &crate::replay::Sources) -> ordinary::Content {
    ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn production_ribs_advance_all_thirty_reveals() {
    let sources = tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, FIGHT).unwrap();
    let seed = rows.record(0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let content = content(&sources);
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let mut reveals = 0_usize;
    let (held, stop) = run
        .witness_through(
            &mut rows,
            Playback::new(seed, controller, 1..=LAST_FIGHT_CUT),
            |_, _, fields| {
                if fields
                    .iter()
                    .any(|field| field.field == UPLOADS_FIELD && !field.bytes.is_empty())
                {
                    reveals = reveals.saturating_add(1);
                }
                Ok(())
            },
        )
        .unwrap();
    assert_eq!((held, stop), (LAST_FIGHT_CUT, Stop::End));
    assert_eq!(reveals, 30);
    tests::diagnostic(format_args!(
        "{held} fight cuts with {reveals} production ribs reveals"
    ));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_ribs_object_strips_match_native_reveals() {
    let sources = tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, FIGHT).unwrap();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let art = crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .looks
        .ridley_ribs;
    let seed = rows.record(0).unwrap();
    let mut video = Video::default();
    admit(&mut video, &seed).unwrap();

    let mut held = None;
    let mut null_cuts = 0_usize;
    let mut null_fields = 0_usize;
    let mut reveals = 0;
    let mut first_omitted_difference = None;
    let mut first_held_clock_difference = None;
    for cut in 0..=LAST_FIGHT_CUT {
        let record = rows.record(cut).unwrap();
        let clock = clock(decode_clock(&record.wram).unwrap());
        if clock != (Beat::Closed, 1) {
            first_held_clock_difference.get_or_insert(cut);
        }
        if cut == 1156 {
            assert_eq!(clock, (Beat::Opening, 1));
        }
        if cut >= 1157 {
            assert_eq!(clock, (Beat::Wide, 20), "ribs clock at fight cut {cut}");
        }
        let native = receipts(&record).unwrap();
        if let Some(previous) = &held {
            let expected = observations(clock, &native, &record.vram).unwrap();
            null_cuts = null_cuts.saturating_add(usize::from(&expected == previous));
            null_fields = null_fields.saturating_add(
                expected[..2]
                    .iter()
                    .zip(previous)
                    .filter(|(a, b)| a == b)
                    .count(),
            );
        }
        held = Some(observations(clock, &[], &record.vram).unwrap());
        if !native.is_empty() {
            assert_eq!(
                native.len(),
                2,
                "two native ribs descriptors at fight cut {cut}"
            );
            assert_eq!(VRAM_WRITE_QUEUE_TAIL.read(&record.wram).unwrap(), 0);
            let revealed = match clock.0 {
                Beat::Opening => RibLook::Closed,
                Beat::Wide | Beat::Closed => RibLook::PartlyOpen,
                Beat::Closing => RibLook::Wide,
            };
            if reveals == 0 {
                assert_eq!(cut, FIRST_REVEAL);
                assert_eq!(revealed, RibLook::Closed);
                for start in STRIP_STARTS {
                    assert!(
                        video.memory.vram[span(start)] == record.vram[span(start)],
                        "doorway picture already shows the first reveal at {start:#06x}"
                    );
                }
            }
            queue_ribs(&mut video.batch, revealed, &art).unwrap();
            check_reveal_receipt(cut, &mut video, &native);
            compare_cartridge_strips(rom.lorom(), &native, &video, cut);
            reveals += 1;
        }
        for start in STRIP_STARTS {
            assert!(
                video.memory.vram[span(start)] == record.vram[span(start)],
                "ribs strip at fight cut {cut}, VRAM {start:#06x}"
            );
            retain_omission(
                &mut first_omitted_difference,
                cut,
                &seed.vram[span(start)],
                &record.vram[span(start)],
            );
        }
    }
    assert_eq!(reveals, 30);
    assert_eq!((null_cuts, null_fields), (1033, 2617));
    assert_eq!(first_held_clock_difference, Some(FIRST_REVEAL));
    assert_eq!(first_omitted_difference, Some(597));
    tests::diagnostic(format_args!(
        "{reveals} native receipts restored through c{LAST_FIGHT_CUT}. \
             Omitted and shifted receipts differ at c{FIRST_REVEAL}. \
             The omitted picture first differs at c597."
    ));
}

fn compare_cartridge_strips(
    rom: import::rom::Lorom<'_>,
    native: &[Receipt],
    video: &Video,
    cut: u64,
) {
    for receipt in native {
        let rom_bytes = rom
            .read(
                import::rom::RomAddress::new(receipt.source.bank, receipt.source.offset),
                usize::from(receipt.bytes),
            )
            .unwrap();
        let wrote = &video.memory.vram[span(receipt.destination)];
        assert!(
            wrote
                .iter()
                .copied()
                .flat_map(u16::to_le_bytes)
                .eq(rom_bytes.iter().copied()),
            "published strip matches independent ROM source at fight cut {cut}"
        );
    }
}

fn retain_omission(found: &mut Option<u64>, cut: u64, closed: &[u16], current: &[u16]) {
    if closed != current {
        found.get_or_insert(cut);
    }
}

fn check_reveal_receipt(cut: u64, video: &mut Video, native: &[Receipt]) {
    if cut == FIRST_REVEAL {
        check_publication_controls(video, native);
    }
    assert!(
        restored_receipts(video) == native,
        "ribs upload receipt at fight cut {cut}"
    );
}

fn restored_receipts(video: &mut Video) -> Vec<Receipt> {
    *video = canonical::from_bytes(&canonical::try_to_bytes(video).unwrap()).unwrap();
    let serviced = video.process_vram_writes(&Graphics::default());
    assert_eq!(video.batch.vram.len(), 0);
    production_receipts(&serviced)
}

fn check_publication_controls(video: &Video, native: &[Receipt]) {
    let mut omitted = video.clone();
    omitted.batch.vram.clear();
    assert_eq!(restored_receipts(&mut omitted).len(), 0);
    assert!(
        !native.is_empty(),
        "an omitted first reveal loses both receipts"
    );

    let mut shifted = video.clone();
    let destination = &mut shifted.batch.vram[0].to.0;
    *destination = destination.checked_add(1).unwrap();
    let receipts = restored_receipts(&mut shifted);
    assert!(
        receipts != native,
        "a shifted upper row differs at the first receipt"
    );
    assert_eq!(receipts[1].destination, STRIP_STARTS[1]);
}
