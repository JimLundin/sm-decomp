use super::*;
use boss_ceres_ridley::{RumbleBurst, RumbleParticle};

#[test]
fn a_burst_on_release_still_observes_the_hold() {
    let mut passage = Report::play();
    passage.room_sounds[RoomSound::Held] = true;
    let (held, _) = State::default().next(None, &passage, None).unwrap();
    let turn = Some(OverlayTurn {
        figure: None,
        lights: None,
        burst: Some(RumbleBurst {
            particle: RumbleParticle::Smoke,
            centre: types::Pair {
                x: core::num::Wrapping(0),
                y: core::num::Wrapping(0),
            },
            sound_limit: 6,
        }),
        start_rotation: None,
    });
    let mut release = Report::play();
    release.room_sounds[RoomSound::LetThrough] = true;

    let (released, offer) = held.next(turn, &release, Some(Request::Absent)).unwrap();
    assert_eq!(offer.unwrap().permission, OfferPermission::Disabled);
    assert_eq!(released, State::default());

    let (served, offer) = released
        .next(turn, &Report::play(), Some(Request::Absent))
        .unwrap();
    assert_eq!(offer.unwrap().permission, OfferPermission::Enabled);
    assert_eq!(
        served.sender.progress,
        SenderProgress::AwaitCue(CueId::ShaftExplosion)
    );
    assert!(served.sender.queue.cues().is_empty());
    assert_eq!(served.request, Request::Cue(CueId::ShaftExplosion));
}
