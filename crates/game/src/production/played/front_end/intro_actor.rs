use super::super::intro::Fault;
use super::super::{flashback, intro_missiles as missiles, intro_rooms as rooms};
use super::ActorsContent;
use super::intro_cannon::{Cannon, VIEW};

pub(super) struct TurnOwners<'a> {
    pub(super) entry: &'a mut IntroEntryState,
    pub(super) cannon: &'a mut Cannon,
}

impl TurnOwners<'_> {
    pub(super) fn stock_at_start(&self, items: Set<types::Item>) -> hud::StockAtStart {
        hud::StockAtStart {
            counts: EnumMap::from_fn(|ammo| self.entry.supplies.ammunition[ammo].count),
            equipped: hud::Equipped {
                grapple_beam: items[types::Item::GrappleBeam],
                x_ray_scope: items[types::Item::XRayScope],
            },
        }
    }
}

pub(super) type ActorReplies = (
    player::appearance::SoundsWaiting,
    Option<player::appearance::PulseObservations>,
);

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
        charge: player::appearance::Charge::new(0).ok_or(Fault::IntroControls)?,
        hurt: hurt.ok_or(Fault::HurtNeighbours)?,
    })
}
use crate::intent::SpriteDraw;
use crate::production::playback::{self, Playback};
use ::save_files::{Gear, PlayerProfile};
use enum_map::EnumMap;
use player::intro_entry::state::{
    ControlMapChoice, EquipmentChange, IntroFile, Presence, Supplies,
};
use player::intro_entry::{IntroEntryState, IntroInput};
use render::RowColours;
use scenes::intro::{ButtonSetting, Equipment, FightReply, FrameAwaitingReply};
use types::item_controls::ItemControls;
use types::options::Settings;
use types::save_files::{Control, ControlBindings};
use types::supplies::{Ammo, Stock};
use types::{ControllerButton, Parity, Parts, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorFile {
    pub energy: Stock,
    pub reserves: Stock,
    pub owned: Gear,
    pub gear: Gear,
    pub buttons: ControlBindings,
    pub ammunition: EnumMap<Ammo, Stock>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actors {
    pub entry: IntroEntryState,
    pub owned: Gear,
    pub gear: Gear,
    pub rooms: Option<rooms::State>,
    pub battle: Option<Battle>,
    pub discovery: Option<super::DiscoveryRoom>,
    cannon: Cannon,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Battle {
    pub playback: Playback,
    pub encounter_draw: SpriteDraw,
    pub weapon_draws: [SpriteDraw; 2],
    pub encounter: flashback::EncounterState,
}

pub(super) struct FightTurn {
    pub(super) reply: FightReply,
    pub(super) flash: Option<flashback::FlashRow>,
    pub(super) sounds: Vec<super::Sound>,
}

impl Battle {
    fn actor_turn(
        &mut self,
        room: &mut rooms::State,
        owners: &mut TurnOwners<'_>,
        dissolve: u16,
        parity: Parity,
        motion: &rooms::Motion<'_>,
        content: &ActorsContent,
    ) -> Result<(Vec<projectiles::MissileCandidate>, Vec<super::Sound>), Fault> {
        let x = room.actor.samus.movement.position.x.pixel();
        let phase = self.playback.phase();
        let turn = self
            .playback
            .turn(playback::WholeX(x.0), playback::CrossfadeCount(dissolve));
        let control = room
            .actor
            .enter_turn(phase, motion.movement)
            .map_err(Fault::IntroRoom)?;
        if let Some(handoff) = turn.handoff {
            if handoff != playback::Handoff::StandLeft {
                return Err(Fault::IntroControls);
            }
            let standing = room
                .actor
                .stand_left(&content.room.appearance)
                .map_err(Fault::IntroRoom)?;
            room.actor.turns.place_at_handoff(standing);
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
        let (input, eligible) = owners.cannon.inputs(
            &room.actor,
            pad,
            owners
                .cannon
                .last_movie_press(owners.entry.controls[Control::Shoot])?,
            mode,
            &content.missiles,
        )?;
        let item_controls = room
            .actor
            .recorded_item_controls(control.item_controls, owners.stock_at_start(motion.items));
        let motion = room
            .actor_turn(pad, parity, &content.room.rooms, motion, item_controls)
            .map_err(Fault::IntroRoom)?;
        let candidates = owners.cannon.update(
            &mut room.actor,
            &mut owners.entry.supplies.ammunition[Ammo::Missiles],
            &input,
            eligible,
            &content.missiles,
        )?;
        if let Some(outcome) = &motion.movement {
            owners.cannon.moved(outcome);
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
        candidates: Vec<projectiles::MissileCandidate>,
        normal: RowColours,
    ) -> flashback::Effects {
        let play = flashback::RoomPlay {
            samus_x: room.actor.samus.movement.position.x.pixel(),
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
            match parity {
                Parity::Even => Parity::Odd,
                Parity::Odd => Parity::Even,
            },
            if frame
                .requests()
                .any(|request| request == scenes::intro::FlashbackRequest::HideFightSamusAndShots)
            {
                flashback::ReturnDissolve::ReachesZero
            } else {
                flashback::ReturnDissolve::Continuing
            },
            &play,
            normal,
        )
    }
}

impl Actors {
    #[must_use]
    pub const fn cannon_protection(&self) -> u16 {
        self.cannon.protection
    }

    pub(super) fn waiting(file: ActorFile, settings: Settings) -> Self {
        let intro_file = IntroFile {
            energy: file.energy.count,
            supplies: Supplies {
                energy_capacity: file.energy.capacity,
                ammunition: file.ammunition,
                reserves: file.reserves,
            },
            controls: file.buttons,
            settings,
        };
        let mut entry = IntroEntryState {
            supplies: intro_file.supplies,
            settings,
            controls: file.buttons,
            samus: Presence::Waiting { energy: 0 },
        };
        let _: Option<_> = player::intro_entry::receive(
            &mut entry,
            &player::intro_entry::IntroEntryRules::reference(),
            IntroInput::File(intro_file),
        );
        Self {
            entry,
            owned: file.owned,
            gear: file.gear,
            rooms: None,
            battle: None,
            discovery: None,
            cannon: Cannon::default(),
        }
    }

    #[must_use]
    pub const fn energy(&self) -> Option<Stock> {
        let current = match (&self.rooms, self.entry.samus) {
            (Some(room), _) => room.actor.health.energy.whole.get(),
            (None, Presence::Waiting { energy }) => energy,
            (None, Presence::Created { .. }) => return None,
        };
        Some(Stock {
            count: current,
            capacity: self.entry.supplies.energy_capacity,
        })
    }

    #[must_use]
    pub fn ammunition(&self, kind: Ammo) -> Stock {
        self.entry.supplies.ammunition[kind]
    }

    #[must_use]
    pub const fn reserves(&self) -> Stock {
        self.entry.supplies.reserves
    }

    #[must_use]
    pub const fn buttons(&self) -> &ControlBindings {
        &self.entry.controls
    }

    #[must_use]
    pub const fn players_map(&self) -> Option<&ControlBindings> {
        match &self.entry.samus {
            Presence::Created { players_map } => Some(players_map),
            Presence::Waiting { .. } => None,
        }
    }

    pub(super) fn equip(&mut self, equipment: Equipment) -> Result<(), Fault> {
        let change = EquipmentChange {
            missiles: Stock {
                count: equipment.missiles,
                capacity: equipment.missile_capacity,
            },
            map: match equipment.buttons {
                ButtonSetting::Default => ControlMapChoice::Default,
                ButtonSetting::PlayersOwn => ControlMapChoice::PlayersOwn,
            },
        };
        let mut entry = self.entry;
        let creation = player::intro_entry::receive(
            &mut entry,
            &player::intro_entry::IntroEntryRules::reference(),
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
        self.discovery.as_mut().ok_or(Fault::DiscoveryRoom)?.turn(
            room,
            &mut TurnOwners {
                entry: &mut self.entry,
                cannon: &mut self.cannon,
            },
            super::intro_discovery::Frame {
                dissolve,
                closes,
                parity,
            },
            &motion,
            content,
        )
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
        let visible = frame.state().fight == scenes::intro::state::FightVisibility::InFront;
        let (candidates, sounds) = if visible {
            let motion = motion(content, self.gear.items, replies)?;
            battle.actor_turn(
                room,
                &mut TurnOwners {
                    entry: &mut self.entry,
                    cannon: &mut self.cannon,
                },
                frame.state().dissolve,
                parity,
                &motion,
                content,
            )?
        } else {
            (Vec::new(), Vec::new())
        };
        let effects = battle.encounter_turn(
            frame,
            parity,
            room,
            candidates,
            content.encounter.normal_boss,
        );
        if let Some(hit) = effects.missile_impact {
            let slot = missiles::slot_from_id(hit.0).ok_or(Fault::IntroRoomTurn)?;
            if !missiles::hit(&mut room.actor.shots, slot, &content.missiles) {
                return Err(Fault::IntroRoomTurn);
            }
        }
        if visible {
            room.actor.health.protection = room
                .actor
                .health
                .play_frame(
                    player::health::Impact::Absent,
                    &player::health::HealthRules::REFERENCE,
                )
                .state
                .protection;
        }
        if let Some(ring) = effects.ring_knockback {
            let protection = player::health::ProtectionFrames::new(ring.invincible_beats)
                .ok_or(Fault::IntroRoomTurn)?;
            let hit = types::Hit {
                side: ring.direction,
                push: types::PushFrames::new(ring.knockback_beats).ok_or(Fault::IntroRoomTurn)?,
            };
            room.actor.health = room.actor.health.apply_ring_protection(protection);
            room.actor.samus.movement.apply_ring_push(hit);
        }
        let hiding = effects.intro == Some(flashback::FightCue::HideSamus);
        battle.weapon_draws = if visible && !hiding {
            self.cannon.drawn(movie);
            missiles::draw_twice(&mut room.actor.shots, VIEW, &content.missiles)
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
            reply: if effects.intro == Some(flashback::FightCue::CuePageTwo) {
                FightReply::ReadyToReturn
            } else {
                FightReply::Fighting
            },
            sounds,
            flash: effects.palette,
        })
    }
}
