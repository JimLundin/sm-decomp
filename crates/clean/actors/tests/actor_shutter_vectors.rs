#![cfg(test)]

mod door_fixture;

use core::num::Wrapping;

use actors::colour::PaletteOwners;
use actors::population::placing::{PopulationColourSets, RidleyRoomColours};
use actors::population::roster::{HerPresence, StationActors, StationProgress};
use actors::population::stage::{ColourSet, Stage};
use actors::shutter::ShutterState;
use actors::vent::VentMount;
use actors::vent::puff::VentFacing;
use actors::{
    ActorFamily, Population, PopulationAnswer, PopulationEntry, Species, SupplementaryActor,
    SupplementaryActors, SupplementaryTurn, answer_population,
};
use enum_map::EnumMap;
use render::{ActorOwner, SeenColours};
use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectDisposition, EffectOccasion, EffectOffer,
    EffectOfferResult, EffectRefusal, EffectSender, EffectWork, OfferCurrent, SoundGroup,
};
use types::{Hitbox, Pair, Px, Side};

const PLACE: Pair<Px> = Pair {
    x: Wrapping(0x80),
    y: Wrapping(0x60),
};
const SHUTTER: ActorFamily = ActorFamily::Shutter;
const SHUTTER_OFFER: EffectOffer = EffectOffer::new(CueId::Door, EffectOccasion::ShutterOpening);
const DOOR_ROW: EffectBankRow = EffectBankRow::new(
    CueId::Door,
    SoundGroup::Contact,
    EffectOccasion::Usual,
    CueAllowance::Six,
);
const SHUTTER_ROW: EffectBankRow = EffectBankRow::new(
    CueId::Door,
    SoundGroup::Contact,
    EffectOccasion::ShutterOpening,
    CueAllowance::One,
);
const STATION_SLOTS: usize = 32;
const CALM: StationProgress = StationProgress {
    stage: Stage::Calm,
    ridley: actors::bosses::ridley::outcome::RidleyOutcome::Undefeated,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
enum Entry {
    #[serde(rename = "ShutterPlacement")]
    Placement,
    #[serde(rename = "ShutterOpens")]
    Opens,
    #[serde(rename = "ShutterRollback")]
    Rollback,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ShutterBlocking {
    Clear,
    Blocks,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    entries: Vec<Entry>,
    source: Source,
    takes: Vec<TakeRow>,
    radius: Option<[u16; 2]>,
    draws: Option<Vec<u16>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeRow {
    take: Take,
    state: Seen,
    blocking: ShutterBlocking,
    clicks: usize,
    proposed_clicks: usize,
}

impl TakeRow {
    const fn observed(&self) -> Observed {
        Observed {
            state: self.state,
            blocking: self.blocking,
            clicks: self.clicks,
            proposed: self.proposed_clicks,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Observed {
    state: Seen,
    blocking: ShutterBlocking,
    clicks: usize,
    proposed: usize,
}

struct Room {
    actors: SupplementaryActors,
    sound: EffectSender,
    before_turn: SupplementaryActors,
    after_turn: SupplementaryActors,
}

fn population(shutters: usize) -> Population {
    let shutter = PopulationEntry {
        family: SHUTTER,
        place: PLACE,
    };
    Population {
        entries: core::iter::repeat_n(shutter, shutters).collect(),
        random: RandomNumber(0),
    }
}

fn admit_shutters(shutters: usize) -> Option<SupplementaryActors> {
    let PopulationAnswer { placement, reply } = answer_population(
        &population(shutters),
        CALM,
        &colour_sets(),
        &door_fixture::reference(),
    )?;
    assert_eq!(reply.colours, []);
    assert_eq!(reply.draws, 0);
    assert_eq!(reply.music, []);
    Some(placement.supplementary)
}

fn seen(actors: &SupplementaryActors) -> Seen {
    match actors.occupants().into_iter().next() {
        Some(SupplementaryActor::Shutter(shutter)) => Seen::Shutter(shutter.state),
        None => Seen::Unplaced(Unplaced::Empty),
    }
}

fn shutter_blocking(boxes: &[types::Hitbox]) -> ShutterBlocking {
    if boxes.is_empty() {
        ShutterBlocking::Clear
    } else {
        ShutterBlocking::Blocks
    }
}

fn is_joined_click(report: EffectOfferResult) -> bool {
    assert_eq!(
        (report.cue, report.occasion),
        (CueId::Door, EffectOccasion::ShutterOpening)
    );
    assert_eq!(
        (report.queue, report.allowance),
        (SoundGroup::Contact, CueAllowance::One)
    );
    report.result == EffectDisposition::Joined
}

impl Room {
    fn fixture(bank: &EffectBank) -> Self {
        Self {
            actors: admit_shutters(1).expect("the fixture admits its Shutter"),
            sound: EffectSender::new(bank, OfferCurrent::ENABLED),
            before_turn: SupplementaryActors::empty(),
            after_turn: SupplementaryActors::empty(),
        }
    }

    fn standing(&self) -> Observed {
        Observed {
            state: seen(&self.actors),
            blocking: shutter_blocking(&self.actors.blocking()),
            clicks: 0,
            proposed: 0,
        }
    }

    fn admit(&mut self, shutters: usize) -> Observed {
        match admit_shutters(shutters) {
            Some(admitted) => {
                self.actors = admitted;
                self.standing()
            }
            None => Observed {
                state: Seen::Unplaced(Unplaced::Refused),
                blocking: ShutterBlocking::Clear,
                clicks: 0,
                proposed: 0,
            },
        }
    }

    fn commit(&mut self, turn: SupplementaryTurn) -> Observed {
        let queued = self.sound.waiting(CueId::Door).unwrap().get();
        let proposed = turn.deferred.len();
        assert_eq!(turn.deferred, vec![SHUTTER_OFFER; proposed]);
        let work = Vec::from_iter(
            turn.deferred
                .into_iter()
                .map(|offer| EffectWork::Offer(offer).into()),
        );
        let reports = self.sound.apply(&work).unwrap();
        let clicks = reports
            .iter()
            .filter(|&&report| is_joined_click(report))
            .count();
        let remaining = self.sound.waiting(CueId::Door).unwrap().get();
        assert_eq!(usize::from(remaining.checked_sub(queued).unwrap()), clicks);
        self.actors = turn.candidate;
        Observed {
            state: seen(&self.actors),
            blocking: shutter_blocking(&turn.blocking),
            clicks,
            proposed,
        }
    }

    fn refuse(&self, turn: &SupplementaryTurn) -> Observed {
        assert_eq!(turn.deferred, [SHUTTER_OFFER]);
        let incomplete_bank = EffectBank::new(&[DOOR_ROW]).unwrap();
        let mut sender =
            EffectSender::restore(&incomplete_bank, self.sound.state().clone()).unwrap();
        let before = sender.state().clone();
        let work = [
            EffectWork::Offer(EffectOffer::usual(CueId::Door)).into(),
            EffectWork::Offer(turn.deferred.first().copied().expect("the deferred offer")).into(),
        ];
        assert_eq!(sender.apply(&work), Err(EffectRefusal::UnknownOccasion));
        assert_eq!(sender.into_state(), before);
        Observed {
            state: seen(&self.actors),
            blocking: shutter_blocking(&turn.blocking),
            clicks: 0,
            proposed: turn.deferred.len(),
        }
    }

    fn restore(&mut self, checkpoint: &SupplementaryActors) -> Observed {
        self.actors = roundtrip_actors(checkpoint);
        self.standing()
    }

    fn take(&mut self, take: Take) -> Observed {
        match take {
            Take::Place | Take::ReplaceShutter => self.admit(1),
            Take::PlaceTwo => self.admit(2),
            Take::ReplaceEmpty => self.admit(0),
            Take::Hold => self.standing(),
            Take::Turn | Take::TurnWithoutContact => {
                self.before_turn = self.actors.clone();
                let observed = self.commit(self.actors.turn(HerPresence::InTheRoom));
                self.after_turn = self.actors.clone();
                observed
            }
            Take::Passage => self.commit(self.actors.turn(HerPresence::InPassage)),
            Take::RefuseWouldOpen => {
                self.before_turn = self.actors.clone();
                self.refuse(&self.actors.turn(HerPresence::InTheRoom))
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
    actors: SupplementaryActors,
}

fn roundtrip_actors(actors: &SupplementaryActors) -> SupplementaryActors {
    let saved = toml::to_string(&Checkpoint {
        actors: actors.clone(),
    })
    .expect("a supplementary checkpoint saves");
    toml::from_str::<Checkpoint>(&saved)
        .expect("a supplementary checkpoint loads")
        .actors
}

fn check(vector: &Vector) {
    let id = &vector.id;
    assert_eq!(vector.source, Source::Constructed, "{id}");
    assert_ne!(vector.entries.len(), 0, "{id} must cite its spec entries");
    let bank = EffectBank::new(&[DOOR_ROW, SHUTTER_ROW]).unwrap();
    let mut room = Room::fixture(&bank);
    let observed: Vec<Observed> = vector.takes.iter().map(|row| room.take(row.take)).collect();
    let expected: Vec<Observed> = vector.takes.iter().map(TakeRow::observed).collect();
    assert_eq!(observed, expected, "{id}");
    check_shutter_box(vector);
}

fn check_shutter_box(vector: &Vector) {
    let id = &vector.id;
    if let Some([x, y]) = vector.radius {
        let boxes = admit_shutters(1)
            .expect("one Shutter is admitted")
            .blocking();
        let radii: Vec<[u16; 2]> = boxes
            .iter()
            .map(
                |&Hitbox {
                     radius:
                         Pair {
                             x: Wrapping(radius_x),
                             y: Wrapping(radius_y),
                         },
                     ..
                 }| [radius_x, radius_y],
            )
            .collect();
        assert_eq!(radii, Vec::from([[x, y]]), "{id}: radius");
        assert_eq!(
            boxes.first().map(|hitbox| hitbox.centre),
            Some(PLACE),
            "{id}: centre"
        );
    }
    if let Some(draws) = &vector.draws {
        assert_eq!(
            draws.iter().position(|&count| count != 0),
            None,
            "{id}: the Shutter takes no random number, so its takes draw none"
        );
    }
}

#[test]
fn every_shutter_vector_matches_the_model() {
    let text = vector_file::read("actor-shutter").expect("actor-shutter vectors are readable");
    let suite: Suite = toml::from_str(&text).expect("actor-shutter vectors parse");
    assert_ne!(suite.vector.len(), 0, "suite.vector must not be empty");
    for vector in &suite.vector {
        check(vector);
    }
}

#[test]
fn an_unknown_key_is_refused() {
    assert_ne!(
        toml::from_str::<Suite>("vector = []\nunknown = true").err(),
        None,
        "unexpected suite key accepted"
    );
}

const fn black_set(_: ColourSet) -> SeenColours {
    SeenColours::BLACK
}

fn colour_sets() -> PopulationColourSets {
    PopulationColourSets {
        doors: EnumMap::from_fn(black_set),
        ridley_room: RidleyRoomColours {
            baby: SeenColours::BLACK,
            his_door: SeenColours::BLACK,
        },
        owners: PaletteOwners {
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
        random: RandomNumber(0x1234),
    }
}

#[test]
fn a_shutter_leaves_the_ceres_entries_their_order_and_capacity() {
    let door = ActorFamily::Door(Side::Left);
    let vent = ActorFamily::Vent(VentMount::Facing(VentFacing::Down));
    let families: Vec<ActorFamily> = (0..STATION_SLOTS)
        .map(|index| if index == 1 { vent } else { door })
        .collect();
    let without = mixed(&families);
    let with_shutter: Vec<ActorFamily> = (0..=STATION_SLOTS)
        .map(|index| match index {
            1 => SHUTTER,
            2 => vent,
            _ => door,
        })
        .collect();
    let with = mixed(&with_shutter);
    let sets = colour_sets();
    let answer_without = answer_population(&without, CALM, &sets, &door_fixture::reference())
        .expect("the Ceres entries are admitted");
    let answer_with = answer_population(&with, CALM, &sets, &door_fixture::reference())
        .expect("the mixed population is admitted");
    let ceres_without = &answer_without.placement;
    let ceres_with = &answer_with.placement;
    assert_eq!(ceres_with.ridley, ceres_without.ridley);
    assert_eq!(ceres_with.shaft_placement, ceres_without.shaft_placement);
    assert_eq!(ceres_with.station, ceres_without.station);
    assert_eq!(answer_with.reply, answer_without.reply);
    assert_eq!(ceres_with.actors.occupied().len(), STATION_SLOTS);
    assert_eq!(ceres_with.actors, ceres_without.actors);
    assert_eq!(
        seen(&ceres_with.supplementary),
        Seen::Shutter(ShutterState::Closed)
    );
    assert_eq!(
        seen(&ceres_without.supplementary),
        Seen::Unplaced(Unplaced::Empty)
    );
}

#[test]
fn admission_returns_both_rosters_or_refuses_the_population() {
    let door = ActorFamily::Door(Side::Left);
    let sets = colour_sets();
    let PopulationAnswer {
        placement: live, ..
    } = answer_population(
        &mixed(&[door, SHUTTER]),
        CALM,
        &sets,
        &door_fixture::reference(),
    )
    .expect("both families admit their entries");
    assert_eq!(live.actors.occupied().len(), 1);
    assert_eq!(
        seen(&live.supplementary),
        Seen::Shutter(ShutterState::Closed)
    );

    let refused = answer_population(
        &mixed(&[door, SHUTTER, SHUTTER]),
        CALM,
        &sets,
        &door_fixture::reference(),
    );
    assert_eq!(refused, None, "refused must be None");

    let PopulationAnswer {
        placement: cleared, ..
    } = answer_population(&mixed(&[]), CALM, &sets, &door_fixture::reference())
        .expect("the empty population is admitted");
    assert_eq!(cleared.actors, StationActors::empty());
    assert_eq!(cleared.supplementary, SupplementaryActors::empty());
}

#[test]
fn an_unknown_entry_stays_inert_beside_the_supplementary_roster() {
    let door = ActorFamily::Door(Side::Left);
    let other = ActorFamily::Other {
        species: Species(0x0007),
        parameters: [0, 0],
    };
    let without = mixed(&[door, SHUTTER]);
    let with = mixed(&[other, door, other, SHUTTER, other]);
    let sets = colour_sets();
    let baseline = answer_population(&without, CALM, &sets, &door_fixture::reference())
        .expect("both families are admitted");
    assert_eq!(
        answer_population(&with, CALM, &sets, &door_fixture::reference()),
        Some(baseline)
    );
    let PopulationAnswer {
        placement: others, ..
    } = answer_population(
        &mixed(&[other, other]),
        CALM,
        &sets,
        &door_fixture::reference(),
    )
    .expect("no entry is refused");
    assert_eq!(others.actors, StationActors::empty());
    assert_eq!(others.supplementary, SupplementaryActors::empty());
}

#[test]
fn a_refused_turn_leaves_the_held_roster_untouched() {
    let held = admit_shutters(1).expect("one Shutter is admitted");
    let refused = held.turn(HerPresence::InTheRoom);
    assert_eq!(refused.deferred.len(), 1);
    drop(refused);
    assert_eq!(seen(&held), Seen::Shutter(ShutterState::Closed));
    let retried = held.turn(HerPresence::InTheRoom);
    assert_eq!(retried.deferred.len(), 1);
    assert_eq!(seen(&retried.candidate), Seen::Shutter(ShutterState::Open));
}

struct Cut {
    take: Take,
    expected: Observed,
}

const EMPTY_ROOM: Observed = Observed {
    state: Seen::Unplaced(Unplaced::Empty),
    blocking: ShutterBlocking::Clear,
    clicks: 0,
    proposed: 0,
};
const OPEN_ROOM: Observed = Observed {
    state: Seen::Shutter(ShutterState::Open),
    blocking: ShutterBlocking::Clear,
    clicks: 0,
    proposed: 0,
};

const ROSTER_CUTS: [Cut; 7] = [
    Cut {
        take: Take::RefuseWouldOpen,
        expected: Observed {
            state: Seen::Shutter(ShutterState::Closed),
            blocking: ShutterBlocking::Blocks,
            clicks: 0,
            proposed: 1,
        },
    },
    Cut {
        take: Take::ReplaceEmpty,
        expected: EMPTY_ROOM,
    },
    Cut {
        take: Take::RestoreBeforeTurn,
        expected: Observed {
            state: Seen::Shutter(ShutterState::Closed),
            blocking: ShutterBlocking::Blocks,
            clicks: 0,
            proposed: 0,
        },
    },
    Cut {
        take: Take::Turn,
        expected: Observed {
            state: Seen::Shutter(ShutterState::Open),
            blocking: ShutterBlocking::Blocks,
            clicks: 1,
            proposed: 1,
        },
    },
    Cut {
        take: Take::ReplaceEmpty,
        expected: EMPTY_ROOM,
    },
    Cut {
        take: Take::RestoreAfterTurn,
        expected: OPEN_ROOM,
    },
    Cut {
        take: Take::Turn,
        expected: OPEN_ROOM,
    },
];

#[test]
fn restores_the_saved_roster_before_and_after_a_shutter_turn() {
    let bank = EffectBank::new(&[DOOR_ROW, SHUTTER_ROW]).unwrap();
    let mut room = Room::fixture(&bank);
    for Cut { take, expected } in ROSTER_CUTS {
        assert_eq!(room.take(take), expected, "after {take:?}");
    }
}

#[test]
fn a_passage_turn_contributes_no_box_and_no_sound() {
    let held = admit_shutters(1).expect("one Shutter is admitted");
    let passage = held.turn(HerPresence::InPassage);
    assert_eq!(passage.blocking, Vec::new());
    assert_eq!(passage.deferred, Vec::new());
    assert_eq!(passage.candidate, held);
}

fn checkpoint_text(actors: &SupplementaryActors) -> String {
    toml::to_string(&Checkpoint {
        actors: actors.clone(),
    })
    .expect("a supplementary checkpoint saves")
}

#[test]
fn an_empty_roster_saves_and_loads_as_empty() {
    let empty = SupplementaryActors::empty();
    let saved = checkpoint_text(&empty);
    assert_eq!(saved, "[actors]\nshutters = []\n");
    let loaded = toml::from_str::<Checkpoint>(&saved)
        .expect("an empty checkpoint loads")
        .actors;
    assert_eq!(loaded, empty);
    assert_eq!(seen(&loaded), Seen::Unplaced(Unplaced::Empty));
    assert_eq!(loaded.blocking(), Vec::new());
    let replaced = admit_shutters(0).expect("an empty room is admitted");
    assert_eq!(roundtrip_actors(&replaced), empty);
}

#[test]
fn an_occupied_roster_saves_and_loads_with_its_state() {
    let closed = admit_shutters(1).expect("one Shutter is admitted");
    let open = closed.turn(HerPresence::InTheRoom).candidate;
    for (held, state) in [(&closed, ShutterState::Closed), (&open, ShutterState::Open)] {
        let loaded = toml::from_str::<Checkpoint>(&checkpoint_text(held))
            .expect("an occupied checkpoint loads")
            .actors;
        assert_eq!(&loaded, held);
        assert_eq!(seen(&loaded), Seen::Shutter(state));
        assert_eq!(loaded.blocking(), held.blocking());
        assert_eq!(
            loaded.turn(HerPresence::InTheRoom),
            held.turn(HerPresence::InTheRoom)
        );
    }
}

#[test]
fn a_checkpoint_holding_more_shutters_than_the_slot_is_refused() {
    let one = checkpoint_text(&admit_shutters(1).expect("one Shutter"));
    let (_, shutter) = one
        .split_once("[[actors.shutters]]")
        .expect("the occupant saves as a table");
    let two = format!("{one}\n[[actors.shutters]]{shutter}");
    assert_ne!(toml::from_str::<Checkpoint>(&two).err(), None, "{two}");
}
