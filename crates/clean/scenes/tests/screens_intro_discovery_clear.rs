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
    AdvancePress, CutPermissions, DiscoveryPictureClear, DissolveSets, EncounterReplies,
    Installation, IntroContent, IntroCut, IntroCutEvent, IntroInstallation, IntroRoomContext,
    IntroRoomPlay, IntroRoomTurn, IntroRoomTurned, IntroTiming, IntroWork, Offer, PreparedFrame,
    RoomContributions, Rules, SamusTurn, ScriptContext, discovery_picture_clear, encounter_parity,
    take_cut,
};
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::{Pair, Parity};

#[derive(Default)]
struct CountedDiscovery {
    turns: Vec<IntroRoomTurn>,
}

impl IntroRoomPlay for CountedDiscovery {
    type Picture = ();
    type Refusal = ();

    fn install(&mut self, _request: IntroInstallation) -> Installation {
        Installation::Accepted
    }

    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        _context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<()>, ()> {
        self.turns.push(turn);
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

fn returning_from_discovery(dissolve: u16) -> IntroState {
    IntroState {
        stage: IntroStage::OutOfDiscovery,
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve,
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

fn cut() -> IntroCut {
    IntroCut {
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
    }
}

fn published(dissolve: u16) -> (PreparedFrame<()>, Vec<IntroRoomTurn>) {
    let mut state = IntroTiming {
        scene: returning_from_discovery(dissolve),
        room: Some(IntroRoom::Discovery),
        work: IntroWork::AtRest,
    };
    let content = content();
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let mut room = CountedDiscovery::default();
    let events = take_cut(&mut state, &cut(), script, &mut room);
    let frame = events
        .into_iter()
        .find_map(|event| {
            let IntroCutEvent::Published(frame) = event else {
                return None;
            };
            Some(*frame)
        })
        .expect("the frame is published");
    (frame, room.turns)
}

#[test]
fn the_settled_discovery_return_clears_the_discovery_picture() {
    let (frame, turns) = published(0);
    assert_eq!(turns, []);
    assert!(frame.room.is_none());
    assert_eq!(
        discovery_picture_clear(IntroStage::OutOfDiscovery, &frame.scene, &frame.report),
        Some(DiscoveryPictureClear),
    );
}

#[test]
fn the_closing_discovery_step_keeps_the_discovery_picture() {
    let (frame, turns) = published(1);
    assert_eq!(turns, [IntroRoomTurn::Discovery]);
    assert_eq!(
        discovery_picture_clear(IntroStage::OutOfDiscovery, &frame.scene, &frame.report),
        None,
    );
}

#[test]
fn the_shared_choices_match_the_room_turn() {
    assert_eq!(SamusTurn::from(FightVisibility::InFront), SamusTurn::Plays);
    assert_eq!(
        SamusTurn::from(FightVisibility::Hidden),
        SamusTurn::Withheld
    );
    assert_eq!(encounter_parity(Parity::Even), Parity::Odd);
    assert_eq!(encounter_parity(Parity::Odd), Parity::Even);
}
