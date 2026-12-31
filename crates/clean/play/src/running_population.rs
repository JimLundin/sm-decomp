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

impl<T> ScheduledTurn<T> {
    fn map<U>(self, map: impl FnOnce(T) -> U) -> ScheduledTurn<U> {
        match self {
            Self::Admitted(turn) => ScheduledTurn::Admitted(map(turn)),
            Self::Held => ScheduledTurn::Held,
        }
    }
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

impl<A, P> RunningCut<A, P> {
    pub fn run<I, C, D, R, AR, PR>(
        self,
        mut inputs: I,
        sound: &mut RoomSound,
    ) -> Result<RunningCandidates<I, C, D, R>, RunningRefusal<AR, PR>>
    where
        A: FnOnce(PopulationOffer, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let offer = running_offer(self.start, self.contact_geometry);
        let populated = match self.population {
            ScheduledTurn::Admitted(population) => {
                let receipt = population(offer, &mut inputs).map_err(RunningRefusal::Population)?;
                sound
                    .population(receipt.sounds)
                    .map_err(RunningRefusal::Sound)?;
                Populated {
                    owner: Some(receipt.owner),
                    encounter: receipt.encounter,
                }
            }
            ScheduledTurn::Held => Populated {
                owner: None,
                encounter: PopulationEncounter::QUIET,
            },
        };
        let player = match self.player {
            ScheduledTurn::Admitted(player) => {
                Some(player(&populated.encounter, sound.player()).map_err(RunningRefusal::Player)?)
            }
            ScheduledTurn::Held => None,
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

pub struct WeaponVisit<F> {
    pub offer: crate::WeaponOffer,
    pub input: projectiles::UpdateInput,
    pub receive: F,
}

type RunningWeaponCandidates<I, C, D, R> = RunningCandidates<(RunningWeapons, I), C, D, R>;
type RunningWeaponResult<I, C, D, R, W, A, P> =
    Result<RunningWeaponCandidates<I, C, D, R>, RunningWeaponRefusal<W, A, P>>;

impl<A, P> RunningCut<A, P> {
    /// Stage one weapon visit before the population reads the updated shots and pending aim.
    pub fn run_with_weapons<I, C, D, R, WR, AR, PR>(
        self,
        inputs: (&RunningWeapons, I),
        weapon: Option<
            WeaponVisit<
                impl FnOnce(projectiles::UpdateInput, &mut projectiles::State) -> Result<(), WR>,
            >,
        >,
        sound: &mut RoomSound,
    ) -> RunningWeaponResult<I, C, D, R, WR, AR, PR>
    where
        A: FnOnce(PopulationOffer, &RunningWeapons, &mut I) -> Result<PopulationReceipt<C, D>, AR>,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    {
        let (carried, population_inputs) = inputs;
        let mut weapons = carried.clone();
        if let Some(WeaponVisit {
            offer,
            mut input,
            receive,
        }) = weapon
        {
            input.mode = offer.mode;
            input.clock = offer.clock;
            input.cannon.pending_aim = weapons.pending_aim;
            receive(input, &mut weapons.shots).map_err(RunningWeaponRefusal::Weapons)?;
            weapons.pending_aim = None;
        }
        let weapon_view = &weapons;
        let population = self.population.map(|population| {
            move |offer, owner_inputs: &mut I| population(offer, weapon_view, owner_inputs)
        });
        let candidates = RunningCut {
            population,
            player: self.player,
            start: self.start,
            contact_geometry: self.contact_geometry,
        }
        .run(population_inputs, sound)
        .map_err(RunningWeaponRefusal::Running)?;
        Ok(RunningCandidates {
            inputs: (weapons, candidates.inputs),
            population: candidates.population,
            encounter: candidates.encounter,
            player: candidates.player,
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
    cannon.shoot = if actions.current.held.has_any(types::button::SHOOT) {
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
    cannon.new_press = press(actions.current.pressed);
    cannon.previous_new_press = press(actions.previous_pressed);
    Ok(())
}
