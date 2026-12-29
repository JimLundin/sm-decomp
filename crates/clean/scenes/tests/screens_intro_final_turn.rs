#![cfg(test)]

mod screens_intro_fixture;

use core::convert::Infallible;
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
    type Refusal = Infallible;

    fn install(&mut self, _request: IntroInstallation) -> Installation {
        Installation::Accepted
    }

    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<()>, Self::Refusal> {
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
fn the_discovery_finish_reaches_its_final_turn() {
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
    assert_eq!(room.heard.len(), 1, "one turn was taken: {:?}", room.heard);
    let [requests] = room.heard.as_array().expect("one turn was taken");
    assert_ne!(
        requests.iter().position(|seen| seen == &finish),
        None,
        "{requests:?}"
    );
    assert_ne!(
        events
            .iter()
            .position(|seen| seen == &IntroCutEvent::Scene(finish)),
        None
    );
    assert_ne!(
        events
            .iter()
            .position(|seen| seen == &IntroCutEvent::RoomTurned(IntroRoomTurn::Discovery)),
        None
    );
    assert_ne!(
        events
            .iter()
            .position(|event| matches!(event, IntroCutEvent::Published(_))),
        None
    );
}
