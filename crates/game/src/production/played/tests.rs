use super::passage::Timing;
use super::{
    Content, Fault, Figure, HudFrame, Inputs, Outputs, Palettes, Passing, Progress, RoomDisplay,
    RoomVideo, Rules, State, UnproducedInput, arrival, frame, front_end, passage, station,
};
use crate::production::FigureClip;
use crate::production::RoomSnapshot;
use crate::production::animation::AppearanceContent;
use crate::production::content::MovementContent;
use crate::production::played::frame::RoomTurnFrame;
use crate::production::played::{CameraFrame, Frame};
use crate::production::room_loading::{LoadFault, Rooms};
use crate::production::tests::{fixtures, terrain_cells};
use crate::production::{Bus, Production, ProductionFault, RoomAdmission, SceneFrame, Unsupported};
use ::camera::{RememberedPosition, ViewPosition};
use ::hud;
use actors::door::CeresDoor;
use actors::population::stage::Stage;
use core::num::Wrapping;
use data::assets::art::Tile;
use data::assets::ridley_ribs;
use data::assets::samus::PoseContent;
use hud::{
    CancelButton, CountdownRuns, FrameCount, HudPictures, SamusMap, SelectButton, StockAtStart,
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

    let room = shaft_entry_view(state(Vec::new()));
    let mut absent_video = super::room_video::RoomVideo::default();
    let prior = Scroll { x: 7, y: 9 };
    absent_video.show_picture(render::level_lines::BackgroundPicture {
        anchor: Some(ShaftAnchor(Scroll { x: 16, y: 32 }.pixels())),
        prepared: prior.pixels(),
        ..absent_video.picture
    });
    absent_video.video.batch.registers.set_back_scroll(prior);
    let mut quiet_video = absent_video.clone();

    let unchanged = room.prepare_back_scroll(&mut absent_video, None);
    absent_video.back_scroll(unchanged, Held, super::RoomDisplay::Encode);
    let changed = room.prepare_back_scroll(
        &mut quiet_video,
        Some(Effects {
            front: NO_OFFSET,
            back: NO_OFFSET,
            actor_shake: ActorShake::Unasked,
        }),
    );
    quiet_video.back_scroll(changed, Held, super::RoomDisplay::Encode);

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

fn shaft_entry_view(placed: State) -> State {
    let passage = placed.passage;
    let room = passage.room;
    let entry = room.entry;
    let view = entry.view;
    State {
        passage: passage::State {
            room: super::passage::Room {
                entry: crate::production::shaft_entry::State {
                    view: crate::production::shaft_entry::View {
                        room: rooms::shaft_entry::view::SHAFT_ENTRY_VIEW,
                        ..view
                    },
                    ..entry
                },
                ..room
            },
            ..passage
        },
        ..placed
    }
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
        version: session::progress::Version::Default,
        id: data::assets::world::rooms::CERES_ELEVATOR_ROOM,
        area: types::Area::Ceres,
        entered_through: None,
        tileset: None,
        entry: crate::production::shaft_entry::State::default(),
        blocks: tilemap::State {
            cells: terrain_cells(
                16,
                Vec::from_iter(std::iter::repeat_n(types::room_cell::CellKind::Air, 256)),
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

pub(in crate::production) fn state(doors: Vec<CeresDoor>) -> State {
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
            drawn_controls: player::controls::DrawnControls::default(),
            travelled: player::movement::TravelledDistances::default(),
            movement,
            appearance: player::appearance::Appearance::initialized(
                types::WholeEnergy::new(99).unwrap(),
            ),
            figure: figure(),
        },
        camera: ::camera::Camera::initialise(view, RememberedPosition(movement.position)),
        exposure: ::camera::ExposureState::filled(view),
        passage: first_passage(),
        palette: Palettes {
            current: render::Palette::BLACK,
            target: render::Palette::BLACK,
        },
        health: full_health(),
        hud: blank_hud(),
        station: calm_station(doors, stage),
        quake: effects::quake::State {
            phase: effects::quake::QuakePhase(0),
            shake: None,
        },
        arrival: arrival::State::PLAYING,
    }
}

fn first_passage() -> passage::State {
    passage::State {
        doors: Doors::Play,
        station: types::StationId(0),
        room: room(),
        map_room: hud::Room {
            cell: Pair { x: 0, y: 0 },
            blocks: Pair { x: 0, y: 0 },
        },
    }
}

fn full_health() -> player::health::State {
    player::health::State {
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
    }
}

pub(in crate::production) fn blank_hud() -> hud::HudState {
    hud::HudState {
        countdown: hud::Countdown::Dormant,
        grid: hud::HudGrid::filled(hud::Tile::new(
            types::Look::default(),
            hud::ColourSet::new(0).unwrap(),
        )),
        shown: hud::Shown::default(),
        selection: hud::Selection::None,
        explored: hud::MapCellSet::default(),
        mini_map: hud::MiniMapPower::On,
    }
}

fn calm_station(doors: Vec<CeresDoor>, stage: Stage) -> station::State {
    station::State {
        warning_wait: None,
        contacts: None,
        supplementary: actors::SupplementaryActors::empty(),
        actors: actors::population::roster::StationActors::new(
            doors
                .into_iter()
                .map(actors::population::roster::RoomActor::Door)
                .map(actors::population::roster::StationActor::Room)
                .collect(),
        )
        .unwrap(),
        pad_cover: crate::production::shaft::GONE,
        escape_shaft: None,
        stage,
    }
}

pub(super) fn quiet_snapshot(
    room: &State,
    video: &super::room_video::RoomVideo,
    progress: &Progress,
) -> RoomSnapshot {
    RoomSnapshot {
        room: room.clone(),
        video: Box::new(video.clone()),
        cartridge: None,
        clock: clock(),
        progress: progress.clone(),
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

pub(in crate::production) fn inputs(held: types::Buttons) -> Inputs {
    physical_inputs(held, held)
}

fn physical_inputs(held: types::Buttons, pressed: types::Buttons) -> Inputs {
    Inputs {
        held,
        pressed,
        physical: Some(frame::PhysicalControls {
            sample: player::controls::ControllerSample {
                held: fixture_buttons(held),
                pressed: fixture_buttons(pressed),
            },
            bindings: types::save_files::default_controls(),
        }),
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

fn fixture_buttons(actions: types::Buttons) -> Set<types::ControllerButton> {
    use types::{ControllerButton, button};
    Set::from_fn(|key| {
        let action = match key {
            ControllerButton::A => button::JUMP,
            ControllerButton::B => button::RUN,
            ControllerButton::X => button::SHOOT,
            ControllerButton::L => button::AIM_DOWN,
            ControllerButton::R => button::AIM_UP,
            ControllerButton::Left => button::LEFT,
            ControllerButton::Right => button::RIGHT,
            ControllerButton::Up => button::UP,
            ControllerButton::Down => button::DOWN,
            ControllerButton::Y | ControllerButton::Start | ControllerButton::Select => {
                types::Buttons::default()
            }
        };
        actions.has_any(action)
    })
}

pub(in crate::production) fn hud_frame() -> HudFrame {
    HudFrame {
        buttons: hud::ItemButtons {
            select: SelectButton::NotPressed,
            cancel: CancelButton::NotPressed,
        },
        stock_at_start: StockAtStart {
            counts: enum_map::EnumMap::default(),
            equipped: types::Set::default(),
        },
        map_collected: ::hud::AreaMap::Uncollected,
        countdown: CountdownRuns::MaintainCountdown,
    }
}

pub(in crate::production) fn content() -> Content {
    content_with(&data::assets::samus::palettes::SamusPalettes::default())
}

fn plain_version() -> data::assets::world::Version {
    use data::assets::world::{Back, RoomSetup, Version};
    Version {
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
    }
}

pub(super) fn plain_burst_art() -> super::shaft::BurstArt {
    let picture = data::assets::room_effects::Picture {
        hold: core::num::NonZeroU16::MIN,
        sprites: data::spritemap::Spritemap::default(),
    };
    super::shaft::BurstArt::new(data::assets::room_effects::ShaftBurst {
        smoke: repeat(picture.clone()),
        small_explosion: repeat(picture),
    })
    .unwrap()
}

pub(super) fn world() -> data::assets::world::World {
    use data::assets::world::{DoorwayRow, RoomRow, World};
    let here = data::assets::world::rooms::CERES_ELEVATOR_ROOM;
    let entry = types::DoorwayId(0);
    World::new(
        Vec::from([RoomRow {
            key: here,
            value: world_room(),
        }]),
        Vec::from([DoorwayRow {
            key: entry,
            value: world_entry(here, entry),
        }]),
    )
    .unwrap()
}

fn world_room() -> data::assets::world::Room {
    use data::assets::world::{ItemLighting, MapPlace, Room};
    Room {
        name: "Ceres Elevator Room".to_owned(),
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
        default: plain_version(),
    }
}

fn world_entry(
    here: rooms::loader::RoomId,
    entry: types::DoorwayId,
) -> data::assets::world::Doorway {
    use data::assets::world::{
        self, Arrival, Destination, DoorRule, Doorway, Heading, ScreenCoordinate,
    };
    Doorway {
        escape_route: rooms::doors::EscapeRoute::Elsewhere,
        destination: Destination::Room {
            room: here,
            doorway: entry,
        },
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
    }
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

mod actor_restore;
#[path = "../../../../clean/actors/tests/door_fixture/mod.rs"]
mod door_fixture;
mod encounter;
mod front_scroll;
#[path = "../../../../clean/actors/tests/pad_fixture/mod.rs"]
mod pad_fixture;
#[path = "../../../../clean/actors/tests/ridley_content/mod.rs"]
mod ridley_content;
#[path = "../../../../clean/actors/tests/ridley_fixture/mod.rs"]
mod ridley_fixture;
mod scroll;
pub(in crate::production) mod sound_admission;
pub(super) mod sprite_budget;
#[path = "../../../../clean/actors/tests/vent_fixture/mod.rs"]
mod vent_fixture;

fn depths() -> data::assets::actors::DrawingDepths {
    data::assets::actors::DrawingDepths {
        overlay: render::sprite::SpriteActorDepth::new(2).unwrap(),
        vent: render::sprite::SpriteActorDepth::new(5).unwrap(),
        ridley: render::sprite::SpriteActorDepth::new(5).unwrap(),
    }
}

pub(in crate::production) fn held_door(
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
        starts: crate::content::fixtures::starts(),
        tilesets: data::assets::tilesets::Tilesets::default(),
        actors: crate::content::fixtures::actors(),
        samus: data::assets::samus::palettes::SamusPalettes::default(),
        slopes: data::level::slope::Slopes::default(),
        reactions: data::blocks::Reactions::default(),
    }
}

fn room_bank() -> sound::EffectBank {
    use sound::{
        CueAllowance::{Fifteen, One, Six},
        CueId::{
            BackgroundSilence, Beam, BeamImpact, Door, Footstep, Hurt, Land, LowEnergyWarning,
            SamusSilence, ShaftExplosion, SpinEnded,
        },
        EffectBankRow,
        EffectOccasion::{ShutterOpening, Usual},
        SoundGroup::{Action, Ambient, Contact},
    };
    sound::EffectBank::new(&[
        EffectBankRow::new(Beam, Action, Usual, Fifteen),
        EffectBankRow::new(BeamImpact, Ambient, Usual, Six),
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
    let poses = distinct_poses();
    let rooms = rooms();
    Content {
        effect_bank: room_bank(),
        loader: loader(&rooms),
        ceres_colours: crate::content::loader::ceres_colours(&rooms.actors),
        beacon: rooms.actors.beacon.effect().unwrap(),
        samus_uploads: None,
        ridley_picture: None,
        cartridge_format: crate::exact::save_files::Format::test_format(),
        clock_figures: clock_figures(),
        standing: None,
        shaft_track: None,
        graphics: None,
        jump_dust_art: None,
        depths: depths(),
        door_program: door_fixture::reference(),
        vent_content: vent_fixture::vent_content(),
        pad_program: pad_fixture::reference(),
        overlay_program: first_overlay(),
        shaft_burst_art: None,
        movement: plain_movement(&poses),
        appearance: looping_appearance(poses, palettes),
        colour_groups: data::assets::hud::PassageColourGroups {
            groups: repeat(rooms::doors::ColourGroup::Other),
        },
        rooms,
        hud: hud_pictures(),
        opening_hud: None,
        map: SamusMap::default(),
        start: station_start(),
        ridley: ridley_content(),
        ridley_flyby_art: None,
        ridley_ribs_art: Some(ribs_art()),
        warning: None,
        encounter: None,
    }
}

fn distinct_poses() -> Vec<player::pose::Pose> {
    let map = data::assets::samus::map::MAP;
    map.iter()
        .enumerate()
        .filter(|&(at, entry)| map.iter().position(|first| first.key == entry.key) == Some(at))
        .map(|(_, entry)| entry.key)
        .collect::<Vec<player::pose::Pose>>()
}

fn first_overlay() -> actors::shaft::overlay::OverlayProgram {
    actors::shaft::overlay::OverlayProgram::new(
        actors::shaft::look::FigureId(1),
        types::program::Frames::ONE,
    )
}

fn plain_movement(poses: &[player::pose::Pose]) -> MovementContent {
    MovementContent::new(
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
    .unwrap()
}

fn looping_appearance(
    poses: Vec<player::pose::Pose>,
    palettes: &data::assets::samus::palettes::SamusPalettes,
) -> AppearanceContent {
    AppearanceContent::new(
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
            boosted: enum_map::EnumMap::from_array(std::array::repeat(player::appearance::Pace(
                Vec::new(),
            ))),
        },
        crate::production::pulse_colours(palettes),
    )
    .unwrap()
}

fn station_start() -> scenes::arrival::Start {
    scenes::arrival::Start {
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
    let figure = data::spritemap::Spritemap {
        entries: Vec::from([data::spritemap::SpritemapEntry::default()]),
    };
    data::assets::countdown::Figures {
        frame: figure.clone(),
        digits: repeat(figure),
    }
}

pub(in crate::production) fn hud_pictures() -> HudPictures {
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

pub(in crate::production) fn rules() -> Rules {
    Rules {
        sprites: render::budget::Rules::REFERENCE,
        movement: player::movement::MovementRules::default(),
        appearance: player::appearance::AppearanceRules::VANILLA,
        camera: ::camera::Rules::REFERENCE,
        doors: rooms::doors::Rules::default(),
        health: player::health::HealthRules::REFERENCE,
        hud: hud::Rules::reference(),
        ceres: actors::population::rules::Rules::default(),
        encounter: crate::content::encounter::Settings::default(),
        arrival: scenes::arrival::Rules::REFERENCE,
    }
}

pub(super) fn play(
    state: &mut State,
    held: types::Buttons,
    ceres: Stage,
) -> Result<Outputs, Fault> {
    play_with(state, &mut clock(), &content(), FrameAt { held, ceres })
}

#[derive(Clone, Copy)]
pub(super) struct FrameAt {
    pub(super) held: types::Buttons,
    pub(super) ceres: Stage,
}

pub(super) fn play_with(
    state: &mut State,
    clock: &mut frame::State,
    content: &Content,
    frame_at: FrameAt,
) -> Result<Outputs, Fault> {
    let FrameAt { held, ceres } = frame_at;
    let mut room_video = super::room_video::RoomVideo::default();
    let mut progress = Progress::default();
    state.station.enter_stage(ceres);
    state.step(RoomTurnFrame {
        room_video: &mut room_video,
        clock,
        progress: &mut progress,
        turn: Frame {
            inputs: &inputs(held),
            passing: &passing(),
            hud: hud_frame(),
        },
        content,
        rules: &rules(),
        display: RoomDisplay::Encode,
    })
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

pub(in crate::production) fn passing() -> Passing {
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
    fn new(clock: frame::State, state: State) -> Self {
        let room_video = RoomVideo::default();
        let progress = Progress::default();
        Self {
            state,
            progress,
            room_video,
            clock,
        }
    }

    fn play(&mut self, inputs: &Inputs, passing: &Passing, content: &Content) -> Outputs {
        self.state
            .step(RoomTurnFrame {
                room_video: &mut self.room_video,
                clock: &mut self.clock,
                progress: &mut self.progress,
                turn: Frame {
                    inputs,
                    passing,
                    hud: hud_frame(),
                },
                content,
                rules: &rules(),
                display: RoomDisplay::Encode,
            })
            .unwrap()
    }
}

#[test]
fn each_falling_frame_leaves_the_camera_at_samus_new_remembered_centre() {
    let mut fixture = RoomFixture::new(clock(), falling());
    let content = content();
    let input = inputs(types::Buttons::default());
    for fall in [
        types::fixed(Wrapping(101), 0x4000),
        types::fixed(Wrapping(102), 0x9C00),
    ] {
        let before = fixture.state.samus.movement.position;
        assert_eq!(fixture.state.camera.seen(), before);
        let _ = fixture.play(&input, &passing(), &content);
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
    let mut fixture = RoomFixture::new(initial_clock, state(Vec::new()));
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
        let _ = fixture.play(&input, &passing(), &content);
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

    let mut fixture = RoomFixture::new(
        clock(),
        with_doors(
            state(Vec::new()),
            doors_at(rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14))),
        ),
    );
    let content = content();
    let _ = fixture.play(&inputs(Buttons::default()), &held_passage(), &content);
    assert_eq!(
        fixture.state.passage.doors,
        doors_at(rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14)))
    );
    assert_eq!(fixture.state.samus.last_draw_jump, JumpButton::Up);

    let _ = fixture.play(&inputs(JUMP), &completing_passage(), &content);
    assert_eq!(fixture.state.passage.doors, Doors::Play);
    assert_eq!(fixture.state.samus.last_draw_jump, JumpButton::Up);
    assert_eq!(fixture.state.samus.movement.jump_held.frames.0, 0);

    let input = physical_inputs(JUMP, Buttons::default());
    let _ = fixture.play(&input, &passing(), &content);
    assert_eq!(fixture.state.samus.last_draw_jump, JumpButton::Held);
    assert_eq!(fixture.state.samus.movement.jump_held.frames.0, 0);
}

fn with_starting_pose(base: &player::State, movement: player::movement::Samus) -> player::State {
    let pose = movement.pose;
    let figure = base.figure;
    let unchanged = *base;
    player::State {
        movement: player::movement::Samus {
            choices: player::movement::Choices::starting_in(pose),
            ..movement
        },
        figure: Figure { pose, ..figure },
        ..unchanged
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
        Vec::from_iter(
            std::iter::repeat_n(types::room_cell::CellKind::Air, 16 * 8).chain(
                std::iter::repeat_n(types::room_cell::CellKind::Solid, 16 * 8),
            ),
        ),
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
        self.pad_cover = pad;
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

    let mut fixture = RoomFixture::new(clock(), grounded());
    let _ = fixture.play(&inputs(JUMP), &passing(), &content());
    let samus = &fixture.state.samus.movement;
    assert_eq!(samus.pose.action, Action::TakingOff);
    assert_eq!(samus.jump_held.frames.0, 1);
}

#[test]
fn armed_jump_is_spent_before_the_active_draw_counts() {
    use player::movement::{FrameBefore, JumpHeld};
    use player::pose::Action;
    use types::{Buttons, button::JUMP};

    let mut room = grounded();
    room.samus.movement.hold_jump(JumpHeld {
        frames: Wrapping(5),
        before: FrameBefore::Settled,
    });
    let mut fixture = RoomFixture::new(clock(), room);
    let input = physical_inputs(JUMP, Buttons::default());
    let _ = fixture.play(&input, &passing(), &content());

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
    let base = state(Vec::new());
    let video = super::room_video::RoomVideo::default();
    let progress = Progress::default();
    let restore = |state: &State| {
        let saved = admission
            .save(&quiet_snapshot(state, &video, &progress))
            .unwrap();
        admission
            .restore(&saved)
            .map(|RoomSnapshot { room: restored, .. }| restored)
    };
    let mut kinds = base.passage.room.blocks.screens.kinds;
    kinds[1] = types::ScreenKind::Open;
    let size = base.passage.room.blocks.screens.size;
    let screens = tilemap::Screens { size, kinds };
    let camera = base.passage.room.camera.clone();
    let room = with_room_bounds(base, screens, camera.clone());
    assert_eq!(restore(&room).unwrap(), room);
    let narrow = tilemap::Screens {
        size: tilemap::ScreensSize::new(2, 1).unwrap(),
        kinds,
    };
    assert_eq!(
        restore(&with_room_bounds(room.clone(), narrow, camera)),
        Err(AdmissionFault::Played(Fault::CameraTurn))
    );
    assert_eq!(
        restore(&with_room_bounds(room, screens, moved_camera())),
        Err(AdmissionFault::Played(Fault::CameraTurn))
    );
}

#[test]
fn station_rejects_scoped_cartridges_and_binds_movement_before_item_buttons() {
    use crate::production::{RoomAdmission, SceneFrame};
    use player::controls::ControllerSample;
    use player::movement::JumpButton;
    use types::ControllerButton::R;
    use types::save_files::{Binding, Control, OpaqueValue, default_controls};

    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let work = passing();
    let mut pad = ControllerSample {
        held: Set::default(),
        pressed: Set::default(),
    };
    let mut unrecognized = default_controls();
    unrecognized[Control::Jump] = Binding::Unrecognized(OpaqueValue::Word(222));
    unrecognized[Control::ItemCancel] = Binding::Unrecognized(OpaqueValue::Word(111));
    let controls = refuse_unrecognized(&entry, unrecognized, pad, &work);
    pad.held.insert(R);
    for (map, expected_jump, expected_cancel) in [
        (controls, JumpButton::Held, CancelButton::Held),
        (default_controls(), JumpButton::Up, CancelButton::NotPressed),
    ] {
        let run = station_run(&entry, map);
        let mut resumed = run.restore_from(&run.save().unwrap()).unwrap();
        let station = resumed.station_turn(pad, &map).unwrap();
        assert_eq!(station.hud.buttons.cancel, expected_cancel);
        let frame = Frame {
            inputs: &station.inputs,
            hud: station.hud,
            passing: &work,
        };
        let _ = resumed
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        let RoomSnapshot { room, .. } = RoomAdmission::into_room(resumed).unwrap();
        assert_eq!(room.samus.last_draw_jump, expected_jump);
    }
}
fn refuse_unrecognized(
    entry: &crate::production::RoomAdmission,
    unrecognized: types::save_files::ControlBindings,
    pad: player::controls::ControllerSample,
    work: &Passing,
) -> types::save_files::ControlBindings {
    use crate::production::{ProductionFault, SceneFrame};
    use types::ControllerButton::R;
    use types::save_files::{Binding, Control};
    let mut controls = unrecognized;
    for refused in [Control::Jump, Control::ItemCancel] {
        let mut run = station_run(entry, controls);
        let before = run.save().unwrap();
        let input = SceneFrame::Station { pad, passing: work };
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
    controls
}

fn station_run(
    entry: &crate::production::RoomAdmission,
    controls: types::save_files::ControlBindings,
) -> crate::production::Production {
    use crate::exact::save_files::EncodedRun;
    let format = &entry.content().cartridge_format;
    let mut cartridge =
        front_end::Cartridge::power_on(format, &crate::production::save_files::fresh_battery());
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
    cartridge.state.activate(types::file_select::Slot::First);
    cartridge.state.hold_run(file);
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
}

#[test]
fn production_restores_a_room_and_advances_without_the_original_owner() {
    use crate::production::SceneFrame;

    let mut live = admitted_falling();
    let inputs = inputs(types::Buttons::default());
    let passing = passing();
    let hud = hud_frame();
    let frame = Frame {
        inputs: &inputs,
        passing: &passing,
        hud,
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

    let mut restored = restored_falling(&saved);
    assert_eq!(
        restored
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap(),
        outputs
    );
    assert_eq!(restored.save().unwrap(), expected);
}

fn played_scene() -> crate::production::SceneContent {
    crate::production::SceneContent::Played(Box::new(content()))
}

fn played_rules() -> crate::production::Rules {
    crate::production::Rules {
        played: Some(rules()),
        ..crate::production::Rules::default()
    }
}

fn restored_falling(saved: &crate::production::SavedProduction) -> crate::production::Production {
    crate::production::Production::restore(
        saved,
        crate::production::Content {
            scene: Some(played_scene()),
            ..crate::production::Content::default()
        },
        played_rules(),
    )
    .unwrap()
}

fn admitted_falling() -> crate::production::Production {
    let room = falling();
    crate::production::Production::admit_scene_state(
        crate::State {
            mode: Some(crate::ModeState::Played(Box::new(room))),
            frame_clock: Some(clock()),
            video: Some(crate::VideoState::Room(Box::default())),
            progress: Some(Progress::default()),
            ..crate::State::default()
        },
        played_scene(),
        played_rules(),
    )
    .unwrap()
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
    use crate::production::{Content, System};
    use crate::{ModeState, VideoState};

    let mut video = super::room_video::RoomVideo::default();
    video.show_clock(super::clock_picture::ClockPicture {
        prepared: super::clock_picture::tests::sample(1),
        published: super::clock_picture::tests::sample(2),
    });
    let world = crate::State {
        mode: Some(ModeState::Played(Box::new(state(Vec::new())))),
        video: Some(VideoState::Room(Box::new(video))),
        ..crate::State::default()
    };
    let bytes = crate::exact::checkpoint::save_world(&world).unwrap();
    let restored = crate::exact::checkpoint::restore_seed(
        &Content::default(),
        &bytes,
        types::set_of([System::Scene]),
    )
    .unwrap();
    assert_eq!(restored.as_ref(), &world);
}

#[test]
fn checkpoint_keeps_semantic_light_independent_of_held_registers() {
    use crate::production::{Content, System};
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
            &Content::default(),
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
        .record_published_light(semantic);
    let restored = restore(&crate::exact::checkpoint::save_world(&current).unwrap());
    assert_eq!(restored.as_ref(), &current);
    let restored_video = restored.video.as_ref().unwrap().room().unwrap();
    assert_eq!(restored_video.published_light(), Some(semantic));
    assert_eq!(
        crate::exact::light::read(&restored_video.video.committed),
        Some(ScreenLight::FULL)
    );
}

fn held_arrival(entry: &RoomAdmission) -> RoomSnapshot {
    use crate::production::{ArrivalSeed, flight_admission::ArrivalCarry};
    use render::light::ScreenLight;

    let initial = state(Vec::new());
    let seed = ArrivalSeed {
        arrival: ArrivalCarry {
            play_time: initial.play_time,
            language: types::options::Language::English,
            health: initial.health,
            quake: initial.quake,
            enemy_staging: Some(super::room_video::EnemyStaging::Cleared),
        },
        light: ScreenLight::FULL,
        colours: initial.palette,
        displayed: &render::Palette::BLACK,
    };
    let game = entry.seed_arrival(seed, clock()).unwrap();
    let mut snapshot = RoomAdmission::into_room(game).unwrap();
    snapshot
        .video
        .show_clock(super::clock_picture::ClockPicture {
            prepared: super::clock_picture::tests::sample(1),
            published: super::clock_picture::tests::sample(2),
        });
    assert_eq!(
        snapshot.video.published_light.replace(ScreenLight::BLACK),
        Some(ScreenLight::FULL)
    );
    snapshot
}

#[test]
fn a_fresh_receiver_preserves_the_arrival_clock_through_retry() {
    use render::light::ScreenLight;

    let fresh = || RoomAdmission::new(sprite_budget::with_station_start(), rules()).unwrap();
    let creator = fresh();
    let snapshot = held_arrival(&creator);
    let mut direct = creator.admit(snapshot.clone()).unwrap();
    let saved = direct.save().unwrap();
    assert_eq!(creator.save(&snapshot).unwrap(), saved);
    drop(creator);

    let receiver = fresh();
    let restored = receiver.restore(&saved).unwrap();
    assert_eq!(restored.video.clock_picture, snapshot.video.clock_picture);
    assert_eq!(restored.video.published_light, Some(ScreenLight::BLACK));
    assert_eq!(
        crate::exact::light::read(&restored.video.video.committed),
        Some(ScreenLight::FULL)
    );
    assert_eq!(restored, snapshot);
    let mut resumed = receiver.admit(restored).unwrap();
    assert_eq!(resumed, direct);
    assert_eq!(resumed.save().unwrap(), saved);

    check_arrival_retry(&mut resumed, &mut direct, &saved);
}

fn check_arrival_retry(
    resumed: &mut Production,
    direct: &mut Production,
    saved: &crate::production::SavedProduction,
) {
    let inconsistent = Inputs {
        held: types::button::SHOOT,
        ..inputs(types::Buttons::default())
    };
    for _ in 0..2 {
        assert_eq!(
            physical_cut(resumed, &inconsistent, &passing(), RoomDisplay::Encode).err(),
            Some(ProductionFault::Unsupported(Unsupported::Played(
                Fault::ControlActions
            )))
        );
        assert_eq!(resumed, direct);
        assert_eq!(&resumed.save().unwrap(), saved);
    }
    let expected = advance_clock_turn(direct).unwrap();
    assert_eq!(advance_clock_turn(resumed).unwrap(), expected);
    assert_eq!(resumed, direct);
    assert_eq!(resumed.save().unwrap(), direct.save().unwrap());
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
    let mut seeded = supplementary_fixture(Some(seed_entry(actors::ActorFamily::Shutter)));
    let progress = Progress::default();
    let entry = ShutterEntry {
        rules: rules(),
        clock: clock(),
        progress: progress.clone(),
    };
    load_at_seed(
        &mut seeded.room,
        &mut seeded.video,
        &progress,
        &seeded.content,
    )
    .unwrap();
    assert_eq!(seeded.room.station.supplementary.blocking().len(), 1);
    let approaching = State {
        samus: approaching_shutter(&seeded.room.samus),
        ..with_doors(seeded.room, Doors::Play)
    };
    let at = approaching.samus.movement.position.x;

    let inputs = inputs(types::button::RIGHT);
    let passing = passing();
    let hud = hud_frame();
    let cut = |given| Frame {
        inputs: given,
        passing: &passing,
        hud,
    };
    let video = seeded.video;
    let mut live = entry.admit(approaching.clone(), video.clone(), seeded.content.clone());
    let mut refused = entry.admit(approaching, video, without_clips(seeded.content));
    let before = refused.save().unwrap();
    assert_refuses(&mut refused, cut(&inputs));
    assert_eq!(refused.save().unwrap(), before);
    assert_opens_once(&mut live, cut(&inputs), at);
}

fn assert_opens_once(live: &mut crate::production::Production, frame: Frame, at: types::Fixed) {
    let saved = live.save().unwrap();
    let mut restored = live.restore_from(&saved).unwrap();
    let expected = ShutterObservation {
        clicks: Vec::from([sound::EffectOffer::new(
            sound::CueId::Door,
            sound::EffectOccasion::ShutterOpening,
        )]),
        position_x: at,
    };
    assert_eq!(advance_shutter(live, frame), expected);
    assert_eq!(advance_shutter(&mut restored, frame), expected);
    assert_eq!(live.save().unwrap(), restored.save().unwrap());
    let opened = live.save().unwrap();
    let mut reopened = live.restore_from(&opened).unwrap();
    assert_stays_open(&mut reopened, frame, at);
}

struct ShutterEntry {
    rules: Rules,
    clock: frame::State,
    progress: Progress,
}

impl ShutterEntry {
    fn admit(
        &self,
        room: State,
        video: super::room_video::RoomVideo,
        content: Content,
    ) -> crate::production::Production {
        crate::production::RoomAdmission::new(content, self.rules.clone())
            .unwrap()
            .admit(RoomSnapshot {
                room,
                video: Box::new(video),
                cartridge: None,
                clock: self.clock,
                progress: self.progress.clone(),
            })
            .unwrap()
    }
}

fn without_clips(base: Content) -> Content {
    let paces = base.appearance.content().paces.clone();
    let &pulse_colours = base.appearance.content().pulse_colours;
    Content {
        appearance: AppearanceContent::new(Vec::new(), paces, pulse_colours).unwrap(),
        ..base
    }
}

fn assert_refuses(refused: &mut crate::production::Production, frame: Frame) {
    assert_ne!(
        refused
            .advance(crate::production::SceneFrame::Played(frame.into()).into())
            .err(),
        None,
        "the refused production must refuse the cut"
    );
}

fn assert_stays_open(reopened: &mut crate::production::Production, frame: Frame, at: types::Fixed) {
    let ShutterObservation {
        clicks,
        position_x: to,
    } = advance_shutter(reopened, frame);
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
    let fixture = seed_entry(actors::ActorFamily::Other {
        species: actors::Species(7),
        parameters: [0, 0],
    });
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
    load_at_seed(
        &mut control,
        &mut control_video,
        &progress,
        &control_content,
    )
    .unwrap();
    assert_eq!(
        control.station.supplementary,
        actors::SupplementaryActors::empty()
    );
    assert_eq!(
        load_at_seed(
            &mut unknown,
            &mut unknown_video,
            &progress,
            &unknown_content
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
    let ridley = seed_entry(actors::ActorFamily::Ridley);

    let placed = escape_load(Area::Ceres, HazePlacement::Ceres, Some(ridley), &progress);
    assert_eq!(placed.passage.room.entry.haze, Haze::Ordinary);
    assert_eq!(placed.station.stage, Stage::Calm);
    assert_ne!(
        placed.station.actors.last_ridley(),
        None,
        "placed.station.actors.last_ridley() must not be None"
    );

    let escaping = escape_load(Area::Ceres, HazePlacement::Ceres, None, &progress);
    assert_eq!(escaping.passage.room.entry.haze, Haze::Ordinary);
    assert_eq!(escaping.station.stage, Stage::Escape);

    let mut defeated = progress.clone();
    defeated.defeated[Area::Ceres].insert(BossKind::MainBoss);
    let cleared = escape_load(Area::Ceres, HazePlacement::Ceres, Some(ridley), &defeated);
    assert_eq!(cleared.passage.room.entry.haze, Haze::Red);
    assert_eq!(
        cleared.station.actors.last_ridley(),
        None,
        "cleared.station.actors.last_ridley() must be None"
    );

    let elsewhere = escape_load(Area::Brinstar, HazePlacement::None, None, &defeated);
    assert_eq!(elsewhere.passage.room.area, Area::Brinstar);
    assert_eq!(elsewhere.passage.room.entry.haze, Haze::Absent);
}

fn escape_load(
    area: types::Area,
    haze: rooms::loader::HazePlacement,
    actor: Option<actors::PopulationEntry>,
    saved_progress: &Progress,
) -> State {
    let SupplementaryFixture {
        room: mut state,
        mut video,
        content: base,
    } = supplementary_fixture(actor);
    state.station.enter_stage(Stage::Escape);
    let mut plans = base.loader.into_plans();
    let id = state.passage.room.id;
    let plan = plans.rooms.remove(&id).unwrap();
    let usual = plan.usual;
    let _ = plans.rooms.insert(
        id,
        rooms::loader::RoomPlan {
            area,
            usual: rooms::loader::VersionPlan { haze, ..usual },
            ..plan
        },
    );
    let content = Content {
        loader: plans.prepare(),
        ..base
    };
    load_at_seed(&mut state, &mut video, saved_progress, &content).unwrap();
    state
}

fn moved_camera() -> ::camera::Room {
    ::camera::Room::new(
        tilemap::SCREEN_COUNT,
        Pair { x: 1, y: 1 },
        ::camera::Heights {
            while_not_rising: Wrapping(128),
            while_rising: Wrapping(112),
        },
    )
    .unwrap()
}

fn with_room_bounds(base: State, screens: tilemap::Screens, camera: ::camera::Room) -> State {
    let passage = base.passage;
    let room = passage.room;
    let blocks = room.blocks;
    State {
        passage: passage::State {
            room: super::passage::Room {
                blocks: tilemap::State { screens, ..blocks },
                camera,
                ..room
            },
            ..passage
        },
        ..base
    }
}

fn with_map_row(seeded: State, row: i32) -> State {
    let passage = seeded.passage;
    let map_room = passage.map_room;
    let cell = map_room.cell;
    State {
        passage: passage::State {
            map_room: hud::Room {
                cell: Pair { y: row, ..cell },
                ..map_room
            },
            ..passage
        },
        ..seeded
    }
}

const fn stray_enemy() -> types::Hitbox {
    types::Hitbox {
        centre: Pair {
            x: Wrapping(10),
            y: Wrapping(20),
        },
        radius: Pair {
            x: Wrapping(2),
            y: Wrapping(3),
        },
    }
}

const fn seed_entry(family: actors::ActorFamily) -> actors::PopulationEntry {
    actors::PopulationEntry {
        family,
        place: Pair {
            x: Wrapping(80),
            y: Wrapping(108),
        },
    }
}

fn load_at_seed(
    room: &mut State,
    video: &mut super::room_video::RoomVideo,
    progress: &Progress,
    content: &Content,
) -> Result<(), Fault> {
    room.load_seeded(
        types::DoorwayId(0),
        super::passage::Seeded {
            room_video: video,
            clock: clock(),
            progress,
            content,
            rules: &rules(),
        },
    )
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
        .samus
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
    let vent = seed_entry(actors::ActorFamily::Vent(actors::vent::VentMount::Facing(
        actors::vent::puff::VentFacing::Up,
    )));
    let SupplementaryFixture {
        room: seeded,
        mut video,
        content: rejected,
    } = supplementary_fixture(Some(vent));
    let mut state = with_map_row(seeded, 93);
    state.passage.room.enemies.push(stray_enemy());
    let before = state.clone();
    let original_video = video.clone();
    assert_eq!(
        load_at_seed(&mut state, &mut video, &Progress::default(), &rejected).err(),
        Some(Fault::SeedDraws)
    );
    assert_eq!(state, before);
    assert_eq!(video, original_video);
    let accepted = supplementary_fixture(None).content;
    let mut control = before;
    let mut control_video = original_video;
    load_at_seed(
        &mut control,
        &mut control_video,
        &Progress::default(),
        &accepted,
    )
    .unwrap();
    load_at_seed(&mut state, &mut video, &Progress::default(), &accepted).unwrap();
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

pub(super) fn ridley_versions() -> rooms::loader::LoaderContent {
    use data::assets::actors::{CERES_RIDLEY, EnemyGraphics, ZOOMER};
    use data::assets::world::{Conditional, World};
    use render::SpriteSet;
    use session::progress::Condition;

    let assets = rooms();
    let mut authored = assets.world.rooms().next().unwrap().clone();
    authored.value.default.enemies.push(EnemyGraphics {
        species: CERES_RIDLEY,
        row: SpriteSet::of::<1>(),
    });
    let alternate = data::assets::world::Version {
        enemies: Vec::from([
            EnemyGraphics {
                species: ZOOMER,
                row: SpriteSet::of::<3>(),
            },
            EnemyGraphics {
                species: CERES_RIDLEY,
                row: SpriteSet::of::<3>(),
            },
        ]),
        ..authored.value.default.clone()
    };
    authored.value.conditional.push(Conditional {
        condition: Condition::EnteredBy(types::DoorwayId(0)),
        version: alternate,
    });
    let world = World::new(
        Vec::from([authored]),
        assets.world.doorways().cloned().collect(),
    )
    .unwrap();
    loader(&Rooms { world, ..assets })
}

fn check_species_owners(content: &Content, owner: render::ColourOwner) {
    use session::progress::Version;
    let selected = |version| {
        content
            .loader
            .version_plan(rooms::loader::RoomVersion {
                room: data::assets::world::rooms::CERES_ELEVATOR_ROOM,
                version,
            })
            .unwrap()
    };
    let usual = selected(Version::Default);
    let other = selected(Version::Conditional(0));
    let ridley = usual.species.first().unwrap();
    let zoomer = other.species.first().unwrap().owner;
    assert_eq!(Some(ridley), other.species.get(1));
    assert_eq!(ridley.owner, owner);
    assert_ne!(zoomer, owner);
    assert_eq!(
        usual.owner_sets.sprite(zoomer),
        Err(render::NoOwnerSet(zoomer))
    );
}

impl passage::Room {
    fn select_version(&mut self, version: session::progress::Version) {
        self.version = version;
    }
}

#[test]
fn passage_checkpoint_keeps_the_species_assignment_of_the_selected_version() {
    use render::{ColourOwner, SpriteSet};
    use session::progress::Version;
    let content = Content {
        loader: ridley_versions(),
        ..content()
    };
    let owner = ColourOwner::Actor(content.ceres_colours.owners.ridley_species);
    check_species_owners(&content, owner);
    let mut played = state(Vec::new());
    let set = |room: &passage::Room| room.owner_sets(&content).unwrap().sprite(owner);
    played.passage.room.select_version(Version::Conditional(0));
    let saved = played.passage_checkpoint().unwrap();
    played.passage.room.select_version(Version::Default);
    assert_eq!(set(&played.passage.room), Ok(SpriteSet::of::<1>()));
    played.restore_passage(&saved).unwrap();
    assert_eq!(set(&played.passage.room), Ok(SpriteSet::of::<3>()));
    played.passage.room.select_version(Version::Conditional(1));
    assert_eq!(
        played.passage.room.owner_sets(&content).err(),
        Some(Fault::RoomLoad(
            rooms::loader::RoomLoadRefusal::UnknownVersion
        ))
    );
}

fn clock_world(
    source: &data::assets::world::World,
    id: rooms::loader::RoomId,
    condition: session::progress::Condition,
) -> data::assets::world::World {
    use data::assets::world::{Conditional, World};
    let mut destination = source.room(id).unwrap().clone();
    destination.conditional.push(Conditional {
        condition,
        version: destination.default.clone(),
    });
    World::new(
        Vec::from([data::assets::world::RoomRow {
            key: id,
            value: destination,
        }]),
        source.doorways().cloned().collect(),
    )
    .unwrap()
}

fn fixture_tilesets(value: data::assets::tilesets::Tileset) -> data::assets::tilesets::Tilesets {
    let key = data::assets::tilesets::BRINSTAR;
    data::assets::tilesets::Tilesets {
        sets: types::keyed::Table::new(Vec::from([types::keyed::Row { key, value }])).unwrap(),
        ..Default::default()
    }
}

fn clock_destination(content: Content, id: rooms::loader::RoomId) -> Content {
    use rooms::loader::{ConditionalVersion, VersionPlan};
    let condition = session::progress::Condition::EnteredBy(types::DoorwayId(0));
    let world = clock_world(&content.rooms.world, id, condition);
    let mut plans = content.loader.into_plans();
    let plan = plans.rooms.get_mut(&id).unwrap();
    let usual = plan.usual.clone();
    let owner_sets = render::OwnerSets {
        common: render::SpriteSet::of::<3>(),
        ..usual.owner_sets
    };
    plan.versions.push(ConditionalVersion {
        condition,
        plan: VersionPlan {
            owner_sets,
            ..usual
        },
    });
    let rooms = Rooms {
        world,
        tilesets: fixture_tilesets(crate::content::fixtures::tileset()),
        ..content.rooms
    };
    Content {
        rooms,
        loader: plans.prepare(),
        ..content
    }
}

fn with_running_clock(base: State) -> State {
    let countdown = hud::Countdown::Begun(hud::BegunCountdown {
        time_left: hud::TimeLeft::new(0, 32, 0).unwrap(),
        age: hud::CountdownAge::BEGUN,
        place: hud::CountdownPlace::new(Pair {
            x: 128 * 256,
            y: 128 * 256,
        })
        .unwrap(),
    });
    let hud = hud::HudState {
        countdown,
        ..base.hud
    };
    State { hud, ..base }
}

fn load_held(room: &mut State, video: &mut RoomVideo, content: &Content) {
    let normal = passing();
    let loading = Passing {
        timing: Timing {
            publishes: rooms::doors::PassagePublication::Held,
            ..normal.timing
        },
        ..normal
    };
    let _ = room
        .step(RoomTurnFrame {
            room_video: video,
            clock: &mut clock(),
            progress: &mut Progress::default(),
            turn: Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &loading,
                hud: hud_frame(),
            },
            content,
            rules: &rules(),
            display: RoomDisplay::Encode,
        })
        .unwrap();
}

#[test]
fn the_load_turn_prepares_the_destination_clock_and_holds_the_displayed_clock() {
    use rooms::doors::PassagePublication;
    use session::progress::Version;
    let SupplementaryFixture {
        room: base,
        mut video,
        content: original,
    } = supplementary_fixture(None);
    let content = clock_destination(original, base.passage.room.id);
    let mut room = with_doors(
        with_running_clock(base),
        doors_at(rooms::doors::Phase::BUILDING),
    );
    let picture = room
        .hud
        .countdown
        .passage_picture(hud::PassageDraws::Countdown);
    let old_sets = room.passage.room.owner_sets(&content).unwrap();
    let old = video
        .draw_clock(&content, picture, old_sets)
        .unwrap()
        .unwrap();
    video.install_clock(Some(old.clone()), PassagePublication::Publishes);
    load_held(&mut room, &mut video, &content);
    assert_eq!(room.passage.room.version, Version::Conditional(0));
    let sets = room.passage.room.owner_sets(&content).unwrap();
    let destination_clock = video.draw_clock(&content, picture, sets).unwrap().unwrap();
    assert_ne!(old, destination_clock);
    assert_eq!(video.clock_picture.published, old);
    assert_eq!(video.clock_picture.prepared, destination_clock);
    video.install_clock(None, PassagePublication::Publishes);
    assert_eq!(video.clock_picture.published, destination_clock);
}

pub(in crate::production) fn ordinary_clock_snapshot() -> RoomSnapshot {
    let mut room = with_running_clock(state(Vec::new()));
    room.hold_whole_energy(types::WholeEnergy::new(29).unwrap());
    RoomSnapshot {
        room,
        video: Box::default(),
        cartridge: None,
        clock: clock(),
        progress: Progress::default(),
    }
}

fn refusing_clock_content(base: Content) -> Content {
    use data::assets::countdown::Figures;
    use data::spritemap::{Spritemap, SpritemapEntry};

    Content {
        clock_figures: Figures {
            frame: Spritemap {
                entries: Vec::from_iter(std::iter::repeat_n(
                    SpritemapEntry::default(),
                    usize::from(u16::MAX) + 1,
                )),
            },
            ..base.clock_figures
        },
        ..base
    }
}

fn refusing_door_content(base: Content) -> Content {
    Content {
        rooms: Rooms {
            world: data::assets::world::World::default(),
            ..base.rooms
        },
        ..base
    }
}

fn assert_clock_publication(control: &Production, direct: &Bus) {
    let output = direct.scene.clone().unwrap().played().unwrap();
    let cues = Vec::from_iter(output.room.effects.iter().map(|offer| offer.cue));
    assert_eq!(cues, [sound::CueId::LowEnergyWarning]);
    let published = RoomAdmission::into_room(control.clone()).unwrap().video;
    assert_eq!(published.clock_picture.published.len(), 7);
    assert_eq!(
        published.clock_picture.prepared,
        published.clock_picture.published
    );
}

pub(in crate::production) fn advance_clock_turn(
    game: &mut Production,
) -> Result<Bus, ProductionFault> {
    let turn = Frame {
        inputs: &inputs(types::Buttons::default()),
        passing: &passing(),
        hud: hud_frame(),
    };
    game.advance(SceneFrame::Played(turn.into()).into())
}

#[test]
fn ordinary_clock_refusal_precedes_doors_and_leaves_the_turn_available() {
    let snapshot = ordinary_clock_snapshot();
    let clean = content();
    let mut control = RoomAdmission::new(clean.clone(), rules())
        .unwrap()
        .admit(snapshot.clone())
        .unwrap();
    let clean_entry = RoomAdmission::new(clean.clone(), rules()).unwrap();
    let direct = advance_clock_turn(&mut control).unwrap();
    assert_clock_publication(&control, &direct);

    let check = |content, fault| {
        let mut game = RoomAdmission::new(content, rules())
            .unwrap()
            .admit(snapshot.clone())
            .unwrap();
        let before = game.clone();
        assert_eq!(
            advance_clock_turn(&mut game),
            Err(ProductionFault::Unsupported(Unsupported::Played(fault)))
        );
        assert_eq!(game, before);
        let mut retry = clean_entry
            .admit(RoomAdmission::into_room(game).unwrap())
            .unwrap();
        assert_eq!(advance_clock_turn(&mut retry).unwrap(), direct);
        assert_eq!(retry, control);
    };
    let clock_refusal = refusing_clock_content(clean.clone());
    let door_fault = Fault::Load(LoadFault::NotInWorld(snapshot.room.passage.room.id));
    check(clock_refusal.clone(), Fault::Hud);
    check(refusing_door_content(clean), door_fault);
    check(refusing_door_content(clock_refusal), Fault::Hud);
}

fn physical_cut(
    game: &mut Production,
    input: &Inputs,
    passing: &Passing,
    display: RoomDisplay,
) -> Result<Bus, ProductionFault> {
    let frame = Frame {
        inputs: input,
        passing,
        hud: hud_frame(),
    };
    let cut = crate::production::RoomCut {
        pictures: display,
        ..frame.into()
    };
    game.advance(SceneFrame::Played(cut).into())
}

fn restore_physical_draw(
    game: &Production,
    entry: &RoomAdmission,
    expected: player::controls::ControllerSample,
) -> Production {
    let snapshot = RoomAdmission::into_room(game.clone()).unwrap();
    let room_save = entry.save(&snapshot).unwrap();
    let game_save = game.save().unwrap();
    assert!(game_save.eq(&room_save), "checkpoint writers differ");
    let room = entry.restore(&game_save).unwrap();
    let restored = game.restore_from(&room_save).unwrap();
    let production = RoomAdmission::into_room(restored.clone()).unwrap();
    for samus in [room.room.samus, production.room.samus] {
        assert_eq!(samus.drawn_controls.sample.held, expected.held);
        assert_eq!(samus.drawn_controls.sample.pressed, expected.pressed);
        let mut remap = types::save_files::default_controls();
        remap[types::save_files::Control::Shoot] =
            types::save_files::Binding::Button(types::ControllerButton::A);
        let read = samus
            .drawn_controls
            .shoot_actions(&player::controls::ControllerSample::default(), &remap)
            .unwrap();
        assert_eq!(
            read.previous_pressed,
            if expected.pressed.contains(types::ControllerButton::A) {
                types::button::SHOOT
            } else {
                types::Buttons::default()
            },
        );
    }
    assert!(restored.eq(game), "production restore differs");
    assert!(room.eq(&snapshot), "room restore differs");
    restored
}

#[test]
fn physical_history_survives_held_publication_restore_and_release() {
    use rooms::doors::{FadeTime, Phase};
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let start = with_doors(
        with_running_clock(state(Vec::new())),
        doors_at(Phase::Brightening(FadeTime(13))),
    );
    let initial = quiet_snapshot(&start, &RoomVideo::default(), &Progress::default());
    for display in [RoomDisplay::Encode, RoomDisplay::Discard] {
        let seed = prepare_clock_picture(&entry, &initial, display);
        check_physical_passage(&entry, &seed, display);
    }
}

fn prepare_clock_picture(
    entry: &RoomAdmission,
    initial: &RoomSnapshot,
    display: RoomDisplay,
) -> RoomSnapshot {
    let mut game = entry.admit(initial.clone()).unwrap();
    let ready = passing();
    let held = Passing {
        timing: Timing {
            publishes: rooms::doors::PassagePublication::Held,
            ..ready.timing
        },
        ..ready
    };
    let _ = physical_cut(
        &mut game,
        &inputs(types::Buttons::default()),
        &held,
        display,
    )
    .unwrap();
    let seed = RoomAdmission::into_room(game).unwrap();
    assert_eq!(
        seed.room.passage.doors,
        doors_at(rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14))),
    );
    let picture = &seed.video.clock_picture;
    assert_ne!(picture.prepared, picture.published);
    seed
}

struct DrawCheck<'a> {
    timing: Passing,
    input: &'a Inputs,
    sample: player::controls::ControllerSample,
    jump: player::movement::JumpButton,
    picture: DrawPicture,
}

enum DrawPicture {
    Hold,
    Release,
    Ordinary,
}

fn check_physical_passage(entry: &RoomAdmission, seed: &RoomSnapshot, display: RoomDisplay) {
    use types::ControllerButton::Start;
    let mut input = inputs(types::button::JUMP);
    let physical = input.physical.as_mut().unwrap();
    physical.sample.held.insert(Start);
    let next = inputs(types::button::RIGHT);
    let mut game = entry.admit(seed.clone()).unwrap();
    let mut direct = game.clone();
    let passage = PassageCheck {
        entry,
        seed,
        display,
    };
    passage.refuse(&mut game, &input);
    for visit in passage_visits(&input, &next) {
        game = passage.draw(game, &mut direct, &visit);
    }
}

fn passage_visits<'a>(input: &'a Inputs, next: &'a Inputs) -> [DrawCheck<'a>; 3] {
    use player::movement::JumpButton;
    let first = input.physical.unwrap().sample;
    let second = next.physical.unwrap().sample;
    [
        DrawCheck {
            timing: held_passage(),
            input,
            sample: first,
            jump: JumpButton::Held,
            picture: DrawPicture::Hold,
        },
        DrawCheck {
            timing: completing_passage(),
            input: next,
            sample: first,
            jump: JumpButton::Held,
            picture: DrawPicture::Release,
        },
        DrawCheck {
            timing: passing(),
            input: next,
            sample: second,
            jump: JumpButton::Up,
            picture: DrawPicture::Ordinary,
        },
    ]
}

struct PassageCheck<'a> {
    entry: &'a RoomAdmission,
    seed: &'a RoomSnapshot,
    display: RoomDisplay,
}

impl PassageCheck<'_> {
    fn draw(
        &self,
        mut game: Production,
        direct: &mut Production,
        visit: &DrawCheck<'_>,
    ) -> Production {
        let DrawCheck {
            timing,
            input,
            sample,
            jump,
            ..
        } = visit;
        let before = RoomAdmission::into_room(game.clone()).unwrap();
        let expected_output = physical_cut(direct, input, timing, self.display).unwrap();
        let output = physical_cut(&mut game, input, timing, self.display).unwrap();
        assert!(output.eq(&expected_output), "retry output differs");
        assert!(game.eq(direct), "retry production differs");
        let room = RoomAdmission::into_room(game.clone()).unwrap();
        self.clock(&before, &room, visit);
        let restored = restore_physical_draw(&game, self.entry, *sample);
        let samus = RoomAdmission::into_room(restored.clone())
            .unwrap()
            .room
            .samus;
        assert_eq!(samus.last_draw_jump, *jump);
        assert_eq!(samus.movement.jump_held.frames.0, 0);
        restored
    }

    fn clock(&self, before: &RoomSnapshot, room: &RoomSnapshot, visit: &DrawCheck<'_>) {
        match visit.picture {
            DrawPicture::Hold => {
                assert_eq!(room.video.video.published, self.seed.video.video.published);
                assert_eq!(room.video.clock_picture, before.video.clock_picture);
            }
            DrawPicture::Release => {
                self.suppress(before, visit.input, &visit.timing);
                assert_eq!(
                    room.video.clock_picture.published,
                    before.video.clock_picture.prepared
                );
            }
            DrawPicture::Ordinary => {}
        }
    }

    fn suppress(&self, before: &RoomSnapshot, input: &Inputs, release: &Passing) {
        let mut held = self.entry.admit(before.clone()).unwrap();
        let suppressed = Passing {
            timing: Timing {
                publishes: rooms::doors::PassagePublication::Held,
                ..release.timing
            },
            ..release.clone()
        };
        let _ = physical_cut(&mut held, input, &suppressed, self.display).unwrap();
        let after = RoomAdmission::into_room(held).unwrap();
        assert_eq!(after.video.clock_picture, before.video.clock_picture);
        assert_eq!(
            after.room.samus.drawn_controls,
            before.room.samus.drawn_controls
        );
    }

    fn refuse(&self, game: &mut Production, input: &Inputs) {
        let original = game.save().unwrap();
        let held = held_passage();
        let late = Passing {
            admitted: passage::Admitted {
                enemy_tiles: passage::EnemyTileTransfer::Published,
                ..held.admitted
            },
            ..held
        };
        for _ in 0..2 {
            assert_eq!(
                physical_cut(game, input, &late, self.display).err(),
                Some(ProductionFault::Unsupported(Unsupported::Played(
                    Fault::DoorEnemyGraphics
                ))),
            );
            assert!(
                game.save().unwrap().eq(&original),
                "refusal changed the checkpoint"
            );
            let _ =
                restore_physical_draw(game, self.entry, self.seed.room.samus.drawn_controls.sample);
        }
    }
}

#[test]
fn physical_history_refuses_missing_invalid_and_inconsistent_inputs_without_publication() {
    use types::save_files::{Binding, Control, OpaqueValue};
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let seed = quiet_snapshot(
        &state(Vec::new()),
        &RoomVideo::default(),
        &Progress::default(),
    );
    let mut game = entry.admit(seed).unwrap();
    let valid = inputs(types::button::JUMP);
    let invalid = Inputs {
        physical: Some(frame::PhysicalControls {
            bindings: enum_map::EnumMap::from_fn(|control| {
                if control == Control::Shoot {
                    Binding::Unrecognized(OpaqueValue::Word(3))
                } else {
                    valid.physical.unwrap().bindings[control]
                }
            }),
            ..valid.physical.unwrap()
        }),
        ..valid.clone()
    };
    refuse_inputs(&mut game, &valid, invalid);
    let _ = physical_cut(&mut game, &valid, &passing(), RoomDisplay::Encode).unwrap();
    let _ = restore_physical_draw(&game, &entry, valid.physical.unwrap().sample);
}

struct InputRefusal {
    input: Inputs,
    fault: Fault,
}

fn refuse_inputs(game: &mut Production, valid: &Inputs, invalid: Inputs) {
    use types::save_files::Control;
    let before = game.save().unwrap();
    for refusal in [
        InputRefusal {
            input: Inputs {
                physical: None,
                ..valid.clone()
            },
            fault: Fault::MissingPhysicalControls,
        },
        InputRefusal {
            input: invalid,
            fault: Fault::ControlBinding(Control::Shoot),
        },
        InputRefusal {
            input: Inputs {
                pressed: types::Buttons::default(),
                ..valid.clone()
            },
            fault: Fault::ControlActions,
        },
    ] {
        let InputRefusal {
            input,
            fault: expected,
        } = refusal;
        assert_eq!(
            physical_cut(game, &input, &passing(), RoomDisplay::Encode).err(),
            Some(ProductionFault::Unsupported(Unsupported::Played(expected))),
        );
        assert!(
            game.save().unwrap().eq(&before),
            "refusal changed the checkpoint"
        );
    }
}
