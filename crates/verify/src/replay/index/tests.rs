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
            unlistable.validate(&valid.operations),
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
    assert_eq!(
        index
            .select(&[], Some("audio-transport/EffectResources"), None)
            .err(),
        Some(IndexFault::Empty)
    );
    let id = CaseId("audio/native-control".to_owned());
    assert_eq!(
        index.select(&[id.clone(), id], None, None).err(),
        Some(IndexFault::DuplicateSelection(CaseId(
            "audio/native-control".to_owned()
        ))),
        "selection reported the wrong duplicate refusal"
    );
    assert_eq!(
        index
            .select(&[CaseId("missing/case".to_owned())], None, None)
            .err(),
        Some(IndexFault::UnknownCase(CaseId("missing/case".to_owned()))),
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
    let control = case
        .start
        .sender_control()
        .expect("expected a ConstructedSenderOffer start");
    let silent = super::Case {
        start: super::Start::ConstructedSenderOffer {
            control: super::SenderOfferControl {
                cues: Vec::new(),
                ..control.clone()
            },
        },
        ..case.clone()
    };
    assert_eq!(
        silent.validate(&index.operations),
        Err(IndexFault::InvalidCase(silent.id))
    );
    let alternate = super::Case {
        start: super::Start::ConstructedSenderOffer {
            control: super::SenderOfferControl {
                group: sound::SoundGroup::Action,
                ..control.clone()
            },
        },
        ..case.clone()
    };
    assert_eq!(alternate.validate(&index.operations), Ok(()));
    let sources = crate::replay::Sources::default();
    assert_eq!(
        crate::replay::run(&alternate, &index.operations, &sources).outcome,
        crate::replay::result::Outcome::Pass
    );
}

#[test]
fn native_packets_remain_attached_to_cases_extracted_from_the_index() {
    let index = Index::parse(INDEX).unwrap();
    let sender = index
        .cases
        .iter()
        .find(|case| matches!(case.start, super::Start::NativeSenderOffer { .. }))
        .unwrap();
    let standalone: super::Case<super::Borrowed> =
        toml::from_str(&toml::to_string(sender).unwrap()).unwrap();
    assert_eq!(standalone.native_packet.iter().len(), 1);
    assert_eq!(standalone.validate(&index.operations), Ok(()));
    let constructed = index
        .cases
        .iter()
        .find(|case| matches!(case.start, super::Start::ConstructedSenderOffer { .. }))
        .unwrap()
        .clone();
    assert_eq!(constructed.native_packet.iter().len(), 0);
    let with_packet = super::Case {
        native_packet: standalone.native_packet,
        ..constructed
    };
    assert_eq!(
        with_packet.validate(&index.operations),
        Err(IndexFault::InvalidCase(with_packet.id))
    );

    let mut document: super::IndexDocument = toml::from_str(INDEX).unwrap();
    let packets = document.native_packet.as_mut().unwrap();
    packets.push(packets.first().unwrap().clone());
    assert_eq!(
        Index::try_from(document).map(|_| ()),
        Err(super::DocumentFault::NativePacket)
    );
}

fn is_packet_kind(kind: &str, packet: &super::NativePacket) -> bool {
    matches!(
        (kind, packet),
        ("sender", super::NativePacket::Sender(_)) | ("audio", super::NativePacket::Audio(_))
    )
}

#[test]
fn current_indexes_require_each_consumed_native_declaration() {
    for kind in ["sender", "audio"] {
        let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
        doc.native_packet
            .as_mut()
            .unwrap()
            .retain(|packet| !is_packet_kind(kind, packet));
        assert_eq!(
            Index::try_from(doc)
                .ok()
                .and_then(|index| index.validate().ok()),
            None,
            "Index::try_from(doc) .and_then(|index| index.validate().map_err(|_| \"invalid index\")) must be refused"
        );
    }
}

#[test]
fn witnessed_records_require_an_explicit_source_after_renaming() {
    let index = Index::parse(INDEX).unwrap();
    for case in index
        .cases
        .into_iter()
        .filter(|case| case.expectations.provider == super::ExpectedProvider::WitnessedRecordCache)
    {
        let reissued = super::Case {
            id: super::CaseId(format!("{}-reissued", case.id.as_str())),
            ..case
        };
        assert_eq!(reissued.validate(&index.operations), Ok(()));
        let unwitnessed = super::Case {
            ordinary_witness: None,
            ..reissued
        };
        assert_eq!(
            unwitnessed.validate(&index.operations),
            Err(IndexFault::InvalidCase(unwitnessed.id))
        );
    }
}

fn refuse_expected_paths(case: &super::Case<super::Borrowed>, operations: &super::Operations) {
    let pair = case.fixture.clone().unwrap();
    for path in [
        "",
        "expected.toml",
        "../expected.toml",
        "fixture/..",
        "/outside/file",
        "dir/sub/file",
    ] {
        let moved = super::Case {
            fixture: Some(super::FixturePair {
                expected: super::FixtureFile {
                    path: path.to_owned(),
                    ..pair.expected.clone()
                },
                ..pair.clone()
            }),
            ..case.clone()
        };
        assert_eq!(
            moved.validate(operations),
            Err(IndexFault::InvalidCase(moved.id)),
            "{path}"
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
    let first = touchdown.next().unwrap().clone();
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
                .find(|case| case.inputs == super::InputProvider::ScopedShotDrawing)
                .unwrap()
                .fixture
                .clone(),
            ..original
        }
    };
    assert_eq!(
        wrong.validate(&index.operations),
        Err(IndexFault::InvalidCase(wrong.id))
    );

    let standalone: super::Case<super::Borrowed> =
        toml::from_str(&toml::to_string(&first).unwrap()).unwrap();
    assert_eq!(standalone.validate(&index.operations), Ok(()));
    assert_eq!(
        standalone.fixture.unwrap().expected.sha256,
        pair.expected.sha256
    );
    refuse_expected_paths(&first, &index.operations);
}

#[test]
fn shared_fixtures_have_one_valid_declaration_per_provider() {
    let mut doc: super::IndexDocument = toml::from_str(INDEX).unwrap();
    doc.fixture.push(doc.fixture.first().unwrap().clone());
    assert_eq!(
        Index::try_from(doc).map(|_| ()),
        Err(super::DocumentFault::ProviderFixture)
    );
    let document: super::IndexDocument = toml::from_str(INDEX).unwrap();
    let (first, rest) = document.fixture.split_first().unwrap();
    let uncounted = super::FixturePair {
        inputs: super::FixtureFile {
            sha256: "uncounted".to_owned(),
            ..first.inputs.clone()
        },
        ..first.clone()
    };
    let index_document = super::IndexDocument {
        fixture: std::iter::once(uncounted)
            .chain(rest.iter().cloned())
            .collect(),
        ..document
    };
    assert_eq!(
        Index::try_from(index_document).map(|_| ()),
        Err(super::DocumentFault::ProviderFixture)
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
        claim: Some("observed".into()),
    });
    assert_eq!(
        boundary.validate(&index.operations),
        Err(IndexFault::InvalidCase(boundary.id.clone()))
    );
    let case = {
        let original = index.cases.first().unwrap().clone();
        super::Case {
            start: super::Start::CacheCut {
                frame: original.end.cut_inclusive,
            },
            ..original
        }
    };
    assert_eq!(
        case.validate(&index.operations),
        Err(IndexFault::InvalidCase(case.id))
    );
}

fn misspelled(name: &str, flag: &str) -> String {
    if name == flag {
        format!("{name}s")
    } else {
        name.to_owned()
    }
}

fn with_misspelled(
    case: &super::Case<super::Borrowed>,
    flag: &str,
) -> super::Case<super::Borrowed> {
    super::Case {
        expectations: super::Expectations {
            fields: case
                .expectations
                .fields
                .iter()
                .map(|name| misspelled(name, flag))
                .collect(),
            outputs: case
                .expectations
                .outputs
                .iter()
                .map(|name| misspelled(name, flag))
                .collect(),
            ..case.expectations.clone()
        },
        ..case.clone()
    }
}

#[test]
fn a_misspelled_flag_name_fails_the_reader_that_checks_it() {
    use crate::replay::{blackout, movement, played::indexed, result::Outcome};
    let index = Index::parse(INDEX).unwrap();
    for (id, known, flag) in [
        (
            "blackout/pending-room-publication",
            blackout::NAMES.as_slice(),
            blackout::PLATFORM_TILES,
        ),
        (
            "ridley/alternate-offscreen-retreat",
            indexed::TAIL_NAMES.as_slice(),
            indexed::RETREAT_BODY,
        ),
        (
            "movement/escape-leap-landing",
            movement::NAMES.as_slice(),
            movement::LANDING_FLOOR,
        ),
    ] {
        let case = index
            .cases
            .iter()
            .find(|case| case.id.as_str() == id)
            .unwrap();
        let checked = case.checked_expectations(known).unwrap();
        assert_eq!(
            Some(flag).filter(|&name| checked.has_field(name)),
            Some(flag)
        );
        let misspelled = with_misspelled(case, flag);
        assert_eq!(
            misspelled.checked_expectations(known).unwrap_err(),
            Outcome::DataFailure {
                cut: None,
                source: format!("declared field {flag}s is unknown to its reader"),
            }
        );
    }
}
