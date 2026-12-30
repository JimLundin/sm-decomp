use super::super::{intro::Fault, intro_missiles, intro_rooms};
use player::intro_entry::state::Supplies;
use player::movement::{DirectionalTravels, TravelDistance};
use player::pose::Action;
use projectiles::{ShootButton, ShootPress};
use std::num::Wrapping;
use types::Heading;
use types::save_files::Binding;
use types::supplies::{Ammo, Stock};
use types::weapons::FiringDirection;
use types::{ControllerButton, Parts, Set, button};

pub(super) const VIEW: projectiles::ScreenOrigin =
    projectiles::ScreenOrigin(types::Pair { x: 0, y: 0 });

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Cannon {
    travels: DirectionalTravels,
    pending: Option<FiringDirection>,
    previous_movie: Set<ControllerButton>,
    pub(super) protection: u16,
}

#[derive(Clone, Copy)]
pub(super) struct RecordedFire {
    held: ShootButton,
    press: ShootPress,
    previous: ShootPress,
    mode: types::weapons::UpdateMode,
}

impl RecordedFire {
    pub(super) const fn of(
        pad: intro_rooms::DemoPad,
        previous: ShootPress,
        mode: types::weapons::UpdateMode,
    ) -> Self {
        Self {
            held: if pad.held.has_any(button::SHOOT) {
                ShootButton::Held
            } else {
                ShootButton::Up
            },
            press: Self::pressed_in(pad.pressed),
            previous,
            mode,
        }
    }

    pub(super) const fn pressed_in(pressed: types::Buttons) -> ShootPress {
        if pressed.has_any(button::SHOOT) {
            ShootPress::New
        } else {
            ShootPress::None
        }
    }
}

impl Cannon {
    pub(super) fn inputs(
        &self,
        actor: &intro_rooms::Actor<Box<projectiles::State>>,
        fire: RecordedFire,
        content: &intro_missiles::Content,
    ) -> Result<PreparedInput, Fault> {
        let body = &actor.samus.movement;
        let muzzle = |pose| content.muzzle_for(pose).map_err(Fault::IntroWeapon);

        Ok(PreparedInput {
            update: projectiles::UpdateInput {
                mode: fire.mode,
                clock: projectiles::CannonClock::Running,
                cannon: projectiles::CannonInput {
                    shoot: fire.held,
                    new_press: fire.press,
                    previous_new_press: fire.previous,
                    muzzle: muzzle(body.pose)?,
                    previous_muzzle: muzzle(actor.turns.poses.older)?.aim,
                    muzzle_motion: if body.pose.action == Action::Running {
                        projectiles::MuzzleMotion::Moving
                    } else {
                        projectiles::MuzzleMotion::Stationary
                    },
                    pending_aim: self.pending,
                    centre: centre(body.position),
                },
                inheritance: self.inheritance(),
                camera: VIEW,
                room: projectiles::RoomScreens(types::Pair { x: 0, y: 0 }),
            },
            release: if body.pose.is_upright_still() {
                projectiles::MissileRelease::Allowed
            } else {
                projectiles::MissileRelease::Held
            },
        })
    }

    fn inheritance(&self) -> projectiles::Inheritance {
        let travel = |direction| distance(self.travels[direction]);
        projectiles::Inheritance {
            left: travel(Heading::Left),
            right: travel(Heading::Right),
            up: travel(Heading::Up),
            down: travel(Heading::Down),
            camera_vertical_fraction: projectiles::PixelFraction(0),
        }
    }

    pub(super) fn publish(
        &mut self,
        actor: &mut intro_rooms::Actor<Box<projectiles::State>>,
        supplies: &mut Supplies,
        prepared: intro_missiles::Prepared,
    ) -> Result<Vec<projectiles::MissileCandidate>, Fault> {
        let intro_missiles::Committed {
            update: result,
            supply:
                intro_missiles::Supply {
                    stock,
                    selection,
                    protection,
                },
        } = prepared
            .commit(
                &mut actor.shots,
                intro_missiles::Supply {
                    stock: supplies.ammunition[Ammo::Missiles],
                    selection: actor.carry.selection,
                    protection: self.protection,
                },
            )
            .map_err(Fault::IntroWeapon)?;
        supplies.restock(Ammo::Missiles, stock);
        actor.carry.select(selection);
        self.protection = protection;
        if result
            .events
            .contains(&projectiles::Event::PendingAimConsumed)
        {
            self.pending = None;
        }
        Ok(result.candidates)
    }

    pub(super) fn moved(&mut self, outcome: &player::movement::Outcome) {
        self.pending = outcome.pending_aim.or(self.pending);
        self.travels = outcome.travelled;
    }

    pub(super) fn last_movie_press(&self, shoot: Binding) -> Result<ShootPress, Fault> {
        let Binding::Button(binding) = shoot else {
            return Err(Fault::IntroControls);
        };
        Ok(if self.previous_movie.contains(binding) {
            ShootPress::New
        } else {
            ShootPress::None
        })
    }

    pub(super) const fn drawn(&mut self, movie: Set<ControllerButton>) {
        self.previous_movie = movie;
    }
}

fn centre(position: types::Position) -> projectiles::SamusCentre {
    let Wrapping(x) = position.x.pixel();
    let Wrapping(y) = position.y.pixel();
    projectiles::SamusCentre(types::Pair { x, y })
}

fn distance(TravelDistance(travel): TravelDistance) -> projectiles::MovementDistance {
    let types::FixedWords {
        pixel: whole,
        sub: fraction,
    } = travel.words();
    projectiles::MovementDistance {
        whole,
        fraction: projectiles::PixelFraction(fraction),
    }
}

pub(super) struct PreparedInput {
    update: projectiles::UpdateInput,
    release: projectiles::MissileRelease,
}

pub(super) struct Launcher<'a> {
    pub actor: &'a intro_rooms::Actor<Box<projectiles::State>>,
    pub stock: Stock,
}

impl PreparedInput {
    pub(super) fn update(
        &self,
        actor: &intro_rooms::Actor<Box<projectiles::State>>,
        stock: Stock,
        content: &intro_missiles::Content,
    ) -> Result<intro_missiles::Prepared, Fault> {
        let mut world = intro_missiles::NoTerrain;
        let supply = self.supply(stock, actor);
        intro_missiles::prepare(&actor.shots, |next| {
            projectiles::IntroFightTurn::new(
                self.update.clone(),
                content.weapons(),
                projectiles::Rules::REFERENCE,
                &mut world,
            )
            .update(next, supply)
        })
    }

    pub(super) fn continue_release(
        &self,
        spaced: intro_missiles::SpacedRelease,
        Launcher { actor, stock }: Launcher<'_>,
        content: &intro_missiles::Content,
    ) -> Result<intro_missiles::Prepared, Fault> {
        let mut world = intro_missiles::NoTerrain;
        let turn = projectiles::IntroFightTurn::new(
            self.update.clone(),
            content.weapons(),
            projectiles::Rules::REFERENCE,
            &mut world,
        );
        spaced.prepare(turn, self.supply(stock, actor))
    }

    const fn supply(
        &self,
        stock: Stock,
        actor: &intro_rooms::Actor<Box<projectiles::State>>,
    ) -> projectiles::MissileSupply {
        intro_missiles::missile_supply(stock, actor.carry.selection, self.release)
    }
}
