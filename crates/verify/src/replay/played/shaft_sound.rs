use super::{Run, rows::Turn, shaft_native::Visit, word};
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
        Some(trace) if super::finished(current) => RoomSoundService::Ambient(trace.reply(cut)),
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

fn observations(
    permission: Sounds,
    queue: &VecDeque<CueId>,
    progress: &SenderProgress,
    (offer, request): (Option<(CueId, CueAllowance, OfferPermission)>, Request),
) -> ExpectedCut {
    let mut semantics = Vec::from([Observation::quantity(
        "sender.permission",
        i64::from(permission == Sounds::Enabled),
    )]);
    semantics.extend(sender_offer::observations(queue, progress));
    let mut fields = semantics.clone();
    fields.push(Observation {
        field: "shaft-sound.offer".into(),
        bytes: offer
            .into_iter()
            .flat_map(|(cue, allowance, permission)| {
                let allowance = allowance.cues();
                let permission = match permission {
                    OfferPermission::Enabled => 1,
                    OfferPermission::Disabled => 0,
                    OfferPermission::Demo => 2,
                    OfferPermission::Explosion => 3,
                };
                [sender_offer::cue_tag(cue), allowance, permission]
            })
            .collect(),
    });
    fields.push(Observation {
        field: "sender.request".into(),
        bytes: match request {
            Request::Absent => Vec::new(),
            Request::Cue(cue) => Vec::from([sender_offer::cue_tag(cue)]),
        },
    });
    ExpectedCut {
        semantic_count: semantics.len(),
        output_count: OUTPUTS,
        semantics,
        fields,
        replies: 0,
    }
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
    let queue = (0..tail.wrapping_sub(head) % 16)
        .map(|slot| {
            byte(0x0666_usize.saturating_add(usize::from(head.wrapping_add(slot) % 16)))
                .and_then(source_cue)
        })
        .collect::<Result<VecDeque<_>, _>>()?;
    let line = byte(0x064e)?;
    let request = if line == 0 {
        Request::Absent
    } else {
        Request::Cue(source_cue(line)?)
    };
    let progress = match byte(0x064a)? {
        0 => SenderProgress::Ready,
        1 => SenderProgress::AwaitCue(source_cue(line)?),
        2 => SenderProgress::ClearDelay(NonZeroU8::new(byte(0x0651)?).ok_or_else(bad)?),
        3 => SenderProgress::AwaitClear,
        _ => return Err(bad()),
    };
    let sounds = permission(wram)?;
    let offer = if visit == Visit::None {
        None
    } else {
        let permission = match sounds {
            Sounds::Disabled => OfferPermission::Disabled,
            Sounds::Enabled => OfferPermission::Enabled,
        };
        Some((CueId::ShaftExplosion, CueAllowance::Six, permission))
    };
    Ok(observations(sounds, &queue, &progress, (offer, request)))
}

fn actual(state: &SenderCheckpoint, offers: &[EffectOfferResult]) -> ExpectedCut {
    let ambient = &state.senders[SoundGroup::Ambient];
    let offer = offers
        .iter()
        .find(|o| o.cue == CueId::ShaftExplosion && o.queue == SoundGroup::Ambient)
        .map(|o| (o.cue, o.allowance, o.permission));
    observations(
        state.current.sounds,
        ambient.queue.cues(),
        &ambient.progress,
        (offer, state.request_lines[SoundGroup::Ambient]),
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
        &actual(&room.run.view()?.state.sender, &[]).fields,
    )?;
    room.replay(case, |live, turn, _| {
        let cut = turn.cut;
        let mut checkpoint = if cut > frame {
            Some(live.restore_room(cut.saturating_sub(1))?)
        } else {
            None
        };
        let null = actual(&live.view()?.state.sender, &[]);
        let outputs = turn.advance(live)?;
        let visit = if let Some(restored) = checkpoint.as_mut() {
            compare_sender((live, restored), turn, (&outputs, &null), result)?
        } else {
            Visit::None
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
            pending = Some(pending_sender(live, cut)?);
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
            return Err(data_failure(
                Some(last),
                "shaft sender release after pending offer",
            ));
        }
        Ok(())
    })
}

type TurnOutput = (Vec<Observation>, super::played::Outputs);

fn compare_sender<'content>(
    (live, restored): (&Run<'content>, &mut Run<'content>),
    turn: Turn<'_>,
    (outputs, null): (&TurnOutput, &ExpectedCut),
    result: &mut runner::Receipt,
) -> Result<Visit, Outcome> {
    let cut = turn.cut;
    if live.witnesses.shaft()?.sound(turn.place).is_none() {
        return Err(data_failure(Some(cut), "shaft sender reply trace"));
    }
    let visit = super::shaft_native::sound_visit(turn.previous, turn.current)?;
    let observed = expected(&turn.current.wram, visit, cut)?;
    compared(
        cut,
        &observed.fields,
        &actual(&live.view()?.state.sender, &outputs.1.effects).fields,
    )?;
    turn.check_continuation(restored, live, outputs)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    result.restored(1)?;
    result.record(&observed, &null.fields, cut)?;
    Ok(visit)
}

fn pending_sender<'content>(run: &Run<'content>, cut: u64) -> Result<Run<'content>, Outcome> {
    let sender = &run.view()?.state.sender.senders[SoundGroup::Ambient];
    if sender.queue.cues().len() != 2 || sender.progress != SenderProgress::AwaitClear {
        return Err(data_failure(Some(cut), "shaft pending sender"));
    }
    run.restore_room(cut)
}
