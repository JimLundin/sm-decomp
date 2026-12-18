#![cfg(test)]

use core::num::Wrapping;

use enum_map::EnumMap;
use render::light::{FadeCount, ScreenLight};
use render::{Colour, PALETTE_SLOTS, Palette};
use scenes::intro::state::{
    Caret, CaretScript, ClickTurn, FadingColours, FightVisibility, Glows, IntroRoom, IntroStage,
    IntroState, Pan, ScriptPlace, StageWait,
};
use scenes::intro::{
    AdvancePress, CutPermissions, DiscoveryRequest, DissolveSets, EncounterReplies, Installation,
    IntroContent, IntroCut, IntroCutEvent, IntroEvent, IntroInstallation, IntroRoomContext,
    IntroRoomPlay, IntroRoomTurn, IntroRoomTurned, IntroTiming, IntroWork, Offer,
    RoomContributions, Rules, ScriptContext, take_cut,
};
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::{Pair, Parity};

/// A Discovery owner that records each turn's stage-step requests.
#[derive(Default)]
struct Discovery {
    heard: Vec<Vec<IntroEvent>>,
}

impl IntroRoomPlay for Discovery {
    type Picture = ();
    type Refusal = ();

    fn install(&mut self, _request: IntroInstallation) -> Installation {
        Installation::Accepted
    }

    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<()>, ()> {
        assert_eq!(turn, IntroRoomTurn::Discovery);
        self.heard.push(context.report.events.clone());
        Ok(IntroRoomTurned {
            replies: EncounterReplies::QUIET,
            sounds: Vec::new(),
            picture: RoomContributions {
                encounter: (),
                samus: (),
                shots: (),
            },
        })
    }
}

fn content() -> IntroContent {
    IntroContent {
        pages: EnumMap::from_fn(|_| types::program::Program(Vec::new())),
        eyes: EnumMap::from_fn(|_| types::program::Program(Vec::new())),
        baby: EnumMap::from_fn(|_| types::program::Program(Vec::new())),
        caret: EnumMap::from_fn(|_| types::program::Program(Vec::new())),
        full: Palette([Colour::BLACK; PALETTE_SLOTS]),
        sets: EnumMap::from_fn(|_| DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        }),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: Pair {
            x: Wrapping(8),
            y: Wrapping(16),
        },
    }
}

fn finishing_discovery() -> IntroState {
    IntroState {
        stage: IntroStage::OutOfDiscovery,
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve: 1,
        pan: Pan::AT_REST,
        height: 0,
        fight: FightVisibility::InFront,
        baby: None,
        page: None,
        eyes: None,
        caret: Some(Caret {
            place: Pair {
                x: Wrapping(8),
                y: Wrapping(16),
            },
            script: ScriptPlace::start(CaretScript::Steady),
        }),
        glows: Glows::none(),
        click: ClickTurn::Off,
        brightness: ScreenLight::FULL,
        fade: FadeCount::ZERO,
    }
}

// Spec: IntroRoomAdvances. The Discovery takes its final turn and hears the finish request.
#[test]
fn the_discovery_finish_reaches_its_final_turn() {
    let mut state = IntroTiming {
        scene: finishing_discovery(),
        room: Some(IntroRoom::Discovery),
        work: IntroWork::AtRest,
    };
    let content = content();
    let cut = IntroCut {
        permissions: CutPermissions {
            new_work: Offer::Offered,
            room_advance: Offer::Offered,
            publication: Offer::Offered,
        },
        pressed: AdvancePress::None,
        music: MusicReply {
            waiting: MusicWaiting::Ready,
            set: None,
            track: MusicHeard::Silence,
        },
        frame_count: Parity::Even,
    };
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let mut room = Discovery::default();
    let events = take_cut(&mut state, &cut, script, &mut room);
    let finish = IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery);
    let [requests] = room.heard.as_slice() else {
        panic!("one turn was taken: {:?}", room.heard);
    };
    assert!(requests.contains(&finish), "{requests:?}");
    assert!(events.contains(&IntroCutEvent::Scene(finish)));
    assert!(events.contains(&IntroCutEvent::RoomTurned(IntroRoomTurn::Discovery)));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, IntroCutEvent::Published(_)))
    );
}
