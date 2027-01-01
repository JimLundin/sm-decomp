mod fixture;

use super::{AdmissionFault, Content, Fault, Production, Rules, Run, SelectedRoom};
use data::assets::art::{RowColours, Tile};
use data::assets::audio::SampleSource;
use data::assets::authored::{self, Cell, Room};
use fixture::{GOLD, GREEN, advance, frame, room, start};
use player::movement::FloorResponseKind;
use render::budget::{Pieces, TableSize};
use render::sprite::SpriteRequestOutcome;
use sound::CueId;
use types::Parts;
use types::program::Frames;
use types::room_cell::DoorPlace;

#[test]
fn changing_only_the_first_tile_keeps_motion_contacts_holds_and_sound() {
    let mut gold = start(room(1));
    let mut green = start(room(2));
    for turn in 1..=16 {
        let report = advance(&mut gold);
        assert_eq!(report, advance(&mut green), "turn {turn}");
        assert_eq!(
            gold.game().composed().unwrap(),
            green.game().composed().unwrap()
        );
        assert_eq!(gold.cursor, green.cursor);
        let movement = report.movement.unwrap();
        assert_eq!(
            movement.floor_response.map(|response| response.kind),
            if turn == 11 {
                Some(FloorResponseKind::UprightTouchdown)
            } else {
                None
            }
        );
        let player = gold.game().composed().unwrap().movement.unwrap();
        if turn == 1 {
            assert_eq!(player.position.y.words().pixel, 115);
        }
        if turn >= 11 {
            assert_eq!(player.position.y.words().pixel, 120);
        }
        let offers = report.audio.unwrap().offers;
        let expected = match turn {
            3 | 8 | 13 => Some(CueId::Door),
            _ => None,
        };
        assert_eq!(offers.len(), usize::from(expected.is_some()));
        assert_eq!(offers.first().map(|offer| offer.cue), expected);
        check_song(&gold, turn);
        check_picture(&gold, &green, turn);
    }
}

fn check_song(run: &Run, turn: usize) {
    let audio = run.game().transport().unwrap();
    let track = audio.song.tracks.first().unwrap();
    let pitch = match turn % 4 {
        1 | 2 => 28,
        _ => 34,
    };
    assert_eq!(track.pitch.get(), pitch);
    let sounds = run.game().content().authored.sounds().unwrap();
    let sound::TimbreId(id) = track.timbre;
    let instrument = sounds.instruments.get(usize::from(id)).unwrap();
    let sample = sounds.samples.get(instrument.sample.index()).unwrap();
    assert_eq!(sample.frames, 10);
    assert_eq!(sample.loop_from, Some(2));
}

fn check_picture(gold: &Run, green: &Run, turn: usize) {
    let first = matches!(turn, 1 | 2 | 6 | 7 | 11 | 12 | 16);
    let original = gold.picture().unwrap();
    let changed = green.picture().unwrap();
    assert_eq!(original.sprites, changed.sprites);
    assert_eq!(
        original.sprites.outcomes,
        [SpriteRequestOutcome::Admitted {
            clipped: Pieces(0),
            written: Pieces(128),
            capped: Pieces(9),
            refused: Pieces(0),
        }]
    );
    assert_eq!(original.sprites.ordinary_points().count(), 128);
    let piece = original.sprites.ordinary_points().next().unwrap();
    assert_eq!(piece.look.picture.get(), u16::from(!first));
    let point = piece.decoded.point().unwrap();
    assert_eq!(point.x, 64);
    let player = gold.game().composed().unwrap().movement.unwrap();
    assert_eq!(point.y, player.position.y.words().pixel.cast_signed());
    let colour = |art: &authored::Art| {
        let ink = art.piece(piece.look).unwrap();
        let Tile(rows) = ink.tile;
        let RowColours(palette) = ink.colours;
        let pixel = rows.first().unwrap().first().unwrap();
        *palette.get(usize::from(*pixel)).unwrap()
    };
    assert_eq!(colour(original.art), if first { GOLD } else { GREEN });
    assert_eq!(colour(changed.art), GREEN);
}

#[test]
fn all_groups_start_and_restore_idle() {
    let run = start(room(1));
    let at_start = run.save().unwrap();
    let restored = Run::restore(&at_start, room(1), Rules::default()).unwrap();
    assert_eq!(run, restored);
    let state = restored.game().transport().unwrap();
    for (group, idle) in &state.groups {
        assert_eq!(idle.playback, sound::Playback::Empty);
        assert_eq!(idle.handled, sound::Request::Absent);
        assert_eq!(idle.staged, sound::Request::Absent);
        assert_eq!(idle.reply, sound::Request::Absent);
        assert_eq!(
            idle.history.len(),
            if group == sound::SoundGroup::Contact {
                2
            } else {
                1
            }
        );
        assert_eq!(
            idle.history
                .iter()
                .find(|&&entry| entry != sound::ReleaseMemory::Inactive),
            None
        );
    }
    for request in state.sender.request_lines.values() {
        assert_eq!(*request, sound::Request::Absent);
    }
}

#[test]
fn a_restore_keeps_the_held_image_and_does_not_repeat_the_cue() {
    let mut run = start(room(1));
    for _ in 1..=3 {
        let _ = advance(&mut run);
    }
    let saved = run.save().unwrap();
    let mut continued = Run::restore(&saved, room(1), Rules::default()).unwrap();
    assert_eq!(run.picture(), continued.picture());
    for _ in 4..=13 {
        assert_eq!(advance(&mut run), advance(&mut continued));
        assert_eq!(run, continued);
    }
}

#[test]
fn the_selected_table_changes_only_the_capped_draw() {
    let mut ordinary = start(room(1));
    let expanded = Room {
        sprites: render::budget::Rules {
            slots: TableSize::new(256).unwrap(),
        },
        ..room(1)
    };
    let mut large = start(expanded.clone());
    for _ in 1..=12 {
        assert_eq!(advance(&mut ordinary), advance(&mut large));
        assert_eq!(
            ordinary.game().composed().unwrap(),
            large.game().composed().unwrap()
        );
        let default = ordinary.picture().unwrap().sprites;
        let larger = large.picture().unwrap().sprites;
        assert_eq!(default.writes.len(), 128);
        assert_eq!(larger.writes.get(..128), Some(default.writes.as_slice()));
        assert_eq!(larger.writes.get(128).unwrap().piece.0, 128);
        assert_eq!(larger.ordinary_points().count(), 137);
    }
    let saved = large.save().unwrap();
    assert_eq!(
        Run::restore(&saved, room(1), Rules::default()).unwrap_err(),
        Fault::Admission(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Run::restore(&saved, expanded, Rules::default()).unwrap(),
        large
    );
}

#[test]
fn malformed_dimensions_and_missing_doors_stop_at_admission() {
    let bad = |source| Content::from_authored(source).unwrap_err();
    let asset = |reason| Fault::Asset(reason);
    assert_eq!(
        bad(Room {
            width: 0,
            ..room(1)
        }),
        asset(authored::Fault::Geometry)
    );
    assert_eq!(
        bad(Room {
            width: 17,
            ..room(1)
        }),
        asset(authored::Fault::Geometry)
    );
    assert_eq!(
        bad(Room {
            doors: Vec::new(),
            ..room(1)
        }),
        asset(authored::Fault::Door(DoorPlace(3)))
    );
    assert_eq!(bad(room(16)), asset(authored::Fault::Ink));
    assert_eq!(
        bad(Room {
            frames: Vec::new(),
            ..room(1)
        }),
        asset(authored::Fault::EmptyClip)
    );
}

#[test]
fn missing_art_and_invalid_samples_stop_at_admission() {
    let bad = |source| Content::from_authored(source).unwrap_err();
    let expected = room(1)
        .frames
        .first()
        .unwrap()
        .show
        .figure
        .pieces()
        .first()
        .unwrap()
        .look;
    let mut missing_tile = room(1);
    missing_tile.art.tiles.0.clear();
    assert_eq!(
        bad(missing_tile),
        Fault::Asset(authored::Fault::Picture(expected))
    );
    let mut missing_colour = room(1);
    missing_colour.art.colours.clear();
    assert_eq!(
        bad(missing_colour),
        Fault::Asset(authored::Fault::Picture(expected))
    );
    let mut missing_sound = room(1);
    missing_sound.sounds.samples.clear();
    assert_eq!(bad(missing_sound), Fault::Asset(authored::Fault::Sample));
    let bad_loop = with_sample(|sample| SampleSource {
        loop_from: Some(sample.frames),
        ..sample
    });
    assert_eq!(bad(bad_loop), Fault::Asset(authored::Fault::Sample));
}

fn with_sample(edit: impl FnOnce(SampleSource) -> SampleSource) -> Room {
    let source = room(1);
    let sample = *source.sounds.samples.first().unwrap();
    Room {
        sounds: authored::Sounds {
            samples: Vec::from([edit(sample)]),
            ..source.sounds
        },
        ..source
    }
}

#[test]
fn both_the_score_and_the_animation_resolve_their_audio_references() {
    let mut missing_clip = room(1);
    missing_clip.score.effects.clear();
    assert_eq!(
        Content::from_authored(missing_clip).unwrap_err(),
        Fault::Asset(authored::Fault::Cue(sound::EffectOffer::usual(CueId::Door)))
    );
    let mut missing_timbre = room(1);
    missing_timbre.sounds.instruments.clear();
    assert_eq!(
        Content::from_authored(missing_timbre).unwrap_err(),
        Fault::Admission(AdmissionFault::Audio(super::audio::Fault::Refused(
            sound::Inadmissible::SongGraph
        )))
    );
}

#[test]
fn production_rejects_changed_terrain_figure_colour_or_sample_before_restore() {
    let mut run = start(room(1));
    let _ = advance(&mut run);
    let saved = run.game().save().unwrap();
    let mut terrain = room(1);
    let _ = terrain.cells.remove(0);
    terrain.cells.insert(0, Cell::Solid);
    let mut figure = room(1);
    let _ = figure.frames.remove(0);
    figure.frames.insert(0, frame(1, Frames::of::<2>(), None));
    let mut colour = room(1);
    colour.art.colours.fill(RowColours::BLACK);
    let sample = with_sample(|original| SampleSource {
        source_sha256: [7; 32],
        ..original
    });
    for changed in [terrain, figure, colour, sample, room(2)] {
        let content = Content::from_authored(changed).unwrap();
        assert_eq!(
            Production::restore(&saved, content, Rules::default()).unwrap_err(),
            AdmissionFault::ContentChanged
        );
        assert_eq!(run.game().save().unwrap(), saved);
    }
    let matching = Content::from_authored(room(1)).unwrap();
    assert_eq!(
        Production::restore(&saved, matching, Rules::default()).unwrap(),
        *run.game()
    );
}

#[derive(serde::Serialize)]
struct EarlierContent {
    movement: Option<Box<crate::production::MovementContent>>,
    appearance: Option<Box<crate::production::AppearanceContent>>,
    audio: Option<Box<crate::production::audio::Content>>,
    projectiles: Option<crate::production::ProjectileContent>,
    scene: Option<crate::production::SceneContent>,
}

fn earlier_bytes(content: &Content) -> canonical::IdentityBytes {
    canonical::try_identity_bytes(&EarlierContent {
        movement: content.movement.clone(),
        appearance: content.appearance.clone(),
        audio: content.audio.clone(),
        projectiles: content.projectiles.clone(),
        scene: content.scene.clone(),
    })
    .unwrap()
}

#[test]
fn absent_rooms_leave_the_existing_canonical_identity_bytes_alone() {
    let selected = Content::from_authored(room(1)).unwrap();
    let scoped = Content {
        authored: SelectedRoom::default(),
        ..selected.clone()
    };
    for existing in [Content::default(), scoped] {
        assert_eq!(
            canonical::try_identity_bytes(&existing).unwrap(),
            earlier_bytes(&existing)
        );
    }
    let current = canonical::try_identity_bytes(&selected).unwrap();
    let old = earlier_bytes(&selected);
    let extra = current.as_slice().strip_prefix(old.as_slice()).unwrap();
    assert_eq!(extra.first(), Some(&1));
    assert_ne!(extra.len(), 1);
}

#[test]
fn a_second_room_description_agrees_on_cells_exit_and_first_turn() {
    use types::room_cell::{CellKind, DoorMark, Mark, RoomMarkFlag};
    let mut by_rows = room(1);
    by_rows.cells.clear();
    by_rows.cells.extend(std::iter::repeat_n(Cell::Air, 127));
    by_rows.cells.push(Cell::Door(DoorPlace(3)));
    by_rows.cells.extend(std::iter::repeat_n(Cell::Solid, 32));
    let mut first = start(room(1));
    let mut second = start(by_rows);
    assert_eq!(first.game().content(), second.game().content());
    assert_eq!(first.save().unwrap(), second.save().unwrap());
    let world = &first.game().content().authored.room().unwrap().world;
    let gate = world.cells().get(types::Pair { x: 15, y: 7 }).unwrap();
    assert_eq!(gate.kind, CellKind::Door);
    assert_eq!(
        gate.mark,
        Mark::Door(DoorMark {
            door: DoorPlace(3),
            flag: RoomMarkFlag::Clear,
        })
    );
    assert_eq!(
        world.content().door(DoorPlace(3)),
        Some(tilemap::DoorLeads::ToAnotherRoom(types::DoorwayId(8)))
    );
    assert_eq!(advance(&mut first), advance(&mut second));
    assert_eq!(first.picture(), second.picture());
}

#[test]
fn the_last_room_row_has_to_fit_the_movement_grid() {
    let narrow = |height| Room {
        width: 1,
        cells: std::iter::repeat_n(Cell::Air, height).collect(),
        doors: Vec::new(),
        ..room(1)
    };
    let _ = Content::from_authored(narrow(256)).unwrap();
    for height in [257, 4096, 4097] {
        assert_eq!(
            Content::from_authored(narrow(height)).err(),
            Some(Fault::Asset(authored::Fault::Geometry)),
            "height {height}"
        );
    }
}

#[test]
fn movement_meets_an_open_door_as_air_and_a_sealed_one_as_solid() {
    use types::{Block, GridCell, World};
    let at = GridCell::new(15, 7).unwrap();
    let open = start(room(1));
    let passage = &open.game().content().authored.room().unwrap().world;
    assert_eq!(passage.room().inside_sample(at).unwrap().block, Block::Air);
    assert_eq!(
        passage.room().door_contacts(&[at.into()]).unwrap(),
        [tilemap::DoorContact::Passage {
            place: DoorPlace(3),
            exit: types::DoorwayId(8),
        }]
    );
    let closed = start(Room {
        doors: Vec::from([tilemap::DoorExit {
            key: DoorPlace(3),
            exit: tilemap::DoorLeads::Nowhere,
        }]),
        ..room(1)
    });
    let sealed = &closed.game().content().authored.room().unwrap().world;
    assert_eq!(sealed.room().inside_sample(at).unwrap().block, Block::Solid);
    assert_eq!(
        sealed.room().door_contacts(&[at.into()]).unwrap(),
        [tilemap::DoorContact::NoPassage(DoorPlace(3))]
    );
}
