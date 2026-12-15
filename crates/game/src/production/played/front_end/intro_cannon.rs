use super::super::{intro::Fault, intro_missiles as missiles, intro_rooms as rooms};
use crate::weapons_projectiles_bridge::heading;
use player::movement::{Direction, DirectionalTravels};
use player::pose::{Action, FiringDirection};
use projectiles as w1;
use types::save_files::Binding;
use types::supplies::Stock;
use types::{Body, ControllerButton, Parts, Set, button};

pub(super) const VIEW: w1::ScreenOrigin = w1::ScreenOrigin(types::Pair { x: 0, y: 0 });

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Cannon {
    travels: DirectionalTravels,
    pending: Option<FiringDirection>,
    previous_movie: Set<ControllerButton>,
    pub(super) protection: u16,
}

impl Cannon {
    pub(super) fn inputs(
        &self,
        actor: &rooms::Actor,
        pad: rooms::DemoPad,
        previous_new_press: bool,
        mode: types::weapons::UpdateMode,
        content: &missiles::Content,
    ) -> Result<(w1::UpdateInput, bool), Fault> {
        let body = &actor.samus.movement;
        let muzzle = |pose| content.muzzle_for(pose).map_err(Fault::IntroWeapon);
        let distance = |direction: Direction| {
            let (whole, fraction) = self.travels[direction].0.words();
            w1::MovementDistance {
                whole,
                fraction: w1::PixelFraction(fraction),
            }
        };
        Ok((
            w1::UpdateInput {
                mode,
                clock: w1::CannonClock::Running,
                cannon: w1::CannonInput {
                    shoot: w1::ShootButton::from(pad.held.any(button::SHOOT)),
                    new_press: w1::ShootPress::from(pad.pressed.any(button::SHOOT)),
                    previous_new_press: w1::ShootPress::from(previous_new_press),
                    muzzle: muzzle(body.pose)?,
                    previous_muzzle: muzzle(actor.turns.poses.older)?.aim,
                    muzzle_motion: w1::MuzzleMotion::from(body.pose.action == Action::Running),
                    pending_aim: self.pending.map(heading),
                    centre: w1::SamusCentre(types::Pair {
                        x: body.position.x.pixel().0,
                        y: body.position.y.pixel().0,
                    }),
                },
                inheritance: w1::Inheritance {
                    left: distance(Direction::Left),
                    right: distance(Direction::Right),
                    up: distance(Direction::Up),
                    down: distance(Direction::Down),
                    camera_vertical_fraction: w1::PixelFraction(0),
                },
                camera: VIEW,
                room: w1::RoomScreens(types::Pair { x: 0, y: 0 }),
            },
            body.pose.body == Body::Upright && body.pose.action == Action::Still,
        ))
    }

    pub(super) fn update(
        &mut self,
        actor: &mut rooms::Actor,
        stock: &mut Stock,
        input: &w1::UpdateInput,
        eligible: bool,
        content: &missiles::Content,
    ) -> Result<Vec<w1::MissileCandidate>, Fault> {
        let mut world = Contacts::default();
        let prepared = missiles::prepare(
            &actor.shots,
            input,
            (*stock, actor.carry.selection),
            eligible,
            content,
            w1::Rules::REFERENCE,
            &mut world,
        );
        self.publish(actor, stock, &world, prepared)
    }

    pub(super) fn continue_release(
        &mut self,
        actor: &mut rooms::Actor,
        stock: &mut Stock,
        input: &w1::UpdateInput,
        eligible: bool,
        content: &missiles::Content,
        spaced: missiles::SpacedRelease,
    ) -> Result<(), Fault> {
        let mut world = Contacts::default();
        let prepared = spaced.prepare(
            input,
            (*stock, actor.carry.selection),
            eligible,
            content,
            &mut world,
        );
        self.publish(actor, stock, &world, prepared)?;
        Ok(())
    }

    fn publish(
        &mut self,
        actor: &mut rooms::Actor,
        stock: &mut Stock,
        world: &Contacts,
        prepared: missiles::Prepared,
    ) -> Result<Vec<w1::MissileCandidate>, Fault> {
        if world.requested {
            return Err(Fault::IntroShotContact);
        }
        let result = prepared
            .commit(
                &mut actor.shots,
                &mut missiles::Owners {
                    stock,
                    selection: &mut actor.carry.selection,
                    protection: &mut self.protection,
                },
            )
            .map_err(Fault::IntroWeapon)?;
        if result.events.contains(&w1::Event::PendingAimConsumed) {
            self.pending = None;
        }
        Ok(result.candidates)
    }

    pub(super) fn moved(&mut self, outcome: &player::movement::Outcome) {
        self.pending = outcome.pending_aim.or(self.pending);
        self.travels = outcome.travelled;
    }

    pub(super) fn last_movie_press(&self, shoot: Binding) -> Result<bool, Fault> {
        let Binding::Button(binding) = shoot else {
            return Err(Fault::IntroControls);
        };
        Ok(self.previous_movie[binding])
    }

    pub(super) const fn drawn(&mut self, movie: Set<ControllerButton>) {
        self.previous_movie = movie;
    }
}

#[derive(Default)]
struct Contacts {
    requested: bool,
}

impl w1::World for Contacts {
    fn contact_cell(&mut self, _: &w1::Contact, _: u16) -> w1::ContactResponse {
        self.requested = true;
        w1::ContactResponse::Passes
    }
    fn contact_point(&mut self, _: w1::ShotSlot, _: types::Pair<u16>) -> w1::ContactResponse {
        self.requested = true;
        w1::ContactResponse::Passes
    }
}
