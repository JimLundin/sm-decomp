use super::{Fault, Refusal, Saved, Work, population, refused, station};
use crate::production::weapons;
use actors::population::{participation::VisitContext, roster::SamusPresence};
use play::{
    PopulationVisit, PreparedPopulation, RunningCandidates, RunningWeaponCandidates, ScheduledTurn,
    WeaponVisit,
};
use std::cell::OnceCell;
use types::{Pair, Parts};

type Running<R> = RunningCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R>;
type Candidates<R> =
    RunningWeaponCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R>;
type Receipt = play::PopulationReceipt<station::Enemies, station::Deferred>;

pub(in crate::production) fn schedule<R>(
    work: Option<&mut Work<'_>>,
    admission: play::RoomPlayerAdmission,
    population: station::Population<'_>,
    owners: station::OwnerInputs,
    moving: impl FnOnce(&play::PopulationEncounter, &mut sound::EffectBatch) -> Result<R, Fault>,
    sound: &mut play::RoomSound,
) -> Result<Running<R>, Fault> {
    let at = population.state.samus.movement.position;
    match work {
        None => Ok(admission
            .running_cut(
                ScheduledTurn::Admitted(|offer, owners: &mut station::OwnerInputs| {
                    population.turn(offer, owners)
                }),
                moving,
                at,
            )
            .run(owners, sound)?),
        Some(active) => active.run(admission, population, owners, moving, sound),
    }
}

fn supply(
    input: &projectiles::UpdateInput,
    player: types::Position,
    camera: types::Position,
) -> play::WeaponInput {
    let cannon = &input.cannon;
    play::WeaponInput {
        shoot: cannon.shoot,
        new_press: cannon.new_press,
        previous_new_press: cannon.previous_new_press,
        muzzle: cannon.muzzle.clone(),
        previous_muzzle: cannon.previous_muzzle,
        muzzle_motion: cannon.muzzle_motion,
        centre: projectiles::SamusCentre(pixels(player)),
        inheritance: input.inheritance,
        camera: projectiles::ScreenOrigin(pixels(camera)),
        room: input.room,
    }
}

fn pixels(point: types::Position) -> Pair<u16> {
    Pair {
        x: point.x.pixel().0,
        y: point.y.pixel().0,
    }
}

fn failure(reason: play::RunningWeaponRefusal<Fault, Fault, Fault>) -> Fault {
    match reason {
        play::RunningWeaponRefusal::Weapons(error) => error,
        play::RunningWeaponRefusal::Running(error) => error.into(),
    }
}

impl Work<'_> {
    fn run<R>(
        &mut self,
        admission: play::RoomPlayerAdmission,
        members: station::Population<'_>,
        owners: station::OwnerInputs,
        moving: impl FnOnce(&play::PopulationEncounter, &mut sound::EffectBatch) -> Result<R, Fault>,
        sound: &mut play::RoomSound,
    ) -> Result<Running<R>, Fault> {
        let state = members.state;
        let held = state
            .station
            .contacts
            .as_ref()
            .ok_or_else(|| refused(Refusal::MissingRecord))?;
        self.weapons.pending_aim = held.pending_aim;
        let contact = population(
            &state.station,
            members.content,
            members.rules,
            &held.policy,
            Some(held),
        )?;
        let at = state.samus.movement.position;
        let camera = state.camera.position();
        let input = self.input;
        let offer = admission
            .weapon_opportunity(
                play::WeaponWork::Play(members.timing.work_begun),
                state.samus.movement.pose.facing,
                input.weapon.clock,
            )
            .map_err(|error| refused(Refusal::WeaponOpportunity(error)))?;
        let events = OnceCell::new();
        let weapon = WeaponVisit::new(
            &self.weapons,
            offer,
            || supply(input.weapon, at, camera),
            |mut update: projectiles::UpdateInput, shots: &mut projectiles::State| {
                let physical = input
                    .room
                    .frame
                    .inputs
                    .physical
                    .ok_or(Fault::MissingPhysicalControls)?;
                play::bind_cannon_controls(
                    &mut update.cannon,
                    &state.samus.drawn_controls,
                    &physical.sample,
                    &physical.bindings,
                )
                .map_err(Fault::ControlBinding)?;
                let result = weapons::update(
                    shots,
                    weapons::Opportunity {
                        input: &update,
                        world: input.terrain,
                        contacts: &[],
                    },
                    self.setup.content,
                    self.setup.rules,
                )
                .map_err(|_| refused(Refusal::InvalidWeapon))?;
                events
                    .set(result)
                    .map_err(|_| refused(Refusal::InvalidWeapon))
            },
        );
        let active = PreparedPopulation {
            prepare: |_, view, _: &mut station::OwnerInputs| {
                contact
                    .prepare(Some(view), input.bypass)
                    .map_err(|reason| refused(Refusal::Population(reason)))?
                    .ok_or_else(|| refused(Refusal::MissingVisit))
            },
            visit: |visit: PopulationVisit<'_, actors::PopulationSelection<'_>>,
                    owners: &mut station::OwnerInputs| {
                let output = receive(
                    &members,
                    visit,
                    owners,
                    events.get().map_or(&[], Vec::as_slice),
                )?;
                self.next = Some(output.saved);
                self.visits = output.visits;
                Ok(output.receipt)
            },
        };
        let inputs = play::PreparationInput {
            inputs: owners,
            preparation: play::Preparation {
                camera,
                facts: input.permissions,
            },
        };
        let result: Candidates<R> = admission
            .running_cut(ScheduledTurn::Admitted(active), moving, at)
            .run_prepared(weapon, inputs, sound)
            .map_err(failure)?;
        self.events = events.into_inner().unwrap_or_default();
        self.weapons = result.weapons;
        Ok(result.running)
    }
}

struct Received {
    saved: Saved,
    visits: Vec<actors::DoorContactReceipt>,
    receipt: Receipt,
}

fn receive(
    members: &station::Population<'_>,
    visit: PopulationVisit<'_, actors::PopulationSelection<'_>>,
    owners: &mut station::OwnerInputs,
    events: &[projectiles::Event],
) -> Result<Received, Fault> {
    let start = members.frame_start(
        visit.offer.view.start,
        SamusPresence::InTheRoom,
        owners.random.number.word(),
    )?;
    let turn = visit
        .selection
        .visit(
            VisitContext {
                start: &start,
                permissions: visit.facts,
            },
            visit.shots,
            |_, _, _, _| Err(actors::population::PopulationRefusal::Station),
        )
        .map_err(|reason| refused(Refusal::Population(reason)))?;
    let policy = &members
        .state
        .station
        .contacts
        .as_ref()
        .ok_or_else(|| refused(Refusal::MissingRecord))?
        .policy;
    let saved = Saved::capture(&turn.population, policy.clone(), visit.pending_aim)?;
    let frame = turn.frame;
    let offers = sound::PopulationSoundOffers {
        turns: events
            .iter()
            .filter_map(firing)
            .chain(frame.sounds())
            .collect(),
        ..sound::PopulationSoundOffers::default()
    };
    let receipt = members.doors(
        actors::PopulationFrame {
            actors: turn.population.actors().clone(),
            blocking: frame.blocking.clone(),
            station: frame,
            sound_offers: offers,
            overlay: None,
            supplementary: None,
        },
        owners,
    )?;
    Ok(Received {
        saved,
        visits: turn.visits,
        receipt,
    })
}

const fn firing(event: &projectiles::Event) -> Option<sound::EffectOffer> {
    if let projectiles::Event::FireSound { offer, .. } = event {
        Some(*offer)
    } else {
        None
    }
}
