use self::played::intro_rooms;
use self::played::zebes;
use crate::State;
use crate::exact::checkpoint;
use crate::exact::checkpoint_identity::{ContentDigest, Identity, RulesDigest};
use std::sync::Arc;

mod animation;
pub mod audio;
pub mod blackout;
mod camera_semantic;
mod content;
pub mod escape_departure;
#[path = "frame/flight_admission.rs"]
pub mod flight_admission;
#[path = "frame/front_end_admission.rs"]
mod front_end_admission;
pub mod hud;
pub mod intro_missile_scope;
mod movement;
pub mod movement_touchdown;
pub mod playback;
pub mod played;
pub mod ridley;
#[path = "frame/room_admission.rs"]
mod room_admission;
pub use front_end_admission::{FrontEndAdmission, FrontEndSnapshot};
pub mod room_loading;
pub use room_admission::{RoomAdmission, RoomCut, RoomOutput, RoomSnapshot, ShaftAdmissionFault};
pub mod save_files;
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
pub use animation::{AppearanceContent, ClipFault, FigureClip, pulse_colours};
use content::Context;
pub use content::{MovementContent, PoseContent};
use escape_departure::State as Escape;
pub use movement::MovementInputs;
use played::{departure, landing_site};
pub use systems::{
    AudioFrame, Borrowed, Bus, Content, FrameInput, MovementFrame, ProjectileContent,
    ProjectileFrame, ProjectileOutputs, Rules, SceneContent, SceneFrame, SceneOutputs, Selection,
    System,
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
    Appearance(ClipFault),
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
    MovementTouchdownSound(types::SoundRequest),
    BeamContinuation,
    BeamSpan,
    BeamDrawing,
    Sprites(crate::production::sprite_budget::Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionFault {
    RoomLoad(room_loading::LoadFault),
    WrongScope,
    Unsupported(Unsupported),
    Movement(player::movement::Unmoved<tilemap::MotionRefusal>),
    Weapons(crate::weapons_projectiles_bridge::Fault),
    Appearance(ClipFault),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedProduction {
    state: Vec<u8>,
    selection: Selection,
    identity: Identity,
}

impl SavedProduction {
    pub(super) fn for_scene(
        world: &State,
        identity: Identity,
    ) -> Result<Self, canonical::EncodeError> {
        let selection = Selection::from_fn(|system| system == System::Scene);
        Ok(Self {
            state: canonical::try_to_bytes(world)?,
            selection,
            identity,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Production {
    state: Box<State>,
    selection: Selection,
    context: Arc<Context>,
}

impl Production {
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
            context: Arc::new(Context {
                content,
                rules,
                identity,
            }),
        })
    }

    fn admit_known_scene(world: State, context: Context) -> Result<Self, AdmissionFault> {
        let selection = Selection::from_fn(|system| system == System::Scene);
        systems::validate(&world, selection, &context.content, &context.rules)?;
        Ok(Self {
            state: Box::new(world),
            selection,
            context: Arc::new(context),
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
        if let Some(Escape::Shaft(shaft)) = self.escape() {
            Some(&shaft.blackout)
        } else {
            self.scoped_blackout()
        }
    }

    #[must_use]
    pub fn blackout_supplies(&self) -> Option<types::supplies::Supplies> {
        if let Some(Escape::Shaft(_)) = self.escape() {
            return self
                .world()
                .progress
                .as_ref()
                .map(|progress| progress.inventory.supplies);
        }
        let content = self.content();
        let SceneContent::Blackout(content) = content.scene.as_ref()? else {
            return None;
        };
        content.scoped_supplies
    }

    #[must_use]
    pub fn departure(&self) -> Option<&departure::Run> {
        match self.escape()? {
            Escape::Departure(run) => Some(run),
            Escape::Cinematics(cinematic) => Some(&cinematic.run),
            Escape::Shaft(_) | Escape::Zebes(_) | Escape::LandingSite(_) => None,
        }
    }

    #[must_use]
    pub fn battery(&self) -> Option<::save_files::BatteryImage> {
        let scene = self.content().scene.as_ref()?;
        if let SceneContent::Blackout(content) = scene {
            return Some(save_files::image(
                &content.format,
                &self.scoped_blackout()?.owners.files.cartridge,
            ));
        }
        let SceneContent::Escape(content) = scene else {
            return None;
        };
        Some(save_files::image(
            &content.shaft.format,
            &self.escape()?.files()?.cartridge,
        ))
    }

    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    #[must_use]
    pub fn content(&self) -> &ProductionContent {
        &self.context.content
    }

    pub fn advance(&mut self, input: FrameInput<'_>) -> Result<Bus, ProductionFault> {
        let mut candidate = self.state.clone();
        let Context { content, rules, .. } = self.context.as_ref();
        let bus = systems::FrameWork::systems(&mut candidate, content, rules)
            .advance(self.selection, input.borrowed)?;
        self.state = candidate;
        Ok(bus)
    }

    #[must_use]
    pub fn transport(&self) -> Option<&sound::State> {
        self.state.audio.as_deref()
    }

    pub fn save(&self) -> Result<SavedProduction, canonical::EncodeError> {
        Ok(SavedProduction {
            state: canonical::try_to_bytes(&self.state)?,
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
        let state = Self::restore_state(saved, &content, &rules)?;
        Ok(Self {
            state,
            selection: saved.selection,
            context: Arc::new(Context {
                content,
                rules,
                identity: saved.identity,
            }),
        })
    }

    pub fn restore_from(&self, saved: &SavedProduction) -> Result<Self, AdmissionFault> {
        let state = Self::restore_admitted(saved, &self.context)?;
        Ok(Self {
            state,
            selection: saved.selection,
            context: Arc::clone(&self.context),
        })
    }

    fn restore_admitted(
        saved: &SavedProduction,
        context: &Context,
    ) -> Result<Box<State>, AdmissionFault> {
        let identity = context.identity;
        saved.identity.check_content(identity.content)?;
        saved.identity.check_rules(identity.rules)?;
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
