#![cfg(test)]

use core::num::Wrapping;

use actors::ceres::{
    CeresEntry, CeresOwners, ColourSet, DoorEntry, HerPresence, PopulationColourSets,
    RidleyRoomColours, Stage, StationActors, StationProgress, VentFacing, VentMount,
};
use actors::shutter::{SecondShutter, ShutterSlots, ShutterState, ShutterTurn};
use actors::{ActorFamily, Population, PopulationEntry, answer_population};
use enum_map::enum_map;
use render::{ActorOwner, SeenColours};
use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use sound::CueQueue;
use types::{Pair, Px, Side};

mod flag;

use flag::RecordedFlag;

const PLACE: Pair<Px> = Pair {
    x: Wrapping(0x80),
    y: Wrapping(0x60),
};
const CALM: StationProgress = StationProgress {
    stage: Stage::Calm,
    ridley: actors::ceres::ceres_progress::RidleyOutcome::Undefeated,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[expect(
    clippy::enum_variant_names,
    reason = "the variants are the spec's entry ids"
)]
enum Entry {
    ShutterPlacement,
    ShutterOpens,
    ShutterRollback,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum Take {
    Place,
    PlaceTwo,
    Hold,
    Turn,
    TurnWithoutContact,
    Passage,
    RefuseWouldOpen,
    RestoreBeforeTurn,
    RestoreAfterTurn,
    ReplaceEmpty,
    ReplaceShutter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Unplaced {
    Empty,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum Seen {
    Shutter(ShutterState),
    Unplaced(Unplaced),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[expect(dead_code, reason = "the spec test reads the cited entries")]
    entries: Vec<Entry>,
    #[expect(dead_code, reason = "every Shutter vector is constructed")]
    source: Source,
    takes: Vec<Take>,
    states: Vec<Seen>,
    blocking: Vec<RecordedFlag>,
    clicks: Vec<usize>,
    #[serde(default)]
    proposed_clicks: Option<Vec<usize>>,
    #[serde(default)]
    radius: Option<[u16; 2]>,
    #[serde(default)]
    draws: Option<Vec<u16>>,
}

#[derive(Debug, PartialEq, Eq)]
struct Observed {
    state: Seen,
    blocking: RecordedFlag,
    clicks: usize,
    proposed: usize,
}

struct Room {
    shutters: ShutterSlots,
    queue: CueQueue,
    before_turn: ShutterSlots,
    after_turn: ShutterSlots,
}

fn population(shutters: usize) -> Population {
    let shutter = PopulationEntry {
        family: ActorFamily::Shutter,
        place: PLACE,
    };
    Population {
        entries: vec![shutter; shutters],
        station: CALM,
        random: RandomNumber(0),
    }
}

fn seen(shutters: &ShutterSlots) -> Seen {
    shutters
        .occupied()
        .next()
        .map_or(Seen::Unplaced(Unplaced::Empty), |(_, shutter)| {
            Seen::Shutter(shutter.state)
        })
}

fn flag(boxes: &[types::Hitbox]) -> RecordedFlag {
    RecordedFlag::from(!boxes.is_empty())
}

impl Room {
    fn fixture() -> Self {
        Self {
            shutters: ShutterSlots::admit(&population(1)).expect("the fixture admits its Shutter"),
            queue: CueQueue::default(),
            before_turn: ShutterSlots::empty(),
            after_turn: ShutterSlots::empty(),
        }
    }

    fn standing(&self) -> Observed {
        Observed {
            state: seen(&self.shutters),
            blocking: flag(&self.shutters.blocking()),
            clicks: 0,
            proposed: 0,
        }
    }

    fn admit(&mut self, shutters: usize) -> Observed {
        match ShutterSlots::admit(&population(shutters)) {
            Ok(admitted) => {
                self.shutters = admitted;
                self.standing()
            }
            Err(SecondShutter) => Observed {
                state: Seen::Unplaced(Unplaced::Refused),
                blocking: RecordedFlag::Clear,
                clicks: 0,
                proposed: 0,
            },
        }
    }

    fn commit(&mut self, turn: ShutterTurn) -> Observed {
        let queued = self.queue.len();
        let proposed = turn.deferred.len();
        for offer in turn.deferred {
            sound::offer(&mut self.queue, offer);
        }
        self.shutters = turn.candidate;
        Observed {
            state: seen(&self.shutters),
            blocking: flag(&turn.blocking),
            clicks: self.queue.len().saturating_sub(queued),
            proposed,
        }
    }

    fn refuse(&self, turn: &ShutterTurn) -> Observed {
        Observed {
            state: seen(&self.shutters),
            blocking: flag(&turn.blocking),
            clicks: 0,
            proposed: turn.deferred.len(),
        }
    }

    fn restore(&mut self, checkpoint: &ShutterSlots) -> Observed {
        self.shutters = saved_and_loaded(checkpoint);
        self.standing()
    }

    fn take(&mut self, take: Take) -> Observed {
        match take {
            Take::Place | Take::ReplaceShutter => self.admit(1),
            Take::PlaceTwo => self.admit(2),
            Take::ReplaceEmpty => self.admit(0),
            Take::Hold => self.standing(),
            Take::Turn | Take::TurnWithoutContact => {
                self.before_turn = self.shutters.clone();
                let observed = self.commit(self.shutters.turn(HerPresence::InTheRoom));
                self.after_turn = self.shutters.clone();
                observed
            }
            Take::Passage => self.commit(self.shutters.turn(HerPresence::InPassage)),
            Take::RefuseWouldOpen => {
                self.before_turn = self.shutters.clone();
                self.refuse(&self.shutters.turn(HerPresence::InTheRoom))
            }
            Take::RestoreBeforeTurn => {
                let checkpoint = self.before_turn.clone();
                self.restore(&checkpoint)
            }
            Take::RestoreAfterTurn => {
                let checkpoint = self.after_turn.clone();
                self.restore(&checkpoint)
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    shutters: ShutterSlots,
}

fn saved_and_loaded(shutters: &ShutterSlots) -> ShutterSlots {
    let saved = toml::to_string(&Checkpoint {
        shutters: shutters.clone(),
    })
    .expect("a Shutter checkpoint saves");
    toml::from_str::<Checkpoint>(&saved)
        .expect("a Shutter checkpoint loads")
        .shutters
}

fn check(vector: &Vector) {
    let id = &vector.id;
    let mut room = Room::fixture();
    let observed: Vec<Observed> = vector.takes.iter().map(|&take| room.take(take)).collect();
    let proposed = vector
        .proposed_clicks
        .clone()
        .unwrap_or_else(|| observed.iter().map(|seen| seen.proposed).collect());
    let expected: Vec<Observed> = (0..vector.takes.len())
        .map(|at| Observed {
            state: vector.states[at],
            blocking: vector.blocking[at],
            clicks: vector.clicks[at],
            proposed: proposed[at],
        })
        .collect();
    assert_eq!(observed, expected, "{id}");
    if let Some([x, y]) = vector.radius {
        let boxes = ShutterSlots::admit(&population(1))
            .expect("one Shutter is admitted")
            .blocking();
        let radii: Vec<[u16; 2]> = boxes
            .iter()
            .map(|hitbox| [hitbox.radius.x.0, hitbox.radius.y.0])
            .collect();
        assert_eq!(radii, vec![[x, y]], "{id}: radius");
        assert_eq!(boxes[0].centre, PLACE, "{id}: centre");
    }
    if let Some(draws) = &vector.draws {
        assert!(
            draws.iter().all(|&draws| draws == 0),
            "{id}: the Shutter takes no random number, so its takes draw none"
        );
    }
}

#[test]
fn every_shutter_vector_matches_the_model() -> Result<(), Box<dyn std::error::Error>> {
    let suite: Suite = toml::from_str(&vector_file::read("actor-shutter")?)?;
    assert!(!suite.vector.is_empty());
    for vector in &suite.vector {
        check(vector);
    }
    Ok(())
}

#[test]
fn an_unknown_key_is_refused() {
    assert!(toml::from_str::<Suite>("vector = []\nunknown = true").is_err());
}

fn colour_sets() -> PopulationColourSets {
    PopulationColourSets {
        doors: enum_map! {
            ColourSet::Calm => SeenColours::BLACK,
            ColourSet::Escape => SeenColours::BLACK,
        },
        ridley_room: RidleyRoomColours {
            baby: SeenColours::BLACK,
            his_door: SeenColours::BLACK,
        },
        owners: CeresOwners {
            doors: ActorOwner(0),
            his_door: ActorOwner(1),
            baby: ActorOwner(2),
            ridley: ActorOwner(3),
            ridley_species: ActorOwner(4),
            flyby: ActorOwner(5),
            wall_tiles: ActorOwner(6),
        },
    }
}

fn mixed(families: &[ActorFamily]) -> Population {
    Population {
        entries: families
            .iter()
            .map(|&family| PopulationEntry {
                family,
                place: PLACE,
            })
            .collect(),
        station: CALM,
        random: RandomNumber(0x1234),
    }
}

#[test]
fn a_shutter_leaves_the_ceres_entries_their_order_and_capacity() {
    let door = ActorFamily::Ceres(CeresEntry::Door(DoorEntry::Door(Side::Left)));
    let vent = ActorFamily::Ceres(CeresEntry::Vent(VentMount::Facing(VentFacing::Down)));
    let without = mixed(&[door, vent, door]);
    let with = mixed(&[door, ActorFamily::Shutter, vent, door]);
    let mut held_without = StationActors::empty();
    let mut held_with = StationActors::empty();
    let ceres_without = answer_population(&without, &mut held_without, &colour_sets());
    let ceres_with = answer_population(&with, &mut held_with, &colour_sets());
    assert_eq!(ceres_with, ceres_without);
    assert_eq!(held_with, held_without);
    let shutters = ShutterSlots::admit(&with).expect("one Shutter is admitted");
    assert_eq!(seen(&shutters), Seen::Shutter(ShutterState::Closed));
    let ceres_only = ShutterSlots::admit(&without).expect("no Shutter is admitted");
    assert_eq!(seen(&ceres_only), Seen::Unplaced(Unplaced::Empty));
}

#[test]
fn a_refused_turn_leaves_the_held_shutters_untouched() {
    let held = ShutterSlots::admit(&population(1)).expect("one Shutter is admitted");
    let refused = held.turn(HerPresence::InTheRoom);
    assert_eq!(refused.deferred.len(), 1);
    drop(refused);
    assert_eq!(seen(&held), Seen::Shutter(ShutterState::Closed));
    let retried = held.turn(HerPresence::InTheRoom);
    assert_eq!(retried.deferred.len(), 1);
    assert_eq!(seen(&retried.candidate), Seen::Shutter(ShutterState::Open));
}
