use self::played::intro_rooms;
use self::played::zebes;
use crate::State;
use crate::exact::checkpoint;
use crate::exact::checkpoint_identity::{ContentDigest, Identity, RulesDigest};
use flow::modes::OpeningMusicState;

mod animation;
pub mod audio;
pub mod blackout;
mod content;
pub mod escape_departure;
pub mod flight_admission;
mod front_end_admission;
pub use front_end_admission::boot;
pub mod hud;
pub mod intro_missile_scope;
mod journey;
mod movement;
pub mod movement_touchdown;
pub mod playback;
pub mod played;
pub mod ridley;
mod room_admission;
pub mod room_loading;
pub use room_admission::{
    ArrivalSeed, PowerRoomSnapshot, RoomAdmission, RoomCut, RoomOutput, RoomSnapshot,
    ShaftAdmissionFault,
};
pub mod save_files;
pub mod saved_arrival;
mod scene_mode;
pub mod shaft;
pub mod shaft_entry;
pub mod sprite_budget;
mod systems;
#[cfg(test)]
mod tests;
pub mod weapons;
pub mod world;
pub use animation::{AppearanceContent, FigureClip, pulse_colours};
use content::Context;
pub use content::MovementContent;
pub use movement::MovementInputs;
use played::{departure, landing_site};
pub use systems::{
    AudioFrame, Bus, Content, FrameInput, MovementAudioWork, MovementFrame, ObservedAppearance,
    ProjectileContent, ProjectileFrame, ProjectileOutputs, Rules, SceneContent, SceneFrame,
    SceneOutputs, Selection, System,
};
pub use systems::{contacts, power};

#[derive(Debug, PartialEq, Eq)]
pub enum AdmissionFault {
    FrontEnd(played::front_end::Fault),
    Played(played::Fault),
    Departure(departure::Fault),
    Blackout(blackout::Fault),
    IntroRooms(intro_rooms::Fault),
    Playback,
    Zebes(zebes::Fault),
    WrongScope,
    EmptySelection,
    MissingSystemState(System),
    MissingSystemContent(System),
    MissingPose(player::pose::Pose),
    ConflictingPose(player::pose::Pose),
    MovementTouchdownFigure,
    Audio(audio::Fault),
    Weapons(crate::weapons_projectiles_bridge::Fault),
    ContentChanged,
    RulesChanged,
    ContentEncoding,
    RulesEncoding,
    Checkpoint(canonical::DecodeError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    CeresFlight(flight_admission::AdvanceFault),
    FrontEnd(played::front_end::Fault),
    Played(played::Fault),
    Blackout(blackout::Fault),
    Intro(played::intro::Fault),
    IntroRooms(intro_rooms::Fault),
    Departure(departure::Fault),
    LandingSite(landing_site::Fault),
    Zebes(zebes::Fault),
    WeaponImpactSound,
    MissingSystemInput(System),
    MissingMissilePicture,
    PoseContent(player::pose::Pose),
    ElevatorBody,
    BeamWorld,
    ReactiveBeamWorld,
    MovementTouchdownCurrent,
    MovementTouchdownAir,
    Audio(audio::Fault),
    BeamContinuation,
    BeamSpan,
    BeamDrawing,
    Power(power::Refusal),
    Sprites(crate::production::sprite_budget::Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionFault {
    UnrecognizedBinding(types::save_files::Control),
    RoomLoad(room_loading::LoadFault),
    WrongScope,
    Unsupported(Unsupported),
    Movement(player::movement::Unmoved<tilemap::MotionRefusal>),
    Weapons(crate::weapons_projectiles_bridge::Fault),
    Appearance(player::appearance::AppearanceRefusal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedProduction {
    file: Option<journey::SavedFile>,
    state: canonical::CheckpointBytes,
    selection: Selection,
    identity: Identity,
}

impl SavedProduction {
    pub(crate) fn for_scene(
        world: &State<OpeningMusicState>,
        identity: Identity,
    ) -> Result<Self, canonical::EncodeError> {
        let selection = systems::scene_selection();
        Ok(Self {
            state: checkpoint::save_world(world)?,
            file: None,
            selection,
            identity,
        })
    }
}

struct StationTurn {
    inputs: played::Inputs,
    hud: played::HudFrame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Production {
    journey: Option<journey::Journey>,
    admitted: systems::Admitted,
    context: Box<Context>,
}

impl Production {
    fn selection(&self) -> Selection {
        self.admitted.selection()
    }

    pub fn commit(&mut self, next: Self) {
        *self = next;
    }

    pub fn admit(
        state: Box<State<OpeningMusicState>>,
        selection: Selection,
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        systems::validate(&state, selection, &content, &rules)?;
        let identity = Identity::new(&content, &rules)?;
        Ok(Self {
            admitted: systems::Admitted::new(state, selection)?,
            journey: None,
            context: Box::new(Context {
                content,
                rules,
                identity,
            }),
        })
    }

    #[must_use]
    pub fn video(&self) -> Option<&crate::state::video::Video> {
        self.video_state().map(crate::VideoState::image)
    }

    #[must_use]
    pub fn escape(&self) -> Option<&escape_departure::State> {
        let crate::ModeState::Escape(state) = self.mode()? else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn scoped_blackout(&self) -> Option<&blackout::State> {
        let crate::ModeState::Blackout(state) = self.mode()? else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn blackout(&self) -> Option<&blackout::State> {
        if let Some(escape_departure::State::Shaft(shaft)) = self.escape() {
            return Some(&shaft.blackout);
        }
        self.scoped_blackout()
    }

    #[must_use]
    pub fn blackout_supplies(&self) -> Option<types::supplies::Supplies> {
        if let Some(escape_departure::State::Shaft(_)) = self.escape() {
            return self.progress().map(|progress| progress.inventory.supplies);
        }
        let content = self.content();
        let SceneContent::Blackout(blackout) = content.scene.as_ref()? else {
            return None;
        };
        blackout.scoped_supplies
    }

    #[must_use]
    pub fn departure(&self) -> Option<&departure::Run> {
        match self.escape()? {
            escape_departure::State::Departure(run) | escape_departure::State::Cinematics(run) => {
                Some(run)
            }
            escape_departure::State::Shaft(_)
            | escape_departure::State::Zebes(_)
            | escape_departure::State::LandingSite(_) => None,
        }
    }

    #[must_use]
    pub fn battery(&self) -> Option<::save_files::BatteryImage> {
        let cartridge = self.cartridge()?;
        let scene = self.content().scene.as_ref()?;
        if let SceneContent::Blackout(content) = scene {
            return self
                .scoped_blackout()
                .map(|_| cartridge.image(&content.format));
        }
        let SceneContent::Escape(content) = scene else {
            return None;
        };
        let _ = self.escape()?;
        Some(cartridge.image(&content.shaft.format))
    }

    #[must_use]
    pub fn cartridge(&self) -> Option<&played::front_end::Cartridge> {
        self.composed()?.cartridge.as_deref()
    }

    #[must_use]
    pub fn frame_clock(&self) -> Option<played::frame::State> {
        self.composed()?.frame_clock
    }

    #[must_use]
    pub fn mode(&self) -> Option<&crate::ModeState<OpeningMusicState>> {
        self.composed()?.mode.as_ref()
    }

    #[must_use]
    pub fn movement(&self) -> Option<&player::movement::Samus> {
        self.composed()?.movement.as_ref()
    }

    #[must_use]
    pub fn camera(&self) -> Option<&camera::Camera> {
        self.composed()?.camera.as_ref()
    }

    #[must_use]
    pub fn appearance(&self) -> Option<&player::appearance::Appearance> {
        self.composed()?.appearance.as_ref()
    }

    #[must_use]
    pub fn figure(&self) -> Option<player::appearance::Figure> {
        self.composed()?.figure
    }

    #[must_use]
    pub fn projectiles(&self) -> Option<&projectiles::State> {
        self.composed()?.projectiles.as_deref()
    }

    #[must_use]
    pub fn video_state(&self) -> Option<&crate::VideoState> {
        self.composed()?.video.as_ref()
    }

    #[must_use]
    pub fn content(&self) -> &Content {
        &self.context.content
    }

    #[must_use]
    pub fn transport(&self) -> Option<&sound::State> {
        self.composed()?.audio.as_deref()
    }

    pub fn save(&self) -> Result<SavedProduction, canonical::EncodeError> {
        Ok(SavedProduction {
            state: self.admitted.save()?,
            file: self.journey.as_ref().map(journey::Journey::save),
            selection: self.selection(),
            identity: self.context.identity,
        })
    }

    pub fn restore(
        saved: &SavedProduction,
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        saved.identity.check_content(ContentDigest::of(&content)?)?;
        saved.identity.check_rules(RulesDigest::of(&rules)?)?;
        saved.require_scoped()?;
        let admitted = Self::restore_state(saved, &content, &rules)?;
        Ok(Self {
            admitted,
            journey: None,
            context: Box::new(Context {
                content,
                rules,
                identity: saved.identity,
            }),
        })
    }

    fn restore_admitted(
        saved: &SavedProduction,
        context: &Context,
        selection: Selection,
    ) -> Result<systems::Admitted, AdmissionFault> {
        let identity = context.identity;
        saved.identity.check_content(identity.content)?;
        saved.identity.check_rules(identity.rules)?;
        systems::check_scope(saved.selection, selection)?;
        Self::restore_state(saved, &context.content, &context.rules)
    }
}
