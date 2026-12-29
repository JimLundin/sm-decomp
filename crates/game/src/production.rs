use self::played::intro_rooms;
use self::played::zebes;
use crate::State;
use crate::exact::checkpoint;
use crate::exact::checkpoint_identity::{ContentDigest, Identity, RulesDigest};
use std::sync::Arc;

mod animation;
pub mod audio;
pub mod blackout;
mod content;
pub mod escape_departure;
#[path = "frame/flight_admission.rs"]
pub mod flight_admission;
#[path = "frame/front_end_admission.rs"]
mod front_end_admission;
pub mod hud;
pub mod intro_missile_scope;
#[path = "frame/journey.rs"]
mod journey;
mod movement;
pub mod movement_touchdown;
pub mod playback;
pub mod played;
pub mod ridley;
#[path = "frame/room_admission.rs"]
mod room_admission;
pub mod room_loading;
pub use room_admission::{RoomAdmission, RoomCut, RoomOutput, RoomSnapshot, ShaftAdmissionFault};
pub mod save_files;
#[path = "frame/saved_arrival.rs"]
pub mod saved_arrival;
#[path = "frame/scene_mode.rs"]
mod scene_mode;
pub mod shaft;
pub mod shaft_entry;
pub mod sprite_budget;
#[path = "frame.rs"]
mod systems;
#[cfg(test)]
mod tests;
pub mod weapons;
pub mod world;
pub use animation::{AppearanceContent, FigureClip, pulse_colours};
use content::Context;
pub use content::MovementContent;
use escape_departure::State as Escape;
pub use movement::MovementInputs;
use played::{departure, landing_site};
pub use systems::{
    AudioFrame, Borrowed, Bus, Content, FrameInput, MovementAudioWork, MovementFrame,
    ProjectileContent, ProjectileFrame, ProjectileOutputs, Rules, SceneContent, SceneFrame,
    SceneOutputs, Selection, System,
};

pub use systems::{
    Bus as ProductionOutputs, Content as ProductionContent, FrameInput as AdvanceInput,
    Rules as ProductionRules,
};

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
    MissingIntroMissilePicture,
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
        world: &State,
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
    state: Box<State>,
    selection: Selection,
    context: Arc<Context>,
}

impl Production {
    fn commit(&mut self, next: Self) {
        let Self {
            journey,
            state,
            selection,
            context,
        } = next;
        self.journey = journey;
        self.state = state;
        self.selection = selection;
        self.context = context;
    }

    pub fn admit(
        (state, selection): (Box<State>, Selection),
        content: Content,
        rules: Rules,
    ) -> Result<Self, AdmissionFault> {
        systems::validate(&state, selection, &content, &rules)?;
        let identity = Identity::new(&content, &rules)?;
        Ok(Self {
            state,
            selection,
            journey: None,
            context: Arc::new(Context {
                content,
                rules,
                identity,
            }),
        })
    }

    #[must_use]
    pub fn video(&self) -> Option<&crate::state::video::Video> {
        self.world().video.as_ref().map(crate::VideoState::image)
    }

    #[must_use]
    pub fn escape(&self) -> Option<&Escape> {
        let crate::ModeState::Escape(state) = self.world().mode.as_ref()? else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn scoped_blackout(&self) -> Option<&blackout::State> {
        let crate::ModeState::Blackout(state) = self.world().mode.as_ref()? else {
            return None;
        };
        Some(state)
    }

    #[must_use]
    pub fn blackout(&self) -> Option<&blackout::State> {
        match self.escape() {
            Some(Escape::Shaft(shaft)) => Some(&shaft.blackout),
            _ => self.scoped_blackout(),
        }
    }

    #[must_use]
    pub fn blackout_supplies(&self) -> Option<types::supplies::Supplies> {
        match self.escape() {
            Some(Escape::Shaft(_)) => self
                .world()
                .progress
                .as_ref()
                .map(|progress| progress.inventory.supplies),
            _ => self.scoped_supplies(),
        }
    }

    fn scoped_supplies(&self) -> Option<types::supplies::Supplies> {
        let content = self.content();
        let SceneContent::Blackout(blackout) = content.scene.as_ref()? else {
            return None;
        };
        blackout.scoped_supplies
    }

    #[must_use]
    pub fn departure(&self) -> Option<&departure::Run> {
        match self.escape()? {
            Escape::Departure(run) | Escape::Cinematics(run) => Some(run),
            Escape::Shaft(_) | Escape::Zebes(_) | Escape::LandingSite(_) => None,
        }
    }

    #[must_use]
    pub fn battery(&self) -> Option<::save_files::BatteryImage> {
        let cartridge = self.world().cartridge.as_deref()?;
        let scene = self.content().scene.as_ref()?;
        match scene {
            SceneContent::Blackout(content) => {
                let _ = self.scoped_blackout()?;
                Some(cartridge.image(&content.format))
            }
            SceneContent::Escape(content) => {
                let _ = self.escape()?;
                Some(cartridge.image(&content.shaft.format))
            }
            SceneContent::IntroRooms(_)
            | SceneContent::Playback(_)
            | SceneContent::Flashback(_)
            | SceneContent::Discovery(_)
            | SceneContent::Intro(..)
            | SceneContent::Departure(_)
            | SceneContent::Zebes(_)
            | SceneContent::LandingSite(_)
            | SceneContent::Played(_)
            | SceneContent::FrontEnd(_)
            | SceneContent::CeresFlight(_) => None,
        }
    }

    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    #[must_use]
    pub fn content(&self) -> &ProductionContent {
        &self.context.content
    }

    #[must_use]
    pub fn transport(&self) -> Option<&sound::State> {
        self.state.audio.as_deref()
    }

    pub fn save(&self) -> Result<SavedProduction, canonical::EncodeError> {
        Ok(SavedProduction {
            state: checkpoint::save_world(&self.state)?,
            file: self.journey.as_ref().map(journey::Journey::save),
            selection: self.selection,
            identity: self.context.identity,
        })
    }

    pub fn restore(
        saved: &SavedProduction,
        content: ProductionContent,
        rules: ProductionRules,
    ) -> Result<Self, AdmissionFault> {
        saved.identity.check_content(ContentDigest::of(&content)?)?;
        saved.identity.check_rules(RulesDigest::of(&rules)?)?;
        saved.require_scoped()?;
        let state = Self::restore_state(saved, &content, &rules)?;
        Ok(Self {
            state,
            selection: saved.selection,
            journey: None,
            context: Arc::new(Context {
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
    ) -> Result<Box<State>, AdmissionFault> {
        let identity = context.identity;
        saved.identity.check_content(identity.content)?;
        saved.identity.check_rules(identity.rules)?;
        systems::check_scope(saved.selection, selection)?;
        Self::restore_state(saved, &context.content, &context.rules)
    }

    fn restore_state(
        saved: &SavedProduction,
        content: &ProductionContent,
        rules: &ProductionRules,
    ) -> Result<Box<State>, AdmissionFault> {
        let seed = checkpoint::restore_seed(content, &saved.state, saved.selection)?;
        systems::validate(&seed, saved.selection, content, rules)?;
        Ok(seed)
    }
}
