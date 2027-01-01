use super::{Fault, Refusal, Saved, Work, population, refused, station};
use crate::content::encounter::Sources;
use crate::production::{played, weapons::BeamTerrain};
use actors::population::{participation::VisitContext, roster::SamusPresence};
use play::{
    PopulationVisit, PreparedPopulation, RunningCandidates, RunningWeaponCandidates, ScheduledTurn,
    WeaponVisit,
};
use types::{Pair, Parts};

type Running<R> = RunningCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R>;
type Candidates<R> =
    RunningWeaponCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R>;
type Receipt = play::PopulationReceipt<station::Enemies, station::Deferred>;

pub(in crate::production) enum ControlsTurn<'a> {
    Late(&'a mut hud::HudState),
    Early(hud::PlayFrame<'a>),
}

impl ControlsTurn<'_> {
    pub(in crate::production) fn finish(
        self,
        content: hud::HudContent<'_>,
        inputs: &hud::FrameInputs,
    ) -> Result<hud::FrameOutputs, Fault> {
        match self {
            Self::Late(state) => state.frame_of_play(content, inputs),
            Self::Early(frame) => frame.finish(content, inputs.into()),
        }
        .map_err(|_| Fault::Hud)
    }
}

pub(in crate::production) type Visit<'a, 'b, 'c> =
    (&'a mut Work<'b>, &'a mut Option<ControlsTurn<'c>>);

pub(in crate::production) struct Turn<'a, 'b> {
    pub admission: play::RoomPlayerAdmission,
    pub population: station::Population<'a>,
    pub inputs: station::OwnerInputs,
    pub sound: &'b mut play::RoomSound,
}

pub(in crate::production) fn schedule<R>(
    work: Option<Visit<'_, '_, '_>>,
    turn: Turn<'_, '_>,
    moving: impl FnOnce(&play::PopulationEncounter, &mut sound::EffectBatch) -> Result<R, Fault>,
) -> Result<Running<R>, Fault> {
    if let Some((active, controls)) = work {
        return active.run(turn, moving, controls);
    }
    let at = turn.population.state.samus.movement.position;
    Ok(turn
        .admission
        .running_cut(
            ScheduledTurn::Admitted(|offer, owners: &mut station::OwnerInputs| {
                turn.population.turn(offer, owners)
            }),
            moving,
            at,
        )
        .run(turn.inputs, turn.sound)?)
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
        Turn {
            admission,
            population: members,
            inputs,
            sound,
        }: Turn<'_, '_>,
        moving: impl FnOnce(&play::PopulationEncounter, &mut sound::EffectBatch) -> Result<R, Fault>,
        controls: &mut Option<ControlsTurn<'_>>,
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
            Sources {
                content: members.content,
                rules: members.rules,
            },
            &held.policy,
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
        let receiver = Receiver {
            setup: self.setup,
            input,
            state,
            controls,
        };
        let weapon = WeaponVisit::new(
            &self.weapons,
            offer,
            || supply(input.weapon, at, camera),
            |update: projectiles::UpdateInput, shots: &mut projectiles::State| {
                self.events = receiver.receive(update, shots)?;
                Ok(())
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
                let output = receive(&members, visit, owners)?;
                self.next = Some(output.saved);
                self.visits = output.visits;
                Ok(output.receipt)
            },
        };
        let preparation = play::PreparationInput {
            inputs,
            preparation: play::Preparation {
                camera,
                facts: input.permissions,
            },
        };
        let result: Candidates<R> = admission
            .running_cut(ScheduledTurn::Admitted(active), moving, at)
            .run_prepared(weapon, preparation, sound)
            .map_err(failure)?;
        self.weapons = result.weapons;
        Ok(result.running)
    }
}

impl super::Cut<'_> {
    fn switch(
        self,
        state: &played::State,
        controls: &mut Option<ControlsTurn<'_>>,
    ) -> Result<projectiles::PowerAdmission, Fault> {
        let turn = self.room.frame;
        let physical = turn.inputs.physical.ok_or(Fault::MissingPhysicalControls)?;
        let buttons = hud::bound_item_controls(&physical.sample, &physical.bindings)
            .map_err(Fault::ControlBinding)?;
        if buttons != turn.hud.buttons {
            return Err(Fault::ControlActions);
        }
        let Some(ControlsTurn::Late(model)) = controls.take() else {
            return Err(Fault::Hud);
        };
        let frame = model.begin_play_frame(
            hud::ItemControls::Ran,
            hud::ItemControlInputs {
                controls: hud::Controls {
                    select: buttons.select,
                    cancel: buttons.cancel,
                    facing: state.samus.movement.pose.facing,
                },
                moved_by: played::hud::moved_by(state),
                stock: turn.hud.stock_at_start,
            },
        );
        let selection = frame.selection();
        *controls = Some(ControlsTurn::Early(frame));
        Ok(projectiles::PowerAdmission {
            selection,
            pose: self.power.pose,
            active_beams: self.power.active_beams,
            charge: self.power.charge,
            hyper: self.power.hyper,
            grapple: self.power.grapple,
        })
    }
}

struct Receiver<'a, 'b, 'c> {
    setup: super::BeamSetup<'a>,
    input: super::Cut<'a>,
    state: &'a played::State,
    controls: &'b mut Option<ControlsTurn<'c>>,
}

impl Receiver<'_, '_, '_> {
    fn receive(
        self,
        mut update: projectiles::UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<Vec<projectiles::Event>, Fault> {
        let setup = self.setup;
        let physical = self
            .input
            .room
            .frame
            .inputs
            .physical
            .ok_or(Fault::MissingPhysicalControls)?;
        play::bind_cannon_controls(
            &mut update.cannon,
            &self.state.samus.drawn_controls,
            &physical.sample,
            &physical.bindings,
        )
        .map_err(Fault::ControlBinding)?;
        let mut world = BeamTerrain::admitted(self.input.terrain, update.room, setup, shots)
            .map_err(|_| refused(Refusal::InvalidWeapon))?;
        let visit = (update.mode, update.clock);
        let turn =
            projectiles::BeamTurn::new(update, setup.content.model(), setup.rules, &mut world);
        let events = match visit {
            (types::weapons::UpdateMode::WithCannon, projectiles::CannonClock::Running) => {
                let spaced = turn
                    .space_ordinary_power(shots)
                    .map_err(|_| refused(Refusal::InvalidWeapon))?;
                spaced
                    .continue_power(self.input.switch(self.state, self.controls)?)
                    .map_err(|_| refused(Refusal::UnsupportedPower))?
            }
            _ => turn
                .update(shots)
                .map_err(|_| refused(Refusal::InvalidWeapon))?,
        };
        world
            .validate(setup.content, shots)
            .map_err(|_| refused(Refusal::InvalidWeapon))?;
        Ok(events)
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
        turns: frame.sounds().collect(),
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
