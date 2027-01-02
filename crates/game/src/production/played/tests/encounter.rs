use super::{
    Content, Production, Progress, RoomAdmission, RoomDisplay, RoomSnapshot, RoomVideo, Stage,
    actor_restore, clock, completing_passage, content, grounded, loader, passage, passing,
    quiet_snapshot, rules, seed_entry, set_station_head, sound_admission,
};
use crate::content::encounter::{Definition, Encounter};
use crate::production::AdmissionFault;
use crate::production::played::{station::ActorFault, warning};
use actors::bosses::ridley::outcome::CeresDefeat;
use actors::population::ActorRestoreRefusal;
use actors::population::encounter::{
    WarningCandidate, WarningCountdownInput, WarningMusic, WarningSuccessorFamily,
    WarningTimingChoice, WarningWait,
};
use actors::population::roster::HeadActor;
use actors::warning::text::{
    WarningEnglishCell, WarningEnglishProgram, WarningSubtitle, WarningTerminalRest,
};
use data::assets::art::{Cell, Tile, TileRef, TileSheet};
use data::assets::ridley_warning::{Art, ForegroundArt, ForegroundPatch, Line, Place, SheetPatch};
use data::assets::world::{Conditional, RoomSetup, World};
use rooms::loader::RoomVersion;
use session::progress::{Condition, Version};
use sound::{MusicBank, MusicBankRow, MusicTrack};
use std::array::repeat;
use types::options::Language;
use types::program::{Frames, Program, Step, clip};
use types::{DoorwayId, Pair};

fn sheet(ink: u8) -> SheetPatch {
    SheetPatch {
        first: TileRef(1),
        tiles: TileSheet(Vec::from([Tile(repeat(repeat(ink)))])),
    }
}

fn drawing(ink: u8) -> Art {
    let english = WarningEnglishProgram::new(
        Program(Vec::from([
            clip::show(WarningEnglishCell::Blank(Pair { x: 0, y: 0 }), Frames::ONE),
            Step::End,
        ])),
        WarningTerminalRest::new(0).unwrap(),
    )
    .unwrap();
    Art {
        sprites: repeat(sheet(ink)),
        foreground: repeat(ForegroundPatch {
            art: ForegroundArt::Lettering,
            patch: sheet(ink),
        }),
        heading: Line {
            first: Place { column: 2, row: 3 },
            cells: Vec::from([Cell::from_tilemap_word(1)]),
        },
        subtitle: WarningSubtitle::new(Frames::ONE, Vec::new()),
        english,
        glow: repeat([render::Colour::BLACK; 3]),
    }
}

fn art(ink: u8) -> warning::Content {
    warning::Content::new(drawing(ink), Language::English).unwrap()
}

fn encounter_content() -> Content {
    let original = content();
    let black = render::RowColours(repeat(render::Colour::BLACK));
    let render::TileColours(rows) = render::TileColours(repeat(black));
    let mut rooms = data::assets::Rooms {
        world: warning_world(&original.rooms.world),
        tilesets: super::fixture_tilesets(data::assets::tilesets::Tileset {
            palettes: rows.to_vec().into(),
            ..crate::content::fixtures::tileset()
        }),
        ..original.rooms
    };
    rooms
        .samus
        .beams
        .push(data::assets::samus::palettes::BeamPalette {
            beams: types::Set::default(),
            palette: black,
        });
    Content {
        loader: loader(&rooms),
        rooms,
        warning: Some(art(3)),
        ..original
    }
}

fn warning_world(world: &World) -> World {
    use data::assets::world;
    let room = world.rooms().next().unwrap().clone();
    let entrance = world.doorways().next().unwrap().clone();
    let other = world::DoorwayRow {
        key: DoorwayId(1),
        value: entrance.value,
    };
    let default = world::Version {
        population: Vec::from([
            seed_entry(actors::ActorFamily::Ridley),
            seed_entry(actors::ActorFamily::RidleyDoor),
        ]),
        setup: RoomSetup::CeresRidleyHaze,
        ..room.value.default
    };
    let conditional = Conditional {
        condition: Condition::EnteredBy(other.key),
        version: default.clone(),
    };
    let prepared = world::Room {
        conditional: Vec::from([conditional]),
        default,
        ..room.value
    };
    World::new(
        Vec::from([world::RoomRow {
            key: room.key,
            value: prepared,
        }]),
        Vec::from([entrance, other]),
    )
    .unwrap()
}

fn bank() -> MusicBank {
    MusicBank::from_arrays(
        [],
        [
            MusicBankRow::Shared(MusicTrack::ESCAPE),
            MusicBankRow::Shared(MusicTrack::STATION_THEME),
        ],
    )
    .unwrap()
}

fn alternate() -> WarningCandidate<'static> {
    WarningCandidate {
        successor: Some("ShortWarning"),
        replacement_timing: Some(WarningTimingChoice::NextEligibleTurn),
        music: Some(WarningMusic::StationTheme),
        countdown_seconds: Some(WarningCountdownInput::Whole(45)),
        progress_key: Some(CeresDefeat::MiniBoss.boss()),
        ..WarningCandidate::default()
    }
}

fn definition(art: &warning::Content) -> Definition<'_> {
    Definition {
        name: "ShortWarning",
        family: WarningSuccessorFamily::Warning,
        immediate_successor: None,
        art,
    }
}

fn destination() -> RoomVersion {
    RoomVersion {
        room: data::assets::world::rooms::CERES_ELEVATOR_ROOM,
        version: Version::Conditional(0),
    }
}

fn entry() -> RoomAdmission {
    RoomAdmission::new(encounter_content(), rules())
        .unwrap()
        .with_encounter(
            destination(),
            Encounter {
                candidate: alternate(),
                definition: Some(definition(&art(5))),
            },
            &bank(),
        )
        .unwrap()
}

fn load(entry: &RoomAdmission, through: DoorwayId, progress: &Progress) -> RoomSnapshot {
    let mut room = grounded();
    let mut video = RoomVideo::default();
    room.load_seeded(
        through,
        passage::Seeded {
            room_video: &mut video,
            clock: clock(),
            progress,
            content: entry.content(),
            rules: entry.rules(),
        },
    )
    .unwrap();
    quiet_snapshot(&super::with_floor(room), &video, progress)
}

fn ready(entry: &RoomAdmission, through: DoorwayId) -> RoomSnapshot {
    let mut snapshot = load(entry, through, &Progress::default());
    set_station_head(
        &mut snapshot.room.station.actors,
        &HeadActor::Ridley(actor_restore::returned()),
    );
    snapshot.room.station.enter_stage(Stage::Getaway);
    snapshot
}

fn restore(entry: &RoomAdmission, game: &Production) -> RoomSnapshot {
    let saved = game.save().unwrap();
    let snapshot = entry.restore(&saved).unwrap();
    assert_eq!(saved, entry.save(&snapshot).unwrap());
    assert_eq!(game.restore_from(&saved).unwrap(), *game);
    assert_eq!(entry.admit(snapshot.clone()).unwrap(), *game);
    snapshot
}

#[test]
fn room_selection_delays_replacement_by_one_eligible_turn() {
    let entry = entry();
    for (door, version, ink) in [
        (DoorwayId(0), Version::Default, 3),
        (DoorwayId(1), Version::Conditional(0), 5),
    ] {
        let snapshot = ready(&entry, door);
        assert_eq!(snapshot.room.passage.room.version, version);
        let mut game = entry.begin_encounter(snapshot).unwrap();
        if version == Version::Conditional(0) {
            check_wait(&entry, &mut game);
        }
        let first = sound_admission::advance(&mut game, &passing(), RoomDisplay::Encode).unwrap();
        assert_eq!(first.station.warning.unwrap().art, Vec::from([sheet(ink)]));
        let shown = restore(&entry, &game);
        let words = shown.video.video.memory.vram.as_slice();
        let span = crate::exact::encode::tiles::warning_sheet_span(&sheet(ink)).unwrap();
        assert_eq!(
            words.get(span).unwrap(),
            crate::exact::art::planar_words(&sheet(ink).tiles)
        );
        let _ = shown.room.station.actors.warning().unwrap();
        assert_eq!(shown.room.station.warning_wait, None);
    }
}

fn check_wait(entry: &RoomAdmission, game: &mut Production) {
    let before = restore(entry, game);

    assert_eq!(before.room.station.warning_wait, WarningWait::new(0));
    let held = sound_admission::advance(game, &completing_passage(), RoomDisplay::Encode).unwrap();
    assert_eq!(held.station.warning, None);
    assert_eq!(
        before.room.station.actors,
        restore(entry, game).room.station.actors
    );
    let spent = sound_admission::advance(game, &passing(), RoomDisplay::Encode).unwrap();
    assert_eq!(spent.station.warning, None);
    assert_eq!(
        restore(entry, game).room.station.warning_wait,
        WarningWait::new(1)
    );
}

fn retry(game: &mut Production) -> super::Outputs {
    use crate::production::{ProductionFault, Unsupported};
    use sound::{CueId, EffectRefusal, EffectService, Request};
    let saved = game.save().unwrap();
    let mut control = game.restore_from(&saved).unwrap();
    let replies = sound_admission::replies(Request::Cue(CueId::Door));
    let wrong = sound_admission::service(EffectService::Ordinary(replies));
    let failed = sound_admission::advance(game, &wrong, RoomDisplay::Encode);
    let fault = super::Fault::Sound(EffectRefusal::WrongQueue);
    assert_eq!(
        failed,
        Err(ProductionFault::Unsupported(Unsupported::Played(fault)))
    );
    assert_eq!(saved, game.save().unwrap());
    let direct = sound_admission::advance(&mut control, &passing(), RoomDisplay::Encode).unwrap();
    let retried = sound_admission::advance(game, &passing(), RoomDisplay::Encode).unwrap();
    assert_eq!(direct, retried);
    assert_eq!(*game, control);
    retried
}

#[test]
fn pending_and_spent_wait_are_bound_to_the_selected_version_and_retry() {
    let entry = entry();
    let ready = ready(&entry, DoorwayId(1));
    let missing = entry.save(&ready).unwrap();
    let mut game = entry.begin_encounter(ready).unwrap();
    let refused = Some(AdmissionFault::Played(super::Fault::Actor(
        ActorFault::STATION_STATE,
    )));
    assert_eq!(game.restore_from(&missing).err(), refused);
    assert_eq!(entry.restore(&missing).err(), refused);
    for waited in [0, 1] {
        let pending = restore(&entry, &game);
        assert_eq!(pending.room.station.warning_wait, WarningWait::new(waited));
        assert_eq!(entry.begin_encounter(pending).err(), refused);
        let saved = game.save().unwrap();
        check_changed_settings(&entry, &saved);
        check_changed_art(&entry, &saved);
        let output = retry(&mut game);
        assert_eq!(output.station.warning.is_some(), waited == 1);
    }
    let shown = restore(&entry, &game);
    assert_eq!(shown.room.station.warning_wait, None);
    let _ = shown.room.station.actors.warning().unwrap();
    let station = super::station::State {
        warning_wait: WarningWait::new(1),
        ..shown.room.station
    };
    let room = super::State {
        station,
        ..shown.room
    };
    let invalid = entry.save(&RoomSnapshot { room, ..shown }).unwrap();
    assert_eq!(game.restore_from(&invalid).err(), refused);
    assert_eq!(entry.restore(&invalid).err(), refused);
}

fn changes() -> [WarningCandidate<'static>; 5] {
    [
        WarningCandidate {
            replacement_timing: Some(WarningTimingChoice::WhenReady),
            ..alternate()
        },
        WarningCandidate {
            music: Some(WarningMusic::Escape),
            ..alternate()
        },
        WarningCandidate {
            countdown_seconds: Some(WarningCountdownInput::Whole(44)),
            ..alternate()
        },
        WarningCandidate {
            countdown_seconds: Some(WarningCountdownInput::Whole(60)),
            ..alternate()
        },
        WarningCandidate {
            progress_key: Some(CeresDefeat::MainBoss.boss()),
            ..alternate()
        },
    ]
}

fn check_changed_settings(entry: &RoomAdmission, saved: &crate::production::SavedProduction) {
    for candidate in changes() {
        let other = entry
            .with_encounter(
                destination(),
                Encounter {
                    candidate,
                    definition: Some(definition(&art(5))),
                },
                &bank(),
            )
            .unwrap();
        assert_eq!(
            other.restore(saved).err(),
            Some(AdmissionFault::RulesChanged)
        );
    }
}

fn check_changed_art(entry: &RoomAdmission, saved: &crate::production::SavedProduction) {
    let swapped = RoomVersion {
        version: Version::Default,
        ..destination()
    };
    let moved = entry
        .with_encounter(
            swapped,
            Encounter {
                candidate: alternate(),
                definition: Some(definition(&art(5))),
            },
            &bank(),
        )
        .unwrap();
    assert_eq!(
        moved.restore(saved).err(),
        Some(AdmissionFault::ContentChanged)
    );
    let other = entry
        .with_encounter(
            destination(),
            Encounter {
                candidate: alternate(),
                definition: Some(definition(&art(6))),
            },
            &bank(),
        )
        .unwrap();
    assert_eq!(
        other.restore(saved).err(),
        Some(AdmissionFault::ContentChanged)
    );
}

#[test]
fn admission_checks_unvisited_definitions_slots_and_music_before_play() {
    use actors::population::encounter::WarningRefusal;
    let resource = art(4);
    refuse(
        alternate(),
        None,
        &bank(),
        WarningRefusal::MissingDefinition,
    );
    refuse(
        alternate(),
        Some(Definition {
            immediate_successor: Some("ShortWarning"),
            ..definition(&resource)
        }),
        &bank(),
        WarningRefusal::ImmediateCycle,
    );
    refuse(
        WarningCandidate {
            slot: Some(1),
            ..alternate()
        },
        Some(definition(&resource)),
        &bank(),
        WarningRefusal::UnsupportedSlot,
    );
    check_missing_resources(&resource);
}

fn refuse(
    candidate: WarningCandidate<'_>,
    definition: Option<Definition<'_>>,
    bank: &MusicBank,
    reason: actors::population::encounter::WarningRefusal,
) {
    let entry = RoomAdmission::new(encounter_content(), rules()).unwrap();
    let result = entry.with_encounter(
        destination(),
        Encounter {
            candidate,
            definition,
        },
        bank,
    );
    assert_eq!(
        result.err(),
        Some(AdmissionFault::Played(super::Fault::Encounter(reason)))
    );
}

fn check_missing_resources(resource: &warning::Content) {
    use actors::population::encounter::WarningRefusal;
    refuse(
        alternate(),
        Some(definition(resource)),
        &MusicBank::from_arrays([], []).unwrap(),
        WarningRefusal::UnavailableMusic,
    );
    let room = RoomAdmission::new(
        Content {
            warning: Some(art(3)),
            ..content()
        },
        rules(),
    )
    .unwrap();
    let empty = RoomVersion {
        version: Version::Default,
        ..destination()
    };
    let outcome = room.with_encounter(
        empty,
        Encounter {
            candidate: alternate(),
            definition: Some(definition(resource)),
        },
        &bank(),
    );
    assert_eq!(
        outcome.err(),
        Some(AdmissionFault::Played(super::Fault::Encounter(
            WarningRefusal::UnavailableHeadSlot
        )))
    );
}

#[test]
fn omitted_and_explicit_reference_settings_share_a_checkpoint_and_picture() {
    use actors::population::encounter::{REFERENCE_WARNING, WarningTrigger};
    let entry = RoomAdmission::new(encounter_content(), rules()).unwrap();
    let candidate = WarningCandidate {
        trigger: Some(WarningTrigger::WarningReady),
        replacement_timing: Some(WarningTimingChoice::WhenReady),
        successor: Some(REFERENCE_WARNING),
        slot: Some(0),
        music: Some(WarningMusic::Escape),
        countdown_seconds: Some(WarningCountdownInput::Whole(60)),
        progress_key: Some(CeresDefeat::MainBoss.boss()),
    };
    let explicit = entry
        .with_encounter(
            destination(),
            Encounter {
                candidate,
                definition: None,
            },
            &bank(),
        )
        .unwrap();
    let mut original = entry.begin_encounter(ready(&entry, DoorwayId(1))).unwrap();
    let snapshot = explicit.restore(&original.save().unwrap()).unwrap();
    let mut chosen = explicit.admit(snapshot).unwrap();
    let first = sound_admission::advance(&mut original, &passing(), RoomDisplay::Encode).unwrap();
    assert_eq!(
        first,
        sound_admission::advance(&mut chosen, &passing(), RoomDisplay::Encode).unwrap()
    );
    assert_eq!(original.save().unwrap(), chosen.save().unwrap());
}

#[test]
fn selected_music_countdown_and_defeat_survive_the_return_passage() {
    use crate::production::shaft_entry::Haze;
    use types::{Area, BossKind};
    let entry = entry();
    let mut game = entry.begin_encounter(ready(&entry, DoorwayId(1))).unwrap();
    assert_eq!(run_to_escape(&mut game), Some(CeresDefeat::MiniBoss));
    let escaped = restore(&entry, &game);
    let remaining = match escaped.room.hud.countdown {
        hud::Countdown::Begun(started) => Some(started.time_left),
        hud::Countdown::Dormant => None,
    };
    assert_eq!(remaining, Some(hud::TimeLeft::new(0, 45, 0).unwrap()));
    assert_eq!(escaped.room.station.stage, Stage::Escape);
    check_locked_door(&entry, &escaped.progress);
    let mut expected = types::Set::default();
    expected.insert(BossKind::MiniBoss);
    assert_eq!(escaped.progress.defeated[Area::Ceres], expected);
    let transfer = RoomSnapshot {
        room: super::with_doors(
            escaped.room.clone(),
            super::doors_at(rooms::doors::Phase::BUILDING),
        ),
        ..escaped.clone()
    };
    let mut moving = entry.admit(transfer).unwrap();
    let _ = sound_admission::advance(&mut moving, &passing(), RoomDisplay::Encode).unwrap();
    let returned = restore(&entry, &moving);
    assert_eq!(returned.progress, escaped.progress);
    assert_eq!(returned.room.passage.room.version, Version::Default);
    assert_eq!(returned.room.passage.room.entry.haze, Haze::Red);
    assert_eq!(returned.room.station.actors.last_ridley(), None);
    assert_eq!(returned.room.station.stage, Stage::Escape);
    assert_eq!(returned.room.station.actors.doors().count(), 1);
    assert_eq!(returned.room.station.warning_wait, None);
}

fn run_to_escape(game: &mut Production) -> Option<CeresDefeat> {
    use sound::{MusicChange, MusicRequest};
    let track = MusicRequest::usual(MusicChange::Track(MusicTrack::STATION_THEME));
    for turn in 1..=160 {
        let frame = sound_admission::advance(game, &passing(), RoomDisplay::Encode).unwrap();
        let warning = frame.station.warning;
        let expected = if turn == 15 { Some(&track) } else { None };
        assert_eq!(
            warning.as_ref().and_then(|output| output.music.as_ref()),
            expected
        );
        if turn == 15 {
            let shown = warning.as_ref().unwrap();
            assert_eq!(shown.art, Vec::from([sheet(5)]));
            assert_eq!(shown.text.len(), 1);
        }
        if let Some(activation) = warning.and_then(|output| output.activation) {
            return Some(activation.defeat);
        }
    }
    None
}

fn check_locked_door(entry: &RoomAdmission, marked: &Progress) {
    use actors::door::phase::Phase;
    use types::{Area, BossKind};
    let mut reference = Progress::default();
    reference.defeated[Area::Ceres].insert(BossKind::MainBoss);
    check_door(entry, marked, Phase::Closed);
    check_door(entry, &reference, Phase::Locked);
}

fn check_door(entry: &RoomAdmission, progress: &Progress, expected: actors::door::phase::Phase) {
    use actors::door::{DoorVariant, phase::Phase};
    let door = super::held_door(
        DoorVariant::RidleyDoor,
        Phase::Locked,
        1,
        seed_entry(actors::ActorFamily::RidleyDoor).place,
    );
    let room = super::State {
        station: super::calm_station(Vec::from([door]), Stage::Calm),
        ..grounded()
    };
    let snapshot = quiet_snapshot(&room, &RoomVideo::default(), progress);
    let mut live = entry.admit(snapshot).unwrap();
    let _ = sound_admission::advance(&mut live, &passing(), RoomDisplay::Encode).unwrap();
    let state = restore(entry, &live);
    let actual = state.room.station.actors.doors().next().unwrap();
    assert_eq!(
        actual
            .presentation(&entry.content().door_program)
            .unwrap()
            .phase,
        expected
    );
    assert_eq!(actual.cursor.hold.get(), 2);
}

#[test]
fn incompatible_art_and_a_stale_text_position_cannot_start_or_restore() {
    use actors::warning::state::{WarningPhase, WarningState, WarningTypingProgress};
    let mut invalid = drawing(5);
    let patch = invalid.sprites.first_mut().unwrap();
    *patch = SheetPatch {
        first: TileRef(1024),
        ..patch.clone()
    };
    assert_eq!(warning::Content::new(invalid, Language::English), None);
    let entry = entry();
    let mut snapshot = ready(&entry, DoorwayId(1));
    let early = WarningTypingProgress::EarlyEnd(WarningTerminalRest::new(1).unwrap());
    let state = WarningState {
        phase: WarningPhase::Typing(early),
        ..WarningState::ready()
    };
    set_station_head(
        &mut snapshot.room.station.actors,
        &HeadActor::Warning {
            state,
            last: actor_restore::returned(),
        },
    );
    let saved = entry.save(&snapshot).unwrap();
    let refused = Some(AdmissionFault::Played(super::Fault::ActorRestore(
        ActorRestoreRefusal::WarningPhase,
    )));
    assert_eq!(
        entry.begin_encounter(snapshot.clone()).err(),
        Some(AdmissionFault::Played(super::Fault::Actor(
            ActorFault::WARNING_STATE
        )))
    );
    assert_eq!(entry.admit(snapshot).err(), refused);
    assert_eq!(entry.restore(&saved).err(), refused);
}

fn sprite(mut art: Art, patch: SheetPatch) -> Art {
    let last = art.sprites.last_mut().unwrap();
    *last = patch;
    art
}

fn foreground(mut art: Art, patch: SheetPatch) -> Art {
    let last = art.foreground.last_mut().unwrap();
    *last = ForegroundPatch {
        art: ForegroundArt::Doors,
        patch,
    };
    art
}

fn pair(first: u16) -> SheetPatch {
    SheetPatch {
        first: TileRef(first),
        tiles: TileSheet(Vec::from([Tile::default(), Tile::default()])),
    }
}

fn admitted(art: Art) {
    let _ = warning::Content::new(art, Language::English).unwrap();
}

fn refused(art: Art) {
    assert_eq!(warning::Content::new(art, Language::English), None);
}

#[test]
fn warning_art_checks_all_pixels_and_the_full_extent_of_each_sheet() {
    let valid = drawing(5);
    admitted(sprite(valid.clone(), sheet(15)));
    refused(sprite(valid.clone(), sheet(16)));
    admitted(foreground(valid.clone(), sheet(15)));
    refused(foreground(valid.clone(), sheet(16)));
    admitted(sprite(valid.clone(), pair(510)));
    refused(sprite(valid.clone(), pair(511)));
    refused(sprite(
        valid.clone(),
        SheetPatch {
            first: TileRef(512),
            ..sheet(5)
        },
    ));
    refused(foreground(valid.clone(), pair(511)));
    admitted(foreground(valid.clone(), pair(1022)));
    refused(foreground(valid.clone(), pair(1023)));
    refused(foreground(
        valid,
        SheetPatch {
            first: TileRef(1024),
            ..sheet(5)
        },
    ));
}

fn with_glyph(art: Art, tile: u16) -> Art {
    use actors::warning::text::{PositionedGlyph, WarningStroke};
    let glyph = PositionedGlyph {
        cell: Pair { x: 1, y: 3 },
        glyph: types::Look::unflipped(types::Picture::new(tile).unwrap()),
    };
    let letter = WarningEnglishCell::Letter {
        glyph,
        stroke: WarningStroke::Silent,
    };
    let cells = Program(Vec::from([clip::show(letter, Frames::ONE), Step::End]));
    Art {
        english: WarningEnglishProgram::new(cells, art.english.terminal_rest()).unwrap(),
        ..art
    }
}

fn with_heading(art: Art, tile: u16) -> Art {
    let cells = Vec::from([Cell::from_tilemap_word(tile)]);
    Art {
        heading: Line {
            cells,
            ..art.heading
        },
        ..art
    }
}

#[test]
fn each_warning_glyph_needs_a_prepared_tile_and_lettering_precedes_doors() {
    let valid = foreground(sprite(drawing(5), pair(510)), pair(1022));
    admitted(with_heading(valid.clone(), 511));
    admitted(with_heading(valid.clone(), 1023));
    refused(with_heading(valid.clone(), 512));
    admitted(with_glyph(valid.clone(), 511));
    admitted(with_glyph(valid.clone(), 1023));
    refused(with_glyph(valid.clone(), 512));
    let mut reversed = valid;
    let first = reversed.foreground.first_mut().unwrap();
    *first = ForegroundPatch {
        art: ForegroundArt::Doors,
        patch: sheet(5),
    };
    refused(reversed);
}
