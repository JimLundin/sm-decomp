use super::{
    ColourGroup, Content, Fault, Figure, HudFrame, Inputs, Outputs, Palettes, Passing,
    PictureSinks, Progress, RoomDisplay, RoomVideo, Rules, State, Timing, UnproducedInput, arrival,
    frame, front_end, passage, station,
};
use crate::production::FigureClip;
use crate::production::RoomSnapshot;
use crate::production::animation::AppearanceContent;
use crate::production::content::MovementContent;
use crate::production::played::{CameraFrame, Frame};
use crate::production::room_loading::Rooms;
use crate::production::tests::{fixtures, terrain_cells};
use ::camera::{RememberedPosition, ViewPosition};
use ::hud;
use actors::door::CeresDoor;
use actors::population::stage::Stage;
use core::num::Wrapping;
use data::assets::art::Tile;
use data::assets::ridley_ribs;
use data::assets::samus::PoseContent;
use hud::{
    CancelButton, CountdownRuns, FrameCount, HerMap, HudPictures, SelectButton, StockAtStart,
};
use rooms::doors::Doors;
use std::array::repeat;
use types::{Pair, Set};

pub(super) const MUSIC_READY: sound::MusicReply = sound::MusicReply {
    waiting: sound::MusicWaiting::Ready,
    set: None,
    track: sound::MusicHeard::Silence,
};

#[test]
fn quiet_quake_prepares_back_scroll_and_absent_output_holds_it() {
    use crate::state::video::Scroll;
    use effects::quake::{ActorShake, Effects, NO_OFFSET};
    use render::level_lines::ShaftAnchor;
    use rooms::doors::PassagePublication::Held;

    let mut absent = state(Vec::new());
    let mut absent_video = super::room_video::RoomVideo::default();
    absent.passage.room.entry.view.room = rooms::shaft_entry::view::SHAFT_ENTRY_VIEW;
    absent_video.picture.anchor = Some(ShaftAnchor(Scroll { x: 16, y: 32 }.pixels()));
    let prior = Scroll { x: 7, y: 9 };
    absent_video.picture.prepared = prior.pixels();
    absent_video.video.batch.registers.set_back_scroll(prior);
    let quiet = absent.clone();
    let mut quiet_video = absent_video.clone();

    absent.prepare_ordinary_back_scroll(&mut absent_video, None, Held);
    quiet.prepare_ordinary_back_scroll(
        &mut quiet_video,
        Some(Effects {
            front: NO_OFFSET,
            back: NO_OFFSET,
            actor_shake: ActorShake::Unasked,
        }),
        Held,
    );

    let prepared = Scroll {
        x: 0_u16.wrapping_sub(16),
        y: 0_u16.wrapping_sub(32),
    };
    assert_eq!(absent_video.video.batch.registers.scroll[1], prior);
    assert_eq!(quiet_video.video.batch.registers.scroll[1], prepared);
    assert_eq!(
        quiet_video.video.committed.scroll[1],
        absent_video.video.committed.scroll[1]
    );
}

#[test]
fn passage_checkpoint_keeps_the_last_serviced_blocks() {
    let initial = state(Vec::new());
    let serviced = Pair { x: 1, y: -2 };
    let played = State {
        exposure: camera::ExposureState { serviced },
        ..initial
    };
    let saved = played.passage_checkpoint().unwrap();
    let mut refilled = State {
        exposure: ::camera::ExposureState::filled(ViewPosition(played.camera.position())),
        ..played
    };
    refilled.restore_passage(&saved).unwrap();
    assert_eq!(refilled.exposure.serviced, serviced);
}

pub(super) fn figure() -> Figure {
    Figure {
        pose: fixtures::samus().pose,
        sprite: player::pose::Sprite::Plain,
    }
}

fn room() -> passage::Room {
    passage::Room {
        id: data::assets::world::rooms::CERES_ELEVATOR_ROOM,
        area: types::Area::Ceres,
        entered_through: None,
        tileset: None,
        entry: crate::production::shaft_entry::State::default(),
        blocks: tilemap::State {
            cells: terrain_cells(
                16,
                std::iter::repeat_n(types::room_cell::CellKind::Air, 256),
            ),
            places: tilemap::Places::default(),
            screens: crate::production::tests::screens(),
        },
        content: crate::production::tests::content(),
        enemies: Vec::new(),
        camera: ::camera::Room::new(
            tilemap::SCREEN_COUNT,
            types::Pair { x: 1, y: 1 },
            ::camera::Heights {
                while_not_rising: Wrapping(112),
                while_rising: Wrapping(128),
            },
        )
        .unwrap(),
        music: passage::NO_MUSIC_NAMED,
    }
}

pub(super) fn state(doors: Vec<CeresDoor>) -> State {
    state_at_stage(doors, Stage::Calm)
}

pub(super) fn state_at_stage(doors: Vec<CeresDoor>, stage: Stage) -> State {
    let movement = fixtures::samus();
    let view = ViewPosition(Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    });
    State {
        blackout: None,
        sender: sound::SenderCheckpoint::new(sound::OfferCurrent::ENABLED),
        play_time: ::save_files::NO_PLAY_TIME,
        room_tiles: super::ShaftBackground::Pending,
        samus: player::State {
            last_draw_jump: player::movement::JumpButton::Up,
            travelled: player::movement::TravelledDistances::default(),
            movement,
            appearance: player::appearance::Appearance::initialized(
                types::WholeEnergy::new(99).unwrap(),
            ),
            figure: figure(),
        },
        camera: ::camera::Camera::initialise(view, RememberedPosition(movement.position)),
        exposure: ::camera::ExposureState::filled(view),
        passage: passage::State {
            doors: Doors::Play,
            station: types::StationId(0),
            room: room(),
            map_room: hud::Room {
                cell: Pair { x: 0, y: 0 },
                blocks: Pair { x: 0, y: 0 },
            },
        },
        palette: Palettes {
            current: render::Palette::BLACK,
            target: render::Palette::BLACK,
        },
        health: player::health::State {
            energy: player::health::EnergyAmount {
                whole: types::WholeEnergy::new(99).unwrap(),
                fraction: 0,
            },
            pending_loss: player::health::EnergyAmount {
                whole: types::WholeEnergy::ZERO,
                fraction: 0,
            },
            warning: player::health::Warning::Off,
            protection: player::health::ProtectionFrames::ZERO,
        },
        hud: hud::HudState {
            countdown: hud::Countdown::Dormant,
            grid: hud::HudGrid::filled(hud::Tile::new(
                types::Look::default(),
                hud::ColourSet::new(0).unwrap(),
            )),
            shown: hud::Shown::default(),
            selection: hud::Selection::None,
            explored: hud::MapCellSet::default(),
            mini_map: hud::MiniMapPower::On,
        },
        station: station::State {
            supplementary: actors::SupplementaryActors::empty(),
            actors: actors::population::roster::StationActors::new(
                doors
                    .into_iter()
                    .map(actors::population::roster::RoomActor::Door)
                    .map(actors::population::roster::StationActor::Room)
                    .collect(),
            )
            .unwrap(),
            pad_and_cover: crate::production::shaft::GONE,
            escape_shaft: None,
            stage,
        },
        quake: effects::quake::State {
            phase: effects::quake::QuakePhase(0),
            shake: None,
        },
        arrival: arrival::State::PLAYING,
    }
}

pub(super) fn clock() -> frame::State {
    frame::State {
        count: FrameCount(0),
        finished_frames: 0,
        random: shared_random::RandomSequence {
            number: shared_random::RandomNumber(0),
        },
    }
}

pub(super) fn inputs(held: types::Buttons) -> Inputs {
    Inputs {
        held,
        pressed: held,
        items: Set::default().into(),
        parity: types::Parity::Even,
        liquid: player::appearance::Liquid::NONE,
        activities: Set::default(),
        suit: types::suit::Suit::Power,
        grapple: player::appearance::GrappleActivity::Dormant,
        charge: player::appearance::Charge::try_from(0).unwrap(),
        camera_frame: CameraFrame {
            time: ::camera::CameraTime::Running,
            lead_set: None,
        },
    }
}

pub(super) fn hud_frame() -> HudFrame {
    HudFrame {
        buttons: (SelectButton::NotPressed, CancelButton::NotPressed),
        stock_at_start: StockAtStart {
            counts: enum_map::EnumMap::default(),
            equipped: types::Set::default(),
        },
        map_collected: ::hud::AreaMap::Uncollected,
        countdown: CountdownRuns::MaintainCountdown,
    }
}

pub(super) fn content() -> Content {
    content_with(&data::assets::samus::palettes::SamusPalettes::default())
}

pub(super) fn world() -> data::assets::world::World {
    use data::assets::world::{
        self, Arrival, Back, DoorRule, Doorway, Heading, ItemLighting, MapPlace, Room, RoomSetup,
        ScreenCoordinate, Version, World,
    };
    let here = data::assets::world::rooms::CERES_ELEVATOR_ROOM;
    let version = Version {
        music: data::assets::music::room_music(0, 0).unwrap(),
        level: Vec::from_iter(std::iter::repeat_n(data::level::Block::default(), 256)),
        scrolls: ::std::vec::Vec::from([data::level::ScrollArea::Green]),
        tileset: rooms::loader::TilesetId(0),
        back: Back::Level,
        plms: data::plm::PlmPopulation {
            entries: Vec::new(),
            scroll_changes: Vec::new(),
        },
        enemies: Vec::new(),
        starting_enemy_tiles: Vec::new(),
        door_enemy_tiles: Vec::new(),
        population: Vec::new(),
        setup: RoomSetup::Nothing,
    };
    let room = Room {
        id: here,
        place: MapPlace {
            area: data::room::Area::Ceres,
            x: 0,
            y: 0,
        },
        size: data::room::Screens {
            width: 1,
            height: 1,
        },
        scrollers: data::room::Scrollers { up: 112, down: 128 },
        item_lighting: ItemLighting::Lit,
        doors: Vec::new(),
        conditional: Vec::new(),
        default: version,
    };
    let back = Doorway {
        id: types::DoorwayId(0),
        room: here,
        arrival: Arrival {
            way: Heading::Right,
            view: world::Pair {
                x: ScreenCoordinate(0),
                y: ScreenCoordinate(0),
            },
            speed: None,
            spawn: None,
        },
        rule: DoorRule::Nothing,
    };
    World::new(Vec::from([room]), Vec::from([back])).unwrap()
}

fn loader(rooms: &Rooms) -> rooms::loader::LoaderContent {
    let no_room = rooms::intro_rooms::state::CollisionGrid {
        size: rooms::intro_rooms::state::GridSize {
            columns: 0,
            rows: 0,
        },
        cells: Vec::new(),
    };
    let flashbacks = rooms::loader::FlashbackRooms {
        fight: no_room.clone(),
        discovery: no_room,
    };
    crate::content::loader::loader_content(rooms, flashbacks).unwrap()
}

#[path = "../../../../clean/actors/tests/door_fixture/mod.rs"]
mod door_fixture;
#[path = "../../../../clean/actors/tests/pad_fixture/mod.rs"]
mod pad_fixture;
#[path = "../../../../clean/actors/tests/ridley_content/mod.rs"]
mod ridley_content;
#[path = "../../../../clean/actors/tests/ridley_fixture/mod.rs"]
mod ridley_fixture;
mod scroll;
mod sound_admission;
#[path = "../../../../clean/actors/tests/vent_fixture/mod.rs"]
mod vent_fixture;

fn depths() -> data::assets::actors::DrawingDepths {
    data::assets::actors::DrawingDepths {
        overlay: render::sprite::SpriteActorDepth::new(2).unwrap(),
        vent: render::sprite::SpriteActorDepth::new(5).unwrap(),
        ridley: render::sprite::SpriteActorDepth::new(5).unwrap(),
    }
}

pub(super) fn held_door(
    variant: actors::door::DoorVariant,
    phase: actors::door::phase::Phase,
    hold: u16,
    position: types::Pair<types::Px>,
) -> actors::door::CeresDoor {
    use types::program::{At, Cursor, Frames, StepIndex};
    let program = door_fixture::reference();
    (0..program.rows().steps().len())
        .map(|index| actors::door::CeresDoor {
            variant,
            position,
            cursor: Cursor {
                at: At::On(StepIndex(index)),
                hold: Frames::new(hold).unwrap(),
                counter: None,
            },
        })
        .find(|door| matches!(door.presentation(&program),Some(show) if show.phase==phase))
        .unwrap()
}

fn rooms() -> Rooms {
    Rooms {
        world: world(),
        starts: data::assets::start::Starts::default(),
        tilesets: data::assets::tilesets::Tilesets::default(),
        actors: data::assets::actors::Actors::default(),
        samus: data::assets::samus::palettes::SamusPalettes::default(),
        slopes: data::level::slope::Slopes::default(),
        reactions: data::blocks::Reactions::default(),
    }
}

fn room_bank() -> sound::EffectBank {
    use sound::{
        CueAllowance::{Fifteen, One, Six},
        CueId::{
            BackgroundSilence, Door, Footstep, Hurt, Land, LowEnergyWarning, SamusSilence,
            ShaftExplosion, SpinEnded,
        },
        EffectBankRow,
        EffectOccasion::{ShutterOpening, Usual},
        SoundGroup::{Action, Ambient, Contact},
    };
    sound::EffectBank::new([
        EffectBankRow::new(Door, Contact, ShutterOpening, One),
        EffectBankRow::new(Door, Contact, Usual, Six),
        EffectBankRow::new(ShaftExplosion, Ambient, Usual, Six),
        EffectBankRow::new(BackgroundSilence, Ambient, Usual, Fifteen),
        EffectBankRow::new(SamusSilence, Action, Usual, Fifteen),
        EffectBankRow::new(Hurt, Action, Usual, Six),
        EffectBankRow::new(SpinEnded, Action, Usual, Fifteen),
        EffectBankRow::new(LowEnergyWarning, Contact, Usual, Six),
        EffectBankRow::new(Footstep, Contact, Usual, Six),
        EffectBankRow::new(Land, Contact, Usual, Six),
    ])
    .unwrap()
}

pub(super) fn content_with(palettes: &data::assets::samus::palettes::SamusPalettes) -> Content {
    let map = data::assets::samus::map::MAP;
    let poses = map
        .iter()
        .enumerate()
        .filter(|&(at, entry)| map.iter().position(|first| first.key == entry.key) == Some(at))
        .map(|(_, entry)| entry.key)
        .collect::<Vec<player::pose::Pose>>();
    let rooms = rooms();
    Content {
        effect_bank: room_bank(),
        loader: loader(&rooms),
        owner_sets: crate::content::loader::owner_sets().unwrap(),
        ceres_colours: crate::content::loader::ceres_colours(&rooms.actors).unwrap(),
        samus_uploads: None,
        ridley_picture: None,
        cartridge_format: crate::exact::save_files::Format::test_format(),
        clock_figures: clock_figures(),
        standing: None,
        shaft_track: None,
        graphics: None,
        wall_jump_dust_art: None,
        depths: depths(),
        door_program: door_fixture::reference(),
        vent_content: vent_fixture::vent_content(),
        pad_program: pad_fixture::reference(),
        overlay_program: actors::shaft::overlay::OverlayProgram::new(
            actors::shaft::look::FigureId(1),
            types::program::Frames::ONE,
        ),
        shaft_burst_art: None,
        movement: MovementContent::new(
            poses
                .iter()
                .copied()
                .map(|pose| PoseContent {
                    pose,
                    radius: Pair {
                        x: Wrapping(5),
                        y: Wrapping(21),
                    },
                    cannon_heading: None,
                })
                .collect(),
        )
        .unwrap(),
        appearance: AppearanceContent::new(
            poses
                .into_iter()
                .map(|pose| FigureClip {
                    figure: Figure {
                        pose,
                        sprite: player::pose::Sprite::Plain,
                    },
                    clip: player::appearance::Clip::new(
                        types::program::Program(Vec::from([
                            player::appearance::AppearanceProgram::show(
                                player::appearance::Hold::new(4).unwrap(),
                                None,
                            ),
                            types::program::Step::Family(player::appearance::Control::Again(
                                player::appearance::Step::FIRST,
                            )),
                        ])),
                        player::appearance::ClipMarks::default(),
                    ),
                })
                .collect(),
            player::appearance::Paces {
                plain: player::appearance::Pace(Vec::new()),
                boosted: enum_map::EnumMap::from_fn(|_| player::appearance::Pace(Vec::new())),
            },
            crate::production::pulse_colours(palettes),
        )
        .unwrap(),
        colour_groups: repeat(ColourGroup::Other),
        rooms,
        hud: hud_pictures(),
        opening_hud: None,
        map: HerMap::default(),
        start: scenes::arrival::Start {
            place: types::Pair {
                x: Wrapping(0x80),
                y: Wrapping(0x48),
            },
            view: types::Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            station: types::StationId(0),
            own: render::RowColours(repeat(render::Colour::new(0x0123).unwrap())),
        },
        ridley: ridley_content(),
        ridley_flyby_art: None,
        ridley_ribs_art: Some(ribs_art()),
        warning: None,
    }
}

fn ribs_art() -> ridley_ribs::Art {
    let strips = |top, bottom| [top, bottom].map(|pixel| repeat(Tile(repeat(repeat(pixel)))));
    ridley_ribs::Art {
        closed: strips(1, 2),
        partly_open: strips(3, 4),
        wide: strips(5, 6),
    }
}

fn ridley_content() -> actors::bosses::ridley::waking::RidleyContent {
    let wall = |x| types::Pair {
        x: Wrapping(x),
        y: Wrapping(127),
    };
    ridley_content::basic_content(
        wall(8),
        wall(248),
        actors::bosses::ridley::flyby::FlybyZoom::new(0).unwrap(),
    )
}

fn clock_figures() -> data::assets::countdown::Figures {
    let figure = || data::spritemap::Spritemap {
        entries: Vec::from([data::spritemap::SpritemapEntry::default()]),
    };
    data::assets::countdown::Figures {
        frame: figure(),
        digits: core::array::from_fn(|_| figure()),
    }
}

fn hud_pictures() -> HudPictures {
    let look = hud::Look::unflipped(hud::Picture::new(0).unwrap());
    let icon = repeat(repeat(look));
    HudPictures {
        blank: look.picture,
        digits: repeat(look),
        full_tank: look,
        empty_tank: look,
        reserve_sign: repeat(repeat(look)),
        icons: hud::Icons {
            missiles: repeat(repeat(look)),
            super_missiles: icon,
            power_bombs: icon,
            grapple_beam: icon,
            x_ray_scope: icon,
        },
        map_blank: look,
        diagonal: look.picture,
    }
}

pub(super) fn rules() -> Rules {
    Rules {
        movement: player::movement::MovementRules::default(),
        appearance: player::appearance::AppearanceRules::VANILLA,
        camera: ::camera::Rules::REFERENCE,
        doors: rooms::doors::Rules::default(),
        health: player::health::HealthRules::REFERENCE,
        hud: hud::Rules::reference(),
        ceres: actors::population::rules::Rules::default(),
        arrival: scenes::arrival::Rules::REFERENCE,
    }
}

pub(super) fn play(
    state: &mut State,
    held: types::Buttons,
    ceres: Stage,
) -> Result<Outputs, Fault> {
    play_with((state, &mut clock()), &content(), held, ceres)
}

pub(super) fn play_with(
    (state, clock): (&mut State, &mut frame::State),
    content: &Content,
    held: types::Buttons,
    ceres: Stage,
) -> Result<Outputs, Fault> {
    let mut room_video = super::room_video::RoomVideo::default();
    let mut progress = Progress::default();
    state.station.enter_stage(ceres);
    state.step(
        (&mut room_video, clock, &mut progress),
        Frame {
            inputs: &inputs(held),
            passing: &passing(),
            hud: &hud_frame(),
        },
        (content, &rules()),
    )
}

pub(in crate::production) fn doors_at(phase: rooms::doors::Phase) -> Doors {
    Doors::Passing(rooms::doors::Passage {
        phase,
        ..rooms::doors::Passage::through(rooms::doors::Door {
            doorway: types::DoorwayId(0),
            items_dark: rooms::doors::ItemVisibility::Visible,
        })
    })
}

pub(super) fn passing() -> Passing {
    Passing {
        timing: Timing {
            work_begun: session::modes::WorkStart::Began,
            work_done: rooms::doors::PassageWork::Ready,
            publishes: rooms::doors::PassagePublication::Publishes,
            shaft_slide_latch: rooms::doors::PassagePublication::Publishes,
        },
        admitted: passage::Admitted {
            blocks: tilemap::Run::Runs,
            enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
            shaft_background: super::ShaftBackground::Pending,
            contents: rooms::doors::ContentsProgress::BeforeSet,
            audio: passage::PassageAudio {
                service: passage::RoomSoundService::All(sound::EffectService::Withheld),
                sounds_sent: rooms::doors::PassageSounds::Sent,
                music: MUSIC_READY,
            },
            start: arrival::Readiness::NotYet,
        },
    }
}

fn held_passage() -> Passing {
    let ready = passing();
    let timing = ready.timing;
    Passing {
        timing: Timing {
            work_done: rooms::doors::PassageWork::Pending,
            publishes: rooms::doors::PassagePublication::Held,
            ..timing
        },
        ..ready
    }
}

fn completing_passage() -> Passing {
    let ready = passing();
    let timing = ready.timing;
    Passing {
        timing: Timing {
            work_begun: session::modes::WorkStart::Continues,
            ..timing
        },
        ..ready
    }
}

fn falling() -> State {
    let start = state(Vec::new());
    let samus = start.samus;
    let movement = samus.movement;
    let vertical = movement.vertical;
    State {
        samus: player::State {
            movement: player::movement::Samus {
                vertical: player::movement::Vertical {
                    speed: Wrapping(0x1_4000),
                    ..vertical
                },
                ..movement
            },
            ..samus
        },
        ..start
    }
}

struct RoomFixture {
    state: State,
    progress: Progress,
    room_video: RoomVideo,
    clock: frame::State,
}

impl RoomFixture {
    fn new(clock: frame::State, starting_room: impl FnOnce() -> State) -> Self {
        let room_video = RoomVideo::default();
        let progress = Progress::default();
        let state = starting_room();
        Self {
            state,
            progress,
            room_video,
            clock,
        }
    }

    fn step(
        &mut self,
        frame: Frame<'_>,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        self.state.step(
            (&mut self.room_video, &mut self.clock, &mut self.progress),
            frame,
            (content, rules),
        )
    }
}

#[test]
fn each_falling_frame_leaves_the_camera_at_her_new_remembered_centre() {
    let mut fixture = RoomFixture::new(clock(), falling);
    let content = content();
    let input = inputs(types::Buttons::default());
    for fall in [
        types::fixed(Wrapping(101), 0x4000),
        types::fixed(Wrapping(102), 0x9C00),
    ] {
        let before = fixture.state.samus.movement.position;
        assert_eq!(fixture.state.camera.seen(), before);
        let _ = fixture
            .step(
                Frame {
                    inputs: &input,
                    passing: &passing(),
                    hud: &hud_frame(),
                },
                &content,
                &rules(),
            )
            .unwrap();
        let after = fixture.state.samus.movement.position;
        assert_eq!(after.y, fall);
        assert_eq!(fixture.state.camera.seen(), after);
    }
}

#[test]
fn two_finished_room_frames_draw_twice_and_wrap_their_own_counters() {
    struct RoomCounts {
        hud_count: u8,
        finished: u16,
    }
    let initial_clock = frame::State {
        count: FrameCount(254),
        finished_frames: u16::MAX,
        ..clock()
    };
    let mut fixture = RoomFixture::new(initial_clock, || state(Vec::new()));
    let mut sequence = initial_clock.random;
    let content = content();
    let input = inputs(types::Buttons::default());
    for RoomCounts {
        hud_count,
        finished,
    } in [
        RoomCounts {
            hud_count: 255,
            finished: 0,
        },
        RoomCounts {
            hud_count: 0,
            finished: 1,
        },
    ] {
        let _ = shared_random::advance_random(&mut sequence);
        let _ = fixture
            .step(
                Frame {
                    inputs: &input,
                    passing: &passing(),
                    hud: &hud_frame(),
                },
                &content,
                &rules(),
            )
            .unwrap();
        let clock = &fixture.clock;
        assert_eq!(clock.count.0, hud_count);
        assert_eq!(clock.finished_frames, finished);
        assert_eq!(clock.random, sequence);
    }
}

#[test]
fn first_active_draw_reads_the_last_draw_after_a_poll_gap() {
    use player::movement::JumpButton;
    use types::{Buttons, button::JUMP};

    let mut fixture = RoomFixture::new(clock(), || {
        with_doors(
            state(Vec::new()),
            doors_at(rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14))),
        )
    });
    let content = content();
    let rules = rules();
    let _ = fixture
        .step(
            Frame {
                inputs: &inputs(Buttons::default()),
                passing: &held_passage(),
                hud: &hud_frame(),
            },
            &content,
            &rules,
        )
        .unwrap();
    assert_eq!(
        fixture.state.passage.doors,
        doors_at(rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14)))
    );
    assert_eq!(fixture.state.samus.last_draw_jump, JumpButton::Up);

    let _ = fixture
        .step(
            Frame {
                inputs: &inputs(JUMP),
                passing: &completing_passage(),
                hud: &hud_frame(),
            },
            &content,
            &rules,
        )
        .unwrap();
    assert_eq!(fixture.state.passage.doors, Doors::Play);
    assert_eq!(fixture.state.samus.last_draw_jump, JumpButton::Up);
    assert_eq!(fixture.state.samus.movement.jump_held.frames.0, 0);

    let input = Inputs {
        pressed: Buttons::default(),
        ..inputs(JUMP)
    };
    let _ = fixture
        .step(
            Frame {
                inputs: &input,
                passing: &passing(),
                hud: &hud_frame(),
            },
            &content,
            &rules,
        )
        .unwrap();
    assert_eq!(fixture.state.samus.last_draw_jump, JumpButton::Held);
    assert_eq!(fixture.state.samus.movement.jump_held.frames.0, 0);
}

fn with_starting_pose(base: &player::State, movement: player::movement::Samus) -> player::State {
    let pose = movement.pose;
    let figure = base.figure;
    player::State {
        movement: player::movement::Samus {
            choices: player::movement::Choices::starting_in(pose),
            ..movement
        },
        figure: Figure { pose, ..figure },
        ..*base
    }
}

fn grounded() -> State {
    use player::movement::{JumpButton, Phase};
    use player::pose::Action;

    let start = state(Vec::new());
    let movement = start.samus.movement;
    let prior_pose = movement.pose;
    let pose = player::pose::Pose {
        action: Action::Still,
        ..prior_pose
    };
    let vertical = movement.vertical;
    let position = movement.position;
    let grounded = player::movement::Samus {
        pose,
        vertical: player::movement::Vertical {
            phase: Phase::Ground,
            ..vertical
        },
        position: Pair {
            y: Wrapping(108 * 65536 - 1),
            ..position
        },
        ..movement
    };
    let aligned = with_starting_pose(&start.samus, grounded);
    State {
        samus: player::State {
            last_draw_jump: JumpButton::Held,
            ..aligned
        },
        ..with_floor(start)
    }
}

fn with_floor(start: State) -> State {
    let passage = start.passage;
    let room = passage.room;
    let blocks = room.blocks;
    let cells = terrain_cells(
        16,
        std::iter::repeat_n(types::room_cell::CellKind::Air, 16 * 8).chain(std::iter::repeat_n(
            types::room_cell::CellKind::Solid,
            16 * 8,
        )),
    );
    State {
        passage: passage::State {
            room: passage::Room {
                blocks: tilemap::State { cells, ..blocks },
                ..room
            },
            ..passage
        },
        ..start
    }
}

impl station::State {
    pub(crate) const fn enter_stage(&mut self, stage: Stage) {
        self.stage = stage;
    }

    pub(crate) fn place_pad(&mut self, pad: actors::shaft::pad::PadAndCover) {
        self.pad_and_cover = pad;
    }

    pub(crate) fn open_shaft(&mut self, shaft: super::shaft::EscapeShaft) {
        self.escape_shaft = Some(shaft);
    }
}

impl RoomVideo {
    fn show_clock(&mut self, picture: super::clock_picture::ClockPicture) {
        self.clock_picture = picture;
    }
}

impl passage::State {
    pub(crate) fn replace_doors(&mut self, doors: Doors) {
        self.doors = doors;
    }
}

fn with_doors(room: State, doors: Doors) -> State {
    let passage = room.passage;
    State {
        passage: passage::State { doors, ..passage },
        ..room
    }
}

#[test]
fn fresh_jump_still_selects_takeoff_when_the_last_draw_held_jump() {
    use player::pose::Action;
    use types::button::JUMP;

    let mut fixture = RoomFixture::new(clock(), grounded);
    let _ = fixture
        .step(
            Frame {
                inputs: &inputs(JUMP),
                passing: &passing(),
                hud: &hud_frame(),
            },
            &content(),
            &rules(),
        )
        .unwrap();
    let samus = &fixture.state.samus.movement;
    assert_eq!(samus.pose.action, Action::TakingOff);
    assert_eq!(samus.jump_held.frames.0, 1);
}

#[test]
fn armed_jump_is_spent_before_the_active_draw_counts() {
    use player::movement::{FrameBefore, JumpHeld};
    use player::pose::Action;
    use types::{Buttons, button::JUMP};

    let mut fixture = RoomFixture::new(clock(), || {
        let mut room = grounded();
        room.samus.movement.hold_jump(JumpHeld {
            frames: Wrapping(5),
            before: FrameBefore::LandedOrEnded,
        });
        room
    });
    let input = Inputs {
        pressed: Buttons::default(),
        ..inputs(JUMP)
    };
    let _ = fixture
        .step(
            Frame {
                inputs: &input,
                passing: &passing(),
                hud: &hud_frame(),
            },
            &content(),
            &rules(),
        )
        .unwrap();

    let samus = &fixture.state.samus.movement;
    assert_eq!(samus.pose.action, Action::TakingOff);
    assert_eq!(
        samus.jump_held,
        JumpHeld {
            frames: Wrapping(1),
            before: FrameBefore::Other,
        }
    );
}

#[test]
fn room_restore_binds_the_camera_and_screen_extent_to_the_admitted_room() {
    use crate::production::{AdmissionFault, RoomAdmission};
    let admission = RoomAdmission::new(content(), rules()).unwrap();
    let mut room = state(Vec::new());
    let video = super::room_video::RoomVideo::default();
    let progress = Progress::default();
    let restore = |state: &State| {
        let saved = admission
            .save((state, &video, None, clock(), &progress))
            .unwrap();
        admission
            .restore(&saved)
            .map(|RoomSnapshot { room: restored, .. }| restored)
    };
    let screens = &mut room.passage.room.blocks.screens;
    screens.kinds[1] = types::ScreenKind::Open;
    let saved_size = screens.size;
    assert_eq!(restore(&room).unwrap(), room);
    room.passage.room.blocks.screens.size = tilemap::ScreensSize::new(2, 1).unwrap();
    assert_eq!(
        restore(&room),
        Err(AdmissionFault::Played(Fault::CameraTurn))
    );
    room.passage.room.blocks.screens.size = saved_size;
    room.passage.room.camera = ::camera::Room::new(
        tilemap::SCREEN_COUNT,
        Pair { x: 1, y: 1 },
        ::camera::Heights {
            while_not_rising: Wrapping(128),
            while_rising: Wrapping(112),
        },
    )
    .unwrap();
    assert_eq!(
        restore(&room),
        Err(AdmissionFault::Played(Fault::CameraTurn))
    );
}

#[test]
fn station_rejects_scoped_cartridges_and_binds_movement_before_item_buttons() {
    use crate::production::{ProductionFault, RoomAdmission, SceneFrame};
    use player::controls::ControllerSample;
    use player::movement::JumpButton;
    use save_files::{EncodedRun, SaveFormat};
    use types::ControllerButton::R;
    use types::save_files::{Binding, Control, OpaqueValue, default_controls};

    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let start = |controls| {
        let format = &entry.content().cartridge_format;
        let powered = crate::production::save_files::power_on(
            format,
            &crate::production::save_files::fresh_battery(),
        );
        let decoded = format.decode(&EncodedRun::zeroed());
        let profile = decoded.profile;
        let restart = decoded.restart;
        let file = save_files::RunSnapshot {
            profile: save_files::PlayerProfile {
                controls,
                ..profile
            },
            restart: save_files::RestartPoint {
                destination: save_files::Destination::CeresArrival,
                ..restart
            },
            ..decoded
        };
        let cartridge = front_end::Cartridge::from_saved_state(save_files::SaveFilesState {
            active: Some(types::file_select::Slot::First),
            run: Some(file),
            ..powered
        });
        let room = falling();
        entry
            .admit(RoomSnapshot {
                room,
                video: Box::default(),
                cartridge: Some(Box::new(cartridge)),
                clock: clock(),
                progress: Progress::default(),
            })
            .unwrap()
    };
    let work = passing();
    let mut pad = ControllerSample {
        held: Set::default(),
        pressed: Set::default(),
    };
    let mut controls = default_controls();
    controls[Control::Jump] = Binding::Unrecognized(OpaqueValue::Word(222));
    controls[Control::ItemCancel] = Binding::Unrecognized(OpaqueValue::Word(111));
    for refused in [Control::Jump, Control::ItemCancel] {
        let mut run = start(controls);
        let before = run.save().unwrap();
        let input = SceneFrame::Station {
            pad,
            passing: &work,
        };
        assert_eq!(
            run.advance(input.into()).unwrap_err(),
            ProductionFault::WrongScope,
        );
        assert_eq!(
            run.station_turn(pad, &controls).err(),
            Some(ProductionFault::UnrecognizedBinding(refused))
        );
        assert_eq!(run.save().unwrap(), before);
        controls[refused] = Binding::Button(R);
    }
    pad.held.insert(R);
    for (map, expected_jump, expected_cancel) in [
        (controls, JumpButton::Held, CancelButton::Held),
        (default_controls(), JumpButton::Up, CancelButton::NotPressed),
    ] {
        let run = start(map);
        let mut resumed = run.restore_from(&run.save().unwrap()).unwrap();
        let station = resumed.station_turn(pad, &map).unwrap();
        let (_, cancel) = station.hud.buttons;
        assert_eq!(cancel, expected_cancel);
        let frame = Frame {
            inputs: &station.inputs,
            hud: &station.hud,
            passing: &work,
        };
        let _ = resumed
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        let RoomSnapshot { room, .. } = RoomAdmission::into_room(resumed).unwrap();
        assert_eq!(room.samus.last_draw_jump, expected_jump);
    }
}

#[test]
fn production_restores_a_room_and_advances_without_the_original_owner() {
    use crate::production::{self, Production, SceneContent, SceneFrame};
    use std::sync::Arc;

    let content = SceneContent::Played(Arc::new(content()));
    let rules = production::Rules {
        played: Some(Arc::new(rules())),
        ..production::Rules::default()
    };
    let room = falling();
    let mut live = Production::admit_scene_state(
        crate::State {
            mode: Some(crate::ModeState::Played(Box::new(room))),
            frame_clock: Some(clock()),
            video: Some(crate::VideoState::Room(Box::default())),
            progress: Some(Progress::default()),
            ..crate::State::default()
        },
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let inputs = inputs(types::Buttons::default());
    let passing = passing();
    let hud = hud_frame();
    let frame = Frame {
        inputs: &inputs,
        passing: &passing,
        hud: &hud,
    };

    let _ = live
        .advance(SceneFrame::Played(frame.into()).into())
        .unwrap();
    let saved = live.save().unwrap();
    let outputs = live
        .advance(SceneFrame::Played(frame.into()).into())
        .unwrap();
    let expected = live.save().unwrap();
    drop(live);

    let mut restored = Production::restore(
        &saved,
        production::Content {
            scene: Some(content),
            ..production::Content::default()
        },
        rules,
    )
    .unwrap();
    assert_eq!(
        restored
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap(),
        outputs
    );
    assert_eq!(restored.save().unwrap(), expected);
}

impl State {
    pub(crate) const fn hold_whole_energy(&mut self, whole: types::WholeEnergy) {
        let health = self.health;
        self.health = player::health::State {
            energy: player::health::EnergyAmount {
                whole,
                fraction: health.energy.fraction,
            },
            ..health
        };
    }
}

pub(super) fn set_station_head(
    actors: &mut actors::population::roster::StationActors,
    &head: &actors::population::roster::HeadActor,
) {
    use actors::population::roster::StationActor;
    let rest = actors.room_actors().copied().map(StationActor::Room);
    let roster = core::iter::once(StationActor::Head(Box::new(head)))
        .chain(rest)
        .collect();
    actors.replace(roster).unwrap();
}

#[test]
fn the_played_checkpoint_restores_the_room_video_clock() {
    use crate::production::{ProductionContent, System};
    use crate::{ModeState, VideoState};

    let mut video = super::room_video::RoomVideo::default();
    video.show_clock(super::clock_picture::ClockPicture {
        prepared: ::std::vec::Vec::from([[1, 2, 3, 4, 0]]),
        published: ::std::vec::Vec::from([[5, 6, 7, 8, 1]]),
    });
    let world = crate::State {
        mode: Some(ModeState::Played(Box::new(state(Vec::new())))),
        video: Some(VideoState::Room(Box::new(video))),
        ..crate::State::default()
    };
    let bytes = crate::exact::checkpoint::save_world(&world).unwrap();
    let restored = crate::exact::checkpoint::restore_seed(
        &ProductionContent::default(),
        &bytes,
        types::set_of([System::Scene]),
    )
    .unwrap();
    assert_eq!(restored.as_ref(), &world);
}

#[test]
fn checkpoint_keeps_semantic_light_independent_of_held_registers() {
    use crate::production::{ProductionContent, System};
    use crate::{ModeState, VideoState};
    use render::light::{Level, ScreenLight};

    let mut video = super::room_video::RoomVideo::default();
    crate::exact::light::publish(&mut video.video, ScreenLight::FULL);
    let mut current = crate::State {
        mode: Some(ModeState::Played(Box::new(state(Vec::new())))),
        video: Some(VideoState::Room(Box::new(video))),
        ..crate::State::default()
    };
    let restore = |bytes: &canonical::CheckpointBytes| {
        crate::exact::checkpoint::restore_seed(
            &ProductionContent::default(),
            bytes,
            types::set_of([System::Scene]),
        )
        .unwrap()
    };
    let semantic = ScreenLight::Lit(Level::BLACK);
    current
        .video
        .as_mut()
        .unwrap()
        .room_mut()
        .unwrap()
        .published_light = Some(semantic);
    let restored = restore(&crate::exact::checkpoint::save_world(&current).unwrap());
    assert_eq!(restored.as_ref(), &current);
    let restored_video = restored.video.as_ref().unwrap().room().unwrap();
    assert_eq!(restored_video.published_light(), Some(semantic));
    assert_eq!(
        crate::exact::light::read(&restored_video.video.committed),
        Some(ScreenLight::FULL)
    );
}

fn approaching_shutter(base: &player::State) -> player::State {
    let movement = base.movement;
    let prior_pose = movement.pose;
    let pose = player::pose::Pose {
        facing: types::Facing::Right,
        ..prior_pose
    };
    let position = movement.position;
    let prior_run = movement.run;
    let approaching = player::movement::Samus {
        pose,
        position: Pair {
            x: types::fixed(Wrapping(67), 0),
            ..position
        },
        run: player::movement::Run {
            way: types::Side::Right,
            speed: types::fixed(Wrapping(2), 0),
            ..prior_run
        },
        ..movement
    };
    with_starting_pose(base, approaching)
}

#[derive(PartialEq, Eq)]
struct ShutterObservation {
    clicks: Vec<sound::EffectOffer>,
    position_x: types::Fixed,
}

impl core::fmt::Debug for ShutterObservation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("")
            .field(&self.clicks)
            .field(&self.position_x)
            .finish()
    }
}

fn advance_shutter(
    production: &mut crate::production::Production,
    frame: Frame,
) -> ShutterObservation {
    let output = production
        .advance(crate::production::SceneFrame::Played(frame.into()).into())
        .unwrap();
    let room_output = output
        .scene
        .and_then(crate::production::SceneOutputs::played)
        .expect("expected selected room output");
    ShutterObservation {
        clicks: room_output
            .room
            .effects
            .iter()
            .map(|offer| sound::EffectOffer::new(offer.cue, offer.occasion))
            .collect(),
        position_x: room_output.room.movement.unwrap().position_after_moves.x,
    }
}

#[test]
fn selected_population_commits_the_supplementary_turn_once() {
    let fixture = actors::PopulationEntry {
        family: actors::ActorFamily::Shutter,
        place: Pair {
            x: Wrapping(80),
            y: Wrapping(108),
        },
    };
    let SupplementaryFixture {
        mut room,
        mut video,
        content,
    } = supplementary_fixture(Some(fixture));
    let progress = Progress::default();
    let rules = rules();
    let clock = clock();
    room.load_whole_at_seed(
        (&mut video, clock, &progress),
        types::DoorwayId(0),
        (&content, &rules),
    )
    .unwrap();
    assert_eq!(room.station.supplementary.blocking().len(), 1);
    let approaching = State {
        samus: approaching_shutter(&room.samus),
        ..with_doors(room, Doors::Play)
    };
    let at = approaching.samus.movement.position.x;

    let inputs = inputs(types::button::RIGHT);
    let passing = passing();
    let hud = hud_frame();
    let cut = |given| Frame {
        inputs: given,
        passing: &passing,
        hud: &hud,
    };
    let admit = |candidate_room, candidate_video, candidate_content| {
        crate::production::RoomAdmission::new(candidate_content, rules.clone())
            .unwrap()
            .admit(RoomSnapshot {
                room: candidate_room,
                video: Box::new(candidate_video),
                cartridge: None,
                clock,
                progress: progress.clone(),
            })
            .unwrap()
    };
    let mut live = admit(approaching.clone(), video.clone(), content.clone());
    let incomplete = {
        let base = content;
        let paces = player::appearance::AppearanceContent::paces(&base.appearance).clone();
        let &pulse_colours = player::appearance::AppearanceContent::pulse_colours(&base.appearance);
        Content {
            appearance: AppearanceContent::new(Vec::new(), paces, pulse_colours).unwrap(),
            ..base
        }
    };
    let mut refused = admit(approaching, video, incomplete);
    let before = refused.save().unwrap();
    assert_ne!(
        refused
            .advance(crate::production::SceneFrame::Played(cut(&inputs).into()).into())
            .err(),
        None,
        "the refused production must refuse the cut"
    );
    assert_eq!(refused.save().unwrap(), before);
    let saved = live.save().unwrap();
    let mut restored = live.restore_from(&saved).unwrap();
    let door_sound =
        sound::EffectOffer::new(sound::CueId::Door, sound::EffectOccasion::ShutterOpening);
    let expected = || ShutterObservation {
        clicks: Vec::from([door_sound]),
        position_x: at,
    };
    assert_eq!(advance_shutter(&mut live, cut(&inputs)), expected());
    assert_eq!(advance_shutter(&mut restored, cut(&inputs)), expected());
    assert_eq!(live.save().unwrap(), restored.save().unwrap());
    let opened = live.save().unwrap();
    let mut reopened = live.restore_from(&opened).unwrap();
    let ShutterObservation {
        clicks,
        position_x: to,
    } = advance_shutter(&mut reopened, cut(&inputs));
    assert_eq!(clicks, []);
    assert_eq!(at, types::px(Wrapping(67)));
    assert_eq!(
        to,
        types::fixed(Wrapping(67), 0xC000),
        "{to:?} stands at the former Shutter"
    );
}

#[test]
fn ordinary_loading_distinguishes_empty_and_unknown_populations() {
    let fixture = actors::PopulationEntry {
        family: actors::ActorFamily::Other {
            species: actors::Species(7),
            parameters: [0, 0],
        },
        place: Pair {
            x: Wrapping(80),
            y: Wrapping(108),
        },
    };
    let SupplementaryFixture {
        room: mut control,
        video: mut control_video,
        content: control_content,
    } = supplementary_fixture(None);
    let SupplementaryFixture {
        room: mut unknown,
        video: mut unknown_video,
        content: unknown_content,
    } = supplementary_fixture(Some(fixture));
    let progress = Progress::default();
    let rules = rules();
    control
        .load_whole_at_seed(
            (&mut control_video, clock(), &progress),
            types::DoorwayId(0),
            (&control_content, &rules),
        )
        .unwrap();
    assert_eq!(
        control.station.supplementary,
        actors::SupplementaryActors::empty()
    );
    assert_eq!(
        unknown
            .load_whole_at_seed(
                (&mut unknown_video, clock(), &progress),
                types::DoorwayId(0),
                (&unknown_content, &rules),
            )
            .err(),
        Some(super::Fault::RoomLoad(
            rooms::RoomLoadRefusal::FamilyNotTaken
        ))
    );
}

#[test]
fn room_loading_uses_ceres_defeat_before_placing_actors_or_haze() {
    use crate::production::shaft_entry::Haze;
    use rooms::loader::HazePlacement;
    use types::{Area, BossKind};

    let mut progress = Progress::default();
    progress.defeated[Area::Brinstar].insert(BossKind::MainBoss);
    progress.defeated[Area::Ceres].insert(BossKind::MiniBoss);
    let ridley = actors::PopulationEntry {
        family: actors::ActorFamily::Ridley,
        place: Pair {
            x: Wrapping(80),
            y: Wrapping(108),
        },
    };
    let load = |area, haze, actor, saved_progress| {
        let SupplementaryFixture {
            room: mut state,
            mut video,
            mut content,
        } = supplementary_fixture(actor);
        state.station.enter_stage(Stage::Escape);
        let mut plans = content.loader.into_plans();
        let plan = plans.rooms.get_mut(&state.passage.room.id).unwrap();
        plan.area = area;
        plan.usual.haze = haze;
        content.loader = plans.prepare();
        state
            .load_whole_at_seed(
                (&mut video, clock(), saved_progress),
                types::DoorwayId(0),
                (&content, &rules()),
            )
            .unwrap();
        state
    };

    let placed = load(Area::Ceres, HazePlacement::Ceres, Some(ridley), &progress);
    assert_eq!(placed.passage.room.entry.haze, Haze::Ordinary);
    assert_eq!(placed.station.stage, Stage::Calm);
    assert_ne!(
        placed.station.actors.last_ridley(),
        None,
        "placed.station.actors.last_ridley() must not be None"
    );

    let escaping = load(Area::Ceres, HazePlacement::Ceres, None, &progress);
    assert_eq!(escaping.passage.room.entry.haze, Haze::Ordinary);
    assert_eq!(escaping.station.stage, Stage::Escape);

    let mut defeated = progress.clone();
    defeated.defeated[Area::Ceres].insert(BossKind::MainBoss);
    let cleared = load(Area::Ceres, HazePlacement::Ceres, Some(ridley), &defeated);
    assert_eq!(cleared.passage.room.entry.haze, Haze::Red);
    assert_eq!(
        cleared.station.actors.last_ridley(),
        None,
        "cleared.station.actors.last_ridley() must be None"
    );

    let elsewhere = load(Area::Brinstar, HazePlacement::None, None, &defeated);
    assert_eq!(elsewhere.passage.room.area, Area::Brinstar);
    assert_eq!(elsewhere.passage.room.entry.haze, Haze::Absent);
}

struct SupplementaryFixture {
    room: State,
    video: super::room_video::RoomVideo,
    content: Content,
}

fn supplementary_fixture(fixture: Option<actors::PopulationEntry>) -> SupplementaryFixture {
    let base_content = content();
    let room = grounded();
    let mut plans = base_content.loader.into_plans();
    plans
        .her
        .beams
        .insert(rooms::loader::BeamColours {
            switched_on: types::Set::default(),
            colours: render::SeenColours::BLACK,
        })
        .unwrap();
    let _ = plans.tilesets.insert(
        rooms::loader::TilesetId(0),
        rooms::loader::Tileset {
            colours: render::TileColours(repeat(render::RowColours(repeat(render::Colour::BLACK)))),
        },
    );
    plans
        .rooms
        .get_mut(&room.passage.room.id)
        .unwrap()
        .usual
        .population
        .extend(fixture);
    let content = Content {
        loader: plans.prepare(),
        ..base_content
    };
    SupplementaryFixture {
        room,
        video: super::room_video::RoomVideo::default(),
        content,
    }
}

#[test]
fn a_late_seed_refusal_keeps_the_previous_room_and_video_for_retry() {
    let vent = actors::PopulationEntry {
        family: actors::ActorFamily::Vent(actors::vent::VentMount::Facing(
            actors::vent::puff::VentFacing::Up,
        )),
        place: Pair {
            x: Wrapping(80),
            y: Wrapping(108),
        },
    };
    let SupplementaryFixture {
        room: mut state,
        mut video,
        content: rejected,
    } = supplementary_fixture(Some(vent));
    state.passage.map_room.cell.y = 93;
    state.passage.room.enemies.push(types::Hitbox {
        centre: Pair {
            x: Wrapping(10),
            y: Wrapping(20),
        },
        radius: Pair {
            x: Wrapping(2),
            y: Wrapping(3),
        },
    });
    let before = state.clone();
    let original_video = video.clone();
    let load = |candidate_state: &mut State,
                candidate_video: &mut super::room_video::RoomVideo,
                content| {
        candidate_state.load_whole_at_seed(
            (candidate_video, clock(), &Progress::default()),
            types::DoorwayId(0),
            (content, &rules()),
        )
    };
    assert_eq!(
        load(&mut state, &mut video, &rejected).err(),
        Some(Fault::FamiliesDrawAtSeed)
    );
    assert_eq!(state, before);
    assert_eq!(video, original_video);
    let accepted = supplementary_fixture(None).content;
    let mut control = before;
    let mut control_video = original_video;
    load(&mut control, &mut control_video, &accepted).unwrap();
    load(&mut state, &mut video, &accepted).unwrap();
    assert_eq!(state, control);
    assert_eq!(video, control_video);
    assert_eq!(state.passage.map_room.cell, Pair { x: 0, y: 1 });
    assert_eq!(state.passage.map_room.blocks, Pair { x: 16, y: 16 });
    assert_eq!(
        state.passage.room.entered_through,
        Some(types::DoorwayId(0))
    );
    assert_eq!(state.passage.room.enemies, []);
}
