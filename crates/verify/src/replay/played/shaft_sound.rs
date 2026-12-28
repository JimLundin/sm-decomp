use super::{Run, TurnOutput, rows::Turn, shaft_native::Visit, word};
use crate::replay::{
    compare::Observation,
    compared, data_failure,
    index::{Case, Start},
    readers::ExpectedCut,
    result::Outcome,
    runner, sender_offer,
};
use crate::source::WramWord;
use sound::audio::{CueAllowance, CueId, OfferPermission, Request, SenderProgress};
use sound::{EffectOfferResult, OfferCurrent, SenderCheckpoint, SoundGroup, Sounds};
use std::{collections::VecDeque, num::NonZeroU8};

const OUTPUTS: usize = 2;

pub(crate) fn service(
    trace: Option<&super::witnesses::shaft::Sound>,
    cut: u64,
    current: &oracle_record::FrameRecord,
) -> game::production::played::passage::RoomSoundService {
    use game::production::played::passage::RoomSoundService;
    match trace {
        Some(finished_trace) if super::finished(current) => {
            RoomSoundService::Ambient(finished_trace.reply(cut))
        }
        Some(_) | None => RoomSoundService::All(sound::EffectService::Withheld),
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

fn expected(wram: &[u8], visit: Visit, cut: u64) -> Result<ExpectedCut, Outcome> {
    let bad = || data_failure(Some(cut), "Ambient sender RAM");
    let byte = |offset| wram.get(offset).copied().ok_or_else(bad);
    let head = byte(0x0644)?;
    let tail = byte(0x0647)?;
    if head >= 16 || tail >= 16 {
        return Err(bad());
    }
    let source_cue = |value| match value {
        0x25 => Ok(CueId::ShaftExplosion),
        _ => Err(bad()),
    };
    let queue = super::super::ring_span(
        usize::from(head),
        usize::from(tail),
        const { core::num::NonZeroUsize::new(16).unwrap() },
        1,
    )
    .map(|slot| byte(0x0666_usize.saturating_add(slot)).and_then(source_cue))
    .collect::<Result<VecDeque<CueId>, Outcome>>()?;
    let line = byte(0x064e)?;
    let request = if line == 0 {
        Request::Absent
    } else {
        Request::Cue(source_cue(line)?)
    };
    let progress = match byte(0x064a)? {
        0 => Ok(SenderProgress::Ready),
        1 => Ok(SenderProgress::AwaitCue(source_cue(line)?)),
        2 => Ok(SenderProgress::ClearDelay(
            NonZeroU8::new(byte(0x0651)?).ok_or_else(bad)?,
        )),
        3 => Ok(SenderProgress::AwaitClear),
        _ => Err(bad()),
    }?;
    let sounds = permission(wram)?;
    let offer = if visit == Visit::None {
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
    };
    observations(sounds, &queue, &progress, OfferLine { offer, request })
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
    room: crate::replay::played::indexed::AdmittedRoom<'_, '_>,
    case: &Case,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Start::PlayedContinuation { seed, frame } = case.start else {
        return Err(data_failure(None, "shaft sound continuation start"));
    };
    let last = case.end.cut_inclusive;
    let mut pending = None;
    compared(
        seed,
        &expected(&room.seed.wram, Visit::None, seed)?.fields,
        &actual(&room.run.view()?.state.sender, &[])?.fields,
    )?;
    room.replay(case, |live, turn, _| {
        let cut = turn.cut;
        let mut checkpoint = if cut > frame {
            Some(live.restore_room(cut.saturating_sub(1))?)
        } else {
            None
        };
        let null = actual(&live.view()?.state.sender, &[])?;
        let outputs = turn.advance(live)?;
        let visit = match checkpoint.as_mut() {
            Some(restored) => compare_sender((live, restored), turn, (&outputs, &null), result)?,
            None => Visit::None,
        };
        let continued = pending
            .as_mut()
            .map(|restored| turn.check_continuation(restored, live, &outputs))
            .transpose()
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        if continued.is_some() && cut == last {
            result.resumed()?;
        }
        if visit == Visit::FinalBurst {
            pending = Some(live.pending_sender(cut)?);
            result.pending()?;
        }
        if cut == last
            && (result.counts.pending_restorations != 1
                || live.view()?.state.sender.senders[SoundGroup::Ambient].progress
                    != SenderProgress::Ready
                || !live.view()?.state.sender.senders[SoundGroup::Ambient]
                    .queue
                    .cues()
                    .is_empty())
        {
            Err(data_failure(
                Some(last),
                "shaft sender release after pending offer",
            ))
        } else {
            Ok(())
        }
    })
}

fn compare_sender<'content>(
    (live, restored): (&Run<'content>, &mut Run<'content>),
    turn: Turn<'_>,
    (direct, null): (&TurnOutput, &ExpectedCut),
    result: &mut runner::Receipt,
) -> Result<Visit, Outcome> {
    let cut = turn.cut;
    let Some(_) = live.witnesses.shaft()?.sound(turn.place) else {
        return Err(data_failure(Some(cut), "shaft sender reply trace"));
    };
    let visit = super::shaft_native::sound_visit(turn.previous, turn.current)?;
    let observed = expected(&turn.current.wram, visit, cut)?;
    compared(
        cut,
        &observed.fields,
        &actual(&live.view()?.state.sender, &direct.outputs.effects)?.fields,
    )?;
    turn.check_continuation(restored, live, direct)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    result.restored(1)?;
    result.record(&observed, &null.fields, cut)?;
    Ok(visit)
}

impl Run<'_> {
    fn pending_sender(&self, cut: u64) -> Result<Self, Outcome> {
        let sender = &self.view()?.state.sender.senders[SoundGroup::Ambient];
        if sender.queue.cues().len() != 2 || sender.progress != SenderProgress::AwaitClear {
            Err(data_failure(Some(cut), "shaft pending sender"))
        } else {
            self.restore_room(cut)
        }
    }
}
