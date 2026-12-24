use super::{AdmissionFault, Pair, Production, Wrapping, movement, played};
use crate::{
    IntroState, ModeState,
    production::{Rules, SceneContent},
};
use flow::modes::{Mode, OpeningMusicCheckpoint, OpeningMusicPass, OpeningMusicState};
use scenes::intro::{DissolveSets, IntroContent, Language, Script};
use sound::{
    MusicBank, MusicBankRow, MusicHeard, MusicPlace, MusicRequestState, MusicSet, MusicTrack,
    MusicTrackSelection,
};
use std::sync::Arc;
use types::program::Program;

fn empty_script<Key>(_: Key) -> Script {
    Program(Vec::new())
}

#[test]
fn intro_checkpoints_round_trip_and_require_the_admitted_content() {
    let super::MovementFixture {
        production: systems,
        content: systems_content,
        rules: systems_rules,
    } = movement();
    let saved = systems.save().unwrap();
    let bank = Arc::new(data::assets::music::bank().unwrap());
    let elevator = MusicTrack::new("elevator".into());
    let opening = OpeningMusicState::admit(
        OpeningMusicCheckpoint {
            pass: OpeningMusicPass::AwaitingPass,
            pending_end: None,
            dispatched_file: None,
            music: sound::MusicRequestCheckpoint {
                set: Some(MusicSet::CERES),
                track: MusicHeard::Track(MusicTrackSelection::Shared(elevator.clone())),
                ..MusicRequestState::POWER_ON.checkpoint()
            },
        },
        Mode::Intro,
        &bank,
    )
    .unwrap();
    let content = SceneContent::Intro(
        Box::new(IntroContent {
            pages: enum_map::EnumMap::from_fn(empty_script),
            eyes: enum_map::EnumMap::from_fn(empty_script),
            baby: enum_map::EnumMap::from_fn(empty_script),
            caret: enum_map::EnumMap::from_fn(empty_script),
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
        bank,
    );
    let intro = Production::admit_scene(
        ModeState::Intro(IntroState::Script(Box::new(played::intro::Playback::new(
            played::intro::begins(Language::English).unwrap(),
            opening,
        )))),
        content,
        Rules::default(),
    )
    .unwrap();

    let intro_saved = intro.save().unwrap();
    assert_eq!(intro.restore_from(&intro_saved), Ok(intro.clone()));
    let bytes = crate::exact::checkpoint::save_world(intro.world()).unwrap();
    let mut receiving = intro.content().clone();
    let Some(SceneContent::Intro(_, intro_bank)) = &mut receiving.scene else {
        panic!("intro music bank");
    };
    *intro_bank = Arc::new(
        MusicBank::new(
            Vec::from([MusicSet::CERES]),
            vec![MusicBankRow::Local {
                set: MusicSet::CERES,
                place: MusicPlace::new(1).unwrap(),
                track: Some(elevator),
            }],
        )
        .unwrap(),
    );
    assert_eq!(
        crate::exact::checkpoint::restore_seed(
            &receiving,
            &bytes,
            types::set_of([crate::production::System::Scene])
        ),
        Err(AdmissionFault::WrongScope),
    );
    assert_eq!(
        intro.restore_from(&saved),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(&intro_saved, systems_content, systems_rules),
        Err(AdmissionFault::ContentChanged)
    );
}
