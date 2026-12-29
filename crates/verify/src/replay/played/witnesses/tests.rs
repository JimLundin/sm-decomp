use super::super::rows::RowLocation;
use super::{RowWindow, Witnesses};
use crate::replay::borrowed::Operations;
use crate::replay::index::{Case, Index, IndexFault};
use crate::replay::result::Outcome;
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
        let borrowed = index
            .cases
            .first()
            .expect("the indexed case")
            .operations
            .clone();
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

enum OmittedTable {
    Shared,
    RoomVideo,
    Shaft,
    FrontEnd,
}

impl OmittedTable {
    fn omit_from(&self, shared: Witnesses) -> Option<Witnesses> {
        match self {
            Self::Shared => None,
            Self::RoomVideo => Some(Witnesses {
                room_video: None,
                ..shared
            }),
            Self::Shaft => Some(Witnesses {
                shaft: None,
                ..shared
            }),
            Self::FrontEnd => Some(Witnesses {
                front_end: None,
                ..shared
            }),
        }
    }
}

#[test]
fn indexes_declare_every_played_witness_table() {
    let document = OneCaseIndex::with_case("ridley/alternate-rise-hit");
    assert_eq!(Index::parse(&document.text()).err(), None);
    let refusal = Outcome::DataFailure {
        cut: None,
        source: "played witness catalogue".into(),
    };
    check_omitted_tables(&document, &refusal);

    let mut local = document.played_witnesses.clone().unwrap();
    local.room_video.as_mut().unwrap().overlay_pieces = 10;
    let overridden = OneCaseIndex {
        case: Vec::from_iter(document.case.into_iter().map(|case| Case {
            played_witnesses: Some(local.clone()),
            ..case
        })),
        ..document
    };
    let index = Index::parse(&overridden.text()).unwrap();
    let resolved = super::selected(index.cases.first().expect("the indexed case")).unwrap();
    assert_eq!(resolved.room_video().unwrap().overlay_pieces, 10);

    let obsolete = OneCaseIndex {
        format: 1,
        ..overridden
    };
    assert_eq!(
        Index::parse(&obsolete.text()).err(),
        Some(IndexFault::Schema)
    );
    assert_eq!(super::parse(&obsolete.text()).err(), Some(refusal));
}

fn check_omitted_tables(document: &OneCaseIndex, refusal: &Outcome) {
    use OmittedTable::{FrontEnd, RoomVideo, Shaft, Shared};

    for missing in [Shared, RoomVideo, Shaft, FrontEnd] {
        let copied = document.clone();
        let partial = OneCaseIndex {
            played_witnesses: missing.omit_from(copied.played_witnesses.unwrap()),
            ..copied
        };
        let omitted = match missing {
            Shared => "played_witnesses",
            RoomVideo => "room_video",
            Shaft => "shaft",
            FrontEnd => "front_end",
        };
        let text = partial.text();
        assert_eq!(
            Index::parse(&text).err(),
            Some(IndexFault::Syntax),
            "{omitted}"
        );
        assert_eq!(
            super::parse(&text).as_ref().err(),
            Some(refusal),
            "{omitted}"
        );
    }
}

#[test]
fn unrelated_current_recipes_can_omit_the_shared_played_witnesses() {
    let document = OneCaseIndex {
        played_witnesses: None,
        ..OneCaseIndex::with_case("audio/native-control")
    };
    assert_eq!(Index::parse(&document.text()).err(), None);
}

#[test]
fn witness_windows_include_both_cuts_of_the_named_row() {
    let window = RowWindow {
        row: "hall".into(),
        first: 239,
        last: 241,
    };
    let places = [
        RowLocation::new("hall", 238),
        RowLocation::new("hall", 239),
        RowLocation::new("hall", 241),
        RowLocation::new("hall", 242),
        RowLocation::new("shaft", 239),
    ];
    let covered = Vec::from_iter(places.into_iter().filter(|&place| window.contains(place)));
    assert_eq!(
        covered,
        [RowLocation::new("hall", 239), RowLocation::new("hall", 241)]
    );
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
        let reply = |cut| shaft.sound(RowLocation::new(row, cut)).unwrap().reply(cut);
        assert_eq!(reply(first - 1), Request::Absent);
        assert_eq!(reply(first), Request::Cue(CueId::BackgroundSilence));
        assert_eq!(reply(last), Request::Cue(CueId::BackgroundSilence));
        assert_eq!(reply(last + 1), Request::Absent);
    }
    let refusal = Outcome::DataFailure {
        cut: None,
        source: "played witness catalogue".into(),
    };
    for wrong in ["Door", "ShaftExplosion"] {
        let text = INDEX.replacen(
            "cue = \"BackgroundSilence\"",
            &format!("cue = \"{wrong}\""),
            1,
        );
        assert_eq!(super::parse(&text).as_ref().err(), Some(&refusal));
    }
}
