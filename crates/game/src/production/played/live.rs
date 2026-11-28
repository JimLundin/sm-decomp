//! Live play: a new game from her arrival at Ceres, with the pad the only input each frame.
//!
//! A recorded run borrows the platform's lag and audio's replies from its records. Live play
//! takes them from a named timing profile instead, [`Timing::Ideal`]: every frame of work
//! finishes within its frame and publishes, every passage's interrupted work is done on its
//! first frame, audio has sent every sound and holds no queued track, and the start's
//! preparation reaches one stage a frame. These are not the original's timings, so a live run
//! is not compared with a recorded one.

use super::arrival::{self, Begun, Readiness, Setup};
use super::passage::{ActorFetch, EnemyTileTransfer, PassageAudio, Passing, RoomHdma, ShaftRaster};
use super::room_tiles::ShaftBackground;
use super::{Content, Fault, HudFrame, Outputs, Rules, State, frame};
use crate::production::connected::inputs::Inputs;
use crate::production::room_loading;
use types::arrival::{ArrivalStage, ArrivalState, FadeFrames};
use types::brightness::{Blanking, Brightness, Level};

/// Where the platform's and audio's answers come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// No lag, every passage's work done on its first frame, audio always ready, and the
    /// start's preparation one stage a frame.
    Ideal,
}

/// The pad's buttons, in the bits a polling NMI reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joypad(pub u16);

/// The pad's buttons as a new file binds them, in the bits a polling NMI reads them.
pub mod button {
    use super::Joypad;
    /// B.
    pub const B: Joypad = Joypad(0x8000);
    /// Y.
    pub const Y: Joypad = Joypad(0x4000);
    /// Select.
    pub const SELECT: Joypad = Joypad(0x2000);
    /// Start.
    pub const START: Joypad = Joypad(0x1000);
    /// Up.
    pub const UP: Joypad = Joypad(0x0800);
    /// Down.
    pub const DOWN: Joypad = Joypad(0x0400);
    /// Left.
    pub const LEFT: Joypad = Joypad(0x0200);
    /// Right.
    pub const RIGHT: Joypad = Joypad(0x0100);
    /// A.
    pub const A: Joypad = Joypad(0x0080);
    /// X.
    pub const X: Joypad = Joypad(0x0040);
    /// L.
    pub const L: Joypad = Joypad(0x0020);
    /// R.
    pub const R: Joypad = Joypad(0x0010);
}

impl Joypad {
    /// The actions a new file binds these buttons to.
    #[must_use]
    pub fn actions(self) -> types::Buttons {
        use types::button as action;
        [
            (button::B, action::RUN),
            (button::A, action::JUMP),
            (button::X, action::SHOOT),
            (button::LEFT, action::LEFT),
            (button::RIGHT, action::RIGHT),
            (button::UP, action::UP),
            (button::DOWN, action::DOWN),
            (button::R, action::AIM_UP),
            (button::L, action::AIM_DOWN),
        ]
        .into_iter()
        .filter(|(bit, _)| self.0 & bit.0 != 0)
        .fold(types::Buttons::default(), |out, (_, action)| {
            types::Buttons(out.0 | action.0)
        })
    }
}

/// The preparation's stages as the ideal timing reaches them, one a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preparation {
    Background,
    Objects,
    Beam,
    Effects,
    Music,
    Enemies,
    Ready,
}

/// A new game played live from her arrival at Ceres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    state: State,
    inputs: Inputs,
    hud: HudFrame,
    held: Joypad,
    timing: Timing,
    preparation: Preparation,
}

impl Live {
    /// A new game at Ceres as its start is made ready: the screen dark, the room loaded and
    /// her at the top of the shaft, with a new file's energy, controls and clock.
    ///
    /// # Errors
    /// [`Fault::NewGame`] when the start's room does not load from `content`.
    pub fn ceres(content: &Content, timing: Timing) -> Result<Self, Fault> {
        let progress = run_progress::Progress::default();
        let mut frame = frame::State {
            count: interface_hud::FrameCount(0),
            finished_frames: 0,
            random: types::RandomSequence {
                number: types::RandomNumber(0),
            },
        };
        let start = &content.new_game;
        let started = room_loading::start(
            content.start_room,
            room_loading::Run {
                progress: &progress,
                ceres: boss_ceres_ridley::Stage::Calm,
            },
            &content.rooms,
            &start.her_row,
            &mut frame.random,
        )
        .map_err(|_| Fault::NewGame)?;
        let energy = progress.inventory.held.0[run_progress::Supply::Energy].0;
        let health = samus_health::State {
            energy: samus_health::EnergyAmount {
                whole: samus_health::WholeEnergy::new(energy).ok_or(Fault::NewGame)?,
                fraction: 0,
            },
            pending_loss: samus_health::EnergyLoss::ZERO,
            warning: samus_health::Warning::Off,
            protection: samus_health::ProtectionFrames::ZERO,
        };
        let inputs = Inputs {
            held: types::Buttons::default(),
            pressed: types::Buttons::default(),
            items: progress.inventory.items_switched_on,
            parity: types::Parity::Even,
            energy,
            liquid: samus_appearance::Liquid::NONE,
            sounds_waiting: samus_appearance::SoundsWaiting::new(0).ok_or(Fault::NewGame)?,
            activities: types::Set::default(),
            charge: samus_appearance::Charge::new(0).ok_or(Fault::NewGame)?,
            geometry: started.room.geometry.clone(),
            camera: started.room.camera.clone(),
            activity: crate::production::connected::inputs::Activity::Inactive,
        };
        let hud = HudFrame::new_file(&progress).ok_or(Fault::NewGame)?;
        let preparing = arrival::State {
            arrival: ArrivalState {
                stage: ArrivalStage::Preparing,
                brightness: Brightness {
                    level: Level::BLACK,
                    blanking: Blanking::Blanked,
                },
                count: FadeFrames::NONE,
            },
            preparation: Begun::Not,
            setup: Setup::BeforeMusic,
        };
        let state = State::new_game(
            start,
            started,
            health,
            preparing,
            frame,
            types::quake::RoomQuakeState {
                phase: types::quake::QuakePhase(0),
                shake: None,
            },
            Some(super::room_video::EnemyStaging::Cleared),
        )?;
        Ok(Self {
            state,
            inputs,
            hud,
            held: Joypad::default(),
            timing,
            preparation: Preparation::Background,
        })
    }

    /// Every owner's State as the last frame left it.
    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    /// Play one frame with the pad's buttons `held` as a polling NMI reads them: the buttons
    /// that went down since the last frame are its presses.
    ///
    /// # Errors
    /// Every [`Fault`] leaves State unchanged.
    pub fn step(
        &mut self,
        held: Joypad,
        content: &Content,
        rules: &Rules,
    ) -> Result<Outputs, Fault> {
        let pressed = Joypad(held.0 & !self.held.0);
        let mut inputs = self.inputs.clone();
        inputs.held = held.actions();
        inputs.pressed = pressed.actions();
        inputs.parity = if self.state.frame.finished_frames & 1 == 0 {
            types::Parity::Even
        } else {
            types::Parity::Odd
        };
        let hud = self.hud.pressing(held, pressed);
        let (passing, preparation) = self.passing();
        let outputs = self.state.step(&inputs, &passing, &hud, content, rules)?;
        self.held = held;
        self.preparation = preparation;
        Ok(outputs)
    }

    fn passing(&self) -> (Passing, Preparation) {
        let Timing::Ideal = self.timing;
        let (start, preparation) = self.readiness();
        (
            Passing {
                work_begun: true,
                work_done: true,
                publishes: true,
                actor_fetch: ActorFetch::Place,
                enemy_tiles: EnemyTileTransfer::Waiting,
                shaft_background: ShaftBackground::Pending,
                shaft_raster: ShaftRaster::Finished,
                room_hdma: RoomHdma::Hold,
                audio: PassageAudio {
                    shaft_reply: None,
                    sounds_sent: true,
                    music_ready: true,
                },
                random: None,
                start,
            },
            preparation,
        )
    }

    /// This frame's stage of the start's preparation, and the stage the next frame reaches.
    fn readiness(&self) -> (Readiness, Preparation) {
        use Preparation as P;
        if !self.state.arrival.preparing() {
            return (Readiness::NotYet, self.preparation);
        }
        match self.preparation {
            P::Background => (Readiness::StandardBackground { accepted: 0 }, P::Objects),
            P::Objects => (Readiness::StandardObjectsFinished, P::Beam),
            P::Beam => (Readiness::BeamGraphics, P::Effects),
            P::Effects => (Readiness::RoomEffects, P::Music),
            P::Music => match self.state.arrival.setup {
                Setup::BeforeMusic => (Readiness::FinalMusicWait, P::Music),
                Setup::MusicWaits(_) => (Readiness::NotYet, P::Music),
                Setup::Published => self.enemies(),
            },
            P::Enemies => self.enemies(),
            P::Ready => (Readiness::Ready, P::Ready),
        }
    }

    /// The staged enemy tiles go up a chunk a frame, then the room's enemies start.
    fn enemies(&self) -> (Readiness, Preparation) {
        if self.state.room_video.staged_enemy_tiles().is_some() {
            (Readiness::EnemyGraphics, Preparation::Enemies)
        } else {
            (Readiness::EnemyActors, Preparation::Ready)
        }
    }
}
