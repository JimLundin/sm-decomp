use crate::{
    BeamTurn, CannonClock, ContactRefusal, Event, Release, ShotCooldown, State, UpdateMode, World,
    update_spacing,
};
use types::supplies::Selectable;
use types::{Beam, Set};

/// The full selection carried from the HUD's item-control visit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerSelection {
    None,
    Item(Selectable),
    OneShot(Selectable),
}

/// The entering Player pose as classified by the caller for ordinary Power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerPose {
    Standing,
    Running,
    StraightJump,
    Crouch,
    Fall,
    Moonwalk,
    WallStop,
    GroundTurn,
    JumpTurn,
    FallTurn,
    SpinJump,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipmentActivity {
    Inactive,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerAdmission {
    pub selection: PowerSelection,
    pub pose: PowerPose,
    pub active_beams: Set<Beam>,
    pub charge: u16,
    pub hyper: EquipmentActivity,
    pub grapple: EquipmentActivity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PowerRefusal<R> {
    UnsupportedVisit,
    UnsupportedPower,
    World(ContactRefusal<R>),
}

#[must_use]
pub struct OrdinaryPowerTurn<'world, 'state, W> {
    turn: BeamTurn<'world, W>,
    state: &'state mut State,
    cooldown: ShotCooldown,
}

impl<'world, W: World> BeamTurn<'world, W> {
    /// Stage spacing before the caller resolves HUD item controls.
    pub fn space_ordinary_power<'state>(
        self,
        state: &'state mut State,
    ) -> Result<OrdinaryPowerTurn<'world, 'state, W>, PowerRefusal<W::Refusal>> {
        let (mode, clock) = (self.0.input.mode, self.0.input.clock);
        if (mode, clock) != (UpdateMode::WithCannon, CannonClock::Running) {
            return Err(PowerRefusal::UnsupportedVisit);
        }
        let mut cooldown = state.cooldown;
        update_spacing(&mut cooldown, mode, clock);
        Ok(OrdinaryPowerTurn {
            turn: self,
            state,
            cooldown,
        })
    }
}

impl<W: World> OrdinaryPowerTurn<'_, '_, W> {
    #[must_use]
    pub const fn cooldown(&self) -> ShotCooldown {
        self.cooldown
    }

    /// Publish weapon state and events only after muzzle contact and flight succeed.
    pub fn continue_power(
        self,
        admission: PowerAdmission,
    ) -> Result<Vec<Event>, PowerRefusal<W::Refusal>> {
        let Self {
            turn: BeamTurn(pass),
            state,
            cooldown,
        } = self;
        if admission.selection != PowerSelection::None
            || !admission.active_beams.is_empty()
            || admission.charge != 0
            || admission.hyper == EquipmentActivity::Active
            || admission.grapple == EquipmentActivity::Active
        {
            return Err(PowerRefusal::UnsupportedPower);
        }
        let forward_shoot = match admission.pose {
            PowerPose::Standing
            | PowerPose::Running
            | PowerPose::StraightJump
            | PowerPose::Crouch
            | PowerPose::Fall
            | PowerPose::Moonwalk
            | PowerPose::WallStop => true,
            PowerPose::GroundTurn | PowerPose::JumpTurn | PowerPose::FallTurn => {
                pass.input.cannon.pending_aim.is_some()
            }
            PowerPose::SpinJump => false,
            PowerPose::Unsupported => return Err(PowerRefusal::UnsupportedPower),
        };
        let release = if forward_shoot {
            Release::Beam
        } else {
            Release::Suppressed
        };
        pass.transact(state, |transaction, next| {
            next.cooldown = cooldown;
            transaction.launch_update(next, release)
        })
        .map_err(PowerRefusal::World)
    }
}
