use self::played::discovery;
use self::played::explosion;
use self::played::flashback;
use self::played::intro_rooms;
use self::played::zebes;
use crate::{World, state::owned::OwnedState};
use std::sync::Arc;

mod animation;
pub mod audio;
pub mod blackout;
mod camera_semantic;
pub mod connected;
mod content;
mod entries;
pub mod escape_departure;
pub mod health_tail;
pub mod hud;
mod immutable;
pub mod intro_missile_scope;
mod movement;
pub mod movement_touchdown;
pub mod playback;
pub mod played;
pub mod ridley;
pub mod room_loading;
pub mod save_files;
pub mod sender;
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
pub use immutable::CameraRules;
pub use movement::MovementInputs;
use played::{departure, landing_site};
pub use systems::{Borrowed, Bus, Content, FrameInput, Rules, Selection, System};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Escape,
    Blackout,
    Intro,
    IntroRooms,
    Playback,
    SaveFiles,
    Departure,
    LandingSite,
    Zebes,
    Connected,
    Flashback,
    Discovery,
    HealthTail,
    Movement,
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
    SaveFiles(Box<save_files::State>),
    Departure(Box<departure::Run>),
    LandingSite(Box<landing_site::Run>),
    Zebes(Box<zebes::State>),
    Connected(Box<connected::State>),
    Flashback(Box<flashback::EncounterState>),
    Discovery(Box<discovery::DiscoveryState>),
    HealthTail(Box<health_tail::State>),
    Movement(samus_movement::Samus),
    MovementTouchdown(Box<movement_touchdown::State>),
    Audio(Box<audio_transport::State>),
    WeaponsContact(Box<weapons_projectiles::State>),
    IntroMissiles(Box<intro_missile_scope::State>),
    Systems(Box<World>, Selection),
    Progress(Box<run_progress::Progress>),
}

pub enum AdvanceInput<'a> {
    Blackout(blackout::Cut),
    Intro(played::intro::FrameEnd),
    IntroRooms(intro_rooms::Opportunity),
    Flashback(flashback::Cut<'a>),
    Playback(playback::Cut),
    SaveFiles(save_files::Input<'a>),
    IntroMissiles(intro_missile_scope::Input<'a>),
    Discovery(discovery::Frame),
    Departure(departure::Input),
    LandingSite(landing_site::Work),
    Zebes(screens_zebes::FrameAdvance),
    HealthTail(&'a health_tail::Frame),
    Connected {
        inputs: &'a connected::inputs::Inputs,
    },
    ConnectedMap {
        inputs: &'a connected::inputs::Inputs,
        map: connected::early_map::Inputs<'a>,
    },
    Movement {
        inputs: MovementInputs,
        world: world::Admitted<'a>,
    },
    MovementTouchdown(movement_touchdown::Input<'a>),
    Audio {
        offers: &'a [audio_transport::Offer],
        cadence: audio_transport::frame::FrameCadence,
    },
    WeaponsContact {
        input: &'a weapons_projectiles::UpdateInput,
        world: &'a weapons::QuietBeamWorld,
        contacts: &'a [weapons::DoorOpportunity],
    },
    WeaponsContactDrawing {
        shot: weapons::Opportunity<'a>,
        drawing: weapons::FlyingDraw<'a>,
    },
    Systems(FrameInput<'a>),
    Progress(&'a [run_progress::Report]),
    Missing(Scope),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductionOutputs {
    Explosion(Box<explosion::Output>),
    Blackout(Box<blackout::Output>),
    Intro(Option<Box<screens_intro::Report>>),
    IntroRooms(Option<Box<intro_rooms::FirstTurn>>),
    Flashback(flashback::Publication),
    Playback(playback::CutReport),
    SaveFiles(Box<save_files::Output>),
    IntroMissiles(Box<intro_missile_scope::Output>),
    Discovery(discovery::Publication),
    LandingSite,
    Zebes(Box<zebes::Output>),
    HealthTail(health_tail::Output),
    Connected(Box<connected::Outputs>),
    Movement(samus_movement::Outcome),
    MovementTouchdown(Box<movement_touchdown::Outputs>),
    Audio,
    WeaponsContact(weapons::WeaponsOutputs),
    WeaponsContactDrawing(Box<weapons::ShotDrawingOutputs>),
    Systems(Box<Bus>),
    Progress,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AdmissionFault {
    Departure(departure::Fault),
    Blackout(blackout::Fault),
    Playback,
    Zebes(zebes::Fault),
    Connected(connected::Fault),
    WrongScope,
    EmptySelection,
    MissingSystemState(System),
    MissingSystemContext(System),
    MissingPose(types::Pose),
    ConflictingPose(types::Pose),
    MovementTouchdownFigure,
    HealthTailOrigin,
    Audio(audio::Fault),
    Weapons(crate::weapons_projectiles_bridge::Fault),
    Appearance(ClipFault),
    ContentChanged,
    RulesChanged,
    Checkpoint(canonical::DecodeError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    Blackout(blackout::Fault),
    Intro(played::intro::Fault),
    IntroRooms(intro_rooms::Fault),
    SaveFiles(save_files::Fault),
    Departure(departure::Fault),
    LandingSite(landing_site::Fault),
    Zebes(zebes::Fault),
    WeaponImpactSound,
    HealthTailFrame,
    MissingInput(Scope),
    MissingSystemInput(System),
    PoseContent(types::Pose),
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
    Connected(connected::Fault),
    WrongScope,
    Unsupported(Unsupported),
    Movement(samus_movement::Unmoved<world::Refusal>),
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
    context: Arc<Context>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Production {
    state: OwnedState,
    context: Arc<Context>,
}

impl Production {
    pub fn admit(
        seed: ProductionSeed,
        content: ProductionContent,
        rules: ProductionRules,
    ) -> Result<Self, AdmissionFault> {
        let state = match (seed, &content, &rules) {
            (
                ProductionSeed::Systems(world, selection),
                ProductionContent::Systems(content),
                ProductionRules::Systems(rules),
            ) => {
                systems::validate(&world, selection, content, rules)?;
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
            ) => {
                if !playback::valid_phase(phase, content) {
                    return Err(AdmissionFault::Playback);
                }
                OwnedState::Playback(phase)
            }
            (
                ProductionSeed::SaveFiles(state),
                ProductionContent::SaveFiles(_),
                ProductionRules::SaveFiles,
            ) => OwnedState::SaveFiles(state),
            (
                ProductionSeed::IntroMissiles(state),
                ProductionContent::IntroMissiles(_),
                ProductionRules::IntroMissiles(_),
            ) => OwnedState::IntroMissiles(state),
            (
                ProductionSeed::Connected(state),
                ProductionContent::Connected(content),
                ProductionRules::Connected(_),
            ) => {
                content.movement.validate()?;
                state.validate(content).map_err(AdmissionFault::Connected)?;
                OwnedState::Connected(state)
            }
            (
                ProductionSeed::MovementTouchdown(state),
                ProductionContent::MovementTouchdown(content, audio),
                ProductionRules::MovementTouchdown(_),
            ) => {
                state.validate(content, audio)?;
                OwnedState::MovementTouchdown(state)
            }
            (
                ProductionSeed::Movement(samus),
                ProductionContent::Movement(content),
                ProductionRules::Movement(_),
            ) => {
                content.validate()?;
                if content.pose(samus.pose).is_none() {
                    return Err(AdmissionFault::MissingPose(samus.pose));
                }
                OwnedState::Movement(samus)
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
        };
        Ok(Self {
            state,
            context: Arc::new(Context { content, rules }),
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
    pub fn departure(&self) -> Option<&departure::Run> {
        if let OwnedState::Departure(run) = &self.state {
            Some(run)
        } else if let OwnedState::Escape(state) = &self.state
            && let escape_departure::State::Cinematics(c) = state.as_ref()
        {
            Some(&c.run)
        } else {
            None
        }
    }

    #[must_use]
    pub fn battery(&self) -> Option<types::save_files::BatteryImage> {
        match (&self.state, &self.context.content) {
            (OwnedState::Escape(state), ProductionContent::Escape(content)) => Some(
                save_files::image(&content.shaft.format, &state.files().cartridge),
            ),
            (OwnedState::Blackout(state), ProductionContent::Blackout(content)) => Some(
                save_files::image(&content.format, &state.owners.files.cartridge),
            ),
            (OwnedState::SaveFiles(state), ProductionContent::SaveFiles(format)) => {
                Some(save_files::image(format, &state.cartridge))
            }
            _ => None,
        }
    }

    #[must_use]
    pub const fn state(&self) -> &OwnedState {
        &self.state
    }

    #[must_use]
    pub const fn scope(&self) -> Scope {
        match self.state {
            OwnedState::Escape(_) => Scope::Escape,
            OwnedState::Blackout(_) => Scope::Blackout,
            OwnedState::Intro(_) => Scope::Intro,
            OwnedState::Playback(_) => Scope::Playback,
            OwnedState::SaveFiles(_) => Scope::SaveFiles,
            OwnedState::Departure(_) => Scope::Departure,
            OwnedState::LandingSite(_) => Scope::LandingSite,
            OwnedState::Zebes(_) => Scope::Zebes,
            OwnedState::Connected(_) => Scope::Connected,
            OwnedState::IntroRooms(_) => Scope::IntroRooms,
            OwnedState::Flashback(_) => Scope::Flashback,
            OwnedState::Discovery(_) => Scope::Discovery,
            OwnedState::HealthTail(_) => Scope::HealthTail,
            OwnedState::Movement(_) => Scope::Movement,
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
        let Context { content, rules } = self.context.as_ref();
        let outputs = match (&mut state, content, rules, input) {
            (
                OwnedState::Systems { world, selection },
                ProductionContent::Systems(content),
                ProductionRules::Systems(rules),
                AdvanceInput::Systems(input),
            ) => ProductionOutputs::Systems(Box::new(systems::advance(
                world, *selection, content, rules, input,
            )?)),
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
                OwnedState::SaveFiles(state),
                ProductionContent::SaveFiles(format),
                ProductionRules::SaveFiles,
                AdvanceInput::SaveFiles(input),
            ) => ProductionOutputs::SaveFiles(Box::new(state.advance(format, input).map_err(
                |refusal| ProductionFault::Unsupported(Unsupported::SaveFiles(refusal)),
            )?)),
            (
                OwnedState::Connected(state),
                ProductionContent::Connected(content),
                ProductionRules::Connected(rules),
                AdvanceInput::Connected { inputs },
            ) => ProductionOutputs::Connected(Box::new(
                state
                    .advance(inputs, content, rules)
                    .map_err(ProductionFault::Connected)?,
            )),
            (
                OwnedState::Connected(state),
                ProductionContent::Connected(content),
                ProductionRules::Connected(rules),
                AdvanceInput::ConnectedMap { inputs, map },
            ) => ProductionOutputs::Connected(Box::new(
                state
                    .advance_with_map(inputs, content, rules, Some(map))
                    .map_err(ProductionFault::Connected)?,
            )),
            (
                OwnedState::MovementTouchdown(state),
                ProductionContent::MovementTouchdown(content, audio),
                ProductionRules::MovementTouchdown(rules),
                AdvanceInput::MovementTouchdown(input),
            ) => ProductionOutputs::MovementTouchdown(Box::new(movement_touchdown::advance(
                state, content, audio, rules, &input,
            )?)),
            (
                OwnedState::Movement(samus),
                ProductionContent::Movement(content),
                ProductionRules::Movement(rules),
                AdvanceInput::Movement { inputs, world },
            ) => ProductionOutputs::Movement(
                movement::advance_scoped(samus, content, rules, &inputs, &world)?
                    .map_err(ProductionFault::Movement)?,
            ),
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
                state, input, content, *rules, world, contacts,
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
    pub fn transport(&self) -> Option<&audio_transport::State> {
        match &self.state {
            OwnedState::Audio(state) => Some(state),
            OwnedState::MovementTouchdown(state) => Some(&state.audio),
            OwnedState::Intro(_)
            | OwnedState::LandingSite(_)
            | OwnedState::Departure(_)
            | OwnedState::Connected(_)
            | OwnedState::IntroRooms(_)
            | OwnedState::Flashback(_)
            | OwnedState::Playback(_)
            | OwnedState::SaveFiles(_)
            | OwnedState::Discovery(_)
            | OwnedState::Escape(_)
            | OwnedState::Blackout(_)
            | OwnedState::Zebes(_)
            | OwnedState::HealthTail(_)
            | OwnedState::Movement(_)
            | OwnedState::WeaponsContact(_)
            | OwnedState::IntroMissiles(_)
            | OwnedState::Systems { .. }
            | OwnedState::Progress(_) => None,
        }
    }

    pub fn save(&self) -> Result<SavedProduction, SaveFault> {
        Ok(match &self.state {
            OwnedState::Playback(phase) => self.encode_save(*phase),
            OwnedState::SaveFiles(state) => self.encode_save(state.clone()),
            OwnedState::Escape(state) => self.encode_save(state.clone()),
            OwnedState::Blackout(state) => self.encode_save(state.clone()),
            OwnedState::Departure(state) => self.encode_save(state.clone()),
            OwnedState::LandingSite(state) => self.encode_save(state.clone()),
            OwnedState::Connected(state) => self.encode_save(state.clone()),
            OwnedState::IntroRooms(state) => self.encode_save(state.clone()),
            OwnedState::Flashback(state) => self.encode_save(state.clone()),
            OwnedState::Discovery(state) => self.encode_save(state.clone()),
            OwnedState::HealthTail(state) => self.encode_save(state.clone()),
            OwnedState::Zebes(state) => self.encode_save(state.clone()),
            OwnedState::Movement(state) => self.encode_save(*state),
            OwnedState::Audio(state) => self.encode_save(state.clone()),
            OwnedState::MovementTouchdown(state) => self.encode_save(state.clone()),
            OwnedState::WeaponsContact(state) => self.encode_save(state.clone()),
            OwnedState::IntroMissiles(state) => self.encode_save(state.clone()),
            OwnedState::Systems { world, selection } => SavedProduction {
                state: canonical::to_bytes(world),
                selection: Some(*selection),
                context: Arc::clone(&self.context),
            },
            OwnedState::Intro(_) | OwnedState::Progress(_) => {
                return Err(SaveFault::Unsupported(self.scope()));
            }
        })
    }

    fn encode_save<S: serde::Serialize>(&self, state: S) -> SavedProduction {
        SavedProduction {
            state: canonical::to_bytes(&state),
            selection: None,
            context: self.context.clone(),
        }
    }

    pub fn restore(
        saved: &SavedProduction,
        content: ProductionContent,
        rules: ProductionRules,
    ) -> Result<Self, AdmissionFault> {
        if saved.context.content != content {
            return Err(AdmissionFault::ContentChanged);
        }
        if saved.context.rules != rules {
            return Err(AdmissionFault::RulesChanged);
        }
        let seed = match &content {
            ProductionContent::Escape(_) => ProductionSeed::Escape(decode(saved)?),
            ProductionContent::Blackout(_) => ProductionSeed::Blackout(decode(saved)?),
            ProductionContent::IntroRooms(_) => ProductionSeed::IntroRooms(decode(saved)?),
            ProductionContent::Flashback(_) => ProductionSeed::Flashback(decode(saved)?),
            ProductionContent::Playback(_) => ProductionSeed::Playback(decode(saved)?),
            ProductionContent::SaveFiles(_) => ProductionSeed::SaveFiles(decode(saved)?),
            ProductionContent::IntroMissiles(_) => ProductionSeed::IntroMissiles(decode(saved)?),
            ProductionContent::Discovery(_) => ProductionSeed::Discovery(decode(saved)?),
            ProductionContent::Departure(_) => ProductionSeed::Departure(decode(saved)?),
            ProductionContent::LandingSite(_) => ProductionSeed::LandingSite(decode(saved)?),
            ProductionContent::Zebes(_) => ProductionSeed::Zebes(decode(saved)?),
            ProductionContent::Connected(_) => ProductionSeed::Connected(decode(saved)?),
            ProductionContent::HealthTail(_) => ProductionSeed::HealthTail(decode(saved)?),
            ProductionContent::Movement(_) => ProductionSeed::Movement(decode(saved)?),
            ProductionContent::MovementTouchdown(..) => {
                ProductionSeed::MovementTouchdown(decode(saved)?)
            }
            ProductionContent::Audio(_) => ProductionSeed::Audio(decode(saved)?),
            ProductionContent::WeaponsContact(_) => ProductionSeed::WeaponsContact(decode(saved)?),
            ProductionContent::Systems(_) => ProductionSeed::Systems(
                decode(saved)?,
                saved.selection.ok_or(AdmissionFault::WrongScope)?,
            ),
            ProductionContent::Intro(_) | ProductionContent::Progress => {
                return Err(AdmissionFault::WrongScope);
            }
        };
        Self::admit(seed, content, rules)
    }
}

fn decode<S: serde::de::DeserializeOwned>(saved: &SavedProduction) -> Result<S, AdmissionFault> {
    canonical::from_bytes(&saved.state).map_err(AdmissionFault::Checkpoint)
}
