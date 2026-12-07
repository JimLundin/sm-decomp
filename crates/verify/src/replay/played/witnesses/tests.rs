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
            .filter(|case| case.id.0 == id)
            .map(|mut case| {
                case.played_witnesses = None;
                case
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
    let mut document = OneCaseIndex::with_case("audio/native-control");
    document.played_witnesses = None;
    assert!(Index::parse(&document.text()).is_ok());
}
