use super::Witnesses;
use crate::replay::borrowed::Operations;
use crate::replay::index::{Case, Index};
use serde::Serialize;

const INDEX: &str = include_str!("../../../../../../scenarios/replay/index.toml");

#[derive(Clone, Serialize)]
struct OneCaseIndex {
    format: u16,
    engine_api: String,
    observation_schema: String,
    lock: std::path::PathBuf,
    played_witnesses: Option<Witnesses>,
    borrowed: Operations,
    case: Vec<Case>,
}

impl OneCaseIndex {
    fn with_case(id: &str) -> Self {
        let index = Index::parse(INDEX).unwrap();
        let borrowed = index.cases[0].operations.clone();
        let case = index
            .cases
            .into_iter()
            .filter(|case| case.id.as_str() == id)
            .map(|case| Case {
                played_witnesses: None,
                ..case
            })
            .collect();
        Self {
            format: index.format,
            engine_api: index.engine_api,
            observation_schema: index.observation_schema,
            lock: index.lock,
            played_witnesses: Some(super::parse(INDEX).unwrap()),
            borrowed,
            case,
        }
    }

    fn text(&self) -> String {
        toml::to_string(self).unwrap()
    }
}

#[test]
fn indexes_declare_every_played_witness_table() {
    let mut document = OneCaseIndex::with_case("ridley/alternate-rise-hit");
    assert!(Index::parse(&document.text()).is_ok());
    for omitted in ["played_witnesses", "room_video", "shaft", "front_end"] {
        let mut partial = document.clone();
        let shared = partial.played_witnesses.as_mut().unwrap();
        match omitted {
            "room_video" => shared.room_video = None,
            "shaft" => shared.shaft = None,
            "front_end" => shared.front_end = None,
            _ => partial.played_witnesses = None,
        }
        let text = partial.text();
        assert!(Index::parse(&text).is_err(), "{omitted}");
        assert!(super::parse(&text).is_err(), "{omitted}");
    }

    let mut local = document.played_witnesses.clone().unwrap();
    local.room_video.as_mut().unwrap().overlay_pieces = 10;
    document.case[0].played_witnesses = Some(local);
    let index = Index::parse(&document.text()).unwrap();
    let resolved = super::selected(&index.cases[0]).unwrap();
    assert_eq!(resolved.room_video().unwrap().overlay_pieces, 10);

    document.format = 1;
    assert!(Index::parse(&document.text()).is_err());
    assert!(super::parse(&document.text()).is_err());
}

#[test]
fn unrelated_current_recipes_can_omit_the_shared_played_witnesses() {
    let document = OneCaseIndex {
        played_witnesses: None,
        ..OneCaseIndex::with_case("audio/native-control")
    };
    assert!(Index::parse(&document.text()).is_ok());
}

#[test]
fn ambient_acknowledgements_follow_the_offered_cue_and_release() {
    use sound::{CueId, Request};
    let catalogue = super::parse(INDEX).unwrap();
    let shaft = catalogue.shaft().unwrap();
    for (row, first, last) in [
        ("chain-any-0007-E06B", 100, 106),
        ("chain-any-0008-E021", 105, 111),
        ("chain-any-0009-DFD7", 173, 179),
        ("chain-any-0010-DF8D", 115, 118),
    ] {
        let reply = |cut| shaft.sound((row, cut)).unwrap().reply(cut);
        assert_eq!(reply(first - 1), Request::Absent);
        assert_eq!(reply(first), Request::Cue(CueId::BackgroundSilence));
        assert_eq!(reply(last), Request::Cue(CueId::BackgroundSilence));
        assert_eq!(reply(last + 1), Request::Absent);
    }
    for wrong in ["Door", "ShaftExplosion"] {
        let text = INDEX.replacen(
            "cue = \"BackgroundSilence\"",
            &format!("cue = \"{wrong}\""),
            1,
        );
        assert!(super::parse(&text).is_err());
    }
}
