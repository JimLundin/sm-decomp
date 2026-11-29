fn diagnostic(args: std::fmt::Arguments<'_>) {
    use std::io::Write as _;
    writeln!(std::io::stdout().lock(), "{args}").unwrap();
}
fn index() -> super::super::index::Index {
    super::super::index::Index::parse(include_str!("../../../../../scenarios/replay/index.toml"))
        .unwrap()
}
fn sources() -> super::super::Sources {
    let path = |name| std::env::var_os(name).unwrap().into();
    super::super::Sources {
        cache: path("SM_CACHE"),
        rom: path("SM_ROM"),
        native: path("SM_CONNECTED_SOURCE"),
        lock: path("SM_LOCK"),
        ..Default::default()
    }
}

#[test]
#[ignore = "private connected source, cache and player ROM"]
fn connected_common_runner() {
    let index = index();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "connected-ordinary/carried-running-camera")
        .unwrap();
    let sources = sources();
    let result = super::super::run(case, &sources);
    diagnostic(format_args!(
        "CONNECTED_RESULT {:?} counts={:?} digest={}",
        result.outcome, result.counts, result.observation_sha256
    ));
    assert!(result.passed());
}
#[test]
#[ignore = "complete private pinned cache, native fixtures and player ROM"]
fn connected_complete_index_preserves_all_reviewed_floors() {
    let snapshot = super::super::index::IndexSnapshot::parse(include_str!(
        "../../../../../scenarios/replay/index.toml"
    ))
    .unwrap();
    let index = snapshot.index();
    let sources = sources();
    let results: Vec<_> = index
        .cases
        .iter()
        .map(|case| {
            let result = super::super::run(case, &sources);
            diagnostic(format_args!(
                "REPLAY_BASELINE id={} outcome={:?} counts={:?} digest={}",
                case.id.0, result.outcome, result.counts, result.observation_sha256
            ));
            result
        })
        .collect();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../");
    let baseline =
        super::super::baseline::Baseline::read(&root.join("scenarios/replay/baseline.toml"))
            .unwrap();
    baseline.check(&snapshot, &results).unwrap();
    diagnostic(format_args!(
        "CONNECTED_FULL_BASELINE cases={} all_floor_atoms_held=true",
        results.len()
    ));
}
#[test]
#[ignore = "private reviewed current Contact and wrap source"]
fn connected_marked_contact_and_first_wrap_have_complete_publications() {
    use game::production::ProductionOutputs;
    use game::state::owned::OwnedState;
    use samus_appearance::{GraphicalContact, Sound};
    let index = index();
    let sources = sources();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "connected-ordinary/carried-running-camera")
        .unwrap();
    let mut admitted = super::super::recorded::admit(case, &sources).unwrap();
    let mut holds = 0usize;
    let mut advances = 0usize;
    let mut wraps = Vec::new();
    for cut in 7..=15 {
        let OwnedState::Connected(before) = admitted.production.state() else {
            panic!()
        };
        let playhead = before.appearance.0.animation.playhead;
        let contact = GraphicalContact {
            figure: before.playing.0,
            playhead,
        };
        let ProductionOutputs::Connected(output) = admitted
            .inputs
            .advance(&mut admitted.production, cut)
            .unwrap()
        else {
            panic!()
        };
        let expected_contact = (cut == 10).then_some(contact);
        let expected_sound = (cut == 10).then_some(Sound::Footstep.offer());
        let graphics_match = output.contact == expected_contact;
        if !graphics_match {
            diagnostic(format_args!(
                "CONNECTED_PUBLICATION_DIFFERENCE cut={cut} field=appearance.graphics"
            ));
        }
        assert!(graphics_match);
        let sounds_match = output.sounds == expected_sound.into_iter().collect::<Vec<_>>();
        if !sounds_match {
            diagnostic(format_args!(
                "CONNECTED_PUBLICATION_DIFFERENCE cut={cut} field=appearance.sounds"
            ));
        }
        assert!(sounds_match);
        let OwnedState::Connected(after) = admitted.production.state() else {
            panic!()
        };
        let step = after.appearance.0.animation.playhead.step;
        if step == playhead.step {
            holds += 1;
        } else {
            advances += 1;
        }
        if step < playhead.step {
            wraps.push(cut);
        }
    }
    assert_eq!((holds, advances), (5, 4));
    assert_eq!(wraps, vec![14]);
    diagnostic(format_args!(
        "CONNECTED_PUBLICATIONS holds={holds} advances={advances} first_wrap=14 marked_contact=10 graphics=1 sounds=1"
    ));
}
