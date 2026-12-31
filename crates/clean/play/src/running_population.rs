use crate::room_admission::{RoomPlayerAdmission, WeaponOffer};
use crate::room_sound::RoomSound;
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
    /// Carry the later pose publication into the next admitted weapon visit.
    pub fn publish_aim(&mut self, heading: Option<types::weapons::FiringDirection>) {
        self.pending_aim = heading.or(self.pending_aim);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningWeaponRefusal<W, A, P> {
    Weapons(W),
    Running(RunningRefusal<A, P>),
}

pub struct WeaponInput {
    pub cannon: projectiles::CannonInput,
    pub inheritance: projectiles::Inheritance,
    pub camera: projectiles::ScreenOrigin,
    pub room: projectiles::RoomScreens,
}

pub trait WeaponReceiver {
    type Refusal;

    fn update(
        self,
        input: projectiles::UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<(), Self::Refusal>;
}

impl<F, W> WeaponReceiver for F
where
    F: FnOnce(projectiles::UpdateInput, &mut projectiles::State) -> Result<(), W>,
{
    type Refusal = W;

    fn update(
        self,
        input: projectiles::UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<(), W> {
        self(input, shots)
    }
}

pub struct WeaponVisit<F> {
    pub offer: WeaponOffer,
    pub input: WeaponInput,
    pub receive: F,
}

pub struct RunningWeaponInputs<'a, I> {
    pub weapons: &'a RunningWeapons,
    pub population: I,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunningWeaponCandidates<I, C, D, R> {
    pub weapons: RunningWeapons,
    pub running: RunningCandidates<I, C, D, R>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RunningWeaponOutcome<I, C, D, R, W, A, P> {
    Candidates(Box<RunningWeaponCandidates<I, C, D, R>>),
    Refused(RunningWeaponRefusal<W, A, P>),
}

impl RunningWeapons {
    fn visit<W>(&mut self, visit: WeaponVisit<impl WeaponReceiver<Refusal = W>>) -> Result<(), W> {
        let input = projectiles::UpdateInput {
            mode: visit.offer.mode,
            clock: visit.offer.clock,
            cannon: projectiles::CannonInput {
                pending_aim: self.pending_aim,
                ..visit.input.cannon
            },
            inheritance: visit.input.inheritance,
            camera: visit.input.camera,
            room: visit.input.room,
        };
        visit.receive.update(input, &mut self.shots)?;
        self.pending_aim = None;
        Ok(())
    }
}

impl<A, P> RunningCut<A, P> {
    /// Stage one weapon visit before the population reads the updated shots and pending aim.
    pub fn run_with_weapons<I, C, D, R, W, AR, PR>(
        self,
        entering: RunningWeaponInputs<'_, I>,
        weapon: Option<WeaponVisit<impl WeaponReceiver<Refusal = W>>>,
        sound: &mut RoomSound,
    ) -> RunningWeaponOutcome<I, C, D, R, W, AR, PR>
    where
        A: FnOnce(PopulationOffer, &RunningWeapons, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let mut weapons = entering.weapons.clone();
        let updated = weapon.map(|visit| weapons.visit(visit)).transpose();
        if let Err(refusal) = updated {
            return RunningWeaponOutcome::Refused(RunningWeaponRefusal::Weapons(refusal));
        }
        let scheduled = self.schedule(entering.population, sound, |population, offer, inputs| {
            population(offer, &weapons, inputs)
        });
        match scheduled {
            Ok(running) => RunningWeaponOutcome::Candidates(Box::new(RunningWeaponCandidates {
                weapons,
                running,
            })),
            Err(refusal) => RunningWeaponOutcome::Refused(RunningWeaponRefusal::Running(refusal)),
        }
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
