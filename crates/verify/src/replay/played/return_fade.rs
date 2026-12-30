#![cfg(test)]

use super::colours::visible;
use super::return_timing::CutTiming;
use super::rows::{Playback, Replay, Turn};
use super::{Sources, frame, movement};
use crate::replay::result::Outcome;
use game::state::video::CgramWord;
use oracle_record::FrameRecord;
use rooms::doors::{Activity, Doors, FadeTime, PassagePublication, PassageWork, Phase};

fn difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: field.to_owned(),
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn native_return_darkening() -> Result<(), Outcome> {
    prove(&super::tests::sources())
}

fn prove(sources: &Sources) -> Result<(), Outcome> {
    let lock = super::read_lock(sources)?;
    let witnesses = super::witnesses::read(super::lock_root(sources)?)?;
    let fade = &witnesses.shaft()?.return_fade;
    let window = &fade.window;
    let mut rows = super::open_rows(sources, &lock, &window.row)?;
    let seed = rows.record(0)?;
    let content = super::ordinary::Content::load(&sources.rom)?;
    let controller = super::seed_controller(&seed)?;
    let mut replay = FadeRun {
        run: super::Run::from_record(&seed, &content, &witnesses)?,
        restored: None,
    };
    let mut played = Replay::new(Playback::new(seed, controller, 1..=window.last));
    let counts = played.cuts().try_fold(
        FadeCounts {
            interrupted: 0,
            prepared: 0,
        },
        |counts, cut| replay.turn(fade, counts, played.turn_at(&mut rows, cut)?),
    )?;
    let FadeCounts {
        interrupted: early,
        prepared,
    } = counts;
    assert_eq!(early, fade.interrupted);
    assert_eq!(prepared, fade.prepared);
    Ok(())
}

struct FadeRun<'a> {
    run: super::Run<'a>,
    restored: Option<super::Run<'a>>,
}

impl FadeRun<'_> {
    fn turn(
        &mut self,
        fade: &super::witnesses::shaft::Fade,
        counts: FadeCounts,
        turn: &Turn,
    ) -> Result<FadeCounts, Outcome> {
        let timing = observed_timing(&self.run, turn)?;
        let direct = turn.advance(&mut self.run)?;
        if turn.cut < fade.window.first {
            Ok(counts)
        } else {
            let work = self.check(fade, turn, FadeStep { timing, direct })?;
            Ok(counts.record(&work, fade.first_palette.., turn.cut))
        }
    }

    fn check(
        &mut self,
        fade: &super::witnesses::shaft::Fade,
        turn: &Turn,
        FadeStep { timing, direct }: FadeStep,
    ) -> Result<FadeWork, Outcome> {
        let Self { run, restored } = self;
        if let Some(mut saved) = restored.take() {
            turn.check_continuation(&mut saved, run, &direct)?;
        }
        let work = FadeWork::from_timing(timing);
        if work == FadeWork::Interrupted {
            let _ = restored.insert(run.restore_room(turn.cut)?);
        }
        let door = DoorTurn {
            runs: direct.outputs.doors.runs,
            timing,
        };
        compare(turn, run, door, fade)?;
        if turn.cut == 1618 {
            let view = run.view()?;
            let colours = ShownColours {
                palette: view.state.palette.clone(),
                physical: view.video.video.memory.cgram,
            };
            colour_controls(turn, &colours, timing)?;
        }
        Ok(work)
    }
}

struct FadeStep {
    timing: CutTiming,
    direct: super::TurnOutput,
}

struct FadeCounts {
    interrupted: usize,
    prepared: usize,
}

impl FadeCounts {
    fn record(self, work: &FadeWork, palette_window: core::ops::RangeFrom<u64>, cut: u64) -> Self {
        let prepared = if palette_window.contains(&cut) && work.has_colours() {
            self.prepared.saturating_add(1)
        } else {
            self.prepared
        };
        let interrupted = match work {
            FadeWork::Interrupted => self.interrupted.saturating_add(1),
            FadeWork::Pending | FadeWork::Published => self.interrupted,
        };
        Self {
            interrupted,
            prepared,
        }
    }
}

#[derive(PartialEq, Eq)]
enum FadeWork {
    Pending,
    Interrupted,
    Published,
}

impl FadeWork {
    const fn from_timing(timing: CutTiming) -> Self {
        match (timing.ready, timing.publishes) {
            (_, PassagePublication::Publishes) => Self::Published,
            (PassageWork::Ready, PassagePublication::Held) => Self::Interrupted,
            (PassageWork::Pending, PassagePublication::Held) => Self::Pending,
        }
    }

    const fn has_colours(&self) -> bool {
        matches!(self, Self::Interrupted | Self::Published)
    }
}

fn observed_timing(run: &super::Run, turn: &Turn) -> Result<CutTiming, Outcome> {
    let passage = &run.view()?.state.passage;
    let mut timing = run.return_timing;
    let work = timing.room_work(&passage.doors, turn, &run.witnesses.passages)?;
    Ok(CutTiming {
        ready: work.contents.ready,
        publishes: work.publishes,
    })
}

#[derive(Clone, Copy)]
struct DoorTurn {
    runs: types::Set<Activity>,
    timing: CutTiming,
}

struct ShownColours {
    palette: render::Palettes,
    physical: [CgramWord; render::PALETTE_SLOTS],
}

fn compare(
    turn: &Turn,
    run: &super::Run,
    door: DoorTurn,
    fade: &super::witnesses::shaft::Fade,
) -> Result<(), Outcome> {
    let current = &turn.current;
    let cut = turn.cut;
    compare_phase(run, current, cut)?;
    compare_held(run, current, cut)?;
    if cut < fade.first_palette {
        if door.runs.contains(Activity::Timer) == (cut == fade.timer_draw) {
            Ok(())
        } else {
            Err(difference(cut, "doors.timer-draw"))
        }
    } else {
        let view = run.view()?;
        let colours = ShownColours {
            palette: view.state.palette.clone(),
            physical: view.video.video.memory.cgram,
        };
        compare_colours(cut, current, &colours, door.timing)
    }
}

fn compare_phase(run: &super::Run, current: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let read = |at| super::shaft_native::word(current, at);
    let expected_phase = match read(0x099c)? {
        0xe29e => Some(Phase::Quieting {
            asked: rooms::doors::SilenceRequest::Asked,
        }),
        0xe2db => Some(Phase::Darkening(FadeTime(read(0xc400)?))),
        0xe2f7 => Some(Phase::Squaring),
        _ => None,
    }
    .ok_or_else(|| super::data_failure(Some(cut), "return door phase observation"))?;
    let phase = match &run.view()?.state.passage.doors {
        Doors::Passing(passage) => Some(passage.phase),
        Doors::Play => None,
    };
    if phase == Some(expected_phase) {
        Ok(())
    } else {
        Err(difference(cut, "doors.phase"))
    }
}

fn compare_held(run: &super::Run, current: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let expected_clock = frame::seed(&current.wram)?;
    (if run.view()?.clock.finished_frames == expected_clock.finished_frames {
        Ok(())
    } else {
        Err(difference(cut, "finished-frames"))
    })?;
    (if run.view()?.clock.count == expected_clock.count {
        Ok(())
    } else {
        Err(difference(cut, "frame-count"))
    })?;
    (if run.view()?.state.hud.countdown == crate::replay::hud::countdown_origin(&current.wram)? {
        Ok(())
    } else {
        Err(difference(cut, "hud.countdown"))
    })?;
    if run.view()?.state.samus.movement.position == movement::seed(&current.wram)?.position {
        Ok(())
    } else {
        Err(difference(cut, "movement.position"))
    }
}

fn compare_colours(
    cut: u64,
    current: &FrameRecord,
    ShownColours { palette, physical }: &ShownColours,
    timing: CutTiming,
) -> Result<(), Outcome> {
    let shown = visible::shown(current)?;
    let visible = |colours: &render::Palette| visible::rgb(&shown, &colours.bits());
    if super::shaft_native::word(current, 0x099c)? == 0xe2db {
        (if visible(&palette.target) == visible::rgb(&shown, &native_colours(current, 0xc200)?) {
            Ok(())
        } else {
            Err(difference(cut, "doors.colours.goal"))
        })?;
    }
    if FadeWork::from_timing(timing).has_colours() {
        (if visible(&palette.current) == visible::rgb(&shown, &native_colours(current, 0xc000)?) {
            Ok(())
        } else {
            Err(difference(cut, "doors.colours.screen"))
        })?;
    }
    let recorded: &[u16; render::PALETTE_SLOTS] = current
        .cgram
        .as_slice()
        .try_into()
        .map_err(|_| super::data_failure(Some(current.index), "return fade colours"))?;
    if visible::rgb(&shown, &physical.map(|CgramWord(word)| word)) == visible::rgb(&shown, recorded)
    {
        Ok(())
    } else {
        Err(difference(cut, "doors.colours.published"))
    }
}

fn native_colours(
    record: &FrameRecord,
    first: usize,
) -> Result<[u16; render::PALETTE_SLOTS], Outcome> {
    let (bank, _) = record
        .wram
        .get(first..)
        .ok_or_else(|| super::data_failure(Some(record.index), "return fade colours"))?
        .as_chunks::<2>();
    let words: &[[u8; 2]; render::PALETTE_SLOTS] = bank
        .first_chunk()
        .ok_or_else(|| super::data_failure(Some(record.index), "return fade colours"))?;
    Ok(words.map(u16::from_le_bytes))
}

fn colour_controls(turn: &Turn, colours: &ShownColours, timing: CutTiming) -> Result<(), Outcome> {
    assert_eq!(timing.publishes, PassagePublication::Publishes);
    let shown = visible::shown(&turn.current)?;
    let (spare, _) = shown
        .iter()
        .enumerate()
        .find(|&(slot, &present)| is_spare_colour(slot, present))
        .unwrap();
    let spare_changed = ShownColours {
        palette: colours.palette.clone(),
        physical: with_spare_changed(&colours.physical, spare),
    };
    compare_colours(turn.cut, &turn.current, &spare_changed, timing)?;

    let stale = ShownColours {
        palette: colours.palette.clone(),
        physical: turn
            .previous
            .cgram
            .first_chunk()
            .expect("stale colours")
            .map(CgramWord),
    };
    assert_eq!(
        compare_colours(turn.cut, &turn.current, &stale, timing),
        Err(Outcome::Difference {
            cut: turn.cut,
            field: "doors.colours.published".into(),
        }),
    );
    Ok(())
}

fn with_spare_changed(
    physical: &[CgramWord; render::PALETTE_SLOTS],
    spare: usize,
) -> [CgramWord; render::PALETTE_SLOTS] {
    let changed: Vec<CgramWord> = physical
        .iter()
        .enumerate()
        .map(|(slot, &word)| flipped_at(spare, slot, word))
        .collect();
    changed.try_into().expect("spare colours")
}

const fn flipped_at(spare: usize, slot: usize, CgramWord(word): CgramWord) -> CgramWord {
    if slot == spare {
        CgramWord(word ^ 1)
    } else {
        CgramWord(word)
    }
}

fn is_spare_colour(slot: usize, present: visible::Sample) -> bool {
    present == visible::Sample::Unused && slot > 128 && slot % 16 != 0
}
