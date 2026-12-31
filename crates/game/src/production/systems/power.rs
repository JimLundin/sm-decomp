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
    #[cfg(test)]
    pub(in crate::production) probe: std::sync::mpsc::Sender<Step>,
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
    pub completed: Option<(Box<hud::HudState>, hud::FrameOutputs)>,
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) enum Step {
    Offer,
    Spacing(projectiles::ShotCooldown),
    Controls(hud::Selection),
    Staged(Box<RunningWeapons>, Vec<projectiles::Event>),
}

struct Candidate<'a> {
    weapons: RunningWeapons,
    frame: hud::PlayFrame<'a>,
    events: Vec<projectiles::Event>,
}

type Population = fn(
    play::PopulationOffer,
    &RunningWeapons,
    &mut (),
) -> Result<play::PopulationReceipt<(), ()>, ()>;
type Player = fn(&play::PopulationEncounter, &mut sound::EffectBatch) -> Result<(), ()>;
type Failure = play::RunningWeaponRefusal<ProductionFault, (), ()>;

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

    fn stage<'a>(
        &self,
        state: &projectiles::State,
        setup: BeamSetup<'_>,
        hud: &'a mut hud::HudState,
    ) -> Result<Candidate<'a>, ProductionFault> {
        let grapple = self
            .grapple
            .ok_or_else(|| refused(Refusal::MissingGrapple))?;
        let admission = play::RoomPlayerAdmission {
            lock: self.lock,
            pad: self.pad,
        };
        #[cfg(test)]
        let _ = self.probe.send(Step::Offer);
        let offer = admission
            .weapon_opportunity(play::WeaponWork::Play(self.start), self.facing, self.clock)
            .map_err(|reason| refused(Refusal::Opportunity(reason)))?;
        let entering = RunningWeapons {
            shots: state.clone(),
            pending_aim: self.pending_aim,
        };
        let mut completed = None;
        let visit = WeaponVisit::new(
            &entering,
            offer,
            || self.supply(),
            |mut input, shots| {
                play::bind_cannon_controls(
                    &mut input.cannon,
                    &self.drawn,
                    &self.physical.sample,
                    &self.physical.bindings,
                )
                .map_err(ProductionFault::UnrecognizedBinding)?;
                let mut world = BeamTerrain::admitted(&self.world, input.room, setup, shots)?;
                let turn = projectiles::BeamTurn::new(
                    input,
                    setup.content.model(),
                    setup.rules,
                    &mut world,
                )
                .space_ordinary_power(shots)
                .map_err(power_fault)?;
                #[cfg(test)]
                let _ = self.probe.send(Step::Spacing(turn.cooldown()));
                let frame = hud.begin_play_frame(hud::ItemControls::Ran, self.controls()?);
                #[cfg(test)]
                let _ = self.probe.send(Step::Controls(frame.selection()));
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
                completed = Some((frame, events));
                Ok(())
            },
        );
        let cut: RunningCut<Population, Player> = RunningCut {
            population: ScheduledTurn::Held,
            player: ScheduledTurn::Held,
            start: self.position,
            contact_geometry: play::ContactGeometry::Withheld,
        };
        let mut sound = play::RoomSound::new(self.sender.clone());
        let staged: Result<_, Failure> = cut.run_with_weapons(visit, (), &mut sound);
        let weapons = staged
            .map_err(|reason| match reason {
                Failure::Weapons(error) => error,
                Failure::Running(_) => ProductionFault::WrongScope,
            })?
            .weapons;
        let (frame, events) = completed.ok_or_else(|| refused(Refusal::NoVisit))?;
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
        #[cfg(test)]
        let _ = self
            .probe
            .send(Step::Staged(Box::new(weapons.clone()), events.clone()));
        let completed = match &self.later {
            Some(later) => {
                let report = frame
                    .finish(
                        hud::HudContent {
                            look: hud::HudLook {
                                rules: &later.rules,
                                pictures: &later.pictures,
                            },
                            map: &later.map,
                        },
                        later.inputs,
                    )
                    .map_err(|reason| refused(Refusal::Hud(reason)))?;
                Some((hud, report))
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
