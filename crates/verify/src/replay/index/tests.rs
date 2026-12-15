use super::{CaseId, Index, IndexFault};
const INDEX: &str = include_str!("../../../../../scenarios/replay/index.toml");
#[test]
fn selections_take_every_case_and_refuse_empty_duplicate_or_unknown_ones() {
    let index = Index::parse(INDEX).unwrap();
    assert_eq!(
        index.select(&[], None, None).unwrap().len(),
        index.cases.len()
    );
    assert!(matches!(
        index.select(&[], Some("audio-transport/EffectResources"), None),
        Err(IndexFault::Empty)
    ));
    let id = CaseId("audio/native-control".to_owned());
    assert!(matches!(
        index.select(&[id.clone(), id], None, None),
        Err(IndexFault::DuplicateSelection(_))
    ));
    assert!(matches!(
        index.select(&[CaseId("missing/case".to_owned())], None, None),
        Err(IndexFault::UnknownCase(_))
    ));
}
#[test]
fn constructed_sender_queues_and_offers_belong_to_the_selected_group() {
    let index = Index::parse(INDEX).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "sender-offer/ordered-pair")
        .unwrap();
    let super::Start::ConstructedSenderOffer { control } = &case.start else {
        panic!()
    };
    let mut invalid = control.clone();
    invalid.cues.clear();
    assert!(!invalid.valid());
    invalid.cues.push(sound::CueId::Beam);
    assert!(!invalid.valid());
    for expected in [false, true] {
        let mut invalid = control.clone();
        if expected {
            invalid.expected.push(sound::CueId::Beam);
        } else {
            invalid.seed.push(sound::CueId::Beam);
        }
        assert!(!invalid.valid());
    }
}

#[test]
fn native_packets_remain_attached_to_cases_extracted_from_the_index() {
    let index = Index::parse(INDEX).unwrap();
    let sender = index
        .cases
        .iter()
        .find(|case| matches!(case.start, super::Start::NativeSenderOffer { .. }))
        .unwrap();
    let standalone = super::Case {
        operations: sender.operations.clone(),
        ..toml::from_str(&toml::to_string(sender).unwrap()).unwrap()
    };
    assert!(standalone.native_packet.is_some() && standalone.validate().is_ok());
    let mut constructed = index
        .cases
        .iter()
        .find(|case| matches!(case.start, super::Start::ConstructedSenderOffer { .. }))
        .unwrap()
        .clone();
    assert!(constructed.native_packet.is_none());
    constructed.native_packet = standalone.native_packet;
    assert!(constructed.validate().is_err());

    let mut document: super::IndexDocument = toml::from_str(INDEX).unwrap();
    let packets = document.native_packet.as_mut().unwrap();
    packets.push(packets.first().unwrap().clone());
    assert!(Index::try_from(document).is_err());
}

#[test]
fn current_indexes_require_each_consumed_native_declaration() {
    for kind in ["sender", "health", "audio"] {
        let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
        doc.native_packet.as_mut().unwrap().retain(|packet| {
            !matches!(
                (kind, packet),
                ("sender", super::NativePacket::Sender(_))
                    | ("health", super::NativePacket::Health(_))
                    | ("audio", super::NativePacket::Audio(_))
            )
        });
        assert!(
            Index::try_from(doc)
                .and_then(|index| index.validate().map_err(|_| "invalid index"))
                .is_err()
        );
    }
}

#[test]
fn witnessed_records_require_an_explicit_source_after_renaming() {
    let index = Index::parse(INDEX).unwrap();
    for mut case in index
        .cases
        .into_iter()
        .filter(|case| case.expectations.provider == super::ExpectedProvider::WitnessedRecordCache)
    {
        case.id.0.push_str("-reissued");
        assert!(case.validate().is_ok());
        case.ordinary_witness = None;
        assert!(case.validate().is_err());
    }
}

#[test]
fn shared_fixture_pairs_travel_with_selected_cases() {
    let index = Index::parse(INDEX).unwrap();
    let mut touchdown = index
        .cases
        .iter()
        .filter(|case| case.inputs == super::InputProvider::NativeTouchdownInputs);
    let mut first = touchdown.next().unwrap().clone();
    let second = touchdown.next().unwrap();
    let pair = first.fixture.as_ref().unwrap();
    assert_eq!(
        pair.inputs.path,
        second.fixture.as_ref().unwrap().inputs.path
    );
    let mut wrong = first.clone();
    wrong.fixture = index
        .cases
        .iter()
        .find(|case| case.inputs == super::InputProvider::EarlyMapInputs)
        .unwrap()
        .fixture
        .clone();
    assert!(wrong.validate().is_err());

    let standalone = super::Case {
        operations: first.operations.clone(),
        ..toml::from_str(&toml::to_string(&first).unwrap()).unwrap()
    };
    assert!(standalone.validate().is_ok());
    assert_eq!(
        standalone.fixture.unwrap().expected.sha256,
        pair.expected.sha256
    );
    for path in [
        "",
        "expected.toml",
        "../expected.toml",
        "fixture/..",
        "/outside/file",
        "dir/sub/file",
    ] {
        first.fixture.as_mut().unwrap().expected.path = path.to_owned();
        assert!(first.validate().is_err(), "{path}");
    }
}

#[test]
fn shared_fixtures_have_one_valid_declaration_per_provider() {
    let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
    doc.fixture.push(doc.fixture.first().unwrap().clone());
    assert!(Index::try_from(doc).is_err());
    let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
    doc.fixture.first_mut().unwrap().inputs.sha256 = "uncounted".to_owned();
    assert!(Index::try_from(doc).is_err());
}

#[test]
fn connected_packets_bind_the_reviewed_scope_independently_of_the_case_name() {
    let index = Index::parse(INDEX).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.connected_packet.is_some())
        .unwrap()
        .clone();
    case.id = CaseId("connected-ordinary/another-prefix".to_owned());
    case.end.cut_inclusive = case.connected_packet.as_ref().unwrap().first_end;
    assert!(case.validate().is_ok());
    case.row = "another-row".to_owned();
    assert!(case.validate().is_err());
    case.row = case.connected_packet.as_ref().unwrap().row.clone();
    case.connected_packet.as_mut().unwrap().directory = "../outside".to_owned();
    assert!(case.validate().is_err());
    case.connected_packet = None;
    assert!(case.validate().is_err());
}

#[test]
fn unknown_keys_are_rejected() {
    assert!(matches!(
        Index::parse(&format!("extra = true\n{INDEX}")),
        Err(IndexFault::Syntax)
    ));
}

#[test]
fn public_recipe_cannot_borrow_undeclared_inputs_or_start_at_its_end() {
    let index = Index::parse(INDEX).unwrap();
    let mut boundary = index
        .cases
        .iter()
        .find(|c| c.inputs == super::InputProvider::Unavailable)
        .unwrap()
        .clone();
    boundary.borrowed.push(super::Borrowed {
        dependency: "control".into(),
        provider: "missing-provider".into(),
        fields: Vec::from(["invented-input".into()]),
        phase: "before".into(),
        claim: "observed".into(),
    });
    assert!(matches!(
        boundary.validate(),
        Err(IndexFault::InvalidCase(_))
    ));
    let mut case = index.cases.first().unwrap().clone();
    case.start = super::Start::CacheCut {
        frame: case.end.cut_inclusive,
    };
    assert!(matches!(case.validate(), Err(IndexFault::InvalidCase(_))));
}

#[test]
fn a_misspelled_flag_name_fails_the_reader_that_checks_it() {
    use crate::replay::{blackout, movement, played::indexed, result::Outcome};
    let index = Index::parse(INDEX).unwrap();
    for (id, known, flag) in [
        (
            "blackout/pending-room-publication",
            &blackout::NAMES[..],
            blackout::MEMORY,
        ),
        (
            "ridley/alternate-offscreen-retreat",
            &indexed::TAIL_NAMES[..],
            indexed::RETREAT_BODY,
        ),
        (
            "movement/escape-leap-landing",
            &movement::NAMES[..],
            movement::LANDING_FLOOR,
        ),
    ] {
        let mut case = index
            .cases
            .iter()
            .find(|case| case.id.0 == id)
            .unwrap()
            .clone();
        assert_eq!(case.declares(known, flag), Ok(true));
        let expectations = &mut case.expectations;
        for name in expectations
            .fields
            .iter_mut()
            .chain(&mut expectations.outputs)
            .filter(|name| name.as_str() == flag)
        {
            *name = format!("{name}s");
        }
        assert_eq!(
            case.declares(known, flag),
            Err(Outcome::DataFailure {
                cut: None,
                source: format!("declared field {flag}s is unknown to its reader"),
            })
        );
    }
}
