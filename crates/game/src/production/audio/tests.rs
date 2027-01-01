use super::Fault;
use crate::production::{
    AdmissionFault, AudioFrame, Production, ProductionFault, Unsupported, tests::fixtures,
};

use sound::frame::{AudioFrameError, EffectCadence, FrameCadence, TurnCount};
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectDisposition, EffectOccasion, EffectOffer,
    EffectRefusal, EffectWork, Request, SoundGroup,
};

fn admit() -> Production {
    fixtures::admit_audio(fixtures::transport(), fixtures::audio_content()).unwrap()
}

const fn offer(cue: CueId) -> EffectWork {
    EffectWork::Offer(EffectOffer::usual(cue))
}

fn busy(work: &[EffectWork]) -> crate::production::FrameInput<'_> {
    AudioFrame {
        work,
        cadence: fixtures::busy_cadence(),
    }
    .into()
}

#[test]
fn a_frame_offers_then_serves_and_the_service_presents_the_offered_cue() {
    let mut production = admit();
    let report = production
        .advance(
            AudioFrame {
                work: &[offer(CueId::Land)],
                cadence: fixtures::busy_cadence(),
            }
            .into(),
        )
        .unwrap()
        .audio
        .unwrap();
    let contact = SoundGroup::Contact;
    let offer = report.offers.first().expect("an offer");
    assert_eq!(offer.result, EffectDisposition::Joined);
    assert_eq!(report.service[contact], Some(Request::Cue(CueId::Land)));
    let state = production.transport().unwrap();
    assert_eq!(
        state.sender.request_lines[contact],
        Request::Cue(CueId::Land)
    );
    assert_eq!(state.sender.senders[contact].queue.cues().len(), 0);
}

#[test]
fn a_frame_without_turns_or_service_only_queues_its_offers() {
    let mut production = admit();
    let report = production
        .advance(
            AudioFrame {
                work: &[offer(CueId::Land), offer(CueId::Door)],
                cadence: fixtures::silent_cadence(),
            }
            .into(),
        )
        .unwrap()
        .audio
        .unwrap();
    assert_eq!(report.service.values().flatten().next(), None);
    let state = production.transport().unwrap();
    assert_eq!(
        state.sender.senders[SoundGroup::Contact]
            .queue
            .cues()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [CueId::Land, CueId::Door]
    );
    assert_eq!(
        state.sender.request_lines[SoundGroup::Contact],
        Request::Absent
    );
}

#[test]
fn a_restored_transport_plays_its_next_frame_as_the_carried_one() {
    let mut carried = admit();
    let _ = carried
        .advance(
            AudioFrame {
                work: &[offer(CueId::Beam)],
                cadence: fixtures::busy_cadence(),
            }
            .into(),
        )
        .unwrap();
    let saved = carried.save().unwrap();
    let mut restored = carried.restore_from(&saved).unwrap();
    assert_eq!(restored.composed().unwrap(), carried.composed().unwrap());
    for production in [&mut carried, &mut restored] {
        let _ = production
            .advance(
                AudioFrame {
                    work: &[],
                    cadence: fixtures::busy_cadence(),
                }
                .into(),
            )
            .unwrap();
    }
    assert_eq!(restored.composed().unwrap(), carried.composed().unwrap());
    assert_eq!(restored.save().unwrap(), carried.save().unwrap());
}

#[test]
fn restore_requires_the_same_effect_bank_even_when_the_playback_graph_matches() {
    let carried = admit();
    let saved = carried.save().unwrap();
    let current = carried.content().clone();
    let graph = current.audio.as_ref().unwrap().graph().clone();
    let rows: Vec<EffectBankRow> = graph.effect_bank.clone().into();
    let silence = EffectBankRow::new(
        CueId::ContactSilence,
        SoundGroup::Contact,
        EffectOccasion::Usual,
        CueAllowance::Six,
    );
    let extended = sound::Content {
        effect_bank: EffectBank::new(&Vec::from_iter(
            rows.into_iter()
                .chain([silence])
                .collect::<Vec<EffectBankRow>>(),
        ))
        .unwrap(),
        ..graph
    };
    let content = crate::production::Content {
        audio: Some(Box::new(super::Content::checked(extended, 1, 2).unwrap())),
        ..current
    };
    assert_eq!(
        Production::restore(&saved, content, crate::production::Rules::default()),
        Err(AdmissionFault::ContentChanged),
    );
}

#[test]
fn an_unknown_offer_and_a_missing_playback_clip_refuse_at_distinct_turns() {
    let mut production = admit();
    let before = production.save().unwrap();
    assert_eq!(
        production.advance(busy(&[offer(CueId::Land), offer(CueId::ContactSilence)])),
        Err(ProductionFault::Unsupported(Unsupported::Audio(
            Fault::Frame(AudioFrameError::Offer(EffectRefusal::UnknownCue),)
        ))),
    );
    assert_eq!(production.save().unwrap(), before);

    let unknown_occasion = EffectWork::Offer(EffectOffer::new(
        CueId::Land,
        EffectOccasion::ShutterOpening,
    ));
    assert_eq!(
        production.advance(busy(&[unknown_occasion])),
        Err(ProductionFault::Unsupported(Unsupported::Audio(
            Fault::Frame(AudioFrameError::Offer(EffectRefusal::UnknownOccasion),)
        ))),
    );
    assert_eq!(production.save().unwrap(), before);

    let _ = production.advance(busy(&[offer(CueId::Door)])).unwrap();
    let checkpoint = production.save().unwrap();
    let mut restored_production = production.restore_from(&checkpoint).unwrap();
    assert_eq!(
        restored_production.advance(busy(&[])),
        Err(ProductionFault::Unsupported(Unsupported::Audio(
            Fault::Frame(AudioFrameError::MissingClip {
                group: SoundGroup::Contact,
                cue: CueId::Door,
            },)
        ))),
    );
    assert_eq!(restored_production.save().unwrap(), checkpoint);
}

const HELD_SERVICE: FrameCadence = FrameCadence {
    effects: EffectCadence::AroundHeldService {
        before: TurnCount::ZERO,
        after: TurnCount::ZERO,
    },
    music: TurnCount::ZERO,
};

#[test]
fn held_service_reports_each_clear_and_the_rejected_offer() {
    let mut production = admit();
    let _ = production.advance(busy(&[offer(CueId::Land)])).unwrap();
    let report = production
        .advance(
            AudioFrame {
                work: &[EffectWork::Hold, offer(CueId::Door)],
                cadence: HELD_SERVICE,
            }
            .into(),
        )
        .unwrap()
        .audio
        .unwrap();
    let offer = report.offers.first().expect("an offer");
    assert_eq!(offer.result, EffectDisposition::Disabled);
    assert_eq!(
        report
            .service
            .values()
            .find(|write| !matches!(write, Some(Request::Absent))),
        None
    );
    let state = production.transport().unwrap();
    assert_eq!(
        state.sender.senders[SoundGroup::Contact].progress,
        sound::SenderProgress::AwaitInterruptedClear,
    );
}
