use super::{Run, TurnOutput, rows::Turn, shaft_native::Visit, word};
use crate::replay::{
    compare::Observation,
    compared, data_failure,
    index::{Borrowed, Case, Start},
    readers::ExpectedCut,
    result::Outcome,
    runner, sender_offer,
};
use crate::source::WramWord;
use sound::audio::{CueAllowance, CueId, OfferPermission, Request, SenderProgress};
use sound::{EffectOfferResult, OfferCurrent, SenderCheckpoint, SoundGroup, Sounds};
use std::{collections::VecDeque, num::NonZeroU8};

const OUTPUTS: usize = 2;
const SENDER_QUEUE: core::num::NonZeroUsize = core::num::NonZeroUsize::new(16).unwrap();

pub(crate) fn service(
    trace: Option<&super::witnesses::shaft::Sound>,
    cut: u64,
    current: &oracle_record::FrameRecord,
) -> game::production::played::passage::RoomSoundService {
    use game::production::played::passage::RoomSoundService;
    let finished_trace = if super::is_finished(current) {
        trace
    } else {
        None
    };
    match finished_trace {
        Some(finished) => RoomSoundService::Ambient(finished.reply(cut)),
        None => RoomSoundService::All(sound::EffectService::Withheld),
    }
}

fn permission(wram: &[u8]) -> Result<Sounds, Outcome> {
    Ok(
        if word(
            wram,
            WramWord {
                name: "room sound disable",
                offset: 0x05f5,
            },
        )? == 0
        {
            Sounds::Enabled
        } else {
            Sounds::Disabled
        },
    )
}

pub(crate) fn seed(wram: &[u8]) -> Result<SenderCheckpoint, Outcome> {
    Ok(SenderCheckpoint::new(OfferCurrent {
        sounds: permission(wram)?,
        ..OfferCurrent::ENABLED
    }))
}

#[derive(serde::Serialize)]
struct ShaftOffer {
    cue: CueId,
    allowance: CueAllowance,
    permission: OfferPermission,
}

struct OfferLine {
    offer: Option<ShaftOffer>,
    request: Request,
}

fn observations(
    permission: Sounds,
    queue: &VecDeque<CueId>,
    progress: &SenderProgress,
    OfferLine { offer, request }: OfferLine,
) -> Result<ExpectedCut, Outcome> {
    let semantics: Vec<Observation> =
        std::iter::once(Observation::encoded("sender.permission", &permission)?)
            .chain(sender_offer::observations(queue, progress)?)
            .collect();
    let mut fields = semantics.clone();
    fields.push(Observation::encoded("shaft-sound.offer", &offer)?);
    fields.push(Observation::encoded("sender.request", &request)?);
    Ok(ExpectedCut {
        semantic_count: semantics.len(),
        output_count: OUTPUTS,
        semantics,
        fields,
        replies: 0,
    })
}

fn sender_failure(cut: u64) -> Outcome {
    data_failure(Some(cut), "Ambient sender RAM")
}

fn source_cue(value: u8, cut: u64) -> Result<CueId, Outcome> {
    match value {
        0x25 => Ok(CueId::ShaftExplosion),
        _ => Err(sender_failure(cut)),
    }
}

fn sender_byte(wram: &[u8], cut: u64, offset: usize) -> Result<u8, Outcome> {
    wram.get(offset).copied().ok_or_else(|| sender_failure(cut))
}

fn queued_cue(wram: &[u8], cut: u64, slot: usize) -> Result<CueId, Outcome> {
    source_cue(
        sender_byte(wram, cut, 0x0666_usize.saturating_add(slot))?,
        cut,
    )
}

fn expected(wram: &[u8], visit: Visit, cut: u64) -> Result<ExpectedCut, Outcome> {
    let byte = |offset| sender_byte(wram, cut, offset);
    let head = byte(0x0644)?;
    let tail = byte(0x0647)?;
    (if head < 16 && tail < 16 {
        Ok(())
    } else {
        Err(sender_failure(cut))
    })?;
    let queue = super::super::ring_span(usize::from(head), usize::from(tail), SENDER_QUEUE, 1)
        .map(|slot| queued_cue(wram, cut, slot))
        .collect::<Result<VecDeque<CueId>, Outcome>>()?;
    let line = byte(0x064e)?;
    let request = if line == 0 {
        Request::Absent
    } else {
        Request::Cue(source_cue(line, cut)?)
    };
    let progress = match byte(0x064a)? {
        0 => Ok(SenderProgress::Ready),
        1 => Ok(SenderProgress::AwaitCue(source_cue(line, cut)?)),
        2 => Ok(SenderProgress::ClearDelay(
            NonZeroU8::new(byte(0x0651)?).ok_or_else(|| sender_failure(cut))?,
        )),
        3 => Ok(SenderProgress::AwaitClear),
        _ => Err(sender_failure(cut)),
    }?;
    let sounds = permission(wram)?;
    let offer = shaft_offer(visit, sounds);
    observations(sounds, &queue, &progress, OfferLine { offer, request })
}

fn shaft_offer(visit: Visit, sounds: Sounds) -> Option<ShaftOffer> {
    if visit == Visit::None {
        None
    } else {
        let permission = match sounds {
            Sounds::Disabled => OfferPermission::Disabled,
            Sounds::Enabled => OfferPermission::Enabled,
        };
        Some(ShaftOffer {
            cue: CueId::ShaftExplosion,
            allowance: CueAllowance::Six,
            permission,
        })
    }
}

fn actual(state: &SenderCheckpoint, offers: &[EffectOfferResult]) -> Result<ExpectedCut, Outcome> {
    let ambient = &state.senders[SoundGroup::Ambient];
    let offer = offers
        .iter()
        .find(|o| o.cue == CueId::ShaftExplosion && o.queue == SoundGroup::Ambient)
        .map(|offered| ShaftOffer {
            cue: offered.cue,
            allowance: offered.allowance,
            permission: offered.permission,
        });
    observations(
        state.current.sounds,
        ambient.queue.cues(),
        &ambient.progress,
        OfferLine {
            offer,
            request: state.request_lines[SoundGroup::Ambient],
        },
    )
}

pub(crate) fn run(
    room: crate::replay::played::indexed::AdmittedRoom,
    case: &Case<Borrowed>,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Start::PlayedContinuation { seed, frame } = case.start else {
        return Err(data_failure(None, "shaft sound continuation start"));
    };
    compare_seed(&room, seed)?;
    let crate::replay::played::indexed::RoomPlayback {
        run: live,
        mut rows,
        playback,
    } = crate::replay::played::indexed::RoomPlayback::new(room, case.end.cut_inclusive);
    let mut sender = SenderReplay {
        frame,
        last: case.end.cut_inclusive,
        live,
        pending: None,
    };
    let mut replay = crate::replay::played::rows::Replay::new(playback);
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        sender.turn(turn, result)?;
    }
    Ok(())
}

struct SenderReplay<'a> {
    frame: u64,
    last: u64,
    live: Run<'a>,
    pending: Option<Run<'a>>,
}

impl SenderReplay<'_> {
    fn turn(&mut self, turn: &Turn, result: &mut runner::Receipt) -> Result<(), Outcome> {
        let live = &mut self.live;
        let cut = turn.cut;
        let mut checkpoint = live.checkpoint_after(self.frame, cut)?;
        let null = actual(&live.view()?.state.sender, &[])?;
        let outputs = turn.advance(live)?;
        let visit = match checkpoint.as_mut() {
            Some(saved) => compare_sender(live, saved, turn, &outputs)?.record(result, &null)?,
            None => Visit::None,
        };
        let continued = self
            .pending
            .as_mut()
            .map(|restored| turn.check_continuation(restored, live, &outputs))
            .transpose()
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        if continued.is_some() && cut == self.last {
            result.resumed()?;
        }
        if visit == Visit::FinalBurst {
            self.pending = Some(live.pending_sender(cut)?);
            result.pending()?;
        }
        if cut == self.last {
            check_release(live, result, self.last)
        } else {
            Ok(())
        }
    }
}

fn compare_seed(
    room: &crate::replay::played::indexed::AdmittedRoom,
    seed: u64,
) -> Result<(), Outcome> {
    compared(
        seed,
        &expected(&room.seed.wram, Visit::None, seed)?.fields,
        &actual(&room.run.view()?.state.sender, &[])?.fields,
    )
}

fn check_release(live: &Run, result: &runner::Receipt, last: u64) -> Result<(), Outcome> {
    if result.counts.pending_restorations != 1
        || live.view()?.state.sender.senders[SoundGroup::Ambient].progress != SenderProgress::Ready
        || !live.view()?.state.sender.senders[SoundGroup::Ambient]
            .queue
            .cues()
            .is_empty()
    {
        Err(data_failure(
            Some(last),
            "shaft sender release after pending offer",
        ))
    } else {
        Ok(())
    }
}

struct SenderVisit {
    visit: Visit,
    observed: ExpectedCut,
    cut: u64,
}

impl SenderVisit {
    fn record(&self, result: &mut runner::Receipt, null: &ExpectedCut) -> Result<Visit, Outcome> {
        result.restored(1)?;
        result.record(&self.observed, &null.fields, self.cut)?;
        Ok(self.visit)
    }
}

fn compare_sender(
    live: &Run,
    restored: &mut Run,
    turn: &Turn,
    direct: &TurnOutput,
) -> Result<SenderVisit, Outcome> {
    let cut = turn.cut;
    let Some(_) = live.witnesses.shaft()?.sound(turn.place.borrowed()) else {
        return Err(data_failure(Some(cut), "shaft sender reply trace"));
    };
    let visit = super::shaft_native::sound_visit(&turn.previous, &turn.current)?;
    let observed = expected(&turn.current.wram, visit, cut)?;
    compared(
        cut,
        &observed.fields,
        &actual(&live.view()?.state.sender, &direct.outputs.effects)?.fields,
    )?;
    turn.check_continuation(restored, live, direct)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    Ok(SenderVisit {
        visit,
        observed,
        cut,
    })
}

impl Run<'_> {
    fn checkpoint_after(&self, frame: u64, cut: u64) -> Result<Option<Self>, Outcome> {
        if cut > frame {
            self.restore_room(cut.saturating_sub(1)).map(Some)
        } else {
            Ok(None)
        }
    }

    fn pending_sender(&self, cut: u64) -> Result<Self, Outcome> {
        let sender = &self.view()?.state.sender.senders[SoundGroup::Ambient];
        if sender.queue.cues().len() != 2 || sender.progress != SenderProgress::AwaitClear {
            Err(data_failure(Some(cut), "shaft pending sender"))
        } else {
            self.restore_room(cut)
        }
    }
}
