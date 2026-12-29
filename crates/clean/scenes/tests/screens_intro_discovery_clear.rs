#![cfg(test)]

mod screens_intro_fixture;

use core::convert::Infallible;
use scenes::intro::state::{FightVisibility, IntroStage};
use scenes::intro::{
    DiscoveryPictureClear, EncounterReplies, Installation, IntroCutEvent, IntroInstallation,
    IntroRoomContext, IntroRoomPlay, IntroRoomTurn, IntroRoomTurned, PreparedFrame,
    RoomContributions, Rules, SamusTurn, ScriptContext, discovery_picture_clear, encounter_parity,
    take_cut,
};
use screens_intro_fixture::{discovery_cut, empty_content, returning_from_discovery};
use types::Parity;

#[derive(Default)]
struct CountedDiscovery {
    turns: Vec<IntroRoomTurn>,
}

impl IntroRoomPlay for CountedDiscovery {
    type Picture = ();
    type Refusal = Infallible;

    fn install(&mut self, _request: IntroInstallation) -> Installation {
        Installation::Accepted
    }

    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        _context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<()>, Self::Refusal> {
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

fn published_frame(event: IntroCutEvent<()>) -> Option<PreparedFrame<()>> {
    let IntroCutEvent::Published(frame) = event else {
        return None;
    };
    Some(*frame)
}

struct PublishedCut {
    frame: PreparedFrame<()>,
    turns: Vec<IntroRoomTurn>,
}

fn published(dissolve: u16) -> PublishedCut {
    let mut state = returning_from_discovery(dissolve);
    let content = empty_content();
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let mut room = CountedDiscovery::default();
    let events = take_cut(&mut state, &discovery_cut(), script, &mut room);
    let frame = events
        .into_iter()
        .find_map(published_frame)
        .expect("the frame is published");
    PublishedCut {
        frame,
        turns: room.turns,
    }
}

#[test]
fn the_settled_discovery_return_clears_the_discovery_picture() {
    let PublishedCut { frame, turns } = published(0);
    assert_eq!(turns, []);
    assert_eq!(frame.room, None, "frame.room must be None");
    assert_eq!(
        discovery_picture_clear(IntroStage::OutOfDiscovery, &frame.scene, &frame.report),
        Some(DiscoveryPictureClear),
    );
}

#[test]
fn the_closing_discovery_step_keeps_the_discovery_picture() {
    let PublishedCut { frame, turns } = published(1);
    assert_eq!(turns, [IntroRoomTurn::Discovery]);
    assert_eq!(
        discovery_picture_clear(IntroStage::OutOfDiscovery, &frame.scene, &frame.report),
        None,
    );
}

#[test]
fn the_shared_choices_match_the_room_turn() {
    assert_eq!(SamusTurn::of(FightVisibility::InFront), SamusTurn::Plays);
    assert_eq!(SamusTurn::of(FightVisibility::Hidden), SamusTurn::Withheld);
    assert_eq!(encounter_parity(Parity::Even), Parity::Odd);
    assert_eq!(encounter_parity(Parity::Odd), Parity::Even);
}
