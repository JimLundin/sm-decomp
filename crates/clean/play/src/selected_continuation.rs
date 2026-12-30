use std::num::Wrapping;

use hud::{FrameOutputs, HudState};
use player::appearance::BoostStage;
use player::equipment::Equipment;
use player::movement::Samus;
use player::pose::Sprite;
use player::{PlayerReport, State};
use rooms::doors::Exports;
use tilemap::{Frame, OtherParts, Request, Run, Screens, View};
use types::{Item, Pair, Parts, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollPlayerUnsupported {
    SpeedBooster,
    ScrewAttack,
    Boosting,
    ScrewAttackFigure,
}

struct ItemRefusal {
    item: Item,
    refusal: ScrollPlayerUnsupported,
}

const REFUSED_ITEMS: [ItemRefusal; 2] = [
    ItemRefusal {
        item: Item::SpeedBooster,
        refusal: ScrollPlayerUnsupported::SpeedBooster,
    },
    ItemRefusal {
        item: Item::ScrewAttack,
        refusal: ScrollPlayerUnsupported::ScrewAttack,
    },
];

pub fn admit_scroll_player(
    state: &State,
    equipment: &Equipment,
) -> Result<(), ScrollPlayerUnsupported> {
    let on = equipment.switched_on();
    let refused = REFUSED_ITEMS.iter().find(|row| on.contains(row.item));
    match (
        refused,
        state.appearance.animation.stage,
        state.figure.sprite,
    ) {
        (Some(row), _, _) => Err(row.refusal),
        (None, BoostStage::Boosting, _) => Err(ScrollPlayerUnsupported::Boosting),
        (None, _, Sprite::ScrewAttack) => Err(ScrollPlayerUnsupported::ScrewAttackFigure),
        (None, _, _) => Ok(()),
    }
}

pub struct HudSample {
    pub state: HudState,
    pub outputs: FrameOutputs,
}

pub struct BlockOpportunity {
    pub previous: camera::Camera,
    pub run: Run,
}

pub struct OrdinaryRoom<C> {
    candidate: C,
}

pub struct PaddedRoom<C> {
    candidate: C,
}

pub struct CompletedSubject<C, S> {
    candidate: C,
    completed: Option<S>,
}

pub struct ChosenSubject<C, S> {
    candidate: C,
    subject: S,
}

pub struct ScrolledBlocks<C, S> {
    candidate: C,
    subject: S,
    screens: Screens,
}

pub struct FollowedCamera<C> {
    candidate: C,
    camera: camera::Camera,
}

pub struct DrawnBody<C, B> {
    candidate: C,
    camera: camera::Camera,
    body: B,
}

pub struct OrdinarySamples<C, B> {
    candidate: C,
    camera: camera::Camera,
    body: B,
    hud_state: HudState,
    hud_outputs: FrameOutputs,
}

pub struct FlownRoom<C, B, Q> {
    samples: OrdinarySamples<C, B>,
    quake: Q,
}

pub struct ReachedRoom<C, B, Q, R> {
    flown: FlownRoom<C, B, Q>,
    reach: R,
}

pub struct SampledQuake<C, B, Q, R, D> {
    reached: ReachedRoom<C, B, Q, R>,
    draw_shake: D,
}

pub struct AdvancedQuake<C, B, Q, R, D, X> {
    sampled: SampledQuake<C, B, Q, R, D>,
    shaken: X,
}

pub struct OrdinaryDoors<C, B, Q, D, X, R> {
    pub candidate: C,
    pub camera: camera::Camera,
    pub body: B,
    pub hud_state: HudState,
    pub hud_outputs: FrameOutputs,
    pub quake: Q,
    pub draw_shake: D,
    pub shaken: X,
    pub reach: R,
    pub doors: Exports,
}

impl<C> OrdinaryRoom<C> {
    #[must_use]
    pub const fn of(candidate: C) -> Self {
        Self { candidate }
    }

    pub fn pad<P: FnOnce(&mut C)>(self, pad: P) -> PaddedRoom<C> {
        let mut candidate = self.candidate;
        pad(&mut candidate);
        PaddedRoom { candidate }
    }
}

impl<C> PaddedRoom<C> {
    pub fn completed_subject<S, F: FnOnce(&C) -> Option<S>>(
        self,
        read: F,
    ) -> CompletedSubject<C, S> {
        let completed = read(&self.candidate);
        CompletedSubject {
            candidate: self.candidate,
            completed,
        }
    }
}

impl<C, S> CompletedSubject<C, S> {
    pub fn held_subject<F: FnOnce(&C) -> S>(self, held: F) -> ChosenSubject<C, S> {
        let subject = match self.completed {
            Some(completed) => completed,
            None => held(&self.candidate),
        };
        ChosenSubject {
            candidate: self.candidate,
            subject,
        }
    }
}

impl<C: AsRef<PlayerReport>, S> ChosenSubject<C, S> {
    pub fn blocks<E, F: FnOnce(&mut C, Frame) -> Result<Screens, E>>(
        self,
        opportunity: &BlockOpportunity,
        blocks: F,
    ) -> Result<ScrolledBlocks<C, S>, E> {
        let Self {
            mut candidate,
            subject,
        } = self;
        let requests = block_contacts(candidate.as_ref());
        let previous = opportunity.previous.position();
        let Wrapping(x) = previous.x.pixel();
        let Wrapping(y) = previous.y.pixel();
        let frame = Frame {
            requests,
            moving: Set::default(),
            run: opportunity.run,
            view: View(Pair { x, y }),
            others: OtherParts {
                transfers_before: 0,
                draws: Vec::new(),
            },
        };
        let screens = blocks(&mut candidate, frame)?;
        Ok(ScrolledBlocks {
            candidate,
            subject,
            screens,
        })
    }
}

impl<C, S> ScrolledBlocks<C, S> {
    pub fn camera<E, F: FnOnce(S, &Screens) -> Result<camera::Camera, E>>(
        self,
        follow: F,
    ) -> Result<FollowedCamera<C>, E> {
        let camera = follow(self.subject, &self.screens)?;
        Ok(FollowedCamera {
            candidate: self.candidate,
            camera,
        })
    }
}

impl<C> FollowedCamera<C> {
    pub fn body<B, E, F: FnOnce(&C, &camera::Camera) -> Result<B, E>>(
        self,
        draw: F,
    ) -> Result<DrawnBody<C, B>, E> {
        let body = draw(&self.candidate, &self.camera)?;
        Ok(DrawnBody {
            candidate: self.candidate,
            camera: self.camera,
            body,
        })
    }
}

impl<C, B> DrawnBody<C, B> {
    pub fn hud<E, F: FnOnce(&C) -> Result<HudSample, E>>(
        self,
        hud: F,
    ) -> Result<OrdinarySamples<C, B>, E> {
        let HudSample {
            state: hud_state,
            outputs: hud_outputs,
        } = hud(&self.candidate)?;
        Ok(OrdinarySamples {
            candidate: self.candidate,
            camera: self.camera,
            body: self.body,
            hud_state,
            hud_outputs,
        })
    }
}

impl<C, B> OrdinarySamples<C, B> {
    #[must_use]
    pub const fn hud_outputs(&self) -> &FrameOutputs {
        &self.hud_outputs
    }

    pub fn flight<Q, E, F: FnOnce(&mut C) -> Result<Q, E>>(
        self,
        flight: F,
    ) -> Result<FlownRoom<C, B, Q>, E> {
        let mut samples = self;
        let quake = flight(&mut samples.candidate)?;
        Ok(FlownRoom { samples, quake })
    }
}

impl<C, B, Q> FlownRoom<C, B, Q> {
    pub fn reach<R, E, F: FnOnce(&mut C) -> Result<R, E>>(
        self,
        reaching: F,
    ) -> Result<ReachedRoom<C, B, Q, R>, E> {
        let mut flown = self;
        let reach = reaching(&mut flown.samples.candidate)?;
        Ok(ReachedRoom { flown, reach })
    }
}

impl<C, B, Q, R> ReachedRoom<C, B, Q, R> {
    pub fn quake_sample<D, F: FnOnce(&Q) -> D>(self, sample: F) -> SampledQuake<C, B, Q, R, D> {
        let draw_shake = sample(&self.flown.quake);
        SampledQuake {
            reached: self,
            draw_shake,
        }
    }
}

impl<C, B, Q, R, D> SampledQuake<C, B, Q, R, D> {
    pub fn quake_advance<X, E, F: FnOnce(&mut Q) -> Result<X, E>>(
        self,
        advance: F,
    ) -> Result<AdvancedQuake<C, B, Q, R, D, X>, E> {
        let mut sampled = self;
        let shaken = advance(&mut sampled.reached.flown.quake)?;
        Ok(AdvancedQuake { sampled, shaken })
    }
}

impl<C, B, Q, R, D, X> AdvancedQuake<C, B, Q, R, D, X> {
    pub fn door<E, F: FnOnce(&C, &camera::Camera, &HudState) -> Result<Exports, E>>(
        self,
        door: F,
    ) -> Result<OrdinaryDoors<C, B, Q, D, X, R>, E> {
        let Self { sampled, shaken } = self;
        let SampledQuake {
            reached,
            draw_shake,
        } = sampled;
        let ReachedRoom { flown, reach } = reached;
        let FlownRoom { samples, quake } = flown;
        let OrdinarySamples {
            candidate,
            camera,
            body,
            hud_state,
            hud_outputs,
        } = samples;
        let doors = door(&candidate, &camera, &hud_state)?;
        Ok(OrdinaryDoors {
            candidate,
            camera,
            body,
            hud_state,
            hud_outputs,
            quake,
            draw_shake,
            shaken,
            reach,
            doors,
        })
    }
}

fn block_contacts(report: &PlayerReport) -> Vec<Request> {
    let Some(moved) = &report.outcome else {
        return Vec::new();
    };
    moved
        .inside
        .iter()
        .copied()
        .map(Request::inside)
        .chain(moved.reached.iter().copied().map(Request::reached))
        .collect()
}

#[must_use]
pub const fn passage_player(arriving: player::State, exports: &Exports) -> player::State {
    State {
        movement: Samus {
            position: exports.scene.samus,
            ..arriving.movement
        },
        ..arriving
    }
}
