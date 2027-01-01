use crate::production::played::frame::PhysicalControls;
use crate::production::weapons::{BeamSetup, BeamTerrain, QuietBeamWorld};
use crate::production::{ProductionFault, Unsupported};
use crate::weapons_projectiles_bridge::PowerContent;
use play::{RunningCut, RunningWeapons, ScheduledTurn, WeaponVisit};
use projectiles::{EquipmentActivity, PowerRefusal};
use types::{Parts, weapons::FiringDirection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    MissingGrapple,
    Opportunity(play::WeaponRefusal),
    NoVisit,
    UnsupportedVisit,
    UnsupportedPower,
    Hud(hud::UnsupportedFrame),
}

const fn refused(reason: Refusal) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::Power(reason))
}

fn power_fault(fault: PowerRefusal<ProductionFault>) -> ProductionFault {
    match fault {
        PowerRefusal::UnsupportedVisit => refused(Refusal::UnsupportedVisit),
        PowerRefusal::UnsupportedPower => refused(Refusal::UnsupportedPower),
        PowerRefusal::World(contact) => contact.into_reason(),
    }
}

#[derive(Clone, Debug)]
pub struct Input {
    pub start: session::modes::WorkStart,
    pub lock: types::RoomLock,
    pub pad: types::PadHold,
    pub clock: projectiles::CannonClock,
    pub position: types::Position,
    pub facing: types::Facing,
    pub physical: PhysicalControls,
    pub drawn: player::controls::DrawnControls,
    pub stock: hud::StockAtStart,
    pub moved_by: hud::MovedBy,
    pub hud: Box<hud::HudState>,
    pub later: Option<Box<Finish>>,
    pub pose: projectiles::PowerPose,
    pub active_beams: types::Set<types::Beam>,
    pub charge: u16,
    pub hyper: EquipmentActivity,
    pub grapple: Option<EquipmentActivity>,
    pub pending_aim: Option<FiringDirection>,
    pub muzzle: projectiles::Muzzle,
    pub previous_muzzle: projectiles::MuzzleAim,
    pub muzzle_motion: projectiles::MuzzleMotion,
    pub inheritance: projectiles::Inheritance,
    pub camera: projectiles::ScreenOrigin,
    pub room: projectiles::RoomScreens,
    pub world: QuietBeamWorld,
    pub sender: sound::EffectSender,
}

#[derive(Clone, Debug)]
pub struct Finish {
    pub rules: hud::Rules,
    pub pictures: hud::HudPictures,
    pub map: hud::SamusMap,
    pub inputs: hud::LaterInputs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub events: Vec<projectiles::Event>,
    pub pending_aim: Option<FiringDirection>,
    pub selection: hud::Selection,
    pub completed: Option<Completed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completed {
    pub hud: Box<hud::HudState>,
    pub frame: hud::FrameOutputs,
}

struct Candidate<'a> {
    weapons: RunningWeapons,
    frame: hud::PlayFrame<'a>,
    events: Vec<projectiles::Event>,
}

struct Visit<'a> {
    frame: hud::PlayFrame<'a>,
    events: Vec<projectiles::Event>,
}

struct Offered<'a, 'h> {
    hud: &'h mut hud::HudState,
    setup: BeamSetup<'a>,
    grapple: EquipmentActivity,
}

#[derive(Clone, Copy)]
struct Held;

const fn held<F: Copy>(_: F) -> ScheduledTurn<F> {
    ScheduledTurn::Held
}

const fn population(
    _: play::PopulationOffer,
    _: &RunningWeapons,
    _: &mut Held,
) -> Result<play::PopulationReceipt<Held, Held>, Held> {
    Err(Held)
}

const fn player(_: &play::PopulationEncounter, _: &mut sound::EffectBatch) -> Result<Held, Held> {
    Err(Held)
}

const fn running_fault(
    reason: play::RunningWeaponRefusal<ProductionFault, Held, Held>,
) -> ProductionFault {
    match reason {
        play::RunningWeaponRefusal::Weapons(error) => error,
        play::RunningWeaponRefusal::Running(_) => ProductionFault::WrongScope,
    }
}

impl Finish {
    fn complete(&self, frame: hud::PlayFrame<'_>) -> Result<hud::FrameOutputs, ProductionFault> {
        frame
            .finish(
                hud::HudContent {
                    look: hud::HudLook {
                        rules: &self.rules,
                        pictures: &self.pictures,
                    },
                    map: &self.map,
                },
                self.inputs,
            )
            .map_err(|reason| refused(Refusal::Hud(reason)))
    }
}

impl Input {
    fn supply(&self) -> play::WeaponInput {
        play::WeaponInput {
            shoot: projectiles::ShootButton::Up,
            new_press: projectiles::ShootPress::None,
            previous_new_press: projectiles::ShootPress::None,
            muzzle: self.muzzle.clone(),
            previous_muzzle: self.previous_muzzle,
            muzzle_motion: self.muzzle_motion,
            centre: projectiles::SamusCentre(types::Pair {
                x: self.position.x.pixel().0,
                y: self.position.y.pixel().0,
            }),
            inheritance: self.inheritance,
            camera: self.camera,
            room: self.room,
        }
    }

    fn controls(&self) -> Result<hud::ItemControlInputs, ProductionFault> {
        let buttons = hud::bound_item_controls(&self.physical.sample, &self.physical.bindings)
            .map_err(ProductionFault::UnrecognizedBinding)?;
        Ok(hud::ItemControlInputs {
            controls: hud::Controls {
                select: buttons.select,
                cancel: buttons.cancel,
                facing: self.facing,
            },
            moved_by: self.moved_by,
            stock: self.stock,
        })
    }

    fn receive<'a>(
        &self,
        Offered {
            setup,
            grapple,
            hud,
        }: Offered<'_, 'a>,
        mut input: projectiles::UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<Visit<'a>, ProductionFault> {
        play::bind_cannon_controls(
            &mut input.cannon,
            &self.drawn,
            &self.physical.sample,
            &self.physical.bindings,
        )
        .map_err(ProductionFault::UnrecognizedBinding)?;
        let mut world = BeamTerrain::admitted(&self.world, input.room, setup, shots)?;
        let turn =
            projectiles::BeamTurn::new(input, setup.content.model(), setup.rules, &mut world)
                .space_ordinary_power(shots)
                .map_err(power_fault)?;
        let frame = hud.begin_play_frame(hud::ItemControls::Ran, self.controls()?);
        let events = turn
            .continue_power(projectiles::PowerAdmission {
                selection: frame.selection(),
                pose: self.pose,
                active_beams: self.active_beams,
                charge: self.charge,
                hyper: self.hyper,
                grapple,
            })
            .map_err(power_fault)?;
        world.validate(setup.content, shots)?;
        Ok(Visit { frame, events })
    }

    fn run<
        S: FnOnce() -> play::WeaponInput,
        F: FnOnce(projectiles::UpdateInput, &mut projectiles::State) -> Result<(), ProductionFault>,
    >(
        &self,
        visit: WeaponVisit<'_, S, F>,
    ) -> Result<RunningWeapons, ProductionFault> {
        let cut = RunningCut {
            population: held(population),
            player: held(player),
            start: self.position,
            contact_geometry: play::ContactGeometry::Withheld,
        };
        let mut sound = play::RoomSound::new(self.sender.clone());
        Ok(cut
            .run_with_weapons(visit, Held, &mut sound)
            .map_err(running_fault)?
            .weapons)
    }

    fn opportunity(&self) -> Result<Option<play::WeaponOffer>, ProductionFault> {
        let admission = play::RoomPlayerAdmission {
            lock: self.lock,
            pad: self.pad,
        };
        admission
            .weapon_opportunity(play::WeaponWork::Play(self.start), self.facing, self.clock)
            .map_err(|reason| refused(Refusal::Opportunity(reason)))
    }

    fn stage<'a>(
        &self,
        state: &projectiles::State,
        setup: BeamSetup<'_>,
        hud: &'a mut hud::HudState,
    ) -> Result<Candidate<'a>, ProductionFault> {
        let grapple = self
            .grapple
            .ok_or_else(|| refused(Refusal::MissingGrapple))?;
        let offer = self.opportunity()?;
        let entering = RunningWeapons {
            shots: state.clone(),
            pending_aim: self.pending_aim,
        };
        let offered = Offered {
            hud,
            setup,
            grapple,
        };
        let mut completed = None;
        let visit = WeaponVisit::new(
            &entering,
            offer,
            || self.supply(),
            |input, shots| {
                completed = Some(self.receive(offered, input, shots)?);
                Ok(())
            },
        );
        let weapons = self.run(visit)?;
        let Visit { frame, events } = completed.ok_or_else(|| refused(Refusal::NoVisit))?;
        Ok(Candidate {
            weapons,
            frame,
            events,
        })
    }

    pub(super) fn advance(
        &self,
        state: &mut projectiles::State,
        content: &PowerContent,
        rules: projectiles::Rules,
    ) -> Result<Box<Output>, ProductionFault> {
        let mut hud = self.hud.clone();
        let Candidate {
            weapons,
            frame,
            events,
        } = self.stage(state, BeamSetup { content, rules }, &mut hud)?;
        let selection = frame.selection();
        let completed = match &self.later {
            Some(later) => {
                let report = later.complete(frame)?;
                Some(Completed { hud, frame: report })
            }
            None => None,
        };
        state.commit(weapons.shots);
        Ok(Box::new(Output {
            events,
            pending_aim: weapons.pending_aim,
            selection,
            completed,
        }))
    }
}

#[cfg(test)]
mod tests;
