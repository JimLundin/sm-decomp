#![cfg(test)]

mod screens_intro_fixture;

use scenes::intro::{
    DiscoveryRequest, EncounterReplies, Installation, IntroCutEvent, IntroEvent, IntroInstallation,
    IntroRoomContext, IntroRoomPlay, IntroRoomTurn, IntroRoomTurned, RoomContributions, Rules,
    ScriptContext, take_cut,
};
use screens_intro_fixture::{discovery_cut, empty_content, returning_from_discovery};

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

#[test]
fn the_discovery_finish_reaches_its_final_turn() -> Result<(), String> {
    let mut state = returning_from_discovery(1);
    let content = empty_content();
    let cut = discovery_cut();
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let mut room = Discovery::default();
    let events = take_cut(&mut state, &cut, script, &mut room);
    let finish = IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery);
    let [requests] = room.heard.as_slice() else {
        return Err(format!("one turn was taken: {:?}", room.heard));
    };
    assert!(requests.contains(&finish), "{requests:?}");
    assert!(events.contains(&IntroCutEvent::Scene(finish)));
    assert!(events.contains(&IntroCutEvent::RoomTurned(IntroRoomTurn::Discovery)));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, IntroCutEvent::Published(_)))
    );
    Ok(())
}
