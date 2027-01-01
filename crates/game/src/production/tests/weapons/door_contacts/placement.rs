use super::{
    ActorUpdates, ContactFacts, ContactTime, Interactions, Phase, Production, ProductionFault, RUN,
    ShotSlot, Unsupported, admit_with_content, contacts, content, door, passing, played, power,
    snapshot, step, with_power,
};
use actors::{ActorFamily, PopulationEntry};
use types::Side;

fn entry(x: u16) -> PopulationEntry {
    PopulationEntry {
        family: ActorFamily::Door(Side::Left),
        place: door(x, Phase::Closed).position,
    }
}

fn from_plan(entries: Vec<PopulationEntry>) -> Production {
    let snapshot = snapshot(Vec::from([
        door(132, Phase::Closed),
        door(165, Phase::Closed),
    ]));
    let assets = content();
    let mut plans = assets.loader.into_plans();
    plans
        .rooms
        .get_mut(&snapshot.room.room.passage.room.id)
        .unwrap()
        .usual
        .population
        .extend(entries);
    admit_with_content(
        snapshot,
        contacts::Admission::Placed {
            policy: None,
            pending_aim: None,
        },
        played::Content {
            loader: plans.prepare(),
            ..assets
        },
    )
    .unwrap()
}

const fn placed(facts: ContactFacts) -> contacts::Permissions {
    contacts::Permissions::PlacedDoors {
        interactions: facts.interactions,
        samus_time: facts.samus_time,
        enemies_time: facts.enemies_time,
    }
}

#[test]
fn placed_doors_keep_the_independent_contact_clocks_and_interaction_permission() {
    let live = from_plan(Vec::from([entry(132), entry(165)]));
    let saved = live.save().unwrap();
    for (facts, expected) in [
        (RUN, Some(ShotSlot::Slot0)),
        (
            ContactFacts {
                interactions: Interactions::Disabled,
                ..RUN
            },
            None,
        ),
        (
            ContactFacts {
                samus_time: ContactTime::Stopped,
                ..RUN
            },
            None,
        ),
        (
            ContactFacts {
                enemies_time: ContactTime::Stopped,
                ..RUN
            },
            None,
        ),
    ] {
        let mut actual = live.restore_from(&saved).unwrap();
        let mut supplied = live.restore_from(&saved).unwrap();
        let output = with_power(&mut actual, &passing(), placed(facts), power()).unwrap();
        assert_eq!(output.visits.len(), 2);
        let first = output.visits.first().unwrap();
        assert_eq!(first.conditions.actor_updates, ActorUpdates::Enabled);
        assert_eq!(first.consumed, expected);
        assert_eq!(output, step(&mut supplied, &passing(), facts).unwrap());
        assert_eq!(actual.save().unwrap(), supplied.save().unwrap());
    }
}

#[test]
fn unproved_placement_refuses_before_weapon_work_and_leaves_a_supplied_retry() {
    let first = entry(132);
    let second = entry(165);
    let other = |family| PopulationEntry { family, ..first };
    for entries in [
        Vec::new(),
        Vec::from([first]),
        Vec::from([first, second, entry(181)]),
        Vec::from([second, first]),
        Vec::from([first, entry(166)]),
        Vec::from([other(ActorFamily::Door(Side::Right)), second]),
        Vec::from([other(ActorFamily::ShaftDoor), second]),
        Vec::from([other(ActorFamily::Shutter), second]),
    ] {
        let mut live = from_plan(entries);
        let saved = live.save().unwrap();
        let mut uninterrupted = live.restore_from(&saved).unwrap();
        assert_eq!(
            with_power(&mut live, &passing(), placed(RUN), power()),
            Err(ProductionFault::Unsupported(Unsupported::Played(
                played::Fault::DoorContacts(contacts::Refusal::UnsupportedPopulation)
            )))
        );
        assert_eq!(live.save().unwrap(), saved);
        assert_eq!(
            step(&mut live, &passing(), RUN).unwrap(),
            step(&mut uninterrupted, &passing(), RUN).unwrap()
        );
        assert_eq!(live.save().unwrap(), uninterrupted.save().unwrap());
    }
}
