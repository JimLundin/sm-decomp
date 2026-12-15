use self::played::discovery;
use self::played::explosion;
use self::played::flashback;
use self::played::intro_rooms;
use self::played::zebes;
use crate::exact::checkpoint;
use crate::exact::checkpoint_identity::{ContentDigest, Identity, RulesDigest};
use crate::{State, state::owned::OwnedState};
use std::sync::Arc;

mod animation;
pub mod audio;
pub mod blackout;
mod camera_semantic;
mod content;
mod entries;
pub mod escape_departure;
pub mod hud;
pub mod intro_missile_scope;
mod movement;
pub mod movement_touchdown;
pub mod playback;
pub mod played;
pub mod ridley;
pub mod room_loading;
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
pub use content::{MovementContent, PoseContent, ProductionContent, ProductionRules};
pub use movement::MovementInputs;
use played::{departure, landing_site};
pub use systems::{Borrowed, Bus, Content, FrameInput, MovementFrame, Rules, Selection, System};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Escape,
    Blackout,
    Intro,
    IntroRooms,
    Playback,
    Flashback,
    Discovery,
    MovementTouchdown,
    Audio,
    WeaponsContact,
    IntroMissiles,
    Systems,
    Progress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductionSeed {
    Escape(Box<escape_departure::State>),
    Blackout(Box<blackout::State>),
    Intro(Box<played::intro::State>),
    IntroRooms(Box<intro_rooms::Scoped>),
    Playback(playback::ScenePhase),
    Flashback(Box<flashback::EncounterState>),
    Discovery(Box<discovery::DiscoveryState>),
    MovementTouchdown(Box<movement_touchdown::State>),
    Audio(Box<sound::State>),
    WeaponsContact(Box<projectiles::State>),
    IntroMissiles(Box<intro_missile_scope::State>),
    Systems(Box<State>, Selection),
    Progress(Box<session::progress::Progress>),
}

pub enum AdvanceInput<'a> {
    Blackout(blackout::Cut),
    Intro(played::intro::FrameEnd),
    IntroRooms(intro_rooms::Opportunity),
    Flashback(flashback::Cut<'a>),
    Playback(playback::Cut),
    IntroMissiles(intro_missile_scope::Input<'a>),
    Discovery(discovery::Frame),
    Departure(departure::Input),
    LandingSite(landing_site::Work),
    Zebes(zebes::Cut),
    MovementTouchdown(movement_touchdown::Input<'a>),
    Audio {
        offers: &'a [sound::Offer],
        cadence: sound::frame::FrameCadence,
    },
    WeaponsContact {
        input: &'a projectiles::UpdateInput,
        world: &'a weapons::QuietBeamWorld,
        contacts: &'a [weapons::DoorOpportunity],
    },
    WeaponsContactDrawing {
        shot: weapons::Opportunity<'a>,
        drawing: weapons::FlyingDraw<'a>,
    },
    Systems(FrameInput<'a>),
    Progress(&'a [session::progress::Report]),
    Missing(Scope),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductionOutputs {
    Explosion(Box<explosion::Output>),
    Blackout(Box<blackout::Output>),
    Intro(Option<Box<scenes::intro::IntroReport>>),
    IntroRooms(Option<Box<intro_rooms::FirstTurn>>),
    Flashback(flashback::Publication),
    Playback(playback::CutReport),
    IntroMissiles(Box<intro_missile_scope::Output>),
    Discovery(discovery::Publication),
    LandingSite,
    Zebes(Box<zebes::Output>),
    MovementTouchdown(Box<movement_touchdown::Outputs>),
    Audio,
    WeaponsContact(weapons::WeaponsOutputs),
    WeaponsContactDrawing(Box<weapons::ShotDrawingOutputs>),
    Systems(Box<Bus>),
    Progress(session::progress::Asked),
}

#[derive(Debug, PartialEq, Eq)]
pub enum AdmissionFault {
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
    Blackout(blackout::Fault),
    Intro(played::intro::Fault),
    IntroRooms(intro_rooms::Fault),
    Departure(departure::Fault),
    LandingSite(landing_site::Fault),
    Zebes(zebes::Fault),
    WeaponImpactSound,
    MissingInput(Scope),
    MissingSystemInput(System),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFault {
    Unsupported(Scope),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedProduction {
    state: Vec<u8>,
    selection: Option<Selection>,
    identity: Identity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Production {
    state: OwnedState,
    context: Arc<Context>,
}

fn admit_playback(
    phase: playback::ScenePhase,
    content: &playback::Content,
) -> Result<OwnedState, AdmissionFault> {
    if !playback::valid_phase(phase, content) {
        return Err(AdmissionFault::Playback);
    }
    Ok(OwnedState::Playback(phase))
}

impl Production {
    pub fn admit(
        seed: ProductionSeed,
        content: ProductionContent,
        rules: ProductionRules,
    ) -> Result<Self, AdmissionFault> {
        let state = Self::admit_state(seed, &content, &rules)?;
        let identity = Identity::new(&content, &rules)?;
        Ok(Self {
            state,
            context: Arc::new(Context {
                content,
                rules,
                identity,
            }),
        })
    }

    fn admit_state(
        seed: ProductionSeed,
        content: &ProductionContent,
        rules: &ProductionRules,
    ) -> Result<OwnedState, AdmissionFault> {
        Ok(match (seed, content, rules) {
            (
                ProductionSeed::Systems(world, selection),
                ProductionContent::Systems(content),
                ProductionRules::Systems(_),
            ) => {
                systems::validate(&world, selection, content)?;
                OwnedState::Systems { world, selection }
            }
            (
                ProductionSeed::Flashback(state),
                ProductionContent::Flashback(_),
                ProductionRules::Flashback(_),
            ) => OwnedState::Flashback(state),
            (
                ProductionSeed::Playback(phase),
                ProductionContent::Playback(content),
                ProductionRules::Playback,
            ) => admit_playback(phase, content)?,
            (
                ProductionSeed::IntroMissiles(state),
                ProductionContent::IntroMissiles(_),
                ProductionRules::IntroMissiles(_),
            ) => OwnedState::IntroMissiles(state),
            (
                ProductionSeed::MovementTouchdown(state),
                ProductionContent::MovementTouchdown(content, audio),
                ProductionRules::MovementTouchdown(_),
            ) => {
                state.validate(content, audio)?;
                OwnedState::MovementTouchdown(state)
            }
            (
                ProductionSeed::WeaponsContact(state),
                ProductionContent::WeaponsContact(content),
                ProductionRules::WeaponsContact(_),
            ) => {
                content
                    .validate_state(&state)
                    .map_err(AdmissionFault::Weapons)?;
                OwnedState::WeaponsContact(state)
            }
            (seed, content, rules) => entries::admit(seed, content, rules)?,
        })
    }

    #[must_use]
    pub fn blackout(&self) -> Option<&blackout::State> {
        if let OwnedState::Blackout(state) = &self.state {
            Some(state)
        } else if let OwnedState::Escape(state) = &self.state
            && let escape_departure::State::Shaft(shaft) = state.as_ref()
        {
            Some(&shaft.blackout)
        } else {
            None
        }
    }

    #[must_use]
    pub fn blackout_supplies(&self) -> Option<types::supplies::Supplies> {
        match (&self.state, &self.context.content) {
            (OwnedState::Blackout(_), ProductionContent::Blackout(content)) => {
                content.scoped_supplies
            }
            (OwnedState::Escape(state), ProductionContent::Escape(_)) => match state.as_ref() {
                escape_departure::State::Shaft(shaft) => Some(shaft.progress.inventory.supplies),
                escape_departure::State::Cinematics(_)
                | escape_departure::State::Departure(_)
                | escape_departure::State::Zebes(_)
                | escape_departure::State::LandingSite(_) => None,
            },
            _ => None,
        }
    }

    #[must_use]
    pub fn departure(&self) -> Option<&departure::Run> {
        let OwnedState::Escape(state) = &self.state else {
            return None;
        };
        match state.as_ref() {
            escape_departure::State::Departure(run) => Some(run),
            escape_departure::State::Cinematics(cinematic) => Some(&cinematic.run),
            escape_departure::State::Shaft(_)
            | escape_departure::State::Zebes(_)
            | escape_departure::State::LandingSite(_) => None,
        }
    }

    #[must_use]
    pub fn battery(&self) -> Option<::save_files::BatteryImage> {
        match (&self.state, &self.context.content) {
            (OwnedState::Escape(state), ProductionContent::Escape(content)) => Some(
                save_files::image(&content.shaft.format, &state.files()?.cartridge),
            ),
            (OwnedState::Blackout(state), ProductionContent::Blackout(content)) => Some(
                save_files::image(&content.format, &state.owners.files.cartridge),
            ),
            _ => None,
        }
    }

    #[must_use]
    pub const fn state(&self) -> &OwnedState {
        &self.state
    }

    #[must_use]
    pub fn content(&self) -> &ProductionContent {
        &self.context.content
    }

    #[must_use]
    pub const fn scope(&self) -> Scope {
        match self.state {
            OwnedState::Escape(_) => Scope::Escape,
            OwnedState::Blackout(_) => Scope::Blackout,
            OwnedState::Intro(_) => Scope::Intro,
            OwnedState::Playback(_) => Scope::Playback,
            OwnedState::IntroRooms(_) => Scope::IntroRooms,
            OwnedState::Flashback(_) => Scope::Flashback,
            OwnedState::Discovery(_) => Scope::Discovery,
            OwnedState::MovementTouchdown(_) => Scope::MovementTouchdown,
            OwnedState::Audio(_) => Scope::Audio,
            OwnedState::WeaponsContact(_) => Scope::WeaponsContact,
            OwnedState::IntroMissiles(_) => Scope::IntroMissiles,
            OwnedState::Systems { .. } => Scope::Systems,
            OwnedState::Progress(_) => Scope::Progress,
        }
    }

    pub fn advance(
        &mut self,
        input: AdvanceInput<'_>,
    ) -> Result<ProductionOutputs, ProductionFault> {
        let (candidate, outputs) = self.advance_candidate(self.state.clone(), input)?;
        self.state = candidate;
        Ok(outputs)
    }

    fn advance_candidate(
        &self,
        mut state: OwnedState,
        input: AdvanceInput<'_>,
    ) -> Result<(OwnedState, ProductionOutputs), ProductionFault> {
        let Context { content, rules, .. } = self.context.as_ref();
        let outputs = match (&mut state, content, rules, input) {
            (
                OwnedState::Systems { world, selection },
                ProductionContent::Systems(content),
                ProductionRules::Systems(rules),
                AdvanceInput::Systems(input),
            ) => ProductionOutputs::Systems(Box::new(
                systems::FrameWork {
                    content,
                    rules,
                    borrowed: input.borrowed,
                }
                .advance(world, *selection)?,
            )),
            (
                OwnedState::IntroRooms(state),
                ProductionContent::IntroRooms(content),
                ProductionRules::IntroRooms(rules),
                AdvanceInput::IntroRooms(input),
            ) => ProductionOutputs::IntroRooms(
                state
                    .advance(input, content, rules)
                    .map_err(|fault| ProductionFault::Unsupported(Unsupported::IntroRooms(fault)))?
                    .map(Box::new),
            ),

            (
                OwnedState::Flashback(state),
                ProductionContent::Flashback(art),
                ProductionRules::Flashback(rules),
                AdvanceInput::Flashback(cut),
            ) => ProductionOutputs::Flashback(flashback::advance(state, art, *rules, cut)),
            (
                OwnedState::Playback(phase),
                ProductionContent::Playback(content),
                ProductionRules::Playback,
                AdvanceInput::Playback(cut),
            ) => ProductionOutputs::Playback(playback::advance(phase, content, cut)),
            (
                OwnedState::MovementTouchdown(state),
                ProductionContent::MovementTouchdown(content, audio),
                ProductionRules::MovementTouchdown(rules),
                AdvanceInput::MovementTouchdown(input),
            ) => ProductionOutputs::MovementTouchdown(Box::new(movement_touchdown::advance(
                state,
                (content, rules),
                audio,
                &input,
            )?)),
            (
                OwnedState::WeaponsContact(state),
                ProductionContent::WeaponsContact(content),
                ProductionRules::WeaponsContact(rules),
                AdvanceInput::WeaponsContact {
                    input,
                    world,
                    contacts,
                },
            ) => ProductionOutputs::WeaponsContact(weapons::advance(
                state,
                weapons::Opportunity {
                    input,
                    world,
                    contacts,
                },
                content,
                *rules,
            )?),
            (_, _, _, AdvanceInput::Missing(scope)) if scope == self.scope() => {
                return Err(ProductionFault::Unsupported(Unsupported::MissingInput(
                    scope,
                )));
            }
            (state, content, rules, input) => entries::advance_scene(state, content, rules, input)?,
        };
        Ok((state, outputs))
    }

    #[must_use]
    pub fn transport(&self) -> Option<&sound::State> {
        match &self.state {
            OwnedState::Audio(state) => Some(state),
            OwnedState::MovementTouchdown(state) => Some(&state.audio),
            OwnedState::Intro(_)
            | OwnedState::IntroRooms(_)
            | OwnedState::Flashback(_)
            | OwnedState::Playback(_)
            | OwnedState::Discovery(_)
            | OwnedState::Escape(_)
            | OwnedState::Blackout(_)
            | OwnedState::WeaponsContact(_)
            | OwnedState::IntroMissiles(_)
            | OwnedState::Systems { .. }
            | OwnedState::Progress(_) => None,
        }
    }

    pub fn save(&self) -> Result<SavedProduction, SaveFault> {
        let unsupported = || SaveFault::Unsupported(self.scope());
        let identity = self.context.identity.ok_or_else(unsupported)?;
        let (state, selection) = checkpoint::save_state(&self.state).ok_or_else(unsupported)?;
        Ok(SavedProduction {
            state,
            selection,
            identity,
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
            context: Arc::new(Context {
                content,
                rules,
                identity: Some(saved.identity),
            }),
        })
    }

    pub fn restore_from(&self, saved: &SavedProduction) -> Result<Self, AdmissionFault> {
        let identity = self
            .context
            .identity
            .ok_or(AdmissionFault::ContentChanged)?;
        saved.identity.check_content(Some(identity.content))?;
        saved.identity.check_rules(Some(identity.rules))?;
        let state = Self::restore_state(saved, &self.context.content, &self.context.rules)?;
        Ok(Self {
            state,
            context: Arc::clone(&self.context),
        })
    }

    fn restore_state(
        saved: &SavedProduction,
        content: &ProductionContent,
        rules: &ProductionRules,
    ) -> Result<OwnedState, AdmissionFault> {
        let mut seed = checkpoint::restore_seed(content, &saved.state, saved.selection)?;
        scene_mode::restore_owner(&mut seed);
        Self::admit_state(seed, content, rules)
    }
}
