use super::{CaseId, Index, IndexFault};
const INDEX: &str = include_str!("../../../../../scenarios/replay/index.toml");

#[test]
fn blank_or_multiline_descriptions_cannot_be_listed_as_segments() {
    let valid = Index::parse(INDEX).unwrap();
    let case = valid.cases.first().unwrap();
    for description in [" ", "first line\nsecond line"] {
        let unlistable = {
            let original = case.clone();
            super::Case {
                description: description.to_owned(),
                ..original
            }
        };
        assert_eq!(
            unlistable.validate(),
            Err(IndexFault::InvalidCase(case.id.clone()))
        );
    }
}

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
    assert!(
        matches!(
            index.select(&[id.clone(), id], None, None),
            Err(IndexFault::DuplicateSelection(CaseId(reported))) if reported == "audio/native-control"
        ),
        "selection reported the wrong duplicate refusal"
    );
    assert!(
        matches!(
            index.select(&[CaseId("missing/case".to_owned())], None, None),
            Err(IndexFault::UnknownCase(CaseId(reported))) if reported == "missing/case"
        ),
        "selection reported the wrong unknown refusal"
    );
}
#[test]
fn a_constructed_sender_uses_the_authored_group_for_its_bank() {
    let index = Index::parse(INDEX).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "sender-offer/ordered-pair")
        .unwrap();
    let candidate = case.clone();
    let super::Start::ConstructedSenderOffer { control } = candidate.start else {
        panic!("expected a ConstructedSenderOffer start")
    };
    let mut invalid = control.clone();
    invalid.cues.clear();
    assert!(!invalid.has_cues());
    let alternate = super::Case {
        start: super::Start::ConstructedSenderOffer {
            control: super::SenderOfferControl {
                group: sound::SoundGroup::Action,
                ..control
            },
        },
        ..candidate
    };
    assert_eq!(alternate.validate(), Ok(()));
    assert!(crate::replay::run(&alternate, &crate::replay::Sources::default()).passed());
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
    let constructed = index
        .cases
        .iter()
        .find(|case| matches!(case.start, super::Start::ConstructedSenderOffer { .. }))
        .unwrap()
        .clone();
    assert!(constructed.native_packet.is_none());
    let with_packet = super::Case {
        native_packet: standalone.native_packet,
        ..constructed
    };
    {
        let result = with_packet.validate();
        assert!(
            matches!(&result, Err(IndexFault::InvalidCase(id)) if id == &with_packet.id),
            "{result:?}"
        );
    }

    let mut document: super::IndexDocument = toml::from_str(INDEX).unwrap();
    let packets = document.native_packet.as_mut().unwrap();
    packets.push(packets.first().unwrap().clone());
    assert_eq!(
        Index::try_from(document).map(|_| ()),
        Err(super::INVALID_NATIVE_PACKET)
    );
}

#[test]
fn current_indexes_require_each_consumed_native_declaration() {
    for kind in ["sender", "audio"] {
        let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
        doc.native_packet.as_mut().unwrap().retain(|packet| {
            !matches!(
                (kind, packet),
                ("sender", super::NativePacket::Sender(_))
                    | ("audio", super::NativePacket::Audio(_))
            )
        });
        assert_eq!(
            Index::try_from(doc)
                .and_then(|index| index.validate().map_err(|_| "invalid index"))
                .ok(),
            None,
            "Index::try_from(doc) .and_then(|index| index.validate().map_err(|_| \"invalid index\")) must be refused"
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
        assert_eq!(case.validate(), Ok(()));
        case.ordinary_witness = None;
        let result = case.validate();
        assert!(
            matches!(&result, Err(IndexFault::InvalidCase(id)) if id == &case.id),
            "{result:?}"
        );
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
    let wrong = {
        let original = first.clone();
        super::Case {
            fixture: index
                .cases
                .iter()
                .find(|case| case.inputs == super::InputProvider::ScopedShotDrawingInputs)
                .unwrap()
                .fixture
                .clone(),
            ..original
        }
    };
    {
        let result = wrong.validate();
        assert!(
            matches!(&result, Err(IndexFault::InvalidCase(id)) if id == &wrong.id),
            "{result:?}"
        );
    }

    let standalone = super::Case {
        operations: first.operations.clone(),
        ..toml::from_str(&toml::to_string(&first).unwrap()).unwrap()
    };
    assert_eq!(standalone.validate(), Ok(()));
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
        let result = first.validate();
        assert!(
            matches!(&result, Err(IndexFault::InvalidCase(id)) if id == &first.id),
            "{path}: {result:?}"
        );
    }
}

#[test]
fn shared_fixtures_have_one_valid_declaration_per_provider() {
    let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
    doc.fixture.push(doc.fixture.first().unwrap().clone());
    assert_eq!(
        Index::try_from(doc).map(|_| ()),
        Err("invalid or duplicate provider fixture")
    );
    let mut index_document: super::IndexDocument = toml::from_str(INDEX).unwrap();
    index_document.fixture.first_mut().unwrap().inputs.sha256 = "uncounted".to_owned();
    assert_eq!(
        Index::try_from(index_document).map(|_| ()),
        Err("invalid or duplicate provider fixture")
    );
}

#[test]
fn unknown_keys_are_rejected() {
    assert_eq!(
        Index::parse(&format!("extra = true\n{INDEX}")).map(|_| ()),
        Err(IndexFault::Syntax)
    );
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
    let case = {
        let original = index.cases.first().unwrap().clone();
        super::Case {
            start: super::Start::CacheCut {
                frame: original.end.cut_inclusive,
            },
            ..original
        }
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
            blackout::PLATFORM_TILES,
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
            .find(|case| case.id.as_str() == id)
            .unwrap()
            .clone();
        assert!(case.checked_expectations(known).unwrap().declares(flag));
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
            case.checked_expectations(known).unwrap_err(),
            Outcome::DataFailure {
                cut: None,
                source: format!("declared field {flag}s is unknown to its reader"),
            }
        );
    }
}
