use super::{data_failure, result::Outcome};
use actors::bosses::ridley::outcome::RidleyOutcome;
use oracle_record::FrameRecord;

const ROUTINE: usize = 0x0fa8;
const WARNING: u16 = 0xc04e;
const ESCAPE: u16 = 0xaa50;
const PHASE: usize = 0x0fb2;
const PROGRESS: usize = 0x0fb0;
const GLOW: usize = 0x8030;
const CURSOR: usize = 0x8036;
const WAIT: usize = 0x803a;
const AUDIBLE: usize = 0x803e;
const STATION: usize = 0x093f;
#[cfg(test)]
const SUBTITLES: usize = 0x09e2;
const BOSS_PROGRESS: usize = 0xd82e;
const DOOR_LOCK: usize = 0x0fea;
const WALLS: [usize; 2] = [0x1006, 0x1046];
const MUSIC_TAIL: usize = 0x0639;
const MUSIC_IDS: usize = 0x0619;
const MUSIC_DELAYS: usize = 0x0629;
#[cfg(test)]
const CURRENT_TRACK: usize = 0x07f5;
const STROKE_TAIL: usize = 0x0647;
const STROKE_IDS: usize = 0x0666;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) enum StrokeBeat {
    Silent,
    Audible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) enum Phase {
    Ready,
    Art(u16),
    Heading(u16),
    Typing {
        consumed: u16,
        wait: u16,
        beat: StrokeBeat,
    },
    EscapeReady,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cut {
    pub(crate) phase: Phase,
    pub(crate) glow: u16,
    pub(crate) station: u16,
    pub(crate) ridley: RidleyOutcome,
    door: Door,
    walls: [WallVisibility; 2],
    pub(crate) countdown: hud::Countdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    Unlocked,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WallVisibility {
    Shown,
    Hidden,
}

pub(crate) fn is_warning_room(seed: &FrameRecord) -> bool {
    matches!(word(&seed.wram, ROUTINE), Ok(WARNING | ESCAPE))
}

fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "native warning byte"))
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    let end = at.saturating_add(2);
    wram.get(at..end)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "native warning word"))
}

fn loaded(pointer: u16, start: u16) -> Option<u16> {
    let bytes = pointer.checked_sub(start)?;
    if bytes.is_multiple_of(7) {
        Some(bytes / 7)
    } else {
        None
    }
}

const fn consumed(pointer: u16) -> Option<u16> {
    match pointer {
        0xc450 => Some(0),
        0xc459..=0xc46e => pointer.checked_sub(0xc458),
        0xc473..=0xc484 => pointer.checked_sub(0xc45c),
        0xc489..=0xc49a => pointer.checked_sub(0xc460),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextCell {
    Letter(usize),
    Blank(usize),
}

struct TransferWindow {
    start_address: u16,
    record_count: usize,
}

pub(crate) fn transfers(rom: import::rom::Lorom<'_>) -> Option<Vec<std::ops::Range<usize>>> {
    let spans = [
        TransferWindow {
            start_address: 0xc4cb,
            record_count: 7,
        },
        TransferWindow {
            start_address: 0xc4fe,
            record_count: 8,
        },
    ]
    .into_iter()
    .map(|window| window_transfers(rom, window))
    .collect::<Option<Vec<Vec<std::ops::Range<usize>>>>>()?;
    Some(Vec::from_iter(spans.into_iter().flatten()))
}

fn window_transfers(
    rom: import::rom::Lorom<'_>,
    TransferWindow {
        start_address,
        record_count,
    }: TransferWindow,
) -> Option<Vec<std::ops::Range<usize>>> {
    use import::rom::RomAddress;
    let table = rom
        .read(
            RomAddress::new(0xa6, start_address),
            record_count.checked_mul(7)?,
        )
        .ok()?;
    let (chunks, _) = table.as_chunks::<7>();
    chunks.iter().map(|&row| transfer_span(row)).collect()
}

fn transfer_span([lo, hi, _, _, _, dest_lo, dest_hi]: [u8; 7]) -> Option<std::ops::Range<usize>> {
    let bytes = u16::from_le_bytes([lo, hi]);
    let destination = usize::from(u16::from_le_bytes([dest_lo, dest_hi]));
    let end = destination.checked_add(usize::from(bytes / 2))?;
    if bytes == 0 || !bytes.is_multiple_of(2) || end > 0x8000 {
        None
    } else {
        Some(destination..end)
    }
}

struct TextCommand {
    byte_offset: usize,
    character_count: usize,
}

pub(crate) fn text_cells(rom: import::rom::Lorom<'_>) -> Option<Vec<TextCell>> {
    use import::rom::RomAddress;
    let encoded = rom.read(RomAddress::new(0xa6, 0xc450), 76).ok()?;
    let commands = [
        TextCommand {
            byte_offset: 4,
            character_count: 22,
        },
        TextCommand {
            byte_offset: 30,
            character_count: 18,
        },
        TextCommand {
            byte_offset: 52,
            character_count: 18,
        },
    ]
    .into_iter()
    .map(|command| command_cells(encoded, command))
    .collect::<Option<Vec<Vec<TextCell>>>>()?;
    Some(Vec::from_iter(commands.into_iter().flatten()))
}

fn command_cells(
    encoded: &[u8],
    TextCommand {
        byte_offset,
        character_count,
    }: TextCommand,
) -> Option<Vec<TextCell>> {
    let block = encoded.get(byte_offset..)?;
    let Some((&[13, 0, low, high], letters)) = block.split_first_chunk::<4>() else {
        return None;
    };
    let start = usize::from(u16::from_le_bytes([low, high]));
    Some(Vec::from_iter(
        (start..)
            .zip(letters.get(..character_count)?)
            .map(|(position, byte)| match byte {
                b' ' => TextCell::Blank(position),
                _ => TextCell::Letter(position),
            }),
    ))
}

fn bad_phase() -> Outcome {
    data_failure(None, "native warning phase or progress")
}

fn phase(wram: &[u8]) -> Result<Phase, Outcome> {
    match (word(wram, ROUTINE)?, word(wram, PHASE)?) {
        (WARNING, step) => warning_phase(wram, step),
        (ESCAPE, 0) => Ok(Phase::Escape),
        _ => Err(bad_phase()),
    }
}

fn warning_phase(wram: &[u8], step: u16) -> Result<Phase, Outcome> {
    match step {
        0 => Ok(Phase::Ready),
        2 => art_phase(wram, 0xc4cb, 1..=6, 0),
        4 => art_phase(wram, 0xc4fe, 1..=7, 6),
        6 => Ok(Phase::Heading(word(wram, PROGRESS)?)),
        10 => typing_phase(wram),
        12 => Ok(Phase::EscapeReady),
        _ => Err(bad_phase()),
    }
}

fn art_phase(
    wram: &[u8],
    start: u16,
    runs: std::ops::RangeInclusive<u16>,
    earlier: u16,
) -> Result<Phase, Outcome> {
    Ok(Phase::Art(
        loaded(word(wram, PROGRESS)?, start)
            .filter(|run| runs.contains(run))
            .ok_or_else(bad_phase)?
            .saturating_add(earlier),
    ))
}

fn typing_phase(wram: &[u8]) -> Result<Phase, Outcome> {
    Ok(Phase::Typing {
        consumed: consumed(word(wram, CURSOR)?).ok_or_else(bad_phase)?,
        wait: word(wram, WAIT)?,
        beat: match word(wram, AUDIBLE)? {
            0 => Ok(StrokeBeat::Silent),
            1 => Ok(StrokeBeat::Audible),
            _ => Err(data_failure(None, "native warning stroke selector")),
        }?,
    })
}

fn wall(wram: &[u8], slot: usize) -> Result<WallVisibility, Outcome> {
    let flags = word(wram, slot)?;
    Ok(if flags & 0x0100 == 0 {
        WallVisibility::Shown
    } else {
        WallVisibility::Hidden
    })
}

pub(crate) fn state(record: &FrameRecord) -> Result<Cut, Outcome> {
    let wram = &record.wram;
    let [left, right] = WALLS;
    Ok(Cut {
        phase: phase(wram)?,
        glow: word(wram, GLOW)?,
        station: word(wram, STATION)?,
        ridley: if byte(wram, BOSS_PROGRESS)? & 1 == 0 {
            RidleyOutcome::Undefeated
        } else {
            RidleyOutcome::Defeated
        },
        door: if word(wram, DOOR_LOCK)? == 0 {
            Door::Unlocked
        } else {
            Door::Locked
        },
        walls: [wall(wram, left)?, wall(wram, right)?],
        countdown: super::hud::countdown_origin(wram)?,
    })
}

const MUSIC_RING_BYTES: core::num::NonZeroUsize = core::num::NonZeroUsize::new(16).unwrap();
const STROKE_RING_BYTES: core::num::NonZeroUsize = core::num::NonZeroUsize::new(16).unwrap();
const MUSIC_ENTRY_BYTES: usize = size_of::<u16>();

pub(crate) fn music(before: &FrameRecord, after: &FrameRecord) -> Result<Option<u16>, Outcome> {
    let first = usize::from(word(&before.wram, MUSIC_TAIL)?);
    let tail = usize::from(word(&after.wram, MUSIC_TAIL)?);
    if [first, tail]
        .into_iter()
        .any(|cursor| cursor >= MUSIC_RING_BYTES.get() || !cursor.is_multiple_of(MUSIC_ENTRY_BYTES))
    {
        Err(data_failure(None, "native warning music cursor"))
    } else {
        music_delay(&after.wram, first, tail)
    }
}

fn music_delay(wram: &[u8], first: usize, tail: usize) -> Result<Option<u16>, Outcome> {
    super::ring_span(first, tail, MUSIC_RING_BYTES, MUSIC_ENTRY_BYTES)
        .into_iter()
        .try_fold(None, |delay, position| music_entry(wram, delay, position))
}

fn music_entry(wram: &[u8], delay: Option<u16>, position: usize) -> Result<Option<u16>, Outcome> {
    if word(wram, MUSIC_IDS.strict_add(position))? == 7 {
        match delay {
            Some(_) => Err(data_failure(None, "native warning music duplicate")),
            None => word(wram, MUSIC_DELAYS.strict_add(position)).map(Some),
        }
    } else {
        Ok(delay)
    }
}

pub(crate) fn strokes(before: &FrameRecord, after: &FrameRecord) -> Result<u8, Outcome> {
    let first = usize::from(byte(&before.wram, STROKE_TAIL)?);
    let tail = usize::from(byte(&after.wram, STROKE_TAIL)?);
    if first >= STROKE_RING_BYTES.get() || tail >= STROKE_RING_BYTES.get() {
        Err(data_failure(None, "native warning stroke cursor"))
    } else {
        stroke_count(&after.wram, first, tail)
    }
}

fn stroke_count(wram: &[u8], first: usize, tail: usize) -> Result<u8, Outcome> {
    let ids = super::ring_span(first, tail, STROKE_RING_BYTES, size_of::<u8>())
        .into_iter()
        .map(|at| byte(wram, STROKE_IDS.strict_add(at)))
        .collect::<Result<Vec<u8>, Outcome>>()?;
    Ok(ids
        .into_iter()
        .filter(|&id| id == 0x45)
        .fold(0u8, |count, _| count.saturating_add(1)))
}

#[test]
#[ignore = "pinned record cache"]
fn warning_native_admits_both_room_origins() {
    let sources = super::played::tests::sources();
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        let mut cache = super::row_cache(&sources, row, 1270).unwrap();
        let origin = check_admitted(&mut cache, row);
        check_escape_track(&mut cache, row, origin);
        check_strokes(&mut cache, row);
        check_escape(&mut cache, row);
    }
}

#[cfg(test)]
fn native_record(cache: &mut crate::cache::Cache, number: u64) -> FrameRecord {
    super::readers::record(cache, number).unwrap()
}

#[cfg(test)]
fn check_admitted(cache: &mut crate::cache::Cache, row: &str) -> FrameRecord {
    let origin = native_record(cache, 1270);
    let anchor = state(&origin).unwrap();
    assert_eq!(anchor.phase, Phase::Ready, "{row} admitted phase");
    assert_eq!(anchor.station, 1, "{row} admitted Getaway stage");
    assert_eq!(word(&origin.wram, SUBTITLES).unwrap(), 0, "{row} English");
    assert_eq!(anchor.door, Door::Locked, "{row} admitted room");
    assert_eq!(
        anchor.ridley,
        RidleyOutcome::Undefeated,
        "{row} admitted room"
    );
    assert_eq!(anchor.countdown, hud::Countdown::Dormant);
    assert_eq!(
        state(&native_record(cache, 1277)).unwrap().phase,
        Phase::Art(7)
    );
    assert_eq!(
        state(&native_record(cache, 1284)).unwrap().phase,
        Phase::Heading(128)
    );
    origin
}

#[cfg(test)]
fn check_escape_track(cache: &mut crate::cache::Cache, row: &str, origin: FrameRecord) {
    let _ = (1271..=1294).fold(origin, |prior, cut| track_turn(cache, row, &prior, cut));
}

#[cfg(test)]
fn track_turn(
    cache: &mut crate::cache::Cache,
    row: &str,
    prior: &FrameRecord,
    number: u64,
) -> FrameRecord {
    let after = native_record(cache, number);
    assert_eq!(
        music(prior, &after).unwrap(),
        if number == 1284 { Some(8) } else { None },
        "{row} cut {number} escape track offer"
    );
    let track = byte(&after.wram, CURRENT_TRACK).unwrap();
    assert_eq!(
        byte(&prior.wram, CURRENT_TRACK).unwrap() != track,
        number == 1293,
        "{row} cut {number} track reply"
    );
    assert!(number != 1293 || track == 7, "{row} selected escape track");
    after
}

#[cfg(test)]
const fn typed(phase: Phase) -> Option<u16> {
    match phase {
        Phase::Typing { consumed, .. } => Some(consumed),
        Phase::Ready | Phase::Art(_) | Phase::Heading(_) | Phase::EscapeReady | Phase::Escape => {
            None
        }
    }
}

#[cfg(test)]
struct StrokeCount {
    prior: FrameRecord,
    count: u16,
}

#[cfg(test)]
fn stroke_turn(
    cache: &mut crate::cache::Cache,
    row: &str,
    StrokeCount { prior, count }: StrokeCount,
    number: u64,
) -> StrokeCount {
    let after = native_record(cache, number);
    assert_ne!(typed(state(&after).unwrap().phase), None, "{row} {number}");
    StrokeCount {
        count: count.saturating_add(u16::from(strokes(&prior, &after).unwrap())),
        prior: after,
    }
}

#[cfg(test)]
fn check_strokes(cache: &mut crate::cache::Cache, row: &str) {
    assert!(matches!(
        typed(state(&native_record(cache, 1412)).unwrap().phase),
        Some(0)
    ));
    let mut unknown_beat = native_record(cache, 1412);
    unknown_beat
        .wram
        .get_mut(AUDIBLE..AUDIBLE + 2)
        .unwrap()
        .copy_from_slice(&2_u16.to_le_bytes());
    assert_eq!(
        phase(&unknown_beat.wram),
        Err(data_failure(None, "native warning stroke selector")),
    );
    let start = StrokeCount {
        prior: native_record(cache, 1412),
        count: 0,
    };
    let StrokeCount {
        prior: prior_record,
        count,
    } = (1413..=1584).fold(start, |so_far, cut| stroke_turn(cache, row, so_far, cut));
    assert_eq!(count, 27, "{row} native stroke offers");
    assert_eq!(
        state(&prior_record).unwrap().phase,
        Phase::Typing {
            consumed: 58,
            wait: 0,
            beat: StrokeBeat::Silent,
        }
    );
}

#[cfg(test)]
fn check_escape(cache: &mut crate::cache::Cache, row: &str) {
    assert_eq!(
        state(&native_record(cache, 1585)).unwrap().phase,
        Phase::EscapeReady
    );
    let started = native_record(cache, 1586);
    let activated = state(&started).unwrap();
    assert_eq!(activated.station, 2, "{row} activated Escape stage");
    assert_eq!(
        byte(&native_record(cache, 1585).wram, BOSS_PROGRESS).unwrap()
            ^ byte(&started.wram, BOSS_PROGRESS).unwrap(),
        1,
        "{row} only Ceres MainBoss changes"
    );
    assert_eq!(activated.phase, Phase::Escape);
    assert_eq!(activated.ridley, RidleyOutcome::Defeated);
    assert_eq!(activated.door, Door::Unlocked);
    assert_eq!(activated.walls, [WallVisibility::Hidden; 2]);
    assert_ne!(activated.countdown, hud::Countdown::Dormant);
}

pub(crate) const SHADOW_OAM: std::ops::Range<usize> = 0x0370..0x0590;

#[cfg(test)]
fn has_oam_run(image: &[u8], batch: &game::state::video::NmiBatch, count: usize) -> bool {
    use game::state::video::OAM_SPRITES;
    count != 0
        && count <= batch.oam.low.len()
        && image
            .split_at_checked(OAM_SPRITES.saturating_mul(4))
            .into_iter()
            .any(|(low, high)| has_run_in(low, high, batch, count))
}

#[cfg(test)]
fn has_run_in(low: &[u8], high: &[u8], batch: &game::state::video::NmiBatch, count: usize) -> bool {
    let (entries, rest) = low.as_chunks::<4>();
    rest.is_empty()
        && entries
            .windows(count)
            .enumerate()
            .any(|(start, window)| is_run_at(window, start, high, batch))
}

#[cfg(test)]
fn is_run_at(
    window: &[[u8; 4]],
    start: usize,
    high: &[u8],
    batch: &game::state::video::NmiBatch,
) -> bool {
    window
        .iter()
        .zip(&batch.oam.low)
        .enumerate()
        .all(|(offset, (&raw, entry))| {
            let at = start.saturating_add(offset);
            raw == [entry.x, entry.y, entry.tile, entry.attributes]
                && oam_sprite_bits(high, at) == oam_sprite_bits(&batch.oam.high, offset)
        })
}

#[cfg(test)]
fn oam_sprite_bits(table: &[u8], index: usize) -> Option<u8> {
    table
        .get(index / 4)
        .map(|byte| (byte >> ((index % 4).wrapping_mul(2))) & 3)
}

#[cfg(test)]
#[derive(Clone, Copy)]
enum ClockDraw {
    Present,
    Absent,
}

#[cfg(test)]
fn assert_clock_sprite(
    record: &FrameRecord,
    figures: &data::assets::countdown::Figures,
    clock: hud::BegunCountdown,
    expected: ClockDraw,
) {
    let crate::replay::hud::DrawnCountdown {
        batch,
        pieces: pieces_drawn,
    } = crate::replay::hud::countdown_drawn(figures, clock).unwrap();
    assert_eq!(
        has_oam_run(record.wram.get(SHADOW_OAM).unwrap(), &batch, pieces_drawn,),
        matches!(expected, ClockDraw::Present),
        "native clock shadow OAM at cut {}",
        record.index
    );
    assert_eq!(
        has_oam_run(&record.oam, &batch, pieces_drawn),
        matches!(expected, ClockDraw::Present),
        "native physical clock OAM at cut {}",
        record.index
    );
}

#[cfg(test)]
struct ClockExpectation {
    cut: u64,
    age: u8,
    hundredths: u8,
    draws: ClockDraw,
}

#[cfg(test)]
const INTERRUPTED_DRAW_CHECKS: [ClockExpectation; 3] = [
    ClockExpectation {
        cut: 1610,
        age: 24,
        hundredths: 87,
        draws: ClockDraw::Present,
    },
    ClockExpectation {
        cut: 1611,
        age: 24,
        hundredths: 87,
        draws: ClockDraw::Absent,
    },
    ClockExpectation {
        cut: 1612,
        age: 24,
        hundredths: 87,
        draws: ClockDraw::Present,
    },
];

#[cfg(test)]
const VISIBLE_DRAW_CHECKS: [ClockExpectation; 2] = [
    ClockExpectation {
        cut: 1610,
        age: 24,
        hundredths: 87,
        draws: ClockDraw::Present,
    },
    ClockExpectation {
        cut: 1611,
        age: 25,
        hundredths: 85,
        draws: ClockDraw::Present,
    },
];

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_clock_holds_across_the_first_passage_steps() {
    let sources = super::played::tests::sources();
    let rom = import::rom::Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let figures = crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .looks
        .clock;
    let witness = |row: &str, checks: &[ClockExpectation]| {
        let mut cache = super::row_cache(&sources, row, 1612).unwrap();
        for &ClockExpectation {
            cut,
            age,
            hundredths,
            draws,
        } in checks
        {
            let record = super::readers::record(&mut cache, cut).unwrap();
            let observed = state(&record).unwrap();
            assert_eq!(observed.phase, Phase::Escape, "{row} cut {cut}");
            assert_eq!(observed.ridley, RidleyOutcome::Defeated, "{row} cut {cut}");
            assert_eq!(observed.door, Door::Unlocked, "{row} cut {cut}");
            let clock = match observed.countdown {
                hud::Countdown::Begun(clock) => Some(clock),
                hud::Countdown::Dormant => None,
            }
            .expect("native countdown is begun after warning activation");
            assert_eq!(
                clock.time_left,
                hud::TimeLeft::new(0, 59, hundredths).unwrap(),
                "{row} cut {cut} clock"
            );
            assert_eq!(u8::from(clock.age), age, "{row} cut {cut} clock age");
            assert_clock_sprite(&record, &figures, clock, draws);
        }
    };
    witness("chain-any-0006-E0B5", &INTERRUPTED_DRAW_CHECKS);
    witness("samus-ceres-push", &VISIBLE_DRAW_CHECKS);
}
