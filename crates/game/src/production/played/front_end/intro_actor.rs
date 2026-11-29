//! The chosen file's actor and controls across the opening and the playable intro room.

use super::super::intro::Fault;
use super::super::{flashback, intro_missiles as missiles, intro_rooms as rooms};
use super::ActorsContent;
use super::intro_cannon::{Cannon, VIEW};

/// What a playable room actor reads of the platform each turn: audio's queue count, and the
/// suit selection and grapple activity its hurt colours read, as observed, or none where the
/// platform has no observation.
pub(super) type ActorReplies = (
    samus_appearance::SoundsWaiting,
    Option<samus_appearance::PulseObservations>,
);

/// Her motion in the intro's rooms: the scoped content and rules, the `items` she has on loan,
/// no charge, and the frame's `replies`.
///
/// # Errors
/// [`Fault::HurtNeighbours`] when the frame has no observed hurt opportunity, and
/// [`Fault::IntroControls`] if the appearance refuses a charge of 0.
fn motion(
    content: &ActorsContent,
    items: types::Set<types::Item>,
    (waiting, hurt): ActorReplies,
) -> Result<rooms::Motion<'_>, Fault> {
    Ok(rooms::Motion {
        movement: &content.room.movement,
        appearance: &content.room.appearance,
        movement_rules: &content.rules.movement,
        appearance_rules: &content.rules.appearance,
        items,
        sounds_waiting: waiting,
        charge: samus_appearance::Charge::new(0).ok_or(Fault::IntroControls)?,
        hurt: hurt.ok_or(Fault::HurtNeighbours)?,
    })
}
use crate::intent::SpriteDraw;
use crate::production::playback::{self, Playback};
use enum_map::EnumMap;
use samus_intro_entry::{IntroEntryState, IntroInput};
use screens_intro::{ButtonSetting, Equipment, FightReply, FrameAwaitingReply};
use types::intro_entry::{ControlMapChoice, EquipmentChange, IntroFile, Presence, Supplies};
use types::item_controls::ItemControls;
use types::options::Settings;
use types::save_files::{Ammunition, Control, ControlBindings, Gear, PlayerProfile, Supply};
use types::{ControllerButton, Parity, Parts, RowColours, Set};

/// The starting quantities handed to the intro by the file selection and options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorFile {
    /// Her chosen file's energy and capacity.
    pub energy: Supply,
    /// Her chosen file's reserve energy and capacity.
    pub reserves: Supply,
    /// All gear the file owns.
    pub owned: Gear,
    /// Gear in use when the file began.
    pub gear: Gear,
    /// The controls to restore when the intro returns its loan.
    pub buttons: ControlBindings,
    /// Ammunition before the loan.
    pub ammunition: EnumMap<Ammunition, Supply>,
}

impl From<&PlayerProfile> for ActorFile {
    fn from(profile: &PlayerProfile) -> Self {
        Self {
            energy: profile.energy,
            reserves: profile.reserves,
            owned: profile.owned,
            gear: profile.in_use,
            buttons: profile.controls,
            ammunition: profile.ammunition,
        }
    }
}

/// The actor, her loan and the encounter currently selected by the scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actors {
    /// samus-intro-entry's State: her supplies, settings and control map in use, and whether
    /// she exists, with the player's kept map once she does.
    pub entry: IntroEntryState,
    /// All gear the file owns, which the file carries past the intro.
    pub owned: Gear,
    /// Gear in use when the file began.
    pub gear: Gear,
    /// Her motion, health, ammunition and appearance once the intro creates her.
    pub rooms: Option<rooms::State>,
    /// The fight when it has begun.
    pub battle: Option<Battle>,
    /// The discovery encounter when page 2 selects it.
    pub discovery: Option<super::DiscoveryRoom>,
}

/// The two owners that take a turn on either side of Samus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Battle {
    /// The recorded controls.
    pub playback: Playback,
    cannon: Cannon,
    /// The encounter pictures after the two missile visits.
    pub encounter_draw: SpriteDraw,
    /// Both prepared missile and exhaust draws in their production order.
    pub weapon_draws: [SpriteDraw; 2],
    /// The encounter situated in the room's background.
    pub encounter: flashback::EncounterState,
}

pub(super) struct FightTurn {
    pub(super) reply: FightReply,
    pub(super) flash: Option<RowColours>,
    pub(super) sounds: Vec<super::Sound>,
}

impl Battle {
    fn actor_turn(
        &mut self,
        room: &mut rooms::State,
        entry: &mut IntroEntryState,
        dissolve: u16,
        parity: Parity,
        motion: &rooms::Motion<'_>,
        content: &ActorsContent,
    ) -> Result<
        (
            Vec<weapons_projectiles::MissileCandidate>,
            Vec<super::Sound>,
        ),
        Fault,
    > {
        let x = room.actor.samus.movement.0.position.x.pixel();
        let phase = self.playback.phase();
        let turn = self
            .playback
            .turn(playback::WholeX(x.0), playback::CrossfadeCount(dissolve));
        let control = samus_intro_turns::control_turn(phase);
        room.actor
            .sample_body(phase, motion.movement)
            .map_err(Fault::IntroRoom)?;
        if let Some(handoff) = turn.handoff {
            if handoff != playback::Handoff::StandLeft {
                return Err(Fault::IntroControls);
            }
            let standing = room
                .actor
                .stand_left(&content.room.appearance)
                .map_err(Fault::IntroRoom)?;
            room.actor.turns.0.poses.remember(standing);
        }
        let pad = match (control.item_controls, turn.pad) {
            (ItemControls::Ran, Some(pad)) => rooms::DemoPad {
                held: playback::buttons(pad.current.held),
                pressed: playback::buttons(pad.current.pressed),
            },
            (ItemControls::Skipped, None) => rooms::DemoPad::default(),
            _ => return Err(Fault::IntroControls),
        };
        let mode = control.weapons;
        let (input, eligible) = self.cannon.inputs(
            &room.actor,
            pad,
            entry.controls[Control::Shoot],
            mode,
            &content.missiles,
        )?;
        let motion = room
            .actor_turn(
                pad,
                parity,
                &content.room.rooms,
                motion,
                control.item_controls,
            )
            .map_err(Fault::IntroRoom)?;
        let candidates = self.cannon.update(
            &mut room.actor,
            &mut entry.supplies.ammunition[Ammunition::Missiles].current,
            &input,
            eligible,
            &content.missiles,
        )?;
        if let Some(outcome) = &motion.movement {
            self.cannon.moved(outcome);
        }
        Ok((
            candidates,
            motion
                .sounds
                .into_iter()
                .map(super::Sound::Appearance)
                .collect(),
        ))
    }

    fn encounter_turn(
        &mut self,
        frame: &FrameAwaitingReply<'_>,
        parity: Parity,
        room: &rooms::State,
        candidates: Vec<weapons_projectiles::MissileCandidate>,
    ) -> flashback::Effects {
        let play = flashback::RoomPlay {
            samus_x: room.actor.samus.movement.0.position.x.pixel(),
            shots: candidates
                .into_iter()
                .map(|candidate| flashback::ShotCandidate {
                    id: flashback::ShotId(missiles::slot_id(candidate.slot)),
                    kind: flashback::ShotKind::Missile,
                    x: core::num::Wrapping(candidate.whole_x),
                })
                .collect(),
        };
        flashback::turn(
            &mut self.encounter,
            flashback::Rules::REFERENCE,
            // Residual (#1017): the encounter runs on the flipped frame parity.
            match parity {
                Parity::Even => Parity::Odd,
                Parity::Odd => Parity::Even,
            },
            if frame
                .requests()
                .any(|request| request == screens_intro::FlashbackRequest::HideFightSamusAndShots)
            {
                flashback::ReturnDissolve::ReachesZero
            } else {
                flashback::ReturnDissolve::Continuing
            },
            &play,
        )
    }

    /// The live ammunition, selected item and incoming-shot protection after room work, with
    /// her missile count from samus-intro-entry's State.
    #[must_use]
    pub fn supplies(&self, actor: &rooms::Actor, entry: &IntroEntryState) -> missiles::Supplies {
        self.cannon.supplies(
            actor,
            entry.supplies.ammunition[Ammunition::Missiles].current,
        )
    }
}

impl Actors {
    pub(super) fn waiting(file: ActorFile, settings: Settings) -> Self {
        let intro_file = IntroFile {
            energy: file.energy.current,
            supplies: Supplies {
                energy_capacity: file.energy.maximum,
                ammunition: file.ammunition,
                reserves: file.reserves,
            },
            controls: file.buttons,
            settings,
        };
        // The file replaces the whole State, so the State it arrives on is never read.
        let mut entry = IntroEntryState {
            supplies: intro_file.supplies,
            settings,
            controls: file.buttons,
            samus: Presence::Waiting { energy: 0 },
        };
        let _: Option<_> = samus_intro_entry::receive(
            &mut entry,
            &samus_intro_entry::Rules::reference(),
            IntroInput::File(intro_file),
        );
        Self {
            entry,
            owned: file.owned,
            gear: file.gear,
            rooms: None,
            battle: None,
            discovery: None,
        }
    }

    /// Energy and capacity: the file's energy while she waits, her health owner's once she
    /// exists.
    #[must_use]
    pub const fn energy(&self) -> Option<Supply> {
        let current = match (&self.rooms, self.entry.samus) {
            (Some(room), _) => room.actor.health.0.energy.whole.get(),
            (None, Presence::Waiting { energy }) => energy,
            (None, Presence::Created { .. }) => return None,
        };
        Some(Supply {
            current,
            maximum: self.entry.supplies.energy_capacity,
        })
    }

    /// Ammunition and capacities, which the weapons debit in the played scenes.
    #[must_use]
    pub fn ammunition(&self, kind: Ammunition) -> Supply {
        self.entry.supplies.ammunition[kind]
    }

    /// Reserve energy and its capacity.
    #[must_use]
    pub const fn reserves(&self) -> Supply {
        self.entry.supplies.reserves
    }

    /// The control map in use.
    #[must_use]
    pub const fn buttons(&self) -> &ControlBindings {
        &self.entry.controls
    }

    /// The player's own control map, kept for the return once the lend created her.
    #[must_use]
    pub const fn players_map(&self) -> Option<&ControlBindings> {
        match &self.entry.samus {
            Presence::Created { players_map } => Some(players_map),
            Presence::Waiting { .. } => None,
        }
    }

    /// The intro's lend or return reaches samus-intro-entry. A lend that creates her makes her
    /// owners' fresh States from the creation.
    pub(super) fn equip(&mut self, equipment: Equipment) -> Result<(), Fault> {
        let change = EquipmentChange {
            missiles: Supply {
                current: equipment.missiles,
                maximum: equipment.missile_capacity,
            },
            map: match equipment.buttons {
                ButtonSetting::Default => ControlMapChoice::Default,
                ButtonSetting::PlayersOwn => ControlMapChoice::PlayersOwn,
            },
        };
        let mut entry = self.entry;
        let creation = samus_intro_entry::receive(
            &mut entry,
            &samus_intro_entry::Rules::reference(),
            IntroInput::Change(change),
        );
        match (creation, &self.rooms) {
            (Some(creation), None) => {
                let actor = rooms::Actor::created(&creation).map_err(Fault::IntroRoom)?;
                self.rooms = Some(rooms::State::new(actor, None));
            }
            (None, Some(_)) => {}
            (Some(_), Some(_)) | (None, None) => return Err(Fault::ActorUnstarted),
        }
        self.entry = entry;
        Ok(())
    }

    pub(super) fn start(&mut self, height: i16, content: &ActorsContent) -> Result<(), Fault> {
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        room.start(
            rooms::Start::Fight,
            &content.room.rooms,
            &content.room.appearance,
        )
        .map_err(Fault::IntroRoom)?;
        let background = flashback::RoomBackgroundY(height);
        let mut encounter = flashback::EncounterState::before_encounter(background);
        flashback::start(&mut encounter, background);
        let mut playback = Playback::new(content.pad.clone());
        if playback.start(playback::SceneStart::Battle) != Some(playback::Handoff::StartBattle) {
            return Err(Fault::IntroControls);
        }
        self.battle = Some(Battle {
            playback,
            cannon: Cannon::default(),
            encounter_draw: SpriteDraw::default(),
            weapon_draws: Default::default(),
            encounter,
        });
        Ok(())
    }

    pub(super) fn start_discovery(&mut self, content: &ActorsContent) -> Result<(), Fault> {
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        let discovery = super::DiscoveryRoom::start(room, content)?;
        self.battle = None;
        self.discovery = Some(discovery);
        Ok(())
    }

    pub(super) fn discovery_turn(
        &mut self,
        dissolve: u16,
        closes: bool,
        parity: Parity,
        replies: ActorReplies,
        content: &ActorsContent,
    ) -> Result<super::intro_discovery::DiscoveryTurn, Fault> {
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        let motion = motion(content, self.gear.items, replies)?;
        self.discovery
            .as_mut()
            .ok_or(Fault::DiscoveryRoom)?
            .turn(room, dissolve, closes, parity, &motion, content)
    }

    pub(super) fn turn(
        &mut self,
        frame: &FrameAwaitingReply<'_>,
        parity: Parity,
        movie: Set<ControllerButton>,
        replies: ActorReplies,
        content: &ActorsContent,
    ) -> Result<FightTurn, Fault> {
        let Some(battle) = &mut self.battle else {
            return Ok(FightTurn {
                reply: FightReply::Fighting,
                flash: None,
                sounds: Vec::new(),
            });
        };
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        // Residual (#1017): her turn, health tick and shots run only while the fight is visible.
        let visible = frame.state().fight == types::intro::FightVisibility::InFront;
        let (candidates, sounds) = if visible {
            let motion = motion(content, self.gear.items, replies)?;
            battle.actor_turn(
                room,
                &mut self.entry,
                frame.state().dissolve,
                parity,
                &motion,
                content,
            )?
        } else {
            (Vec::new(), Vec::new())
        };
        let effects = battle.encounter_turn(frame, parity, room, candidates);
        if let Some(hit) = effects.missile_impact {
            let slot = missiles::slot_from_id(hit.0).ok_or(Fault::IntroRoomTurn)?;
            if !missiles::hit(&mut room.actor.shots.0, slot, &content.missiles) {
                return Err(Fault::IntroRoomTurn);
            }
        }
        if visible {
            room.actor.health.0.protection = room
                .actor
                .health
                .0
                .play_frame(
                    samus_health::Impact::Absent,
                    &samus_health::Rules::REFERENCE,
                )
                .state
                .protection;
        }
        // Residual (#1184): the ring's protection and push are written here.
        if let Some(ring) = effects.ring_knockback {
            room.actor.health.0.protection =
                samus_health::ProtectionFrames::new(ring.invincible_beats)
                    .ok_or(Fault::IntroRoomTurn)?;
            let push = &mut room.actor.samus.movement.0.knockback;
            push.side = ring.direction;
            push.time_left =
                types::PushFrames::new(ring.knockback_beats).ok_or(Fault::IntroRoomTurn)?;
        }
        let hiding = effects.intro == Some(flashback::IntroRequest::HideSamus);
        battle.weapon_draws = if visible && !hiding {
            battle.cannon.drawn(movie);
            missiles::draw_twice(&mut room.actor.shots.0, VIEW, &content.missiles)
                .map_err(Fault::IntroWeapon)?
        } else {
            Default::default()
        };
        battle.encounter_draw = flashback::draw(
            &battle.encounter,
            &content.encounter,
            types::Pair {
                x: core::num::Wrapping(VIEW.0.x),
                y: core::num::Wrapping(VIEW.0.y),
            },
        );
        Ok(FightTurn {
            reply: if effects.intro == Some(flashback::IntroRequest::CuePageTwo) {
                FightReply::ReadyToReturn
            } else {
                FightReply::Fighting
            },
            sounds,
            flash: effects
                .palette
                .map(|flash| flashback::flash_colours(&content.encounter, flash)),
        })
    }
}
