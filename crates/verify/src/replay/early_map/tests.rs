use super::*;

#[test]
#[ignore = "requires the pinned record cache, ROM and early Map fixture"]
fn early_map_restores_between_frames_and_refuses_a_missing_map() {
    let sources = Sources {
        cache: std::env::var_os("SM_CACHE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        native: std::env::var_os("SM_CONNECTED_SOURCE").unwrap().into(),
        lock: std::env::var_os("SM_LOCK").unwrap().into(),
        ..Default::default()
    };
    let index = super::super::index::Index::parse(include_str!(
        "../../../../../scenarios/replay/index.toml"
    ))
    .unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.inputs == super::super::index::InputProvider::EarlyMapInputs)
        .unwrap();
    let window = case.cache_window().unwrap();
    let first = *window.cuts.start();
    let AdmittedCase {
        production,
        content,
        rules,
        inputs,
        expected,
        ..
    } = admit(case, &sources).expect("admit reviewed early Map");
    let InputReader::EarlyMap(inputs) = inputs else {
        panic!("early Map input tape")
    };
    let ExpectedReader::EarlyMap(expected) = expected else {
        panic!("early Map expectations")
    };
    let restore = |state: &Production| {
        Production::restore(&state.save().unwrap(), content.clone(), rules.clone()).unwrap()
    };
    let mut direct = production.clone();
    let mut restored = restore(&production);
    let AdvanceInput::Systems(mut frame) = inputs.input(first).unwrap() else {
        panic!("early Map advance")
    };
    let mut missing_map = frame;
    missing_map.borrowed.connected.as_mut().unwrap().map = None;
    let before = restored.clone();
    assert!(matches!(
        restored.advance(AdvanceInput::Systems(missing_map)),
        Err(game::production::ProductionFault::Connected(
            production::Fault::HudMap
        )),
    ));
    assert!(PartialEq::eq(&restored, &before));

    let connected = frame.borrowed.connected.as_mut().unwrap();
    let mut bad_camera = connected.inputs.clone();
    bad_camera.camera.size = [0, 0];
    connected.inputs = &bad_camera;
    assert!(matches!(
        restored.advance(AdvanceInput::Systems(frame)),
        Err(game::production::ProductionFault::Connected(
            production::Fault::Camera
        )),
    ));
    assert_eq!(restored.save().unwrap(), before.save().unwrap());

    for cut in window.cuts {
        inputs.advance(&mut direct, cut).unwrap();
        inputs.advance(&mut restored, cut).unwrap();
        restored = restore(&restored);
        let check = expected.read(cut).unwrap();
        let direct_fields =
            actual(&direct, Some(cut), CarryProjection::from(cut == first)).unwrap();
        let restored_fields =
            actual(&restored, Some(cut), CarryProjection::from(cut == first)).unwrap();
        assert!(super::super::compare::compare(&check.fields, &direct_fields).is_ok());
        assert!(super::super::compare::compare(&check.fields, &restored_fields).is_ok());
        assert!(PartialEq::eq(&direct, &restored));
    }
}
