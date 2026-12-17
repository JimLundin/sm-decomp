use crate::production::tests::fixtures;
use crate::production::{AudioFrame, Production, ProductionOutputs};

use sound::{CueId, OfferPermission, QueueAllowance, Request, SoundGroup};

fn admit() -> Production {
    fixtures::admit_audio(fixtures::transport(), fixtures::audio_content()).unwrap()
}

fn offer(cue: CueId) -> sound::Offer {
    sound::Offer {
        cue,
        allowance: QueueAllowance::Six,
        permission: OfferPermission::Enabled,
    }
}

#[test]
fn a_frame_offers_then_serves_and_the_service_presents_the_offered_cue() {
    let mut production = admit();
    assert_eq!(
        production.advance(
            AudioFrame {
                offers: &[offer(CueId::Land)],
                cadence: fixtures::busy_cadence(),
            }
            .into()
        ),
        Ok(ProductionOutputs::Systems(Box::default()))
    );
    let state = production.transport().unwrap();
    assert_eq!(
        state.request_lines[SoundGroup::Contact],
        Request::Cue(CueId::Land)
    );
    assert!(state.senders[SoundGroup::Contact].queue.is_empty());
}

#[test]
fn a_frame_without_turns_or_service_only_queues_its_offers() {
    let mut production = admit();
    production
        .advance(
            AudioFrame {
                offers: &[offer(CueId::Land), offer(CueId::Door)],
                cadence: fixtures::silent_cadence(),
            }
            .into(),
        )
        .unwrap();
    let state = production.transport().unwrap();
    assert_eq!(
        state.senders[SoundGroup::Contact]
            .queue
            .cues()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [CueId::Land, CueId::Door]
    );
    assert_eq!(state.request_lines[SoundGroup::Contact], Request::Absent);
}

#[test]
fn a_restored_transport_plays_its_next_frame_as_the_carried_one() {
    let mut carried = admit();
    carried
        .advance(
            AudioFrame {
                offers: &[offer(CueId::Beam)],
                cadence: fixtures::busy_cadence(),
            }
            .into(),
        )
        .unwrap();
    let saved = carried.save().unwrap();
    let mut restored = carried.restore_from(&saved).unwrap();
    assert_eq!(restored.state(), carried.state());
    for production in [&mut carried, &mut restored] {
        production
            .advance(
                AudioFrame {
                    offers: &[],
                    cadence: fixtures::busy_cadence(),
                }
                .into(),
            )
            .unwrap();
    }
    assert_eq!(restored.state(), carried.state());
    assert_eq!(restored.save().unwrap(), carried.save().unwrap());
}
