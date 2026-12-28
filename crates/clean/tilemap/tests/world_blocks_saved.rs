#![cfg(test)]

use std::collections::BTreeMap;
use std::fmt::Debug;

use enum_map::enum_map;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOccasion, EffectOffer};
use tilemap::{
    Answer, Becomes, Blocks, Direction, DoorExit, DoorExits, DoorLeads, DoorRefusal, DuplicateDoor,
    Family, Frame, Meeting, OtherParts, OwnStep, PLACE_COUNT, PackedSlope, PatternCell,
    PatternLine, Place, PlaceNumber, Placement, Places, Reaction, Refused, Report, Request,
    RoomCells, RoomContent, Rules, Run, Running, SCREEN_COUNT, ScreenChange, Screens, ScreensSize,
    Script, ScrollReaction, State, SurfaceDepth, Touched, View,
};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, ReactingBody, ReactingKind,
    ReactingMark, ReactionName, ReactsTo, RoomCell, RoomMarkFlag, SlopeMark, StandInWay,
    TerrainGeometry,
};
use types::{Cell, ScreenKind};
use types::{DoorwayId, Heading, Look, Pair, Picture, Set, Way};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved<T> {
    value: T,
}

fn round_trip<T: Serialize + DeserializeOwned + Debug + PartialEq>(value: T) -> T {
    let text = toml::to_string(&Saved { value }).expect("the value saves");
    toml::from_str::<Saved<T>>(&text)
        .expect("a saved value loads")
        .value
}

#[test]
fn room_marks_save_named_choices() {
    use types::Quarter::{Open, Solid};

    for (flag, name) in [(RoomMarkFlag::Clear, "Clear"), (RoomMarkFlag::Set, "Set")] {
        let door: DoorMark = toml::from_str(&format!("door = 128\nflag = \"{name}\""))
            .expect("the saved door loads");
        assert_eq!(
            door,
            DoorMark {
                door: DoorPlace(128),
                flag
            }
        );
        assert_eq!(round_trip(door), door);

        let quarters = [[Open, Solid], [Solid, Open]];
        let slope: SlopeMark = toml::from_str(&format!(
            "geometry.Quarters = [[\"Open\", \"Solid\"], [\"Solid\", \"Open\"]]\nflag = \"{name}\""
        ))
        .expect("the saved slope loads");
        assert_eq!(
            slope,
            SlopeMark {
                geometry: TerrainGeometry::Quarters(quarters),
                flag
            }
        );
        assert_eq!(round_trip(slope), slope);
    }
}

#[test]
fn packed_slopes_save_named_flags() {
    for (flag, name) in [(RoomMarkFlag::Clear, "Clear"), (RoomMarkFlag::Set, "Set")] {
        let saved = format!("shape = 4\nflip = \"None\"\nflag = \"{name}\"\n[at]\nx = 1\ny = 2");
        let slope: PackedSlope = toml::from_str(&saved).unwrap();
        assert_eq!(slope.flag, flag);
        let written = toml::to_string(&slope).unwrap();
        let expected = format!("flag = \"{name}\"");
        assert_eq!(
            written.lines().find(|&line| line == expected),
            Some(expected.as_str())
        );
    }
}

#[test]
fn saved_terrain_rejects_boolean_quarters_and_flags() {
    for boolean in ["false", "true"] {
        assert_eq!(
            toml::from_str::<DoorMark>(&format!("door = 128\nflag = {boolean}"))
                .ok()
                .map(|door| door.flag),
            None
        );
        assert_eq!(toml::from_str::<SlopeMark>(&format!(
                "geometry.Quarters = [[{boolean}, \"Solid\"], [\"Solid\", \"Open\"]]\nflag = \"Clear\""
            )).ok().map(|slope| slope.geometry), None);
        assert_eq!(toml::from_str::<SlopeMark>(&format!(
                "geometry.Quarters = [[\"Open\", \"Solid\"], [\"Solid\", \"Open\"]]\nflag = {boolean}"
            )).ok().map(|slope| slope.flag), None);
        assert_eq!(
            toml::from_str::<PackedSlope>(&format!(
                "shape = 4\nflip = \"None\"\nflag = {boolean}\n[at]\nx = 1\ny = 2"
            ))
            .ok()
            .map(|slope| slope.flag),
            None
        );
    }
}

fn loads<T: DeserializeOwned>(text: &str) -> Result<T, toml::de::Error> {
    toml::from_str::<Saved<T>>(text).map(|saved| saved.value)
}

fn solid(picture: u16) -> RoomCell {
    RoomCell {
        kind: CellKind::Solid,
        mark: Mark::Number(0),
        look: Look::unflipped(Picture::new(picture).expect("a picture of the tileset")),
    }
}

fn room_cells() -> RoomCells {
    let bomb_block = RoomCell {
        kind: CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        }),
        mark: Mark::Reacting(ReactingMark {
            number: 3,
            means: MarkMeaning::Reaction(ReactionName("bomb".into())),
            inside: Inside::HoldsNoPlace,
        }),
        look: Look::unflipped(Picture::new(0x0A2).expect("a picture of the tileset")),
    };
    let door = RoomCell {
        kind: CellKind::Door,
        mark: Mark::Door(DoorMark {
            door: DoorPlace(128),
            flag: RoomMarkFlag::Set,
        }),
        look: Look::default(),
    };
    let stand_in = RoomCell {
        kind: CellKind::StandIn(StandInWay::Down),
        mark: Mark::Reach(-1),
        look: Look::default(),
    };
    RoomCells::new(2, Vec::from([solid(0x312), bomb_block, door, stand_in]))
        .expect("two whole rows")
}

fn three_cell_show(hold: Frames) -> Step<Blocks> {
    Step::Show {
        shows: Vec::from([PatternLine {
            offset: Pair { x: -1, y: 0 },
            direction: Direction::Across,
            cells: Vec::from([
                PatternCell {
                    becomes: Becomes::Air,
                    look: Look::default(),
                },
                PatternCell {
                    becomes: Becomes::Block(ReactsTo::Shots),
                    look: Look::default(),
                },
                PatternCell {
                    becomes: Becomes::StandIn(StandInWay::Across),
                    look: Look::default(),
                },
            ]),
        }]),
        hold,
    }
}

fn reaction() -> Reaction {
    let frames = |count| Frames::new(count).expect("frames the spec allows");
    let show = three_cell_show(frames(u16::MAX));
    let sound = Step::Signal(EffectOffer::new(
        CueId::BlockCrumbles,
        EffectOccasion::BombBlock,
    ));
    Reaction {
        family: Family::Bomb,
        whole_look: Picture::new(0x052),
        first_wait: frames(4),
        scripts: enum_map! {
            tilemap::Script::Broken => Program(vec![
                sound.clone(),
                show.clone(),
                Step::Family(OwnStep::Regrow),
                Step::End,
            ]),
            tilemap::Script::Revealed => Program(vec![show.clone(), Step::End]),
            tilemap::Script::Touched => Program(Vec::new()),
        },
    }
}

fn room_content() -> RoomContent {
    RoomContent {
        reactions: BTreeMap::from([(ReactionName("bomb".into()), reaction())]),
        doors: DoorExits::new([DoorExit {
            key: DoorPlace(128),
            exit: DoorLeads::ToAnotherRoom(DoorwayId(3)),
        }])
        .unwrap(),
    }
}

#[test]
fn room_cells_round_trip() {
    let cells = room_cells();
    assert_eq!(round_trip(cells.clone()), cells);
}

#[test]
fn room_content_round_trips() {
    let content = room_content();
    let restored = round_trip(content.clone());
    assert_eq!(restored, content);
    assert_eq!(
        restored.door(DoorPlace(128)),
        Some(DoorLeads::ToAnotherRoom(DoorwayId(3)))
    );
}

#[test]
fn door_declarations_keep_their_order_and_refuse_duplicate_keys() {
    let first = DoorExit {
        key: DoorPlace(128),
        exit: DoorLeads::Nowhere,
    };
    let second = DoorExit {
        key: DoorPlace(1),
        exit: DoorLeads::ToAnotherRoom(DoorwayId(3)),
    };
    let rows = [first.clone(), second.clone()];
    let exits = DoorExits::new(rows.clone()).unwrap();
    assert_eq!(
        exits.iter().collect::<Vec<_>>(),
        rows.iter().collect::<Vec<_>>()
    );
    assert_eq!(saved(exits), saved(rows));
    for repeated in [
        first.clone(),
        DoorExit {
            key: first.key,
            ..second
        },
    ] {
        let duplicate = [first.clone(), repeated];
        assert_eq!(
            loads::<DoorExits>(&saved(&duplicate))
                .ok()
                .map(|loaded_exits| loaded_exits.iter().count()),
            None
        );
        assert_eq!(DoorExits::new(duplicate), Err(DuplicateDoor(first.key)));
    }
}

#[test]
fn a_late_placement_refusal_leaves_the_entire_batch_unchanged() {
    let original = room_cells();
    let mut cells = original.clone();
    let inside = Cell { x: 0, y: 0 };
    let outside = Cell { x: 2, y: 0 };
    let place = DoorPlace(128);
    assert_eq!(
        cells.place_doors([(place, inside), (place, outside)]),
        Err(DoorRefusal::Outside(outside))
    );
    assert_eq!(cells, original);

    let mut state = State {
        cells: original,
        places: Places::default(),
        screens: Screens {
            size: ScreensSize::new(1, 1).unwrap(),
            kinds: [ScreenKind::Open; SCREEN_COUNT],
        },
    };
    let unchanged = state.clone();
    let placements = [inside, outside].map(|cell| Placement::Scroll {
        cell,
        changes: Vec::new(),
    });
    assert_eq!(
        state.start_placements(&placements),
        Err(Refused::OutsideTheRoom(outside))
    );
    assert_eq!(state, unchanged);
}

fn saved_room(width: u8, count: usize) -> String {
    let cell =
        r#"{ kind = "Solid", mark = { Number = 0 }, look = { picture = 0, flip = "None" } }"#;
    let cells = Vec::from_iter(std::iter::repeat_n(cell, count)).join(", ");
    format!("value = {{ width = {width}, cells = [{cells}] }}")
}

#[test]
fn room_cells_load_only_through_their_size_check() {
    let room = loads::<RoomCells>(&saved_room(2, 4)).unwrap();
    assert_eq!(room.width(), 2);
    assert_eq!(room.height(), 2);
    assert_eq!(room.cells().len(), 4);
    for cell in room.cells() {
        assert_eq!(cell.kind, CellKind::Solid);
        assert_eq!(cell.mark, Mark::Number(0));
        assert_eq!(cell.look, Look::unflipped(Picture::new(0).unwrap()));
    }
    assert_eq!(
        loads::<RoomCells>(&saved_room(2, 3))
            .ok()
            .map(|loaded_room| loaded_room.cells().len()),
        None,
        "no whole rows"
    );
    assert_eq!(
        loads::<RoomCells>(&saved_room(0, 0))
            .ok()
            .map(|loaded_room| loaded_room.width()),
        None,
        "no cells across"
    );
    assert_eq!(
        loads::<RoomCells>(&saved_room(1, 0))
            .ok()
            .map(|loaded_room| loaded_room.cells().len()),
        None,
        "no cells"
    );
    assert_eq!(
        loads::<RoomCells>(&saved_room(255, 12_810))
            .ok()
            .map(|loaded_room| loaded_room.cells().len()),
        None,
        "past 12,800 cells"
    );
}

#[test]
fn a_surface_depth_loads_only_through_its_check() {
    const SHALLOWEST: SurfaceDepth = SurfaceDepth::new(0).unwrap();
    const DEEPEST: SurfaceDepth = SurfaceDepth::new(31).unwrap();
    for (depth, text) in [(SHALLOWEST, "value = 0"), (DEEPEST, "value = 31")] {
        assert_eq!(saved(depth).trim(), text);
        assert_eq!(round_trip(depth), depth);
    }
    assert_eq!(SurfaceDepth::new(32), None);
    assert_eq!(loads::<SurfaceDepth>("value = 32").ok(), None);
}

fn saved<T: Serialize>(value: T) -> String {
    toml::to_string(&Saved { value }).expect("the value saves")
}

#[test]
fn a_wide_door_key_saves_as_its_number() {
    let place = DoorPlace(128);
    assert_eq!(saved(place).trim(), "value = 128");
    assert_eq!(round_trip(place), place);
}

#[test]
fn a_hold_loads_only_as_1_to_65535_frames() {
    let most = Frames::new(u16::MAX).expect("the longest hold");
    assert_eq!(round_trip(most), most);
    assert_eq!(round_trip(Frames::ONE), Frames::ONE);
    assert_eq!(
        loads::<Frames>("value = 32768")
            .map(Frames::get)
            .expect("past the content's bound"),
        32_768
    );
    assert_eq!(loads::<Frames>("value = 0").ok(), None);
    assert_eq!(loads::<Frames>("value = 65536").ok(), None);
}

#[test]
fn a_repeat_count_loads_only_as_1_to_65535_times() {
    let most = Times::new(u16::MAX).expect("the most times");
    assert_eq!(round_trip(most), most);
    assert_eq!(loads::<Times>("value = 0").ok(), None);
    assert_eq!(loads::<Times>("value = 65536").ok(), None);
}

struct PlaceSeed {
    number: PlaceNumber,
    occupant: Place,
}

impl PlaceSeed {
    const fn new(number: PlaceNumber, occupant: Place) -> Self {
        Self { number, occupant }
    }

    fn install(self, Places(pool): &mut Places) {
        let slot = pool
            .get_mut(self.number.get())
            .expect("a place inside the pool");
        *slot = self.occupant;
    }
}

fn places() -> Places {
    let running = Place::Running(Running {
        reaction: ReactionName("bomb".into()),
        script: Script::Broken,
        grows_back_as: Some(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        }),
        cell: Cell { x: 0, y: 0 },
        cursor: Cursor {
            at: At::On(StepIndex(1)),
            hold: Frames::new(4).expect("frames the spec allows"),
            counter: Times::new(2),
        },
    });
    let scroll = Place::Scroll(ScrollReaction {
        cell: Cell { x: 1, y: 1 },
        changes: Vec::from([ScreenChange {
            screen: Pair { x: 1, y: 0 },
            becomes: ScreenKind::Open,
        }]),
        touched: Touched::Yes,
    });
    let mut places = Places::default();
    for seed in [
        PlaceSeed::new(PlaceNumber::new(39).unwrap(), running),
        PlaceSeed::new(PlaceNumber::new(38).unwrap(), scroll),
        PlaceSeed::new(PlaceNumber::new(37).unwrap(), Place::OtherPart),
        PlaceSeed::new(PlaceNumber::new(36).unwrap(), Place::HeldUntilRun),
    ] {
        seed.install(&mut places);
    }
    places
}

fn screens() -> Screens {
    Screens {
        size: ScreensSize::new(2, 1).expect("a room of two screens"),
        kinds: core::array::from_fn(|index| match index {
            1 => ScreenKind::Open,
            2 => ScreenKind::Short,
            _ => ScreenKind::Closed,
        }),
    }
}

#[test]
fn a_state_round_trips() {
    let state = State {
        cells: room_cells(),
        places: places(),
        screens: screens(),
    };
    assert_eq!(round_trip(state.clone()), state);
}

#[test]
fn a_full_pool_reuses_the_ended_scripts_place_on_the_next_frame_after_restore() {
    let target = Cell { x: 1, y: 0 };
    let name = ReactionName("crumble".into());
    let whole_picture = Picture::new(0x052).expect("the whole picture");
    let crumble = Reaction {
        family: Family::Crumble,
        whole_look: Some(whole_picture),
        first_wait: Frames::new(2).expect("two frames before the script runs"),
        scripts: enum_map! {
            Script::Broken => Program(vec![Step::End]),
            Script::Revealed | Script::Touched => Program(Vec::new()),
        },
    };
    let content = RoomContent {
        reactions: BTreeMap::from([(name.clone(), crumble)]),
        doors: DoorExits::empty(),
    };
    let ending = Running {
        reaction: name.clone(),
        script: Script::Broken,
        grows_back_as: None,
        cell: Cell { x: 0, y: 0 },
        cursor: Cursor {
            at: At::Before(StepIndex(0)),
            hold: Frames::ONE,
            counter: None,
        },
    };
    let block = RoomCell {
        kind: CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Touches,
            body: ReactingBody::Block,
        }),
        mark: Mark::Reacting(ReactingMark {
            number: 3,
            means: MarkMeaning::Reaction(name),
            inside: Inside::HoldsNoPlace,
        }),
        look: Look::default(),
    };
    let base = solid(0x052);
    let ended_cell = RoomCell {
        mark: block.mark.clone(),
        ..base
    };
    let mut live = State {
        cells: RoomCells::new(2, Vec::from([ended_cell, block])).expect("a whole row"),
        places: Places(core::array::from_fn(|_| Place::OtherPart)),
        screens: screens(),
    };
    let freed = PlaceNumber::new(17).expect("a place inside the pool");
    PlaceSeed::new(freed, Place::Running(ending.clone())).install(&mut live.places);
    let mut restored = round_trip(live.clone());
    assert_eq!(restored, live);

    let frame = Frame {
        requests: &[Request::Meets {
            cell: target,
            meeting: Meeting::Touch(Way::Move(Heading::Down)),
        }],
        moving: Set::default(),
        run: Run::Runs,
        view: View(Pair { x: 0, y: 0 }),
        others: &OtherParts {
            transfers_before: 0,
            draws: Vec::new(),
        },
    };
    let rules = Rules::default();
    let step = |state: &mut State| state.step(&rules, &content, frame).expect("a valid frame");

    let mut expected = live.clone();
    PlaceSeed::new(freed, Place::Free).install(&mut expected.places);
    let refused_start = step(&mut live);
    assert_eq!(
        refused_start,
        Report {
            answers: vec![Answer::Air],
            ..Report::default()
        }
    );
    assert_eq!(step(&mut restored), refused_start);
    assert_eq!(live, expected);
    assert_eq!(restored, expected);

    let cell = expected.cells.get_mut(target).expect("the requested block");
    cell.kind = CellKind::Solid;
    cell.look = Look::unflipped(whole_picture);
    let started = Running {
        cell: target,
        ..ending
    };
    PlaceSeed::new(freed, Place::Running(started)).install(&mut expected.places);
    let accepted_start = step(&mut live);
    assert_eq!(
        accepted_start,
        Report {
            answers: vec![Answer::Solid],
            ..Report::default()
        }
    );
    assert_eq!(step(&mut restored), accepted_start);
    assert_eq!(live, expected);
    assert_eq!(restored, expected);
}

#[test]
fn a_room_size_in_screens_loads_only_through_its_check() {
    let largest = ScreensSize::new(5, 10).expect("50 screens");
    assert_eq!(round_trip(largest), largest);
    let size = loads::<ScreensSize>("value = { across = 50, down = 1 }").unwrap();
    assert_eq!(size.across(), 50);
    assert_eq!(size.down(), 1);
    assert_eq!(
        loads::<ScreensSize>("value = { across = 0, down = 1 }").ok(),
        None
    );
    assert_eq!(
        loads::<ScreensSize>("value = { across = 1, down = 0 }").ok(),
        None
    );
    assert_eq!(
        loads::<ScreensSize>("value = { across = 17, down = 3 }").ok(),
        None
    );
}

#[test]
fn a_place_number_constructs_and_loads_at_both_ends() {
    const FIRST: PlaceNumber = PlaceNumber::new(0).expect("the first place");
    const LAST: PlaceNumber = PlaceNumber::new(PLACE_COUNT - 1).expect("the last place");
    const LAST_INDEX: usize = LAST.get();
    assert_eq!(FIRST.get(), 0);
    assert_eq!(LAST_INDEX, PLACE_COUNT - 1);
    for (place, text) in [(FIRST, "value = 0"), (LAST, "value = 39")] {
        assert_eq!(saved(place).trim(), text);
        assert_eq!(round_trip(place), place);
    }
}

#[test]
fn a_place_number_refuses_numbers_past_the_pool_without_wrapping() {
    const PAST_LAST: Option<PlaceNumber> = PlaceNumber::new(PLACE_COUNT);
    assert_eq!(PAST_LAST, None);
    assert_eq!(PlaceNumber::new(256), None);
    assert_eq!(PlaceNumber::new(295), None);
    assert_eq!(loads::<PlaceNumber>("value = 40").ok(), None);
    assert_eq!(loads::<PlaceNumber>("value = 256").ok(), None);
    assert_eq!(loads::<PlaceNumber>("value = 295").ok(), None);
}

fn saved_places(count: usize) -> String {
    format!("value = [{}]", vec![r#""Free""#; count].join(", "))
}

#[test]
fn the_places_load_only_as_40() {
    let places = loads::<Places>(&saved_places(PLACE_COUNT))
        .map_err(|_| "valid place table refused")
        .unwrap();
    for place in &places {
        assert_eq!(place, &Place::Free, "expected a free place");
    }
    assert_eq!(loads::<Places>(&saved_places(PLACE_COUNT - 1)).ok(), None);
    assert_eq!(loads::<Places>(&saved_places(PLACE_COUNT + 1)).ok(), None);
}

fn saved_screens(count: usize) -> String {
    let kinds = Vec::from_iter(std::iter::repeat_n(r#""Closed""#, count)).join(", ");
    format!("value = {{ size = {{ across = 1, down = 1 }}, kinds = [{kinds}] }}")
}

#[test]
fn the_screens_load_only_as_50() {
    let screens = loads::<Screens>(&saved_screens(SCREEN_COUNT))
        .map_err(|_| "valid screen table refused")
        .unwrap();
    assert_eq!(screens.size.across(), 1);
    assert_eq!(screens.size.down(), 1);
    for kind in screens.kinds {
        assert_eq!(kind, ScreenKind::Closed);
    }
    assert_eq!(
        loads::<Screens>(&saved_screens(SCREEN_COUNT - 1)).ok(),
        None
    );
    assert_eq!(
        loads::<Screens>(&saved_screens(SCREEN_COUNT + 1)).ok(),
        None
    );
    let no_room = saved_screens(SCREEN_COUNT).replace("across = 1", "across = 0");
    assert_eq!(
        loads::<Screens>(&no_room)
            .ok()
            .map(|loaded_screens| loaded_screens.size),
        None,
        "a room of no screens"
    );
}

#[test]
fn block_programs_keep_the_authored_cue_and_occasion_in_place_order() {
    enum ProgramOffers {
        One([EffectOffer; 1]),
        Two([EffectOffer; 2]),
    }

    struct ProgramRow {
        number: PlaceNumber,
        family: Family,
        offers: ProgramOffers,
    }

    let crumble = EffectOffer::usual(CueId::BlockCrumbles);
    let speed = EffectOffer::usual(CueId::BlockBreaksOnContact);
    let super_missile = EffectOffer::new(CueId::BlockCrumbles, EffectOccasion::SuperMissileBlock);
    let bomb_contact = EffectOffer::new(CueId::BlockBreaksOnContact, EffectOccasion::BombBlock);
    let bomb_break = EffectOffer::new(CueId::BlockCrumbles, EffectOccasion::BombBlock);
    let rows = [
        ProgramRow {
            number: PlaceNumber::new(0).unwrap(),
            family: Family::Crumble,
            offers: ProgramOffers::One([crumble]),
        },
        ProgramRow {
            number: PlaceNumber::new(1).unwrap(),
            family: Family::Speed,
            offers: ProgramOffers::One([speed]),
        },
        ProgramRow {
            number: PlaceNumber::new(2).unwrap(),
            family: Family::SuperMissile,
            offers: ProgramOffers::One([super_missile]),
        },
        ProgramRow {
            number: PlaceNumber::new(3).unwrap(),
            family: Family::Bomb,
            offers: ProgramOffers::Two([bomb_contact, bomb_break]),
        },
    ];
    let mut state = State {
        cells: room_cells(),
        places: Places::default(),
        screens: screens(),
    };
    let mut reactions = BTreeMap::new();
    for ProgramRow {
        number,
        family,
        offers,
    } in rows
    {
        let place = number.get();
        let name = ReactionName(format!("place-{place}"));
        let signals = match &offers {
            ProgramOffers::One(one) => one.as_slice(),
            ProgramOffers::Two(two) => two.as_slice(),
        };
        let _ = reactions.insert(
            name.clone(),
            Reaction {
                family,
                whole_look: None,
                first_wait: Frames::ONE,
                scripts: enum_map! {
                    Script::Broken => Program(signals.iter().copied().map(Step::Signal).collect()),
                    Script::Revealed | Script::Touched => Program(Vec::new()),
                },
            },
        );
        let running = Running {
            reaction: name,
            script: Script::Broken,
            grows_back_as: None,
            cell: Cell { x: 0, y: 0 },
            cursor: Cursor {
                at: At::Before(StepIndex(0)),
                hold: Frames::ONE,
                counter: None,
            },
        };
        PlaceSeed::new(number, Place::Running(running)).install(&mut state.places);
    }
    let frame = Frame {
        requests: &[],
        moving: Set::default(),
        run: Run::Runs,
        view: View(Pair { x: 0, y: 0 }),
        others: &OtherParts {
            transfers_before: 0,
            draws: Vec::new(),
        },
    };
    let content = RoomContent {
        reactions,
        doors: DoorExits::empty(),
    };
    let report = state.step(&Rules::default(), &content, frame).unwrap();
    assert_eq!(
        report.sounds,
        [bomb_contact, bomb_break, super_missile, speed, crumble]
    );
}
