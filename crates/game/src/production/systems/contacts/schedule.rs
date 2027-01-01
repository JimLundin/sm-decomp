use super::{Fault, Refusal, Saved, Work, population, refused, station};
use crate::content::encounter::Sources;
use crate::production::{played, weapons::BeamTerrain};
use actors::population::{participation::VisitContext, roster::SamusPresence};
use play::{
    PopulationVisit, PreparedPopulation, RunningCandidates, RunningWeaponCandidates, ScheduledTurn,
    WeaponVisit,
};
use types::{Pair, Parts};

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

pub(in crate::production) struct Visit<'a, 'b, 'c> {
    pub active: &'a mut Work<'b>,
    pub controls: &'a mut Option<ControlsTurn<'c>>,
}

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
) -> Result<RunningCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R>, Fault>
{
    if let Some(Visit { active, controls }) = work {
        return active.run(turn, moving, controls);
    }
    let at = turn.population.state.samus.movement.position;
    let update = admitted(|offer, owners| turn.population.turn(offer, owners));
    Ok(turn
        .admission
        .running_cut(update, moving, at)
        .run(turn.inputs, turn.sound)?)
}

const fn admitted<T, F: FnOnce(play::PopulationOffer, &mut station::OwnerInputs) -> T>(
    update: F,
) -> ScheduledTurn<F> {
    ScheduledTurn::Admitted(update)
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

struct Pass<'a> {
    selection: actors::population::participation::ContactPopulation<'a>,
    offer: Option<play::WeaponOffer>,
    entering: play::RunningWeapons,
}

impl station::Population<'_> {
    fn door_pass(
        &self,
        admission: play::RoomPlayerAdmission,
        work: &Work<'_>,
    ) -> Result<Pass<'_>, Fault> {
        let state = self.state;
        let held = state
            .station
            .contacts
            .as_ref()
            .ok_or_else(|| refused(Refusal::MissingRecord))?;
        let selection = population(
            &state.station,
            Sources {
                content: self.content,
                rules: self.rules,
            },
            &held.policy,
        )?;
        let offer = admission
            .weapon_opportunity(
                play::WeaponWork::Play(self.timing.work_begun),
                state.samus.movement.pose.facing,
                work.input.weapon.clock,
            )
            .map_err(|error| refused(Refusal::WeaponOpportunity(error)))?;
        let entering = play::RunningWeapons {
            shots: work.weapons.shots.clone(),
            pending_aim: held.pending_aim,
        };
        Ok(Pass {
            selection,
            offer,
            entering,
        })
    }
}

const fn callbacks<
    T,
    B: FnOnce(play::PopulationOffer, types::Position, &mut station::OwnerInputs) -> Result<T, Fault>,
    V: FnOnce(PopulationVisit<'_, T>, &mut station::OwnerInputs) -> Result<Receipt, Fault>,
>(
    prepare: B,
    visit: V,
) -> PreparedPopulation<B, V> {
    PreparedPopulation { prepare, visit }
}

impl Work<'_> {
    fn run<R>(
        &mut self,
        turn: Turn<'_, '_>,
        moving: impl FnOnce(&play::PopulationEncounter, &mut sound::EffectBatch) -> Result<R, Fault>,
        controls: &mut Option<ControlsTurn<'_>>,
    ) -> Result<
        RunningCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R>,
        Fault,
    > {
        let pass = turn.population.door_pass(turn.admission, self)?;
        let state = turn.population.state;
        let at = state.samus.movement.position;
        let camera = state.camera.position();
        let input = self.input;
        let receiver = Receiver {
            setup: self.setup,
            input,
            state,
            controls,
        };
        let weapon = WeaponVisit::new(
            &pass.entering,
            pass.offer,
            || supply(input.weapon, at, camera),
            |request, shots| receiver.stage(request, shots, &mut self.events),
        );
        let active = ScheduledTurn::Admitted(callbacks(
            |_, view, _| pass.select(view, input.bypass),
            |visit, owners| self.report.record(&turn.population, visit, owners),
        ));
        let preparation = input.preparation(turn.inputs, camera);
        let result = turn
            .admission
            .running_cut(active, moving, at)
            .run_prepared(weapon, preparation, turn.sound)
            .map_err(failure)?;
        Ok(self.accept(result))
    }

    fn accept<R>(
        &mut self,
        result: RunningWeaponCandidates<
            station::OwnerInputs,
            station::Enemies,
            station::Deferred,
            R,
        >,
    ) -> RunningCandidates<station::OwnerInputs, station::Enemies, station::Deferred, R> {
        self.weapons = result.weapons;
        result.running
    }
}

impl Pass<'_> {
    fn select(
        &self,
        view: types::Position,
        bypass: super::Bypass,
    ) -> Result<actors::PopulationSelection<'_>, Fault> {
        self.selection
            .prepare(Some(view), bypass)
            .map_err(|reason| refused(Refusal::Population(reason)))?
            .ok_or_else(|| refused(Refusal::MissingVisit))
    }
}

impl super::Cut<'_> {
    const fn preparation(
        self,
        inputs: station::OwnerInputs,
        camera: types::Position,
    ) -> play::PreparationInput<station::OwnerInputs> {
        play::PreparationInput {
            inputs,
            preparation: play::Preparation {
                camera,
                facts: self.permissions,
            },
        }
    }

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
        let _ = controls.insert(ControlsTurn::Early(frame));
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
    fn bind(&self, update: &mut projectiles::UpdateInput) -> Result<(), Fault> {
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
        .map_err(Fault::ControlBinding)
    }

    fn stage(
        self,
        update: projectiles::UpdateInput,
        shots: &mut projectiles::State,
        events: &mut Vec<projectiles::Event>,
    ) -> Result<(), Fault> {
        events.extend(self.receive(update, shots)?);
        Ok(())
    }

    fn receive(
        self,
        mut update: projectiles::UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<Vec<projectiles::Event>, Fault> {
        let setup = self.setup;
        self.bind(&mut update)?;
        let mut world = BeamTerrain::admitted(self.input.terrain, update.room, setup, shots)
            .map_err(|_| refused(Refusal::InvalidWeapon))?;
        let mode = update.mode;
        let clock = update.clock;
        let turn =
            projectiles::BeamTurn::new(update, setup.content.model(), setup.rules, &mut world);
        let events = match (mode, clock) {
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

#[derive(Default)]
pub(super) struct Report {
    pub(super) next: Option<Saved>,
    pub(super) visits: Vec<actors::DoorContactReceipt>,
}

impl Report {
    fn record(
        &mut self,
        members: &station::Population<'_>,
        visit: PopulationVisit<'_, actors::PopulationSelection<'_>>,
        owners: &mut station::OwnerInputs,
    ) -> Result<Receipt, Fault> {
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
        let receipt = members.doors(door_frame(&turn.population, turn.frame), owners)?;
        self.next = Some(saved);
        self.visits = turn.visits;
        Ok(receipt)
    }
}

fn door_frame(
    population: &actors::population::participation::ContactPopulation<'_>,
    frame: actors::population::roster::ActorsFrame,
) -> actors::PopulationFrame {
    let offers = sound::PopulationSoundOffers {
        turns: frame.sounds().collect(),
        ..sound::PopulationSoundOffers::default()
    };
    actors::PopulationFrame {
        actors: population.actors().clone(),
        blocking: frame.blocking.clone(),
        station: frame,
        sound_offers: offers,
        overlay: None,
        supplementary: None,
    }
}
