#![cfg(test)]

use core::num::Wrapping;

use actors::ceres::{
    CeresDoor, CeresEntry, CeresOwners, ColourSet, DoorEntry, DoorKind, FrameStart, HeadActor,
    HerPresence, OverlayTurn, OwnTurns, PlacedWalls, PopulationColourSets, RidleyRoomColours,
    RidleyTurn, RoomActor, RosterRefused, Rules, Stage, StationActor, StationActors,
    StationProgress, VentFacing, VentMount, VentOrdinal, VentTurn, WarningGlowUpdate,
    WarningHandoff, WarningTurn,
};
use actors::slots::Slot;
use actors::{
    ActorFamily, FamiliesAnswer, Population, PopulationEntry, PopulationScope, SupplementaryEntry,
    answer_population, take_population_turn,
};
use enum_map::enum_map;
use render::{ActorOwner, SeenColours};
use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use types::{Pair, Px, Side};

const STATION_SLOTS: usize = 32;
const PLACE: Pair<Px> = Pair {
    x: Wrapping(0x40),
    y: Wrapping(0x40),
};
const CALM: StationProgress = StationProgress {
    stage: Stage::Calm,
    ridley: actors::ceres::ceres_progress::RidleyOutcome::Undefeated,
};
const RIDLEY: StationActor = StationActor::Head(HeadActor::Ridley);
const OVERLAY: StationActor = StationActor::Head(HeadActor::Overlay);
const VENT: StationActor = StationActor::Room(RoomActor::Vent);

#[derive(Debug, Serialize, Deserialize)]
struct LegacyRoster {
    head: Option<HeadActor>,
    rest: Vec<RoomActor>,
}

const fn door(kind: DoorKind, side: Side, stage: Stage) -> CeresDoor {
    CeresDoor::place(kind, side, PLACE, stage).door
}

fn ordinary_door() -> StationActor {
    StationActor::Room(RoomActor::Door(door(
        DoorKind::Door,
        Side::Right,
        Stage::Calm,
    )))
}

fn walls() -> PlacedWalls {
    PlacedWalls {
        left: door(DoorKind::GetawayWall, Side::Left, Stage::Getaway),
        right: door(DoorKind::GetawayWall, Side::Right, Stage::Getaway),
    }
}

fn slot(ordinal: u8) -> Slot {
    StationActors::slot(ordinal).expect("a station slot")
}

fn roster(head: Option<StationActor>, doors: usize) -> Vec<StationActor> {
    head.into_iter()
        .chain(std::iter::repeat_with(ordinary_door).take(doors))
        .collect()
}

const fn start(warning: WarningHandoff) -> FrameStart {
    FrameStart {
        her: PLACE,
        presence: HerPresence::InPassage,
        progress: CALM,
        shake_frames_left: 0,
        random: 0,
        warning,
    }
}

#[derive(Default)]
struct Offers {
    walls: Option<PlacedWalls>,
    heads: Vec<HeadActor>,
    vents: Vec<(Slot, VentOrdinal)>,
}

impl OwnTurns for Offers {
    fn ridley(&mut self) -> RidleyTurn {
        self.heads.push(HeadActor::Ridley);
        RidleyTurn {
            shake: None,
            touch: None,
            stage: None,
            walls: self.walls.take(),
            colours: Vec::new(),
            flyby: None,
        }
    }

    fn warning(&mut self) -> WarningTurn {
        self.heads.push(HeadActor::Warning);
        WarningTurn {
            defeat: None,
            glow: WarningGlowUpdate::Keep,
        }
    }

    fn overlay(&mut self) -> OverlayTurn {
        self.heads.push(HeadActor::Overlay);
        OverlayTurn {
            figure: None,
            lights: None,
            burst: None,
            start_rotation: None,
        }
    }

    fn vent(&mut self, at: Slot, ordinal: VentOrdinal) -> VentTurn {
        self.vents.push((at, ordinal));
        VentTurn::Unmounted { touch: None }
    }
}

fn advance(actors: &mut StationActors, own: &mut Offers, warning: WarningHandoff) -> Vec<Slot> {
    let frame = actors.take_turns(&start(warning), own, (|number| number, &Rules::default()));
    frame.turns.iter().map(|turn| turn.at).collect()
}

fn ascending(count: usize) -> Vec<Slot> {
    (0..=u8::MAX).take(count).map(slot).collect()
}

fn listed(actors: &StationActors) -> Vec<(Slot, StationActor)> {
    actors.occupied().map(|(at, actor)| (at, *actor)).collect()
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

fn population(entries: impl IntoIterator<Item = CeresEntry>) -> Population {
    Population {
        entries: entries
            .into_iter()
            .map(|entry| PopulationEntry {
                family: ActorFamily::Ceres(entry),
                place: PLACE,
            })
            .collect(),
        random: RandomNumber(0),
    }
}

const DOOR_ENTRY: CeresEntry = CeresEntry::Door(DoorEntry::Door(Side::Left));
const OVERLAY_ENTRY: CeresEntry = CeresEntry::Door(DoorEntry::Overlay);
const VENT_ENTRY: CeresEntry = CeresEntry::Vent(VentMount::Facing(VentFacing::Down));

fn doors(count: usize) -> impl Iterator<Item = CeresEntry> {
    std::iter::repeat_n(DOOR_ENTRY, count)
}

#[test]
fn the_family_refuses_an_unadmitted_population_and_keeps_the_held_roster() {
    let refused: [(&str, Vec<CeresEntry>); 5] = [
        ("late head", vec![DOOR_ENTRY, OVERLAY_ENTRY]),
        ("late Ridley", vec![VENT_ENTRY, CeresEntry::Ridley]),
        ("duplicate head", vec![OVERLAY_ENTRY, OVERLAY_ENTRY]),
        (
            "Ridley and overlay",
            vec![CeresEntry::Ridley, OVERLAY_ENTRY],
        ),
        ("over capacity", doors(STATION_SLOTS + 1).collect()),
    ];
    let before = StationActors::new(vec![RIDLEY, ordinary_door(), VENT]).expect("admitted");
    for (name, entries) in refused {
        let mut held = before.clone();
        let placing = answer_population(&population(entries), CALM, &mut held, &colour_sets());
        assert_eq!(placing.answer, FamiliesAnswer::Unsupported, "{name}");
        assert!(placing.placed.is_empty(), "{name}");
        assert_eq!(placing.station, CALM, "{name}");
        assert_eq!(held, before, "{name}: the held roster stays");
    }
}

#[test]
fn the_family_admits_a_full_dense_population() {
    let admitted = [
        ("headless", doors(STATION_SLOTS).collect::<Vec<_>>()),
        (
            "headed",
            std::iter::once(OVERLAY_ENTRY)
                .chain(doors(STATION_SLOTS - 1))
                .collect(),
        ),
        ("empty", Vec::new()),
    ];
    for (name, entries) in admitted {
        let count = entries.len();
        let mut held = StationActors::new(vec![RIDLEY]).expect("admitted");
        let placing = answer_population(&population(entries), CALM, &mut held, &colour_sets());
        assert!(matches!(placing.answer, FamiliesAnswer::Reply(_)), "{name}");
        let slots: Vec<Slot> = held.occupied().map(|(at, _)| at).collect();
        assert_eq!(
            slots,
            ascending(count),
            "{name}: a dense prefix from slot 0"
        );
    }
}

#[test]
fn an_unadmitted_roster_is_refused_by_name() {
    let cases = [
        (vec![ordinary_door(), RIDLEY], RosterRefused::LateHead),
        (
            vec![RIDLEY, StationActor::Head(HeadActor::Warning)],
            RosterRefused::SecondHead,
        ),
        (roster(None, STATION_SLOTS + 1), RosterRefused::OverCapacity),
        (
            roster(Some(RIDLEY), STATION_SLOTS),
            RosterRefused::OverCapacity,
        ),
    ];
    for (proposed, refusal) in cases {
        assert_eq!(StationActors::new(proposed), Err(refusal));
    }
}

#[test]
fn the_walls_join_together_when_two_slots_are_free() {
    let occupants = STATION_SLOTS - 2;
    let mut actors = StationActors::new(roster(Some(RIDLEY), occupants - 1)).expect("admitted");
    let mut own = Offers {
        walls: Some(walls()),
        ..Offers::default()
    };
    let first = advance(&mut actors, &mut own, WarningHandoff::Waiting);
    assert_eq!(
        first,
        ascending(occupants),
        "the walls take no turn as they join"
    );
    let pair = walls();
    let tail: Vec<_> = listed(&actors).into_iter().skip(occupants).collect();
    assert_eq!(
        tail,
        [
            (slot(30), StationActor::Room(RoomActor::Door(pair.left))),
            (slot(31), StationActor::Room(RoomActor::Door(pair.right))),
        ]
    );
    let next = advance(&mut actors, &mut own, WarningHandoff::Waiting);
    assert_eq!(
        next,
        ascending(STATION_SLOTS),
        "their first turn is the next pass"
    );
}

#[test]
fn neither_wall_joins_when_one_slot_is_free() {
    let occupants = STATION_SLOTS - 1;
    let mut actors = StationActors::new(roster(Some(RIDLEY), occupants - 1)).expect("admitted");
    let before = actors.clone();
    let mut own = Offers {
        walls: Some(walls()),
        ..Offers::default()
    };
    let frame = actors.take_turns(
        &start(WarningHandoff::Waiting),
        &mut own,
        (|number| number, &Rules::default()),
    );
    assert_eq!(frame.turns.first().and_then(|turn| turn.placed), None);
    assert_eq!(frame.goal, None);
    assert_eq!(listed(&actors).len(), occupants);
    let kinds = |actors: &StationActors| -> Vec<bool> {
        actors
            .occupied()
            .map(|(_, actor)| matches!(actor, StationActor::Room(RoomActor::Door(_))))
            .collect()
    };
    assert_eq!(kinds(&actors), kinds(&before));
}

#[test]
fn wall_arrival_and_the_next_warning_turn_agree_through_restore() {
    for (count, admitted) in [(30, Some(walls())), (31, None), (32, None)] {
        let mut live = StationActors::new(roster(Some(RIDLEY), count - 1)).unwrap();
        let restore = |actors: &StationActors| {
            toml::from_str::<StationActors>(&toml::to_string(actors).unwrap()).unwrap()
        };
        let mut resumed = restore(&live);
        let join = |actors: &mut StationActors| {
            let mut own = Offers {
                walls: Some(walls()),
                ..Offers::default()
            };
            actors.take_turns(
                &start(WarningHandoff::Waiting),
                &mut own,
                (|number| number, &Rules::default()),
            )
        };
        let frame = join(&mut live);
        assert_eq!(join(&mut resumed), frame);
        assert_eq!(resumed, live);
        assert_eq!(frame.turns.len(), count);
        assert_eq!(frame.turns.first().and_then(|turn| turn.placed), admitted);
        assert_eq!(frame.goal.is_some(), admitted.is_some());
        let mut restored = restore(&live);
        let mut next = Offers::default();
        let expected = advance(&mut live, &mut next, WarningHandoff::Ready);
        assert_eq!(next.heads, [HeadActor::Warning]);
        assert_eq!(
            expected,
            ascending(if admitted.is_some() {
                STATION_SLOTS
            } else {
                count
            })
        );
        for actors in [&mut resumed, &mut restored] {
            let mut own = Offers::default();
            assert_eq!(advance(actors, &mut own, WarningHandoff::Ready), expected);
            assert_eq!(own.heads, next.heads);
            assert_eq!(*actors, live);
        }
    }
}

#[test]
fn a_mixed_population_combines_starting_boxes_only_on_an_ordinary_room_turn() {
    let mut entries = population([DOOR_ENTRY]);
    let shutter = Pair {
        x: Wrapping(0x80),
        ..PLACE
    };
    entries.entries.insert(
        0,
        PopulationEntry {
            family: ActorFamily::Supplementary(SupplementaryEntry::Shutter),
            place: shutter,
        },
    );
    let mut actors = StationActors::empty();
    let placed = answer_population(&entries, CALM, &mut actors, &colour_sets());
    let ordinary = FrameStart {
        presence: HerPresence::InTheRoom,
        ..start(WarningHandoff::Waiting)
    };
    let passage = start(WarningHandoff::Waiting);
    let run = |start, scope| {
        take_population_turn(
            (&mut actors.clone(), &placed.supplementary),
            (start, scope),
            &mut Offers::default(),
            (|number| number, &Rules::default()),
        )
    };

    let room = run(&ordinary, PopulationScope::Room);
    assert_eq!(room.station.turns.len(), 1);
    assert_eq!(room.station.blocking.len(), 1);
    assert_eq!(
        room.blocking
            .iter()
            .map(|box_| box_.centre)
            .collect::<Vec<_>>(),
        [PLACE, shutter]
    );
    assert_eq!(room.sounds.len(), 1);
    assert!(room.supplementary.unwrap().blocking().is_empty());
    assert_eq!(placed.supplementary.blocking().len(), 1);

    let during_passage = run(&passage, PopulationScope::Room);
    assert_eq!(during_passage.blocking, during_passage.station.blocking);
    assert!(during_passage.sounds.is_empty());
    assert_eq!(
        during_passage.supplementary.as_ref(),
        Some(&placed.supplementary)
    );

    let flyby = run(&ordinary, PopulationScope::RidleyFlyby);
    assert_eq!(flyby.station, room.station);
    assert_eq!(flyby.blocking, flyby.station.blocking);
    assert!(flyby.sounds.is_empty());
    assert_eq!(flyby.supplementary, None);
}

#[test]
fn a_vent_is_offered_its_slot_and_its_ordinal_among_the_vents() {
    let mut actors =
        StationActors::new(vec![OVERLAY, ordinary_door(), VENT, ordinary_door(), VENT])
            .expect("admitted");
    let mut own = Offers::default();
    let turns = advance(&mut actors, &mut own, WarningHandoff::Waiting);
    assert_eq!(turns, ascending(5));
    let ordinals: Vec<(u8, u8)> = own
        .vents
        .iter()
        .map(|(at, ordinal)| (at.ordinal(), ordinal.get()))
        .collect();
    assert_eq!(ordinals, [(2, 0), (4, 1)]);
}

#[test]
fn the_warning_takes_his_slot_and_its_turn_and_keeps_the_others() {
    let mut actors = StationActors::new(vec![RIDLEY, ordinary_door(), VENT]).expect("admitted");
    let before = listed(&actors);
    let mut own = Offers::default();
    let turns = advance(&mut actors, &mut own, WarningHandoff::Ready);
    assert_eq!(turns, ascending(3));
    assert_eq!(own.heads, [HeadActor::Warning]);
    assert_eq!(
        actors.get(Slot::FIRST),
        Some(&StationActor::Head(HeadActor::Warning))
    );
    assert_eq!(actors.get(slot(2)), before.get(2).map(|(_, actor)| actor));
    assert_eq!(actors.get(slot(3)), None);
}

fn legacy_cases() -> [(StationActors, LegacyRoster); 3] {
    let door = RoomActor::Door(door(DoorKind::Door, Side::Right, Stage::Calm));
    let headed = vec![RIDLEY, StationActor::Room(door), VENT];
    let headless = vec![StationActor::Room(door), VENT];
    [
        (
            StationActors::empty(),
            LegacyRoster {
                head: None,
                rest: Vec::new(),
            },
        ),
        (
            StationActors::new(headed).expect("admitted"),
            LegacyRoster {
                head: Some(HeadActor::Ridley),
                rest: vec![door, RoomActor::Vent],
            },
        ),
        (
            StationActors::new(headless).expect("admitted"),
            LegacyRoster {
                head: None,
                rest: vec![door, RoomActor::Vent],
            },
        ),
    ]
}

#[test]
fn the_roster_saves_in_the_legacy_head_and_rest_form() {
    for (actors, legacy) in legacy_cases() {
        let saved = toml::to_string(&actors).expect("saved");
        assert_eq!(
            saved,
            toml::to_string(&legacy).expect("legacy"),
            "{legacy:?}"
        );
        let restored: StationActors = toml::from_str(&saved).expect("restored");
        assert_eq!(restored, actors, "{legacy:?}");
    }
}

#[test]
fn a_restored_roster_continues_as_the_saved_one_would() {
    for (actors, legacy) in legacy_cases() {
        let mut restored: StationActors =
            toml::from_str(&toml::to_string(&legacy).expect("legacy")).expect("restored");
        let mut kept = actors;
        for warning in [WarningHandoff::Waiting, WarningHandoff::Ready] {
            let mut own_restored = Offers::default();
            let mut own_kept = Offers::default();
            let rules = Rules::default();
            let restored_frame = restored.take_turns(
                &start(warning),
                &mut own_restored,
                (|number| number, &rules),
            );
            let kept_frame =
                kept.take_turns(&start(warning), &mut own_kept, (|number| number, &rules));
            assert_eq!(restored_frame, kept_frame, "{legacy:?}");
            assert_eq!(restored, kept, "{legacy:?}");
            assert_eq!(own_restored.vents, own_kept.vents, "{legacy:?}");
        }
    }
}

#[test]
fn a_legacy_roster_the_slots_cannot_hold_is_refused() {
    let vents = |count: usize| vec![RoomActor::Vent; count];
    let refused = [
        LegacyRoster {
            head: Some(HeadActor::Overlay),
            rest: vents(STATION_SLOTS),
        },
        LegacyRoster {
            head: None,
            rest: vents(STATION_SLOTS + 1),
        },
    ];
    for legacy in refused {
        let saved = toml::to_string(&legacy).expect("legacy");
        assert!(
            toml::from_str::<StationActors>(&saved).is_err(),
            "{legacy:?}"
        );
    }
    let admitted = [
        LegacyRoster {
            head: Some(HeadActor::Overlay),
            rest: vents(STATION_SLOTS - 1),
        },
        LegacyRoster {
            head: None,
            rest: vents(STATION_SLOTS),
        },
    ];
    for legacy in admitted {
        let saved = toml::to_string(&legacy).expect("legacy");
        let restored: StationActors = toml::from_str(&saved).expect("restored");
        assert_eq!(restored.occupied().count(), STATION_SLOTS, "{legacy:?}");
    }
    for incompatible in [
        "head = \"Door\"\nrest = []\n",
        "rest = [\"Ridley\"]\n",
        "head = \"Ridley\"\n",
    ] {
        assert!(
            toml::from_str::<StationActors>(incompatible).is_err(),
            "{incompatible}"
        );
    }
}
