use super::{Cut, Phase, RoomBackgroundY, RoomPlay};
use crate::production::{AdmissionFault, Production, Rules, SceneContent, SceneFrame};
use crate::{IntroState, ModeState};
use core::num::Wrapping;
use data::assets::flashback::{Art, Scene};
use data::spritemap::{Spritemap, SpritemapEntry};
use scenes::flashback::{
    ClipImage, EncounterContent, EncounterState, EncounterTurn, ReturnDissolve, RingLook,
    RingMotion,
};
use types::Parity;
use types::program::clip::{Clip, show};
use types::program::{Frames, Program, Step, StepIndex, Times};

fn scene(brain: Vec<Step<Clip<ClipImage>>>) -> Scene {
    let image = ClipImage(1);
    let burst = Program(Vec::from([
        show(Some(image), Frames::ONE),
        Step::Goto(StepIndex(0)),
    ]));
    let pictures = Vec::from([Spritemap {
        entries: Vec::from([SpritemapEntry::default()]),
    }]);
    let ring = |motion| show(RingLook { image, motion }, Frames::ONE);
    Scene {
        scene: EncounterContent {
            normal_palette: render::RowColours::BLACK,
            brain: Program(brain),
            ring: Program(Vec::from([
                ring(RingMotion::Forming),
                ring(RingMotion::Moving),
                Step::Goto(StepIndex(1)),
            ])),
            small_burst: burst.clone(),
            large_burst: burst,
        },
        art: Art {
            brain: pictures.clone(),
            ring: pictures.clone(),
            small_burst: pictures.clone(),
            large_burst: pictures,
        },
    }
}

fn admit(brain: Vec<Step<Clip<ClipImage>>>, rules: &Rules) -> Result<Production, AdmissionFault> {
    let art = scene(brain);
    let bytes = canonical::try_to_bytes(&art).unwrap();
    Production::admit_scene(
        ModeState::Intro(IntroState::Flashback(Box::new(
            EncounterState::before_encounter(RoomBackgroundY(0)),
        ))),
        SceneContent::Flashback(Box::new(canonical::from_bytes(&bytes).unwrap())),
        rules.clone(),
    )
}

fn unplayable_brains() -> [Vec<Step<Clip<ClipImage>>>; 5] {
    let picture = show(ClipImage(1), Frames::ONE);
    let loop_back = Step::Goto(StepIndex(0));
    [
        Vec::new(),
        Vec::from([loop_back.clone()]),
        Vec::from([picture.clone(), Step::End]),
        Vec::from([picture.clone(), Step::Goto(StepIndex(1))]),
        Vec::from([
            picture,
            Step::Repeat {
                from: StepIndex(0),
                times: Times::new(2).unwrap(),
            },
            loop_back,
        ]),
    ]
}

#[test]
fn flashback_admits_a_looping_brain_that_can_continue_after_restore() {
    let rules = Rules::default();
    for invalid in unplayable_brains() {
        assert_eq!(
            admit(invalid, &rules).err(),
            Some(AdmissionFault::WrongScope)
        );
    }
    let picture = show(ClipImage(1), Frames::ONE);
    let loop_back = Step::Goto(StepIndex(0));

    let mut direct = admit(Vec::from([picture.clone(), picture, loop_back]), &rules).unwrap();
    let start = SceneFrame::Flashback(Cut {
        phase: Phase::Start(RoomBackgroundY(0)),
        drawing: None,
    });
    let _ = direct.advance(start.into()).unwrap();
    let play = RoomPlay {
        samus_x: Wrapping(156),
        shots: Vec::new(),
    };
    for parity in [Parity::Even, Parity::Odd, Parity::Even, Parity::Odd] {
        let saved = direct.save().unwrap();
        let mut restored =
            Production::restore(&saved, direct.checkpoint_content(), rules.clone()).unwrap();
        let turn = SceneFrame::Flashback(Cut {
            phase: Phase::Turn(EncounterTurn {
                parity,
                dissolve: ReturnDissolve::Continuing,
                play: &play,
            }),
            drawing: None,
        });
        let report = direct.advance(turn.into()).unwrap();
        assert_eq!(restored.advance(turn.into()).unwrap(), report);
        assert_eq!(direct.save().unwrap(), restored.save().unwrap());
    }
}

fn oversized_art(count: usize) -> Spritemap {
    Spritemap {
        entries: Vec::from_iter(core::iter::repeat_n(SpritemapEntry::default(), count)),
    }
}

#[test]
fn oversized_flashback_draws_refuse_single_and_combined_maps() {
    let origin = types::Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
    let picture = super::FightDrawing {
        art: super::Art::MotherBrain,
        at: origin,
        image: ClipImage(1),
        palette: scenes::flashback::ImagePalette(0),
    };
    for count in [32_768, 65_536] {
        let template = scene(Vec::new());
        let content = Scene {
            art: Art {
                brain: Vec::from([oversized_art(count)]),
                ..template.art
            },
            ..template
        };
        let pictures = Vec::from_iter(core::iter::repeat_n(picture, 65_536 / count));
        assert_eq!(
            super::requests(&pictures, &content, origin),
            Err(super::Refusal::Pieces)
        );
    }
}

#[test]
fn missile_piece_limit_applies_per_visit() {
    use crate::weapons_projectiles_bridge::{Fault, draw_pictures};
    use projectiles::{PictureId, PictureIntent, ScreenCentre, ShotSlot};
    let sheet = data::assets::samus::SpriteSheet {
        sprites: Vec::from([oversized_art(32_768)]),
        uploads: Vec::new(),
    };
    let pictures = [ShotSlot::Slot4, ShotSlot::Slot3].map(|slot| PictureIntent {
        slot,
        picture: PictureId(0),
        screen: ScreenCentre(types::Pair { x: 0, y: 0 }),
    });
    for visit in &pictures {
        let requests = draw_pictures(&sheet, core::slice::from_ref(visit)).unwrap();
        assert_eq!(requests.len(), 1);
    }
    assert_eq!(draw_pictures(&sheet, &pictures), Err(Fault::Picture));
}
