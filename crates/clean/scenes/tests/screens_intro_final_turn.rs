#![cfg(test)]

mod screens_intro_fixture;

use scenes::intro::{
    DiscoveryRequest, EncounterReplies, Installation, IntroCutEvent, IntroEvent, IntroRoomContext,
    IntroRoomTurn, IntroRoomTurned, RoomContributions, Rules, ScriptContext, take_cut,
};
use screens_intro_fixture::{discovery_cut, empty_content, returning_from_discovery};

#[derive(Default)]
struct Discovery {
    heard: Vec<Vec<IntroEvent>>,
}

impl Discovery {
    fn turn(&mut self, turn: IntroRoomTurn, context: IntroRoomContext<'_>) -> IntroRoomTurned<()> {
        assert_eq!(turn, IntroRoomTurn::Discovery);
        self.heard.push(context.report.events.clone());
        IntroRoomTurned {
            replies: EncounterReplies::QUIET,
            sounds: Vec::new(),
            picture: RoomContributions {
                encounter: (),
                samus: (),
                shots: (),
            },
        }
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
    let events = take_cut(&mut state, &cut, script)
        .install(|_| Installation::Accepted)
        .turn(|turn, context| Some(room.turn(turn, context)));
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
