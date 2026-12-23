use super::CutReader;
use crate::replay::{Sources, admission, index::Index, readers::ExpectedReader, result::Outcome};

#[test]
#[ignore = "uses the pinned landing row and ROM"]
fn a_single_floor_opportunity_restores_from_its_predecessor() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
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
    let checkpoint = |sample: &super::Case| {
        super::origin_checkpoint(
            sample,
            &admitted.inputs,
            &admitted.production,
            &admitted.actual,
        )
        .unwrap()
        .map(|checkpoint| checkpoint.cut)
    };
    assert_eq!(checkpoint(&case), Some(case.cache_window().unwrap().origin));
    case.expectations.outputs.clear();
    assert_eq!(checkpoint(&case), None);
}

#[test]
fn an_early_difference_keeps_the_matching_prefix_digest() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "sender-offer/ordered-pair")
        .unwrap()
        .clone();
    case.checkpoints = super::Checkpoints::Omitted;
    let sources = Sources::default();
    let complete = crate::replay::run(&case, &sources);
    assert!(complete.passed());

    let mut two_cuts = case.clone();
    two_cuts.end.cut_inclusive = 1;
    let crate::replay::index::Start::ConstructedSenderOffer { control } = &mut case.start else {
        panic!("sender offer control");
    };
    control.allowance = sound::CueAllowance::Nine;
    let mut admitted = admission::admit(&case, &sources).unwrap();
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

    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let find = |name| {
        index
            .cases
            .iter()
            .find(|case| case.id.as_str() == name)
            .unwrap()
    };
    let case = find("sender-offer/ordered-pair");
    let sources = Sources::default();
    let mut admitted = admission::admit(case, &sources).unwrap();
    let mut other = case.clone();
    let crate::replay::index::Start::ConstructedSenderOffer { control } = &mut other.start else {
        panic!("sender offer control");
    };
    control.seed = sound::CueQueue::try_from(
        control
            .seed
            .cues()
            .iter()
            .skip(1)
            .copied()
            .collect::<std::collections::VecDeque<_>>(),
    )
    .unwrap();
    let alternative = admission::admit(&other, &sources).unwrap();
    let mut reader = CutReader {
        inputs: &mut admitted.inputs,
        expected: &mut admitted.expected,
    };
    let mut checkpoints = Vec::new();
    for cut in 0..3 {
        let _ = reader
            .execute(&mut admitted.production, &mut admitted.actual, cut)
            .unwrap();
        checkpoints.push(capture_checkpoint(&admitted.production, &admitted.actual, cut).unwrap());
    }
    let mut proof = CheckpointProof {
        reader: &mut reader,
        production: &admitted.production,
        actual: &admitted.actual,
        schedule: &[0, 1, 2],
    };
    let mut result = super::Receipt::default();
    verify_checkpoints(&mut proof, &checkpoints, None, &mut result).unwrap();
    assert_eq!(result.counts.restorations, 3);
    let saved = checkpoints[1].saved.clone();
    for middle in [
        capture_checkpoint(&alternative.production, &admitted.actual, 1).unwrap(),
        super::CutCheckpoint {
            cut: 1,
            saved,
            actual: ActualReader::SenderOffer(sound::SoundGroup::Action, None),
        },
    ] {
        checkpoints[1] = middle;
        result.counts = Counts::default();
        assert_eq!(
            verify_checkpoints(&mut proof, &checkpoints, None, &mut result),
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
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let mut case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "audio/native-control")
        .unwrap()
        .clone();
    case.end.cut_inclusive = 1;
    case.checkpoints = super::Checkpoints::Omitted;
    let sources = Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        ..Sources::default()
    };
    let mut reference = admission::admit(&case, &sources).unwrap();
    let mut altered = admission::admit(&case, &sources).unwrap();
    for admitted in [&mut reference, &mut altered] {
        let _ = CutReader {
            inputs: &mut admitted.inputs,
            expected: &mut admitted.expected,
        }
        .execute(&mut admitted.production, &mut admitted.actual, 0)
        .unwrap();
    }
    let ExpectedReader::Audio(tape) = &mut altered.expected else {
        panic!()
    };
    let observed = tape
        .cuts
        .iter_mut()
        .find(|cut| cut.number == 1)
        .unwrap()
        .value
        .fields
        .first_mut()
        .unwrap();
    observed.bytes[0] ^= 1;
    let field = observed.field.clone();
    let _ = CutReader {
        inputs: &mut reference.inputs,
        expected: &mut reference.expected,
    }
    .execute(&mut reference.production, &mut reference.actual, 1)
    .unwrap();
    assert!(
        matches!(CutReader {inputs: &mut altered.inputs, expected: &mut altered.expected}.execute(&mut altered.production, &mut altered.actual, 1),
        Err(Outcome::Difference { cut: 1, field: actual }) if actual == field)
    );
    assert!(altered.production.state().eq(reference.production.state()));
    let ExpectedReader::Audio(audio_tape) = &mut altered.expected else {
        panic!()
    };
    audio_tape.cuts.retain(|cut| cut.number != 1);
    assert!(matches!(
        altered.expected.read(1),
        Err(Outcome::DataFailure { cut: Some(1), .. })
    ));
}
