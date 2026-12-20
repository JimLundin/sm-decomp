use super::{AdmissionFault, Pair, Production, Wrapping, movement, played};
use crate::{
    IntroState, ModeState,
    production::{Rules, SceneContent},
};
use scenes::intro::{DissolveSets, IntroContent, Language};
use types::program::Program;

#[test]
fn intro_checkpoints_round_trip_and_require_the_admitted_content() {
    let (systems, systems_content, systems_rules) = movement();
    let saved = systems.save().unwrap();
    let content = SceneContent::Intro(
        Box::new(IntroContent {
            pages: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
            eyes: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
            baby: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
            caret: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
            full: render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]),
            sets: enum_map::EnumMap::from_fn(|_| DissolveSets {
                dims: Vec::new(),
                brightens: Vec::new(),
            }),
            text: Vec::new(),
            caret_colours: Vec::new(),
            caret_home: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
        }),
        std::sync::Arc::new(data::assets::music::bank().unwrap()),
    );
    let intro = Production::admit_scene(
        ModeState::Intro(IntroState::Script(Box::new(played::intro::Playback::new(
            played::intro::begins(Language::English).unwrap(),
            flow::modes::OpeningMusicState::POWER_ON,
        )))),
        content,
        Rules::default(),
    )
    .unwrap();

    let intro_saved = intro.save().unwrap();
    assert_eq!(intro.restore_from(&intro_saved), Ok(intro.clone()));
    assert_eq!(
        intro.restore_from(&saved),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(&intro_saved, systems_content, systems_rules),
        Err(AdmissionFault::ContentChanged)
    );
}
