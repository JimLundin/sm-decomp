use crate::room_admission::{RoomPlayerAdmission, WeaponOffer};
use crate::room_sound::RoomSound;
use collision::ContactFacts;
use sound::{EffectBatch, EffectRefusal};
use types::Position;

use crate::population::{
    ContactGeometry, OwnerCandidate, PlayerPresence, PopulationEncounter, PopulationOffer,
    PopulationOpportunity, PopulationReceipt, PopulationView,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduledTurn<T> {
    Admitted(T),
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningRefusal<A, P> {
    Population(A),
    Player(P),
    Sound(EffectRefusal),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunningCandidates<I, C, D, R> {
    pub inputs: I,
    pub population: Option<OwnerCandidate<C, D>>,
    pub encounter: PopulationEncounter,
    pub player: Option<R>,
}

struct Populated<C, D> {
    owner: Option<OwnerCandidate<C, D>>,
    encounter: PopulationEncounter,
}

pub struct RunningCut<A, P> {
    pub population: ScheduledTurn<A>,
    pub player: ScheduledTurn<P>,
    pub start: Position,
    pub contact_geometry: ContactGeometry,
}

impl RoomPlayerAdmission {
    pub fn running_cut<
        A,
        R,
        PR,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    >(
        self,
        population: ScheduledTurn<A>,
        ordinary: P,
        start: Position,
    ) -> RunningCut<A, P> {
        let player = if self.is_player_held() {
            ScheduledTurn::Held
        } else {
            ScheduledTurn::Admitted(ordinary)
        };
        RunningCut {
            population,
            player,
            start,
            contact_geometry: self.contact_geometry(),
        }
    }
}

impl<A, P> RunningCut<A, P> {
    pub fn run<I, C, D, R, AR, PR>(
        self,
        inputs: I,
        sound: &mut RoomSound,
    ) -> Result<RunningCandidates<I, C, D, R>, RunningRefusal<AR, PR>>
    where
        A: FnOnce(PopulationOffer, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        self.schedule(inputs, sound, |population, offer, owner_inputs| {
            population(offer, owner_inputs)
        })
    }

    fn schedule<I, C, D, R, AR, PR>(
        self,
        mut inputs: I,
        sound: &mut RoomSound,
        visit: impl FnOnce(A, PopulationOffer, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
    ) -> Result<RunningCandidates<I, C, D, R>, RunningRefusal<AR, PR>>
    where
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let receipt = match self.population {
            ScheduledTurn::Admitted(population) => {
                let offer = running_offer(self.start, self.contact_geometry);
                Some(visit(population, offer, &mut inputs).map_err(RunningRefusal::Population)?)
            }
            ScheduledTurn::Held => None,
        };
        self.player.finish(inputs, receipt, sound)
    }
}

impl<P> ScheduledTurn<P> {
    fn finish<I, C, D, R, AR, PR>(
        self,
        inputs: I,
        population: Option<PopulationReceipt<C, D>>,
        sound: &mut RoomSound,
    ) -> Result<RunningCandidates<I, C, D, R>, RunningRefusal<AR, PR>>
    where
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let populated = match population {
            Some(receipt) => {
                sound
                    .population(receipt.sounds)
                    .map_err(RunningRefusal::Sound)?;
                Populated {
                    owner: Some(receipt.owner),
                    encounter: receipt.encounter,
                }
            }
            None => Populated {
                owner: None,
                encounter: PopulationEncounter::QUIET,
            },
        };
        let player = match self {
            Self::Admitted(player) => {
                Some(player(&populated.encounter, sound.player()).map_err(RunningRefusal::Player)?)
            }
            Self::Held => None,
        };
        Ok(RunningCandidates {
            inputs,
            population: populated.owner,
            encounter: populated.encounter,
            player,
        })
    }
}

const fn running_offer(start: Position, contact_geometry: ContactGeometry) -> PopulationOffer {
    PopulationOffer {
        opportunity: PopulationOpportunity::BeforePlayer,
        view: PopulationView {
            start,
            presence: PlayerPresence::Ordinary(contact_geometry),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningWeapons {
    pub shots: projectiles::State,
    pub pending_aim: Option<types::weapons::FiringDirection>,
}

impl RunningWeapons {
    pub fn publish_aim(&mut self, heading: Option<types::weapons::FiringDirection>) {
        self.pending_aim = heading.or(self.pending_aim);
    }
}

pub struct WeaponInput {
    pub shoot: projectiles::ShootButton,
    pub new_press: projectiles::ShootPress,
    pub previous_new_press: projectiles::ShootPress,
    pub muzzle: projectiles::Muzzle,
    pub previous_muzzle: projectiles::MuzzleAim,
    pub muzzle_motion: projectiles::MuzzleMotion,
    pub centre: projectiles::SamusCentre,
    pub inheritance: projectiles::Inheritance,
    pub camera: projectiles::ScreenOrigin,
    pub room: projectiles::RoomScreens,
}

struct WeaponStage<E> {
    weapons: RunningWeapons,
    events: E,
}
pub struct WeaponVisit<'a, S, F> {
    entering: &'a RunningWeapons,
    offer: Option<WeaponOffer>,
    supply: S,
    receive: F,
}

impl<
    'a,
    S: FnOnce() -> WeaponInput,
    W,
    E: Default,
    F: FnOnce(projectiles::UpdateInput, &mut projectiles::State) -> Result<E, W>,
> WeaponVisit<'a, S, F>
{
    pub const fn new(
        entering: &'a RunningWeapons,
        offer: Option<WeaponOffer>,
        supply: S,
        receive: F,
    ) -> Self {
        Self {
            entering,
            offer,
            supply,
            receive,
        }
    }

    fn stage(self) -> Result<WeaponStage<E>, W> {
        let mut candidate = self.entering.clone();
        let events = match self.offer {
            Some(offer) => {
                let input = candidate.update_input(offer, (self.supply)());
                candidate.update(input, self.receive)?
            }
            None => E::default(),
        };
        Ok(WeaponStage {
            weapons: candidate,
            events,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningWeaponRefusal<W, A, P> {
    Weapons(W),
    Running(RunningRefusal<A, P>),
}

impl<W, A, P> From<RunningRefusal<A, P>> for RunningWeaponRefusal<W, A, P> {
    fn from(refusal: RunningRefusal<A, P>) -> Self {
        Self::Running(refusal)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunningWeaponCandidates<I, C, D, R> {
    pub weapons: RunningWeapons,
    pub events: Vec<projectiles::Event>,
    pub running: RunningCandidates<I, C, D, R>,
}

impl RunningWeapons {
    const fn update_input(
        &self,
        offer: WeaponOffer,
        input: WeaponInput,
    ) -> projectiles::UpdateInput {
        projectiles::UpdateInput {
            mode: offer.mode,
            clock: offer.clock,
            cannon: projectiles::CannonInput {
                shoot: input.shoot,
                new_press: input.new_press,
                previous_new_press: input.previous_new_press,
                muzzle: input.muzzle,
                previous_muzzle: input.previous_muzzle,
                muzzle_motion: input.muzzle_motion,
                pending_aim: self.pending_aim,
                centre: input.centre,
            },
            inheritance: input.inheritance,
            camera: input.camera,
            room: input.room,
        }
    }

    fn update<
        E,
        W,
        F: FnOnce(projectiles::UpdateInput, &mut projectiles::State) -> Result<E, W>,
    >(
        &mut self,
        input: projectiles::UpdateInput,
        receive: F,
    ) -> Result<E, W> {
        let events = receive(input, &mut self.shots)?;
        self.pending_aim = None;
        Ok(events)
    }
}

impl<A, P> RunningCut<A, P> {
    pub fn run_with_weapons<
        I,
        C,
        D,
        R,
        AR,
        PR,
        W,
        E: From<RunningWeaponRefusal<W, AR, PR>>,
        S: FnOnce() -> WeaponInput,
        F: FnOnce(projectiles::UpdateInput, &mut projectiles::State) -> Result<(), W>,
    >(
        self,
        visit: WeaponVisit<'_, S, F>,
        population: I,
        sound: &mut RoomSound,
    ) -> Result<RunningWeaponCandidates<I, C, D, R>, E>
    where
        A: FnOnce(PopulationOffer, &RunningWeapons, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let WeaponStage {
            weapons,
            events: (),
        } = visit.stage().map_err(RunningWeaponRefusal::Weapons)?;
        let running = self
            .schedule(population, sound, |receive, offer, owner_inputs| {
                receive(offer, &weapons, owner_inputs)
            })
            .map_err(RunningWeaponRefusal::Running)?;
        Ok(RunningWeaponCandidates {
            weapons,
            events: Vec::new(),
            running,
        })
    }
}

pub fn bind_cannon_controls(
    cannon: &mut projectiles::CannonInput,
    drawn: &player::controls::DrawnControls,
    current: &player::controls::ControllerSample,
    bindings: &types::save_files::ControlBindings,
) -> Result<(), types::save_files::Control> {
    use projectiles::{ShootButton, ShootPress};
    let actions = drawn.shoot_actions(current, bindings)?;
    let shoot = if actions.current.held.has_any(types::button::SHOOT) {
        ShootButton::Held
    } else {
        ShootButton::Up
    };
    let press = |fresh: types::Buttons| {
        if fresh.has_any(types::button::SHOOT) {
            ShootPress::New
        } else {
            ShootPress::None
        }
    };
    let bound = projectiles::CannonInput {
        shoot,
        new_press: press(actions.current.pressed),
        previous_new_press: press(actions.previous_pressed),
        ..cannon.clone()
    };
    cannon.clone_from(&bound);
    Ok(())
}

pub struct Preparation {
    pub camera: Position,
    pub facts: ContactFacts,
}

pub struct PreparationInput<I> {
    pub inputs: I,
    pub preparation: Preparation,
}
struct Prepared<T, V> {
    offer: PopulationOffer,
    facts: ContactFacts,
    selection: T,
    receive: V,
}
pub struct PreparedPopulation<B, V> {
    pub prepare: B,
    pub visit: V,
}

pub struct PopulationVisit<'a, T> {
    pub offer: PopulationOffer,
    pub selection: T,
    pub facts: ContactFacts,
    pub shots: &'a mut projectiles::State,
    pub pending_aim: Option<types::weapons::FiringDirection>,
}

impl<B, V> ScheduledTurn<PreparedPopulation<B, V>> {
    fn select<I, T, AR>(
        self,
        offer: PopulationOffer,
        local: &mut PreparationInput<I>,
    ) -> Result<Option<Prepared<T, V>>, AR>
    where
        B: FnOnce(PopulationOffer, Position, &mut I) -> Result<T, AR>,
    {
        match self {
            Self::Held => Ok(None),
            Self::Admitted(owner) => {
                let selection =
                    (owner.prepare)(offer, local.preparation.camera, &mut local.inputs)?;
                Ok(Some(Prepared {
                    selection,
                    receive: owner.visit,
                    offer,
                    facts: local.preparation.facts,
                }))
            }
        }
    }
}
impl<T, V> Prepared<T, V> {
    fn deliver<I, C, D, AR>(
        self,
        weapons: &mut RunningWeapons,
        inputs: &mut I,
    ) -> Result<PopulationReceipt<C, D>, AR>
    where
        V: FnOnce(PopulationVisit<'_, T>, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
    {
        let current = PopulationVisit {
            offer: self.offer,
            selection: self.selection,
            facts: self.facts,
            shots: &mut weapons.shots,
            pending_aim: weapons.pending_aim,
        };
        (self.receive)(current, inputs)
    }
}
impl<W, A, P> RunningWeaponRefusal<W, A, P> {
    const fn population(reason: A) -> Self {
        Self::Running(RunningRefusal::Population(reason))
    }
}
impl<B, V, P> RunningCut<PreparedPopulation<B, V>, P> {
    pub fn run_prepared<I, T, C, D, R, AR, PR, W, O: From<RunningWeaponCandidates<I, C, D, R>>>(
        self,
        visit: WeaponVisit<
            '_,
            impl FnOnce() -> WeaponInput,
            impl FnOnce(
                projectiles::UpdateInput,
                &mut projectiles::State,
            ) -> Result<Vec<projectiles::Event>, W>,
        >,
        mut local: PreparationInput<I>,
        sound: &mut RoomSound,
    ) -> Result<O, RunningWeaponRefusal<W, AR, PR>>
    where
        B: FnOnce(PopulationOffer, Position, &mut I) -> Result<T, AR>,
        V: FnOnce(PopulationVisit<'_, T>, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let offer = running_offer(self.start, self.contact_geometry);
        let prepared = self
            .population
            .select(offer, &mut local)
            .map_err(RunningWeaponRefusal::population)?;
        let WeaponStage {
            mut weapons,
            events,
        } = visit.stage().map_err(RunningWeaponRefusal::Weapons)?;
        sound.weapons(&events).map_err(RunningRefusal::Sound)?;
        let receipt = prepared
            .map(|owner| owner.deliver(&mut weapons, &mut local.inputs))
            .transpose()
            .map_err(RunningWeaponRefusal::population)?;
        let running = self
            .player
            .finish(local.inputs, receipt, sound)
            .map_err(RunningWeaponRefusal::Running)?;
        Ok(O::from(RunningWeaponCandidates {
            weapons,
            events,
            running,
        }))
    }
}
