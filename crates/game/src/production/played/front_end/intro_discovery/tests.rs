use super::*;
use crate::intent::SpriteDraw;
use actors::clock::Participation;
use sound::{CueId, EffectOffer};

#[derive(serde::Serialize)]
enum PriorDrawGroup {
    Encounter(SpriteDraw),
    Room,
}

#[derive(serde::Serialize)]
struct PriorPublication {
    room: Participation,
    sounds: Vec<EffectOffer>,
    reply: discovery::DiscoveryReply,
    groups: Option<Vec<PriorDrawGroup>>,
}

#[derive(serde::Serialize)]
struct PriorRoom {
    playback: Playback,
    encounter: discovery::DiscoveryState,
    publication: Option<PriorPublication>,
}

#[test]
fn saved_rooms_accept_a_legacy_picture_without_retaining_it() {
    let mut draw = SpriteDraw::default();
    draw.lone(
        Pair { x: -1, y: 12 },
        data::spritemap::SpriteAttributes {
            tile: 17,
            palette: 7,
            priority: 2,
            flip: types::Flip::Down,
        },
    );
    let prior = PriorRoom {
        playback: Playback::OFF,
        encounter: discovery::DiscoveryState::dormant(),
        publication: Some(PriorPublication {
            room: Participation::Ran,
            sounds: vec![EffectOffer::usual(CueId::DiscoveryHatch)],
            reply: discovery::DiscoveryReply::Playing,
            groups: Some(vec![PriorDrawGroup::Encounter(draw), PriorDrawGroup::Room]),
        }),
    };
    let saved = canonical::try_to_bytes(&prior).unwrap();
    let mut restored: DiscoveryRoom = canonical::from_bytes(&saved).unwrap();
    assert!(restored.take_publication().is_none());
    let written = canonical::try_to_bytes(&restored).unwrap();
    let decoded: SavedDiscoveryRoom = canonical::from_bytes(&written).unwrap();
    assert_eq!(decoded.playback, prior.playback);
    assert_eq!(decoded.encounter, prior.encounter);
    assert!(decoded.publication.is_none());
    let recovered: DiscoveryRoom = canonical::from_bytes(&written).unwrap();
    assert_eq!(recovered, restored);
}
