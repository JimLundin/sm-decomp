use super::super::{intro::Fault, intro_missiles as missiles, intro_rooms};
use player::movement::{Direction, DirectionalTravels, TravelDistance};
use player::pose::Action;
use projectiles as w1;
use std::num::Wrapping;
use types::save_files::Binding;
use types::supplies::Stock;
use types::weapons::FiringDirection;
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
    pub(super) const fn of(
        pad: intro_rooms::DemoPad,
        previous: w1::ShootPress,
        mode: types::weapons::UpdateMode,
    ) -> Self {
        Self {
            held: if pad.held.any(button::SHOOT) {
                w1::ShootButton::Held
            } else {
                w1::ShootButton::Up
            },
            press: Self::pressed_in(pad.pressed),
            previous,
            mode,
        }
    }

    pub(super) const fn pressed_in(pressed: types::Buttons) -> w1::ShootPress {
        if pressed.any(button::SHOOT) {
            w1::ShootPress::New
        } else {
            w1::ShootPress::None
        }
    }
}

impl Cannon {
    pub(super) fn inputs(
        &self,
        actor: &intro_rooms::Actor,
        fire: RecordedFire,
        content: &missiles::Content,
    ) -> Result<PreparedInput, Fault> {
        let body = &actor.samus.movement;
        let muzzle = |pose| content.muzzle_for(pose).map_err(Fault::IntroWeapon);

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
                    muzzle_motion: if body.pose.action == Action::Running {
                        w1::MuzzleMotion::Moving
                    } else {
                        w1::MuzzleMotion::Stationary
                    },
                    pending_aim: self.pending,
                    centre: centre(body.position),
                },
                inheritance: self.inheritance(),
                camera: VIEW,
                room: w1::RoomScreens(types::Pair { x: 0, y: 0 }),
            },
            release: if body.pose.stands_upright() {
                w1::MissileRelease::Allowed
            } else {
                w1::MissileRelease::Held
            },
        })
    }

    fn inheritance(&self) -> w1::Inheritance {
        let travel = |direction| distance(self.travels[direction]);
        w1::Inheritance {
            left: travel(Direction::Left),
            right: travel(Direction::Right),
            up: travel(Direction::Up),
            down: travel(Direction::Down),
            camera_vertical_fraction: w1::PixelFraction(0),
        }
    }

    pub(super) fn publish(
        &mut self,
        actor: &mut intro_rooms::Actor,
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
        Ok(if self.previous_movie.contains(binding) {
            w1::ShootPress::New
        } else {
            w1::ShootPress::None
        })
    }

    pub(super) const fn drawn(&mut self, movie: Set<ControllerButton>) {
        self.previous_movie = movie;
    }
}

fn centre(position: types::Position) -> w1::SamusCentre {
    let Wrapping(x) = position.x.pixel();
    let Wrapping(y) = position.y.pixel();
    w1::SamusCentre(types::Pair { x, y })
}

fn distance(TravelDistance(travel): TravelDistance) -> w1::MovementDistance {
    let (whole, fraction) = travel.words();
    w1::MovementDistance {
        whole,
        fraction: w1::PixelFraction(fraction),
    }
}

pub(super) struct PreparedInput {
    update: w1::UpdateInput,
    release: w1::MissileRelease,
}

impl PreparedInput {
    pub(super) fn update(
        &self,
        actor: &intro_rooms::Actor,
        stock: Stock,
        content: &missiles::Content,
    ) -> Result<missiles::Prepared, Fault> {
        let mut world = NoTerrain;
        missiles::prepare(
            content.turn(&self.update, w1::Rules::REFERENCE, &mut world),
            &actor.shots,
            self.supply(stock, actor),
        )
    }

    pub(super) fn continue_release(
        &self,
        spaced: missiles::SpacedRelease,
        (actor, stock): (&intro_rooms::Actor, Stock),
        content: &missiles::Content,
    ) -> Result<missiles::Prepared, Fault> {
        let mut world = NoTerrain;
        let turn = content.turn(&self.update, w1::Rules::REFERENCE, &mut world);
        spaced.prepare(turn, self.supply(stock, actor))
    }

    const fn supply(&self, stock: Stock, actor: &intro_rooms::Actor) -> w1::MissileSupply {
        missiles::missile_supply(stock, actor.carry.selection, self.release)
    }
}

#[derive(Clone, Copy)]
struct NoTerrain;

impl w1::World for NoTerrain {
    type Refusal = Fault;

    fn contact_cell(&mut self, _: &w1::Contact, _: u16) -> Result<w1::ContactResponse, Fault> {
        Err(Fault::IntroShotContact)
    }
    fn contact_point(
        &mut self,
        _: w1::ShotSlot,
        _: types::Pair<u16>,
    ) -> Result<w1::ContactResponse, Fault> {
        Err(Fault::IntroShotContact)
    }
}
