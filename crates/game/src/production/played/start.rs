//! The first room of a fresh Ceres file, assembled by the same room owner used in play.

use super::{Fault, State, arrival, frame, samus};
use canonical::model::Model;
use data::assets::samus::map;
use data::assets::start::NewGame;
use data::pose::PoseId;
use types::{Pair, fixed};
use world_camera::{Camera, RememberedPosition, ViewPosition};
use world_doors::{Doors, Palette};

/// The pose she starts in: facing the screen, in her power suit.
const FACING_THE_SCREEN: PoseId = PoseId(0);

impl State {
    /// A new game begins as the flight hands on (screens-arrival `ANewGameBegins`): the arrival
    /// makes its State and hands on the start, and the start's room loads over the goal colours
    /// the flight handed on.
    ///
    /// `arrival` is the arrival as the flight handed on, with its brightness; `colours` the
    /// screen's colours and their goal as the flight leaves them; `hud` the HUD as it stands
    /// until the status bar goes up.
    ///
    /// # Errors
    /// The new game's start, pose or fresh energy cannot enter play, or its room can't load.
    pub fn new_game(
        begins: NewGameBegins<'_>,
        health: samus_health::State,
        arrival: arrival::State,
        mut frame: frame::State,
        quake: world_quake::State,
        staging: Option<super::room_video::EnemyStaging>,
    ) -> Result<(Self, (interface_hud::Room, data::room::Area)), Fault> {
        let NewGameBegins {
            start,
            room,
            rooms,
            run,
            colours,
            hud,
            screens,
        } = begins;
        let (arrival_state, handed_on) = screens_arrival::a_new_game_begins(
            arrival.arrival.brightness,
            types::Palette(colours.goal),
            &arrival::start(start)?,
        );
        let mut started = crate::production::room_loading::start(
            room,
            run,
            rooms,
            &handed_on.goal.0,
            &screens,
            &mut frame.random,
        )
        .map_err(|_| Fault::NewGame)?;
        // Residual (#995, #1002): her fresh State beyond her place is game's own until
        // samus-intro-entry's fresh actor is composed here.
        let samus = fresh_at((handed_on.place.x.0, handed_on.place.y.0))?;
        // Residual (#995): game chooses the new game's HUD mode. The gameplay display uses
        // small tiles and keeps the HUD above the room.
        started.room.entry.view.hud = crate::state::video::BgMode::TILED;
        let mut room_video = super::room_video::RoomVideo::default();
        room_video.offer_enemy_tiles(staging, started.enemy_tiles);
        let map = started.map;
        Ok((
            Self {
                room_video,
                play_time: crate::production::played::play_time::ZERO,
                clock_picture: super::clock_picture::ClockPicture::default(),
                shaft_sound: super::shaft_sound::State::default(),
                room_tiles: super::room_tiles::ShaftBackground::Pending,
                samus,
                camera: Model(Camera::initialise(
                    ViewPosition(whole(handed_on.view)),
                    RememberedPosition(whole(handed_on.remembered)),
                )),
                health: Model(health),
                hud: Model(hud),
                progress: run_progress::Progress::default(),
                passage: super::passage::State {
                    doors: Doors::Play,
                    awaiting_actors: false,
                    room: started.room,
                    station: handed_on.station,
                    map_room: map.0,
                },
                palette: Palette {
                    screen: colours.screen,
                    goal: started.goal,
                },
                station: super::station::State {
                    actors: super::station::listed(&started.actors),
                    cleared: 0,
                    vents: started.actors.vents,
                    pad_and_cover: crate::production::shaft::GONE,
                    escape_shaft: None,
                    ridley: None,
                    ridley_clock: enemy_interactions::actor::ActorClock::default(),
                    warning: None,
                    stage: boss_ceres_ridley::Stage::Calm,
                },
                quake: Model(quake),
                frame,
                arrival: arrival::State {
                    arrival: arrival_state,
                    ..arrival
                },
            },
            map,
        ))
    }
}

/// What a new game begins from, besides the State the scenes before it carry.
pub struct NewGameBegins<'a> {
    /// The imported start.
    pub start: &'a NewGame,
    /// The start's room.
    pub room: data::id::RoomId,
    /// The rooms the start loads from.
    pub rooms: &'a crate::production::room_loading::Rooms,
    /// What the start's loading reads of the run.
    pub run: crate::production::room_loading::Run<'a>,
    /// The screen's colours and their goal as the flight leaves them.
    pub colours: Palette,
    /// The HUD as it stands until the status bar goes up.
    pub hud: interface_hud::HudState,
    /// The blocks' 50 screens as memory holds them before the first room: a preset room keeps
    /// those past its own.
    pub screens: [types::ScreenKind; world_blocks::SCREEN_COUNT],
}

/// A place in whole pixels, with no fraction.
fn whole(place: Pair<types::Px>) -> Pair<types::Fixed> {
    Pair {
        x: fixed(place.x, 0),
        y: fixed(place.y, 0),
    }
}

/// Her State as a new game starts: standing at rest facing the screen, at `place`, with no
/// speed and nothing chosen before.
fn fresh_at((x, y): (u16, u16)) -> Result<samus::State, Fault> {
    let pose = map::key_of(FACING_THE_SCREEN).ok_or(Fault::NewGame)?;
    let her = whole(Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    });
    Ok(fresh(her, pose))
}

/// Her State as she is created, at rest where and as she is made, with no speed and nothing
/// chosen before.
///
/// Residual (#1060): samus-movement states no entry for a newly created Samus yet, so game
/// writes her motion here; the figure takes her pose in the plain sprite.
pub(super) fn fresh(her: types::Position, pose: types::Pose) -> samus::State {
    let samus = samus_movement::Samus {
        position: her,
        pose,
        run: samus_movement::Run {
            speed: types::ZERO,
            way: types::Side::of(pose.facing),
            carry: samus_movement::Carry::FollowsPad,
            dash: types::ZERO,
            dashing: samus_movement::Dashing::Off,
        },
        vertical: samus_movement::Vertical {
            speed: types::ZERO,
            phase: samus_movement::Phase::Ground,
            bounces: samus_movement::Bounces::None,
        },
        choices: samus_movement::Choices::starting_in(pose),
        seat: samus_movement::Seat::Unseated,
        jump_held: samus_movement::JumpHeld::NONE,
        // No push: the new game clears the side, which reads as left.
        knockback: samus_movement::Knockback::spent(types::Side::Left),
        getaway: samus_movement::Getaway::Idle,
        getaway_release_speed: None,
    };
    samus::State {
        last_draw_jump: Model(samus_movement::JumpButton::Up),
        travelled: Model(samus_movement::TravelledDistances::default()),
        movement: Model(samus),
        appearance: Model(samus_appearance::AppearanceState::INITIAL),
        figure: Model(samus_appearance::Figure {
            pose,
            sprite: types::Sprite::Plain,
        }),
    }
}

/// Her health as a new file starts it: the file's energy, and no loss pending, no warning and no
/// protection.
///
/// Residual (#1061): samus-health states a new file's health nowhere yet.
pub(super) fn new_file_health(energy: u16) -> Result<samus_health::State, Fault> {
    Ok(samus_health::State {
        energy: samus_health::EnergyAmount {
            whole: samus_health::WholeEnergy::new(energy).ok_or(Fault::NewGame)?,
            fraction: 0,
        },
        pending_loss: samus_health::EnergyLoss {
            whole: samus_health::WholeEnergy::ZERO,
            fraction: 0,
        },
        warning: samus_health::Warning::Off,
        protection: samus_health::ProtectionFrames::ZERO,
    })
}
