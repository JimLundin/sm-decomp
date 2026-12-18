use super::super::{intro::Fault, intro_missiles as missiles, intro_rooms as rooms};
use crate::weapons_projectiles_bridge::heading;
use player::movement::{Direction, DirectionalTravels};
use player::pose::{Action, FiringDirection};
use projectiles as w1;
use types::save_files::Binding;
use types::supplies::Stock;
use types::{ControllerButton, Parts, Set, button};

pub(super) const VIEW: w1::ScreenOrigin = w1::ScreenOrigin(types::Pair { x: 0, y: 0 });

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Cannon {
    travels: DirectionalTravels,
    pending: Option<FiringDirection>,
    previous_movie: Set<ControllerButton>,
    pub(super) protection: u16,
}

#[derive(Clone, Copy)]
pub(super) struct RecordedFire {
    held: w1::ShootButton,
    press: w1::ShootPress,
    previous: w1::ShootPress,
    mode: types::weapons::UpdateMode,
}

impl RecordedFire {
    pub(super) fn of(
        pad: rooms::DemoPad,
        previous: w1::ShootPress,
        mode: types::weapons::UpdateMode,
    ) -> Self {
        Self {
            held: pad.held.any(button::SHOOT).into(),
            press: pad.pressed.any(button::SHOOT).into(),
            previous,
            mode,
        }
    }
}

impl Cannon {
    pub(super) fn inputs(
        &self,
        actor: &rooms::Actor,
        fire: RecordedFire,
        content: &missiles::Content,
    ) -> Result<PreparedInput, Fault> {
        let body = &actor.samus.movement;
        let muzzle = |pose| content.muzzle_for(pose).map_err(Fault::IntroWeapon);
        let distance = |direction: Direction| {
            let (whole, fraction) = self.travels[direction].0.words();
            w1::MovementDistance {
                whole,
                fraction: w1::PixelFraction(fraction),
            }
        };
        Ok(PreparedInput {
            update: w1::UpdateInput {
                mode: fire.mode,
                clock: w1::CannonClock::Running,
                cannon: w1::CannonInput {
                    shoot: fire.held,
                    new_press: fire.press,
                    previous_new_press: fire.previous,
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
            release: w1::MissileRelease::from(body.pose.stands_upright()),
        })
    }

    pub(super) fn publish(
        &mut self,
        actor: &mut rooms::Actor,
        stock: &mut Stock,
        prepared: missiles::Prepared,
    ) -> Result<Vec<w1::MissileCandidate>, Fault> {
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

    pub(super) fn last_movie_press(&self, shoot: Binding) -> Result<w1::ShootPress, Fault> {
        let Binding::Button(binding) = shoot else {
            return Err(Fault::IntroControls);
        };
        Ok(self.previous_movie[binding].into())
    }

    pub(super) const fn drawn(&mut self, movie: Set<ControllerButton>) {
        self.previous_movie = movie;
    }
}

pub(super) struct PreparedInput {
    update: w1::UpdateInput,
    release: w1::MissileRelease,
}

impl PreparedInput {
    pub(super) fn update(
        &self,
        actor: &rooms::Actor,
        stock: Stock,
        content: &missiles::Content,
    ) -> Result<missiles::Prepared, Fault> {
        let mut world = Contacts::Quiet;
        let prepared = missiles::prepare(
            content.turn(&self.update, w1::Rules::REFERENCE, &mut world),
            &actor.shots,
            self.supply(stock, actor),
        );
        world.accept(prepared)
    }

    pub(super) fn continue_release(
        &self,
        spaced: missiles::SpacedRelease,
        (actor, stock): (&rooms::Actor, Stock),
        content: &missiles::Content,
    ) -> Result<missiles::Prepared, Fault> {
        let mut world = Contacts::Quiet;
        let turn = content.turn(&self.update, w1::Rules::REFERENCE, &mut world);
        let prepared = spaced.prepare(turn, self.supply(stock, actor));
        world.accept(prepared)
    }

    const fn supply(&self, stock: Stock, actor: &rooms::Actor) -> w1::MissileSupply {
        missiles::missile_supply(stock, actor.carry.selection, self.release)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Contacts {
    Quiet,
    Requested,
}

impl Contacts {
    fn accept(self, prepared: missiles::Prepared) -> Result<missiles::Prepared, Fault> {
        if self == Self::Requested {
            return Err(Fault::IntroShotContact);
        }
        Ok(prepared)
    }
}

impl w1::World for Contacts {
    fn contact_cell(&mut self, _: &w1::Contact, _: u16) -> w1::ContactResponse {
        *self = Self::Requested;
        w1::ContactResponse::Passes
    }
    fn contact_point(&mut self, _: w1::ShotSlot, _: types::Pair<u16>) -> w1::ContactResponse {
        *self = Self::Requested;
        w1::ContactResponse::Passes
    }
}
