use super::execute;
use crate::replay::{Sources, admission, index::Index, readers::ExpectedReader, result::Outcome};

#[test]
#[ignore = "uses the pinned landing row and ROM"]
fn a_single_floor_opportunity_restores_from_its_predecessor() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .into_iter()
        .find(|case| case.expectations.outputs == [super::super::movement::LANDING_FLOOR])
        .unwrap();
    case.id.0 = "reissued-floor".into();
    let sources = Sources {
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        cache: std::env::var_os("SM_CACHE").unwrap().into(),
        lock: std::env::var_os("SM_LOCK").unwrap().into(),
        ..Sources::default()
    };
    let admitted = admission::admit(&case, &sources).unwrap();
    let checkpoint = |case: &super::Case| {
        super::origin_checkpoint(
            case,
            &admitted.inputs,
            &admitted.production,
            &admitted.actual,
        )
        .unwrap()
        .map(|(cut, _, _)| cut)
    };
    assert_eq!(checkpoint(&case), Some(case.cache_window().unwrap().origin));
    case.expectations.outputs.clear();
    assert_eq!(checkpoint(&case), None);
}

#[test]
fn an_early_difference_keeps_the_matching_prefix_digest() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "sender-offer/ordered-pair")
        .unwrap()
        .clone();
    case.checkpoints = false;
    let sources = Sources::default();
    let complete = crate::replay::run(&case, &sources);
    assert!(complete.passed());

    let mut two_cuts = case.clone();
    two_cuts.end.cut_inclusive = 1;
    let mut admitted = admission::admit(&case, &sources).unwrap();
    let super::InputReader::SenderOffer(offers) = &mut admitted.inputs else {
        panic!("sender offer input");
    };
    // The first cut still accepts both offers. The higher allowance makes the second cut
    // accept both again, so only the first cut's expectation matches.
    for offer in offers {
        offer.allowance = types::audio::CueAllowance::Nine;
    }
    admitted.schedule.push(1);
    let mut partial = super::Receipt::default();

    assert_eq!(
        super::run(&two_cuts, admitted, &mut partial),
        Err(Outcome::Difference {
            cut: 1,
            field: "sender.queue".to_owned(),
        }),
    );
    assert_eq!(partial.counts, complete.counts);
    assert_eq!(partial.digest(), complete.observation_sha256);
}

#[test]
fn a_divergent_checkpoint_runs_its_own_suffix_in_capture_order() {
    use super::{CheckpointProof, CutReader, capture_checkpoint, verify_checkpoints};
    use crate::replay::readers::ActualReader;
    use crate::replay::result::Counts;

    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let find = |name| index.cases.iter().find(|case| case.id.0 == name).unwrap();
    let case = find("sender-offer/ordered-pair");
    let sources = Sources::default();
    let mut admitted = admission::admit(case, &sources).unwrap();
    let other = admission::admit(find("sender-offer/deny-smaller-limit"), &sources).unwrap();
    let reader = CutReader {
        case,
        inputs: &admitted.inputs,
        expected: &admitted.expected,
    };
    let mut checkpoints = Vec::new();
    for cut in 0..3 {
        reader
            .execute(&mut admitted.production, &mut admitted.actual, cut)
            .unwrap();
        checkpoints.push(capture_checkpoint(&admitted.production, &admitted.actual, cut).unwrap());
    }
    let proof = CheckpointProof {
        reader: &reader,
        content: &admitted.content,
        rules: &admitted.rules,
        production: &admitted.production,
        actual: &admitted.actual,
        schedule: &[0, 1, 2],
    };
    let mut result = super::Receipt::default();
    verify_checkpoints(proof, &checkpoints, None, &mut result).unwrap();
    assert_eq!(result.counts.restorations, 3);
    let original = checkpoints[1].clone();
    for middle in [
        capture_checkpoint(&other.production, &admitted.actual, 1).unwrap(),
        (
            1,
            original.1,
            ActualReader::SenderOffer(audio_transport::SoundGroup::Action),
        ),
    ] {
        checkpoints[1] = middle;
        result.counts = Counts::default();
        assert_eq!(
            verify_checkpoints(proof, &checkpoints, None, &mut result),
            Err(Outcome::Difference {
                cut: 2,
                field: "sender.queue".to_owned()
            })
        );
        assert_eq!(result.counts.restorations, 1);
    }
}

#[test]
#[ignore = "private pinned native capture"]
fn native_expected_mutation_cannot_change_carried_production() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "audio/native-control")
        .unwrap()
        .clone();
    case.end.cut_inclusive = 1;
    case.checkpoints = false;
    let sources = Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        ..Sources::default()
    };
    let mut reference = admission::admit(&case, &sources).unwrap();
    let mut altered = admission::admit(&case, &sources).unwrap();
    for admitted in [&mut reference, &mut altered] {
        execute(
            &case,
            &admitted.inputs,
            &admitted.expected,
            &mut admitted.production,
            &mut admitted.actual,
            0,
        )
        .unwrap();
    }
    let ExpectedReader::Audio(tape) = &mut altered.expected else {
        panic!()
    };
    let observed = tape
        .cuts
        .iter_mut()
        .find(|(cut, _)| *cut == 1)
        .unwrap()
        .1
        .fields
        .first_mut()
        .unwrap();
    observed.bytes[0] ^= 1;
    let field = observed.field.clone();
    execute(
        &case,
        &reference.inputs,
        &reference.expected,
        &mut reference.production,
        &mut reference.actual,
        1,
    )
    .unwrap();
    assert!(
        matches!(execute(&case, &altered.inputs, &altered.expected, &mut altered.production, &mut altered.actual, 1),
        Err(Outcome::Difference { cut: 1, field: actual }) if actual == field)
    );
    assert!(altered.production.state().eq(reference.production.state()));
    let ExpectedReader::Audio(tape) = &mut altered.expected else {
        panic!()
    };
    tape.cuts.retain(|(cut, _)| *cut != 1);
    assert!(matches!(
        altered.expected.read(&case, 1),
        Err(Outcome::DataFailure { cut: Some(1), .. })
    ));
}
