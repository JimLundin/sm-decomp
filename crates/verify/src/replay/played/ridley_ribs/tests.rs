#![cfg(test)]

use crate::replay::played::rows::{Playback, Replay};
use crate::replay::played::{Collected, ReplayStop, Witness, WitnessedCut};

const LAST_FIGHT_CUT: u64 = 1614;
const FIGHT: &str = "chain-any-0006-E0B5";
const FIRST_REVEAL: u64 = 577;
use super::super::{open_rows, read_lock, tests};
use super::{
    BEAT_FIELD, FightRibs, FrameRecord, LOWER_FIELD, Observation, Outcome, RibBeat, STRIP_STARTS,
    STRIP_WORDS, UPPER_FIELD, Video, admit, clock_fields, data_failure, decode_clock, picture,
    span, strip,
};
use crate::source::VRAM_QUEUE_TAIL;
use crate::source::VRAM_WRITE_QUEUE;
use actors::bosses::ridley::fight::{RibLook, ribs::RibWait};
use data::dma::GraphicsRef;
use game::state::video::VramWord;
const STRIP_BYTES: u16 = 64;
use game::exact::encode::ridley::queue_ribs;
use import::rom::Rom;

use super::super::{Run, ordinary, seed_controller};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn production_ribs_advance_all_thirty_reveals() {
    let sources = tests::sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, FIGHT).unwrap();
    let seed = rows.record(0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let closed = Vec::from([Observation::encoded(BEAT_FIELD, &RibBeat::Closed).unwrap()]);
    let Collected {
        replay: ReplayStop { held, stop },
        value: beats,
    } = run
        .witness_through(
            &mut rows,
            Witness {
                playback: Playback::new(seed, controller, 1..=LAST_FIGHT_CUT),
                value: closed,
            },
            record_beat,
        )
        .unwrap();
    assert_eq!(
        ReplayStop { held, stop },
        ReplayStop::expected_end(LAST_FIGHT_CUT)
    );
    let reveals = beats
        .chunk_by(|beat, next| beat == next)
        .count()
        .saturating_sub(1);
    assert_eq!(reveals, 30);
    tests::diagnostic(&format!(
        "{held} fight cuts with {reveals} production ribs reveals"
    ));
}

fn record_beat(
    mut beats: Vec<Observation>,
    _: &Run<'_>,
    WitnessedCut { fields, .. }: WitnessedCut,
) -> Result<Vec<Observation>, Outcome> {
    let beat = fields
        .into_iter()
        .find(|field| field.field == BEAT_FIELD)
        .ok_or_else(|| data_failure(None, BEAT_FIELD))?;
    beats.push(beat);
    Ok(beats)
}

const HELD_CLOCK: FightRibs = FightRibs {
    beat: RibBeat::Closed,
    remaining: RibWait::new(1).unwrap(),
};
const FIRST_REVEAL_CLOCK: FightRibs = FightRibs {
    beat: RibBeat::Opening,
    remaining: RibWait::new(1).unwrap(),
};
const WIDE_CLOCK: FightRibs = FightRibs {
    beat: RibBeat::Wide,
    remaining: RibWait::new(20).unwrap(),
};

struct StripTally {
    seed_vram: Vec<u16>,
    held: Option<Vec<Observation>>,
    null_cuts: usize,
    null_fields: usize,
    first_omitted_difference: Option<u64>,
    clock_departure: Option<u64>,
    reveals: usize,
}

impl StripTally {
    fn new(seed: &FrameRecord) -> Self {
        Self {
            seed_vram: seed.vram.clone(),
            held: None,
            null_cuts: 0,
            null_fields: 0,
            first_omitted_difference: None,
            clock_departure: None,
            reveals: 0,
        }
    }

    fn note_reveal(&mut self) {
        self.reveals = self.reveals.strict_add(1);
    }

    fn note_clock(&mut self, cut: u64, clock: FightRibs) {
        if clock != HELD_CLOCK {
            let _ = self.clock_departure.get_or_insert(cut);
        }
        if cut == 1156 {
            assert_eq!(clock, FIRST_REVEAL_CLOCK);
        }
        if cut >= 1157 {
            assert_eq!(clock, WIDE_CLOCK, "ribs clock at fight cut {cut}");
        }
    }

    fn note_held(&mut self, expected: Vec<Observation>) {
        if let Some(previous) = &self.held {
            self.null_cuts = self
                .null_cuts
                .saturating_add(usize::from(&expected == previous));
            self.null_fields = self
                .null_fields
                .saturating_add(leading_equal_fields(&expected, previous));
        }
        self.held = Some(expected);
    }

    fn note_strips(&mut self, cut: u64, video: &Video, record: &FrameRecord) {
        for start in STRIP_STARTS {
            assert_eq!(
                video.memory.vram.as_slice().get(span(start)),
                record.vram.get(span(start)),
                "ribs strip at fight cut {cut}, VRAM {start:#06x}"
            );
            retain_omission(
                &mut self.first_omitted_difference,
                cut,
                self.seed_vram.get(span(start)).expect("seed ribs strip"),
                record.vram.get(span(start)).expect("native ribs strip"),
            );
        }
    }

    fn finish(self) {
        let Self {
            null_cuts,
            null_fields,
            first_omitted_difference,
            clock_departure,
            reveals,
            ..
        } = self;
        assert_eq!(reveals, 30);
        assert_eq!((null_cuts, null_fields), (1033, 2617));
        assert_eq!(clock_departure, Some(FIRST_REVEAL));
        assert_eq!(first_omitted_difference, Some(597));
        tests::diagnostic(&format!(
            "{reveals} native receipts restored through c{LAST_FIGHT_CUT}. \
             Omitted and shifted receipts differ at c{FIRST_REVEAL}. \
             The omitted picture first differs at c597."
        ));
    }
}

const fn revealed_look(beat: RibBeat) -> RibLook {
    match beat {
        RibBeat::Opening => RibLook::Closed,
        RibBeat::Wide | RibBeat::Closed => RibLook::PartlyOpen,
        RibBeat::Closing => RibLook::Wide,
    }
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

    let mut tally = StripTally::new(&seed);
    for cut in 0..=LAST_FIGHT_CUT {
        let record = rows.record(cut).unwrap();
        let clock = decode_clock(&record.wram).unwrap();
        tally.note_clock(cut, clock);
        let native = receipts(&record).unwrap();
        tally.note_held(exact_strip_observations(clock, &record.vram));
        if !native.is_empty() {
            assert_eq!(
                native.len(),
                2,
                "two native ribs descriptors at fight cut {cut}"
            );
            assert_eq!(VRAM_QUEUE_TAIL.read(&record.wram).unwrap(), 0);
            let revealed = revealed_look(clock.beat);
            let reveal = Reveal { cut, revealed };
            check_first_reveal(tally.reveals, reveal, &video, &record.vram);
            queue_ribs(&mut video.batch, revealed, &art).unwrap();
            video = check_reveal_receipt(cut, &video, &native);
            compare_cartridge_strips(rom.lorom(), &native, &video, cut);
            tally.note_reveal();
        }
        tally.note_strips(cut, &video, &record);
    }
    tally.finish();
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn real_rib_reveals_publish_and_only_drawn_pixels_are_compared() -> Result<(), Outcome> {
    use super::super::tests::RoomFixture;

    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(FIGHT, FIRST_REVEAL - 1)?;
    let controller = seed_controller(&seed)?;
    let mut replay = Replay::new(Playback::new(seed, controller, FIRST_REVEAL..=1158));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        check_reveal_turn(&mut run, turn)?;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct StripWrite {
    start: VramWord,
    words: usize,
    step: game::state::video::VramStep,
}

const fn row_strip(start: u16) -> StripWrite {
    StripWrite {
        start: VramWord(start),
        words: STRIP_WORDS,
        step: game::state::video::VramStep::Row,
    }
}

fn check_reveal_turn(
    run: &mut super::super::Run,
    turn: &super::super::rows::Turn,
) -> Result<(), Outcome> {
    let output = turn.advance(run)?.outputs;
    if turn.cut == FIRST_REVEAL {
        let writes = Vec::from_iter(
            output
                .serviced_vram
                .iter()
                .filter(|write| STRIP_STARTS.map(VramWord).contains(&write.to))
                .map(|write| StripWrite {
                    start: write.to,
                    words: write.words.len(),
                    step: write.step,
                }),
        );
        assert_eq!(writes, STRIP_STARTS.map(row_strip));
    }
    if matches!(turn.cut, 597 | 1158) {
        let vram = run.view()?.video.video.memory.vram.as_slice();
        check_drawn_pixels(&turn.current, vram)?;
    }
    Ok(())
}

fn check_drawn_pixels(record: &FrameRecord, vram: &[u16]) -> Result<(), Outcome> {
    use crate::replay::compared;

    let reached = picture(record)?;
    let [start, ..] = STRIP_STARTS;
    let expected = strip(UPPER_FIELD, start, &reached, &record.vram)?;
    let actual = strip(UPPER_FIELD, start, &reached, vram)?;
    compared(record.index, std::slice::from_ref(&expected), &[actual])?;
    let flipped = span(start);
    let faulty: Vec<u16> = vram
        .iter()
        .enumerate()
        .map(|(at, &word)| flipped_word(&flipped, at, word))
        .collect();
    let changed = strip(UPPER_FIELD, start, &reached, &faulty)?;
    let wanted = if record.index == 597 {
        Err(Outcome::Difference {
            cut: 597,
            field: UPPER_FIELD.into(),
        })
    } else {
        Ok(())
    };
    assert_eq!(compared(record.index, &[expected], &[changed]), wanted);
    Ok(())
}

fn flipped_word(flipped: &std::ops::Range<usize>, at: usize, word: u16) -> u16 {
    if flipped.contains(&at) {
        word ^ u16::MAX
    } else {
        word
    }
}

fn exact_strip_observations(clock: FightRibs, vram: &[u16]) -> Vec<Observation> {
    clock_fields(clock)
        .unwrap()
        .into_iter()
        .chain(
            [UPPER_FIELD, LOWER_FIELD]
                .into_iter()
                .zip(STRIP_STARTS)
                .map(|(field, start)| Observation {
                    field: field.into(),
                    bytes: vram
                        .get(span(start))
                        .expect("the strip's words are in VRAM")
                        .iter()
                        .flat_map(|word| word.to_le_bytes())
                        .collect(),
                }),
        )
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reveal {
    cut: u64,
    revealed: RibLook,
}

fn check_first_reveal(reveals: usize, reveal: Reveal, video: &Video, native: &[u16]) {
    if reveals == 0 {
        assert_eq!(
            reveal,
            Reveal {
                cut: FIRST_REVEAL,
                revealed: RibLook::Closed
            }
        );
        for start in STRIP_STARTS {
            assert!(
                video.memory.vram.as_slice().get(span(start)) == native.get(span(start)),
                "doorway picture already shows the first reveal at {start:#06x}"
            );
        }
    }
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
        let wrote = video
            .memory
            .vram
            .as_slice()
            .get(span(receipt.destination))
            .expect("published ribs strip");
        assert!(
            wrote
                .iter()
                .copied()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>()
                == rom_bytes,
            "published strip matches independent ROM source at fight cut {cut}"
        );
    }
}

fn retain_omission(found: &mut Option<u64>, cut: u64, closed: &[u16], current: &[u16]) {
    if closed != current {
        let _ = found.get_or_insert(cut);
    }
}

fn check_reveal_receipt(cut: u64, video: &Video, native: &[Receipt]) -> Video {
    let destinations = native.iter().map(|r| r.destination).collect::<Vec<u16>>();
    if cut == FIRST_REVEAL {
        let mut omitted = video.clone();
        omitted.batch.vram.clear();
        assert_eq!(restored_rows(&omitted).rows, []);
        let (first, rest) = video.batch.vram.split_first().expect("a queued strip");
        let VramWord(start) = first.to;
        let moved = game::state::video::VramTransfer {
            to: VramWord(start.checked_add(1).unwrap()),
            ..first.clone()
        };
        let shifted = queueing(
            video,
            Vec::from_iter(core::iter::once(moved).chain(rest.iter().cloned())),
        );
        let rows = restored_rows(&shifted).rows;
        assert_ne!(rows, destinations);
        assert_eq!(rows.get(1), Some(&STRIP_STARTS[1]));
    }
    let restored = restored_rows(video);
    assert_eq!(restored.rows, destinations, "ribs rows at cut {cut}");
    restored.video
}

fn queueing(video: &Video, vram: Vec<game::state::video::VramTransfer>) -> Video {
    Video {
        batch: game::state::video::NmiBatch {
            vram,
            ..video.batch.clone()
        },
        ..video.clone()
    }
}

struct RestoredRows {
    video: Video,
    rows: Vec<u16>,
}

fn restored_rows(video: &Video) -> RestoredRows {
    let mut restored: Video =
        canonical::from_bytes(&canonical::try_to_bytes(video).unwrap()).unwrap();
    let rows = restored.process_vram_writes();
    assert_eq!(restored.batch.vram, []);
    RestoredRows {
        video: restored,
        rows: rows.iter().map(row_start).collect(),
    }
}

fn row_start(write: &game::state::video::VramTransfer) -> u16 {
    assert_eq!(write.words.len(), STRIP_WORDS);
    assert_eq!(write.step, game::state::video::VramStep::Row);
    let VramWord(start) = write.to;
    start
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Receipt {
    destination: u16,
    source: GraphicsRef,
    bytes: u16,
}

fn receipts(record: &FrameRecord) -> Result<Vec<Receipt>, Outcome> {
    let table = VRAM_WRITE_QUEUE
        .read(&record.wram)
        .map_err(|_| data_failure(Some(record.index), "native ribs art"))?;
    let (descriptors, _) = table.as_chunks::<7>();
    let strips: &[[u8; 7]; 2] = descriptors
        .first_chunk()
        .ok_or_else(|| data_failure(Some(record.index), "native ribs art"))?;
    Ok(strips
        .iter()
        .copied()
        .zip(STRIP_STARTS)
        .filter_map(|(descriptor, destination)| strip_receipt(descriptor, destination))
        .collect())
}

fn strip_receipt([ll, lh, sl, sh, bank, dl, dh]: [u8; 7], destination: u16) -> Option<Receipt> {
    let from = GraphicsRef {
        bank,
        offset: u16::from_le_bytes([sl, sh]),
    };
    let to = u16::from_le_bytes([dl, dh]);
    let bytes = u16::from_le_bytes([ll, lh]);
    if to == destination && bytes == STRIP_BYTES && from.bank == 0xb0 {
        Some(Receipt {
            destination: to,
            source: from,
            bytes,
        })
    } else {
        None
    }
}

fn leading_equal_fields(expected: &[Observation], previous: &[Observation]) -> usize {
    (0..2)
        .filter(|&field| {
            expected.get(field).is_some() && expected.get(field) == previous.get(field)
        })
        .count()
}
