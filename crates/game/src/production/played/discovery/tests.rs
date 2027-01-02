use super::{Discovery, DiscoveryError, DiscoveryOrder, DiscoveryState, Frame};
use crate::production::{AdmissionFault, Production, Rules, SceneContent, SceneFrame};
use crate::{IntroState, ModeState};
use data::assets::discovery::{PictureError, Scene};
use data::spritemap::{Spritemap, SpritemapEntry};
use flow::modes::OpeningMusicState;
use scenes::discovery::scene::{
    DiscoveryScene, DrawingRef, DropletContent, FragmentContent, PaletteRef, ProductionError,
    ShellPictures, SpriteRef, Track,
};
use scenes::discovery::state::{
    Cohort, Coord, DropletStage, Egg, FlyingFragment, MOST_DROPLETS, MOST_FRAGMENTS, Offset,
    PieceId, SlimeDroplet,
};
use scenes::discovery::{CutEnd, DiscoveryReply, RoomView};
use sound::{CueId, EffectOffer};
use types::Pair;
use types::program::clip::show;
use types::program::{Frames, Program, Step, StepIndex};

const BAD_DRAWING: DiscoveryError = DiscoveryError::Picture(PictureError::Drawing);
const BAD_PALETTE: DiscoveryError = DiscoveryError::Picture(PictureError::Palette);
const FRAGMENT_COUNT: DiscoveryError = DiscoveryError::Production(ProductionError::FragmentCount);
const HATCH_MARKER: DiscoveryError = DiscoveryError::Production(ProductionError::HatchMarker);
const DROPLET_DESCENT: DiscoveryError = DiscoveryError::Production(ProductionError::DropletDescent);
const FRAGMENT_TRACK: DiscoveryError = DiscoveryError::Production(ProductionError::FragmentTrack);

const SPRITE: SpriteRef = SpriteRef {
    drawing: DrawingRef(0),
    palette: PaletteRef(1),
};

fn shell() -> ShellPictures {
    ShellPictures {
        closed: SPRITE,
        hatch: hatch_program(),
        spent: SPRITE,
        scatter_at: 0,
        release_at: 1,
    }
}

fn hatch_program() -> scenes::discovery::scene::PictureShow {
    Program(Vec::from([show(SPRITE, Frames::of::<5>()), Step::End]))
}

fn scene() -> Scene {
    scene_with_shell(shell())
}

const HOME: Pair<Coord> = Pair {
    x: Coord(0),
    y: Coord(0),
};

fn scene_with_shell(shell: ShellPictures) -> Scene {
    let sprite = SPRITE;
    let home = HOME;
    let track = Track::new(::std::vec::Vec::from([Offset(65_536)])).unwrap();
    Scene {
        scene: DiscoveryScene {
            home,
            shell,
            baby: Program(Vec::from([
                show(sprite, Frames::ONE),
                Step::Goto(StepIndex(0)),
            ])),
            fragments: Vec::from_iter(core::iter::repeat_n(
                FragmentContent {
                    sprite,
                    anchor: home,
                    drift: Offset(0),
                    track: track.clone(),
                },
                MOST_FRAGMENTS,
            )),
            droplets: Vec::from_iter(core::iter::repeat_n(
                DropletContent {
                    sprite,
                    drift: Offset(0),
                    track,
                },
                MOST_DROPLETS,
            )),
            splash: hatch_program(),
            hatch_sound: EffectOffer::usual(CueId::DiscoveryHatch),
            cry_sound: EffectOffer::usual(CueId::DiscoveryCry),
        },
        art: Vec::from([Spritemap {
            entries: Vec::from([SpritemapEntry::default()]),
        }]),
    }
}

fn with_droplet_track(base: Scene, track: Track) -> Scene {
    let (first, rest) = base.scene.droplets.split_first().unwrap();
    let droplets = Vec::from_iter(
        core::iter::once(DropletContent {
            track,
            ..first.clone()
        })
        .chain(rest.iter().cloned()),
    );
    let scene = base.scene;
    Scene {
        scene: DiscoveryScene { droplets, ..scene },
        ..base
    }
}

fn with_fragment_track(base: Scene, track: Track) -> Scene {
    let (first, rest) = base.scene.fragments.split_first().unwrap();
    let fragments = Vec::from_iter(
        core::iter::once(FragmentContent {
            track,
            ..first.clone()
        })
        .chain(rest.iter().cloned()),
    );
    let scene = base.scene;
    Scene {
        scene: DiscoveryScene { fragments, ..scene },
        ..base
    }
}

const FRAME: Frame = Frame {
    cut: CutEnd::Finished,
    request: None,
    room: RoomView {
        centre: Pair { x: 180, y: 149 },
        scroll: Pair { x: 0, y: 0 },
    },
};

fn mode(state: DiscoveryState) -> ModeState<OpeningMusicState> {
    ModeState::Intro(IntroState::Discovery(Box::new(state)))
}

fn with_spent_drawing(base: Scene, drawing: DrawingRef) -> Scene {
    let referenced = base.scene;
    let pictures = referenced.shell;
    let spent = pictures.spent;
    Scene {
        scene: DiscoveryScene {
            shell: ShellPictures {
                spent: SpriteRef { drawing, ..spent },
                ..pictures
            },
            ..referenced
        },
        ..base
    }
}

fn hatch_markers(scatter_at: u16, release_at: u16) -> Scene {
    scene_with_shell(ShellPictures {
        scatter_at,
        release_at,
        ..shell()
    })
}

#[test]
fn discovery_admits_only_usable_referenced_art() {
    let mut art = scene();
    art.art.push(Spritemap::default());
    assert_eq!(
        Discovery::new(art.clone())
            .map(|admitted| admitted.maps.last().map(|map| map.entries.len())),
        Ok(Some(0))
    );
    let mut spent_elsewhere = with_spent_drawing(art, DrawingRef(1));
    assert_eq!(Discovery::new(spent_elsewhere.clone()), Err(BAD_DRAWING));
    let empty = spent_elsewhere.art.last_mut().unwrap();
    empty
        .entries
        .resize(usize::from(u16::MAX), SpritemapEntry::default());
    assert_eq!(
        Discovery::new(spent_elsewhere.clone())
            .map(|admitted| admitted.maps.last().map(|map| map.entries.len())),
        Ok(Some(usize::from(u16::MAX)))
    );
    spent_elsewhere
        .art
        .last_mut()
        .unwrap()
        .entries
        .push(SpritemapEntry::default());
    assert_eq!(Discovery::new(spent_elsewhere), Err(BAD_DRAWING));

    let bad_palette = scene_with_shell(ShellPictures {
        closed: SpriteRef {
            drawing: SPRITE.drawing,
            palette: PaletteRef(8),
        },
        ..shell()
    });
    assert_eq!(Discovery::new(bad_palette), Err(BAD_PALETTE));
}

#[test]
fn discovery_checks_cast_size_hatch_markers_and_droplet_descent() {
    let mut missing = scene();
    let fragment = missing.scene.fragments.pop().unwrap();
    assert_eq!(Discovery::new(missing), Err(FRAGMENT_COUNT));
    let mut surplus = scene();
    surplus.scene.fragments.push(fragment);
    assert_eq!(Discovery::new(surplus), Err(FRAGMENT_COUNT));

    let at_limit = hatch_markers(4, 4);
    {
        let admitted = Discovery::new(at_limit.clone()).unwrap();
        assert_eq!(
            admitted.scene().shell.scatter_at,
            at_limit.scene.shell.scatter_at
        );
        assert_eq!(
            admitted.scene().shell.release_at,
            at_limit.scene.shell.release_at
        );
    }
    assert_eq!(Discovery::new(hatch_markers(5, 4)), Err(HATCH_MARKER));
    assert_eq!(Discovery::new(hatch_markers(4, 5)), Err(HATCH_MARKER));

    for last in [Offset(0), Offset(-1)] {
        let art = with_droplet_track(
            scene(),
            Track::new(::std::vec::Vec::from([Offset(65_536), last])).unwrap(),
        );
        assert_eq!(Discovery::new(art), Err(DROPLET_DESCENT));
    }
}

const SPLASH_START: types::program::Cursor = types::program::Cursor {
    at: types::program::At::On(StepIndex(0)),
    hold: Frames::of::<5>(),
    counter: None,
};

fn full_descent(level: usize) -> Scene {
    with_droplet_track(
        scene(),
        Track::new(Vec::from_iter(
            core::iter::repeat_n(Offset(0), level).chain([Offset(65_536)]),
        ))
        .unwrap(),
    )
}

#[test]
fn discovery_droplet_repeats_the_final_descent_at_saturation() {
    assert_eq!(
        Discovery::new(full_descent(usize::from(u16::MAX) + 1)),
        Err(DROPLET_DESCENT)
    );
    let discovery = Discovery::new(full_descent(usize::from(u16::MAX))).unwrap();
    let mut state = DiscoveryState {
        order: DiscoveryOrder::SceneFirst,
        droplets: Cohort::<SlimeDroplet, MOST_DROPLETS>::new(Vec::from([SlimeDroplet {
            identity: PieceId(0),
            place: Pair {
                x: Coord(0),
                y: Coord(166 << 16),
            },
            stage: DropletStage::Falling { steps: u16::MAX },
        }]))
        .unwrap(),
        ..DiscoveryState::dormant()
    };
    let _ = discovery.scoped(&mut state, FRAME);
    assert_eq!(
        state.droplets.as_slice().first().unwrap().stage,
        DropletStage::Falling { steps: u16::MAX }
    );
    let _ = discovery.scoped(&mut state, FRAME);
    assert_eq!(
        state.droplets.as_slice().first().unwrap().stage,
        DropletStage::Splashing { show: SPLASH_START }
    );
}

#[test]
fn discovery_fragment_finishes_at_the_largest_finite_track_length() {
    let track_len = usize::from(u16::MAX);
    let too_long = with_fragment_track(
        scene(),
        Track::new(Vec::from_iter(core::iter::repeat_n(
            Offset(0),
            track_len + 1,
        )))
        .unwrap(),
    );
    assert_eq!(Discovery::new(too_long), Err(FRAGMENT_TRACK));
    let art = with_fragment_track(
        scene(),
        Track::new(Vec::from_iter(core::iter::repeat_n(Offset(0), track_len))).unwrap(),
    );
    let place = art.scene.home;
    let discovery = Discovery::new(art).unwrap();
    let mut state = DiscoveryState {
        order: DiscoveryOrder::SceneFirst,
        fragments: Cohort::<FlyingFragment, MOST_FRAGMENTS>::new(Vec::from([FlyingFragment {
            identity: PieceId(0),
            place,
            steps: u16::MAX - 1,
        }]))
        .unwrap(),
        ..DiscoveryState::dormant()
    };
    let _ = discovery.scoped(&mut state, FRAME);
    assert_eq!(state.fragments.as_slice().first().unwrap().steps, u16::MAX);
    let _ = discovery.scoped(&mut state, FRAME);
    assert_eq!(
        state.fragments,
        Cohort::<FlyingFragment, MOST_FRAGMENTS>::empty()
    );
}

#[test]
fn discovery_fires_saturated_hatch_marker_once() {
    let saturated = ShellPictures {
        closed: SPRITE,
        hatch: Program(Vec::from([
            show(SPRITE, Frames::new(u16::MAX).unwrap()),
            show(SPRITE, Frames::of::<4>()),
            Step::End,
        ])),
        spent: SPRITE,
        scatter_at: u16::MAX,
        release_at: 1,
    };
    let age = u16::MAX - 1;
    let show = scenes::clip::at_age(&saturated.hatch, age).unwrap();
    let discovery = Discovery::new(scene_with_shell(saturated)).unwrap();
    let mut state = DiscoveryState {
        order: DiscoveryOrder::SceneFirst,
        egg: Egg::Hatching { age, show },
        ..DiscoveryState::dormant()
    };
    let first = discovery.scoped(&mut state, FRAME);
    assert_eq!(first.sounds, [EffectOffer::usual(CueId::DiscoveryHatch)]);
    assert_eq!(state.fragments.as_slice().len(), MOST_FRAGMENTS);
    for _ in 0..3 {
        let continued = discovery.scoped(&mut state, FRAME);
        assert_eq!(continued.sounds, []);
        assert_eq!(continued.reply, DiscoveryReply::Playing);
        assert_eq!(
            state.fragments,
            Cohort::<FlyingFragment, MOST_FRAGMENTS>::empty()
        );
    }
    let ended = discovery.scoped(&mut state, FRAME);
    assert_eq!(ended.reply, DiscoveryReply::PageThreeReady);
    assert_eq!(state.egg, Egg::Spent);
}

#[derive(Clone, Copy)]
enum InvalidPool {
    FragmentBeyondLimit(u8),
    DuplicateFragment(u8),
    DropletBeyondLimit(u8),
    DuplicateDroplet(u8),
}

fn gathered(place: Pair<Coord>, fragment_ids: &[u8], droplet_ids: &[u8]) -> DiscoveryState {
    DiscoveryState {
        order: DiscoveryOrder::SceneFirst,
        fragments: Cohort::<FlyingFragment, MOST_FRAGMENTS>::gathered(
            fragment_ids
                .iter()
                .map(|&id| FlyingFragment {
                    identity: PieceId(id),
                    place,
                    steps: 0,
                })
                .collect(),
        ),
        droplets: Cohort::<SlimeDroplet, MOST_DROPLETS>::gathered(
            droplet_ids
                .iter()
                .map(|&id| SlimeDroplet {
                    identity: PieceId(id),
                    place,
                    stage: DropletStage::Falling { steps: 0 },
                })
                .collect(),
        ),
        ..DiscoveryState::dormant()
    }
}

fn invalid_pool(case: InvalidPool, place: Pair<Coord>) -> DiscoveryState {
    let control = &[0];
    match case {
        InvalidPool::FragmentBeyondLimit(id) => gathered(place, &[id], control),
        InvalidPool::DuplicateFragment(id) => gathered(place, &[id, id], control),
        InvalidPool::DropletBeyondLimit(id) => gathered(place, control, &[id]),
        InvalidPool::DuplicateDroplet(id) => gathered(place, control, &[id, id]),
    }
}

#[test]
fn discovery_restore_checks_both_groups_and_preserves_the_next_turn() {
    let art = scene();
    let place = art.scene.home;
    let discovery = Discovery::new(art).unwrap();
    let rules = Rules::default();
    let mut run = Production::admit_scene(
        mode(gathered(place, &[5, 0], &[3, 0])),
        SceneContent::Discovery(Box::new(discovery)),
        rules.clone(),
    )
    .unwrap();
    let saved = run.save().unwrap();
    for case in [
        InvalidPool::FragmentBeyondLimit(6),
        InvalidPool::DuplicateFragment(3),
        InvalidPool::DropletBeyondLimit(4),
        InvalidPool::DuplicateDroplet(3),
    ] {
        let invalid_state = crate::State {
            mode: Some(mode(invalid_pool(case, place))),
            ..crate::State::default()
        };
        let invalid = crate::production::SavedProduction {
            state: canonical::try_to_bytes(&invalid_state).unwrap(),
            ..saved.clone()
        };
        assert_eq!(
            Production::restore(&invalid, run.checkpoint_content(), rules.clone()).err(),
            Some(AdmissionFault::WrongScope)
        );
    }
    let mut resumed = Production::restore(&saved, run.checkpoint_content(), rules).unwrap();
    let frame = SceneFrame::Discovery(FRAME);
    assert_eq!(run.advance(frame.into()), resumed.advance(frame.into()));
    assert_eq!(run.save().unwrap(), resumed.save().unwrap());
}

#[test]
fn discovery_cohort_encoding_accepts_non_clone_elements() {
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct Element(u8);

    let elements = ::std::vec::Vec::from([Element(2), Element(1)]);
    let checkpoint = canonical::try_to_bytes(&elements).unwrap();
    let identity = canonical::try_identity_bytes(&elements).unwrap();
    let cohort = Cohort::<Element, 2>::new(elements).unwrap();
    assert_eq!(canonical::try_to_bytes(&cohort).unwrap(), checkpoint);
    assert_eq!(canonical::try_identity_bytes(&cohort).unwrap(), identity);
    assert_eq!(canonical::from_bytes(&checkpoint), Ok(cohort));
    assert_eq!(
        canonical::from_bytes::<Cohort<Element, 1>>(&checkpoint),
        Err(canonical::DecodeError::Refused)
    );
}

const ONE_PIECE_ADMITTED: render::sprite::SpriteRequestOutcome =
    render::sprite::SpriteRequestOutcome::Admitted {
        clipped: render::budget::Pieces(0),
        written: render::budget::Pieces(1),
        capped: render::budget::Pieces(0),
        refused: render::budget::Pieces(0),
    };

fn one_piece_figure(picture: u16) -> render::sprite::SpriteFigure {
    use render::SpriteSet;
    use render::piece::PieceOffset;
    use render::sprite::{
        SpriteFigure, SpriteLook, SpritePicture, SpritePiece, SpritePriority, SpriteSize,
    };
    SpriteFigure::new(
        Vec::from([SpritePiece {
            offset: PieceOffset::new(0, 0).unwrap(),
            look: SpriteLook {
                size: SpriteSize::Small,
                picture: SpritePicture::new(picture).unwrap(),
                colour_row: SpriteSet::FIRST,
                priority: SpritePriority::BEHIND_ALL,
                flip: types::Flip::None,
            },
        }]),
        Vec::new(),
    )
    .unwrap()
}

fn render_at(
    y: i16,
    [encounter, caret]: [&render::sprite::SpriteFigure; 2],
    row: render::SpriteSet,
    room_owner: Option<render::ActorOwner>,
) -> Option<render::sprite::SpriteFrame> {
    use super::{DrawGroup, Publication, SceneFigure, ScenePicture};
    let group = DrawGroup::Encounter(Vec::from([SceneFigure {
        figure: encounter.clone(),
        place: Pair { x: 25, y },
        owner: scenes::discovery::Figure::Shell.colour_owner().unwrap(),
        row,
    }]));
    let room = room_request(room_owner);
    let groups = core::iter::once(group)
        .chain(room_owner.map(|_| DrawGroup::Room))
        .collect();
    let publication = Publication {
        room: actors::clock::Participation::Skipped,
        sounds: Vec::new(),
        reply: DiscoveryReply::Playing,
        picture: Some(ScenePicture {
            groups,
            scroll: Pair { x: 11, y: 7 },
        }),
        caret: Some(synthetic_caret(y)),
    };
    let inputs = render::sprite::SpriteFrameInputs {
        rules: render::budget::Rules::REFERENCE,
        sets: &room_owners(),
    };
    publication.sprites(inputs, room.as_slice(), Some(caret))
}

fn synthetic_caret(y: i16) -> scenes::intro::ShownPicture {
    use core::num::Wrapping;
    scenes::intro::ShownPicture {
        picture: scenes::intro::PictureName(String::from("synthetic caret")),
        place: Pair {
            x: Wrapping(52),
            y: Wrapping(u16::try_from(y.checked_add(7).unwrap()).unwrap()),
        },
    }
}

fn room_request(actor: Option<render::ActorOwner>) -> Option<render::sprite::SpriteDrawRequest> {
    use render::budget::Placing;
    use render::sprite::{SpriteColours, SpriteDrawRequest, SpriteLayer};

    actor.map(|owner| SpriteDrawRequest {
        colours: SpriteColours::Owner(render::ColourOwner::Actor(owner)),
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::Samus,
            one_piece_figure(99),
            Pair { x: 0, y: 0 },
            Placing::Lone,
        )
    })
}

fn room_owners() -> render::OwnerSets {
    render::OwnerSets {
        beam: render::SpriteSet::FIRST,
        suit: render::SpriteSet::FIRST,
        flashing: render::SpriteSet::FIRST,
        common: render::SpriteSet::FIRST,
        actors_by_number: Vec::from([Some(render::ActorSet::Sprite(render::SpriteSet::of::<2>()))]),
    }
}

#[test]
fn discovery_window_applies_to_encounter_and_caret() {
    use data::assets::intro::CARET_COLOUR_ROW;
    use render::SpriteSet;
    use render::sprite::SpriteRequestOutcome;

    let encounter = one_piece_figure(71);
    let caret = one_piece_figure(83);
    let encounter_row = SpriteSet::of::<5>();
    let admitted = render_at(382, [&encounter, &caret], encounter_row, None).unwrap();

    assert_eq!(admitted.outcomes, [ONE_PIECE_ADMITTED; 2]);
    let [caret_write, encounter_write] = admitted
        .writes
        .as_array::<2>()
        .expect("both cinematic requests should write one piece");
    assert_eq!(encounter_write.look.picture.get(), 71);
    assert_eq!(encounter_write.look.colour_row, encounter_row);
    assert_eq!(caret_write.look.picture.get(), 83);
    assert_eq!(caret_write.look.colour_row, CARET_COLOUR_ROW);
    let rejected = render_at(383, [&encounter, &caret], encounter_row, None).unwrap();
    assert_eq!(
        rejected.outcomes,
        [
            SpriteRequestOutcome::OutsideWindow,
            SpriteRequestOutcome::OutsideWindow
        ]
    );
    assert_eq!(rejected.writes, []);
}

#[test]
fn discovery_keeps_room_owners_distinct_from_scene_owners() {
    use render::{ActorOwner, SpriteSet};

    let encounter = one_piece_figure(71);
    let caret = one_piece_figure(83);
    let row = SpriteSet::of::<5>();
    let admitted = render_at(382, [&encounter, &caret], row, Some(ActorOwner(0))).unwrap();
    assert_eq!(admitted.outcomes, [ONE_PIECE_ADMITTED; 3]);
    assert_eq!(
        admitted.writes.get(2).unwrap().look.colour_row,
        SpriteSet::of::<2>()
    );
    assert_eq!(
        render_at(382, [&encounter, &caret], row, Some(ActorOwner(1))),
        None
    );
}
