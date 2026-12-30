use super::super::intro::Fault;
use super::super::{flashback, intro_missiles, intro_rooms};
use super::ActorsContent;
use super::intro_cannon::{Cannon, RecordedFire, VIEW};
use super::intro_discovery;
use crate::production::systems::intro_timing::motion;
use core::num::Wrapping;

pub(super) struct TurnOwners<'a> {
    pub(super) room: &'a mut intro_rooms::State<Box<projectiles::State>>,
    pub(super) entry: &'a mut IntroEntryState,
    pub(super) cannon: &'a mut Cannon,
    pub(super) entry_items: Set<types::Item>,
}

impl TurnOwners<'_> {
    pub(super) fn stock_at_start(&self, items: Set<types::Item>) -> hud::StockAtStart {
        hud::StockAtStart {
            counts: self.entry.supplies.ammunition.map(available_units),
            equipped: items,
        }
    }
}

const fn available_units(_ammo: Ammo, stock: Stock) -> u16 {
    stock.count
}

use crate::intent::SpriteDraw;
use crate::production::playback::{self, Playback};
use ::save_files::{Gear, PlayerProfile};
use player::intro_entry::state::{EquipmentChange, IntroFile, Presence, Supplies};
use player::intro_entry::{IntroEntryState, IntroInput};

use scenes::intro::FightReply;
use types::item_controls::ItemControls;
use types::options::Settings;
use types::save_files::{Control, ControlBindings};
use types::supplies::{Ammo, Stock};
use types::{ControllerButton, Parity, Parts, Set};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Actors {
    pub entry: IntroEntryState,
    pub owned: Gear,
    pub gear: Gear,
    pub rooms: Option<intro_rooms::State<Box<projectiles::State>>>,
    pub battle: Option<Battle>,
    pub discovery: Option<super::DiscoveryRoom>,
    cannon: Cannon,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Battle {
    pub playback: Playback,
    pub encounter_draw: SpriteDraw,
    pub weapon_draws: [crate::intent::SpriteDraw; projectiles::INTRO_PRESENTATIONS],
    pub encounter: flashback::EncounterState,
}

#[derive(Clone, Copy)]
pub(in crate::production) struct FightWork {
    pub(in crate::production) participation: scenes::intro::SamusTurn,
    pub(in crate::production) dissolve: u16,
    pub(in crate::production) returning: flashback::ReturnDissolve,
    pub(in crate::production) encounter_parity: Parity,
    pub(in crate::production) movie_pressed: Set<ControllerButton>,
    pub(in crate::production) actor_parity: Parity,
}

struct ActorTiming {
    dissolve: playback::CrossfadeCount,
    parity: Parity,
}

#[derive(Default)]
struct SamusTurn {
    missiles: Vec<projectiles::MissileCandidate>,
    sounds: Vec<sound::EffectOffer>,
    suit: Option<render::RowColours>,
}

pub(in crate::production) struct FightTurn {
    pub(in crate::production) suit: Option<render::RowColours>,
    pub(in crate::production) reply: FightReply,
    pub(in crate::production) flash: Option<flashback::FlashRow>,
    pub(in crate::production) sounds: Vec<sound::EffectOffer>,
}

impl FightTurn {
    const WAITING: Self = Self {
        reply: FightReply::Fighting,
        flash: None,
        suit: None,
        sounds: Vec::new(),
    };
}

impl Battle {
    pub(crate) fn drawn(
        &mut self,
        weapon_draws: [crate::intent::SpriteDraw; projectiles::INTRO_PRESENTATIONS],
        encounter_draw: SpriteDraw,
    ) {
        self.weapon_draws = weapon_draws;
        self.encounter_draw = encounter_draw;
    }

    fn actor_turn(
        &mut self,
        owners: &mut TurnOwners<'_>,
        ActorTiming { dissolve, parity }: ActorTiming,
        content: &ActorsContent,
    ) -> Result<SamusTurn, Fault> {
        let motion = motion(content, owners.entry_items)?;
        let Wrapping(x) = owners.room.actor.samus.movement.position.x.pixel();
        let phase = self.playback.phase();
        let turn = self
            .playback
            .turn(&content.pad, playback::WholeX(x), dissolve);
        let control = owners
            .room
            .actor
            .enter_turn(phase, motion.movement)
            .map_err(Fault::IntroRoom)?;
        if let Some(handoff) = turn.handoff {
            stand_at_handoff(owners, handoff, content)?;
        }
        let pad = demo_pad(control.item_controls, turn.pad)?;
        let step = DemoStep {
            frame: intro_rooms::PadFrame { pad, parity },
            control,
        };
        demo_move(owners, step, motion, content)
    }

    fn encounter_turn(
        &mut self,
        work: FightWork,
        play: &flashback::RoomPlay,
        programs: &scenes::flashback::EncounterContent,
    ) -> flashback::Effects {
        scenes::flashback::beat(
            &mut self.encounter,
            flashback::Rules::REFERENCE,
            flashback::EncounterTurn {
                parity: work.encounter_parity,
                dissolve: work.returning,
                play,
            },
            programs,
        )
    }
}

fn stand_at_handoff(
    owners: &mut TurnOwners<'_>,
    handoff: playback::Handoff,
    content: &ActorsContent,
) -> Result<(), Fault> {
    require_standing(handoff)?;
    let standing = owners
        .room
        .actor
        .stand_left(&content.room.appearance)
        .map_err(Fault::IntroRoom)?;
    owners.room.actor.turns.place_at_handoff(standing);
    Ok(())
}

fn demo_pad(
    item_controls: ItemControls,
    sample: Option<scenes::playback::DemoPad>,
) -> Result<intro_rooms::DemoPad, Fault> {
    match (item_controls, sample) {
        (ItemControls::Ran, Some(pad)) => Ok(intro_rooms::DemoPad {
            held: playback::buttons(pad.current.held),
            pressed: playback::buttons(pad.current.pressed),
        }),
        (ItemControls::Skipped, None) => Ok(intro_rooms::DemoPad::default()),
        _ => Err(Fault::IntroControls),
    }
}

struct DemoStep {
    frame: intro_rooms::PadFrame,
    control: player::intro_turns::ControlTurn,
}

fn demo_move(
    owners: &mut TurnOwners<'_>,
    DemoStep { frame, control }: DemoStep,
    motion: intro_rooms::Motion<'_>,
    content: &ActorsContent,
) -> Result<SamusTurn, Fault> {
    let previous = owners
        .cannon
        .last_movie_press(owners.entry.controls[Control::Shoot])?;
    let input = owners.cannon.inputs(
        &owners.room.actor,
        RecordedFire::of(frame.pad, previous, control.weapons),
        &content.missiles,
    )?;
    let item_controls = owners
        .room
        .actor
        .recorded_item_controls(control.item_controls, owners.stock_at_start(motion.items));
    let room_motion = owners
        .room
        .actor_turn(
            frame,
            intro_rooms::RoomMotion {
                content: &content.room.rooms,
                motion,
            },
            item_controls,
        )
        .map_err(Fault::IntroRoom)?;
    let candidates = publish_update(owners, &input, &content.missiles)?;
    if let Some(outcome) = &room_motion.movement {
        owners.cannon.moved(outcome);
    }
    Ok(SamusTurn {
        missiles: candidates,
        sounds: room_motion.sounds,
        suit: room_motion.colours,
    })
}

fn publish_update(
    owners: &mut TurnOwners<'_>,
    input: &super::intro_cannon::PreparedInput,
    missiles: &intro_missiles::Content,
) -> Result<Vec<projectiles::MissileCandidate>, Fault> {
    let stock = owners.entry.supplies.ammunition[Ammo::Missiles];
    let prepared = input.update(&owners.room.actor, stock, missiles)?;
    owners
        .cannon
        .publish(&mut owners.room.actor, &mut owners.entry.supplies, prepared)
}

fn require_standing(handoff: playback::Handoff) -> Result<(), Fault> {
    let _ = Some(handoff)
        .filter(|&direction| direction == playback::Handoff::StandLeft)
        .ok_or(Fault::IntroControls)?;
    Ok(())
}

fn apply_impact(
    shots: &mut projectiles::State,
    id: u8,
    content: &intro_missiles::Content,
) -> Result<(), Fault> {
    let slot = intro_missiles::slot_from_id(id).ok_or(Fault::IntroRoomTurn)?;
    intro_missiles::hit(shots, slot, content).map_err(|_| Fault::IntroRoomTurn)
}

impl Actors {
    pub fn enter_room(&mut self, room: intro_rooms::State<Box<projectiles::State>>, missiles: u16) {
        self.rooms = Some(room);
        self.entry.hold_missiles(missiles);
        self.battle = None;
    }

    #[must_use]
    pub const fn cannon_protection(&self) -> u16 {
        self.cannon.protection
    }

    pub(super) fn waiting(file: &PlayerProfile, settings: Settings) -> Self {
        let intro_file = IntroFile {
            energy: file.energy.count,
            supplies: Supplies {
                energy_capacity: file.energy.capacity,
                ammunition: file.ammunition,
                reserves: file.reserves,
            },
            controls: file.controls,
            settings,
        };
        let mut entry = IntroEntryState {
            supplies: intro_file.supplies,
            settings,
            controls: file.controls,
            samus: Presence::Waiting { energy: 0 },
        };
        let _: Option<player::intro_entry::Creation> = entry.receive(
            &player::intro_entry::IntroEntryRules::reference(),
            IntroInput::File(intro_file),
        );
        Self {
            entry,
            owned: file.owned,
            gear: file.in_use,
            rooms: None,
            battle: None,
            discovery: None,
            cannon: Cannon::default(),
        }
    }

    #[must_use]
    pub const fn energy(&self) -> Option<Stock> {
        let capacity = self.entry.supplies.energy_capacity;
        match (&self.rooms, self.entry.samus) {
            (Some(room), _) => Some(Stock {
                count: room.actor.health.energy.whole.get(),
                capacity,
            }),
            (None, Presence::Waiting { energy }) => Some(Stock {
                count: energy,
                capacity,
            }),
            (None, Presence::Created { .. }) => None,
        }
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

    pub(in crate::production) fn equip(&mut self, change: EquipmentChange) -> Result<(), Fault> {
        let mut entry = self.entry;
        let creation = entry.receive(
            &player::intro_entry::IntroEntryRules::reference(),
            IntroInput::Change(change),
        );
        match (creation, &self.rooms) {
            (Some(created), None) => {
                let actor = intro_rooms::Actor::created(&created).map_err(Fault::IntroRoom)?;
                self.rooms = Some(intro_rooms::State::new(actor, None));
                Ok(())
            }
            (None, Some(_)) => Ok(()),
            (Some(_), Some(_)) | (None, None) => Err(Fault::ActorUnstarted),
        }?;
        self.entry = entry;
        Ok(())
    }

    pub(in crate::production) fn start(
        &mut self,
        height: i16,
        content: &ActorsContent,
    ) -> Result<(), Fault> {
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        room.start(
            intro_rooms::RoomStart::Fight,
            &content.room.rooms,
            &content.room.appearance,
        )
        .map_err(Fault::IntroRoom)?;
        let background = flashback::RoomBackgroundY(height);
        let mut encounter = flashback::EncounterState::before_encounter(background);
        encounter.admit_start(background);
        let mut playback = Playback::OFF;
        if playback.start(&content.pad, playback::SceneStart::Battle)
            == Some(playback::Handoff::StartBattle)
        {
            self.battle = Some(Battle {
                playback,
                encounter_draw: SpriteDraw::default(),
                weapon_draws: Default::default(),
                encounter,
            });
            Ok(())
        } else {
            Err(Fault::IntroControls)
        }
    }

    pub(in crate::production) fn start_discovery(
        &mut self,
        content: &ActorsContent,
    ) -> Result<(), Fault> {
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        let discovery = super::DiscoveryRoom::start(room, content)?;
        self.battle = None;
        self.discovery = Some(discovery);
        Ok(())
    }

    pub(in crate::production) fn discovery_turn(
        &mut self,
        frame: intro_discovery::Frame,
        content: &ActorsContent,
    ) -> Result<super::intro_discovery::DiscoveryTurn, Fault> {
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        let turn_content = intro_discovery::TurnContent {
            motion: motion(content, self.gear.items)?,
            actors: content,
        };
        self.discovery.as_mut().ok_or(Fault::DiscoveryRoom)?.turn(
            &mut TurnOwners {
                room,
                entry: &mut self.entry,
                cannon: &mut self.cannon,
                entry_items: self.gear.items,
            },
            frame,
            &turn_content,
        )
    }

    pub(in crate::production) fn fight_turn(
        &mut self,
        turn: FightWork,

        content: &ActorsContent,
    ) -> Result<FightTurn, Fault> {
        let Some(battle) = &mut self.battle else {
            return Ok(FightTurn::WAITING);
        };
        let room = self.rooms.as_mut().ok_or(Fault::ActorUnstarted)?;
        let participation = turn.participation;
        let owners = TurnOwners {
            room,
            entry: &mut self.entry,
            cannon: &mut self.cannon,
            entry_items: self.gear.items,
        };
        let samus = battle.fight_samus(owners, turn, content)?;
        let play = room_play(&room.actor, samus.missiles);
        let effects = battle.encounter_turn(turn, &play, &content.encounter.scene);
        follow_encounter(&mut room.actor, &effects, participation, &content.missiles)?;
        let weapon_draws = if turn.participation.should_draw_after(effects.intro) {
            self.cannon.drawn(turn.movie_pressed);
            intro_missiles::draw_twice(&mut room.actor.shots, VIEW, &content.missiles)
                .map_err(Fault::IntroWeapon)?
        } else {
            Default::default()
        };
        let encounter_draw = encounter_picture(&battle.encounter, &content.encounter);
        battle.drawn(weapon_draws, encounter_draw);
        Ok(FightTurn {
            reply: fight_reply(effects.intro),
            sounds: samus.sounds,
            suit: samus.suit,
            flash: effects.palette,
        })
    }
}

fn room_play(
    actor: &intro_rooms::Actor<Box<projectiles::State>>,
    missiles: Vec<projectiles::MissileCandidate>,
) -> flashback::RoomPlay {
    flashback::RoomPlay {
        samus_x: actor.samus.movement.position.x.pixel(),
        shots: missiles
            .into_iter()
            .map(|candidate| flashback::ShotCandidate {
                id: flashback::ShotId(intro_missiles::slot_id(candidate.slot)),
                kind: flashback::ShotKind::Missile,
                x: Wrapping(candidate.whole_x),
            })
            .collect(),
    }
}

fn follow_encounter(
    actor: &mut intro_rooms::Actor<Box<projectiles::State>>,
    effects: &flashback::Effects,
    participation: scenes::intro::SamusTurn,
    missiles: &intro_missiles::Content,
) -> Result<(), Fault> {
    if let Some(flashback::ShotId(hit)) = effects.missile_impact {
        apply_impact(&mut actor.shots, hit, missiles)?;
    }
    if participation.should_play() {
        actor
            .health
            .count_down_protection(&player::health::HealthRules::REFERENCE);
    }
    if let Some(ring) = effects.ring_knockback {
        knock_back(actor, ring)?;
    }
    Ok(())
}

fn knock_back(
    actor: &mut intro_rooms::Actor<Box<projectiles::State>>,
    ring: flashback::RingKnockback,
) -> Result<(), Fault> {
    let protection =
        player::health::ProtectionFrames::new(ring.invincible_beats).ok_or(Fault::IntroRoomTurn)?;
    let hit = types::Hit {
        side: ring.direction,
        push: types::PushFrames::new(ring.knockback_beats).ok_or(Fault::IntroRoomTurn)?,
    };
    actor.health.ring_protect(protection);
    actor.samus.movement.apply_ring_push(hit);
    Ok(())
}

fn encounter_picture(
    encounter: &flashback::EncounterState,
    content: &data::assets::flashback::Scene,
) -> SpriteDraw {
    let projectiles::ScreenOrigin(view) = VIEW;
    flashback::draw(
        encounter,
        content,
        types::Pair {
            x: Wrapping(view.x),
            y: Wrapping(view.y),
        },
    )
}

impl Battle {
    fn fight_samus(
        &mut self,
        mut owners: TurnOwners<'_>,
        turn: FightWork,
        content: &ActorsContent,
    ) -> Result<SamusTurn, Fault> {
        if turn.participation.should_play() {
            self.actor_turn(
                &mut owners,
                ActorTiming {
                    dissolve: playback::CrossfadeCount(turn.dissolve),
                    parity: turn.actor_parity,
                },
                content,
            )
        } else {
            Ok(SamusTurn::default())
        }
    }
}

fn fight_reply(cue: Option<flashback::FightCue>) -> FightReply {
    if cue == Some(flashback::FightCue::CuePageTwo) {
        FightReply::ReadyToReturn
    } else {
        FightReply::Fighting
    }
}
