mod angle;
pub mod art;
pub mod baby;
pub mod colours;
pub mod fight;
pub mod flight;
pub mod flyby;
pub mod getaway;
pub mod outcome;
pub mod phase;
pub mod picture;
pub mod roar;
pub mod sequence;
pub mod tail;
pub mod takeoff;
pub mod wait;
pub mod waking;

use super::Boss;
use core::num::Wrapping;

use crate::bosses::ridley::fight::RibLook;
use crate::bosses::ridley::getaway::progress::GetawayState;
use crate::bosses::ridley::outcome::RidleyOutcome;
use crate::clock::{ActorClock, Participation};
use crate::population::inputs::GameFrames;
use sound::{MusicChange, MusicDelay, MusicRequest};
use types::{Hit, Pair, Px};

use crate::bosses::ridley::baby::{Baby, BabyColours, BabyCry, BabyLook};
use crate::bosses::ridley::fight::picture::{
    FightParts, FightPictureInputs, FightPictureOrder, FightPictureStage, TailIntent,
};
use crate::bosses::ridley::fight::ribs::FightRibs;
use crate::bosses::ridley::fight::wings::FightWings;
use crate::bosses::ridley::flight::{
    Bound, Fight, HoverRuns, Ruled, STILL, Speed, Steered, flown, hover, short_of, slowed,
};
use crate::bosses::ridley::flyby::GetawayEffects;
use crate::bosses::ridley::getaway::{GetawayBackdrop, GetawayContent};
use crate::bosses::ridley::phase::{
    FlightPhase, PhaseRun, PhaseStep, RidleyPassage, RidleyPhase, RoarSound,
};
use crate::bosses::ridley::roar::RidleyLook;
use crate::bosses::ridley::tail::aim::TailAim;
use crate::bosses::ridley::tail::flight::{FlightTail, TAIL_SEGMENTS, TailSwish};
use crate::bosses::ridley::tail::{TailCurl, place_at_rest, tail_hit};
use crate::bosses::ridley::takeoff::{LIFT_OFF, TakeOffFigure, TakeOffStart, hopped};
use crate::bosses::ridley::waking::{BodyColours, EyeColours, RidleyContent};
use crate::population::contact::Her;
use crate::population::rules::Rules;
use crate::population::stage::{ShakeStart, Stage};

const PLACE: Pair<Px> = Pair {
    x: Wrapping(186),
    y: Wrapping(169),
};

const NO_FRACTION: Pair<u8> = Pair { x: 0, y: 0 };
const RISE_PULL: Speed = Wrapping(16);
const SLOWS_ABOVE: Px = Wrapping(112);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CeresRidley {
    pub clock: ActorClock,
    pub phase: RidleyPhase,
    pub look: Option<RidleyLook>,
    pub position: Pair<Px>,
    pub fraction: Pair<u8>,
    pub speed: Pair<Speed>,
    pub takeoff: Option<TakeOffFigure>,
    pub hover_runs: HoverRuns,
    pub baby: Baby,
    pub curl: TailCurl,
    pub flight_tail: Option<FlightTail>,
    pub wings: FightWings,
    pub ribs: FightRibs,
}

const RIDLEY_PLACED: MusicRequest = MusicRequest {
    change: MusicChange::Silence,
    delay: MusicDelay::Usual,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeStop;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidleyPlacing {
    pub ridley: CeresRidley,
    pub boss: Boss,
    pub music: MusicRequest,
    pub shake: ShakeStop,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RidleyFrame {
    pub passage: RidleyPassage,
    pub finished: GameFrames,
    pub picture: FightPictureInputs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidleyRun {
    pub ridley: CeresRidley,
    pub cry: Option<BabyCry>,
    pub colours: Option<BabyColours>,
    pub eye_colours: Option<EyeColours>,
    pub body_colours: Option<BodyColours>,
    pub music: Option<MusicRequest>,
    pub roar: Option<RoarSound>,
    pub hit: Option<Hit>,
    pub tail_places: Option<[Pair<Px>; TAIL_SEGMENTS]>,
    pub swish: Option<TailSwish>,
    pub bound: Option<Bound>,
    pub shake: Option<ShakeStart>,
    pub backdrop: Option<GetawayBackdrop>,
    pub getaway: Option<GetawayEffects>,
    pub parts: Option<FightParts>,
    pub rib_reveal: Option<RibLook>,
    pub hurt_refresh: Option<u16>,
}

impl RidleyRun {
    const fn handoff(ridley: CeresRidley) -> Self {
        Self {
            ridley,
            cry: None,
            colours: None,
            eye_colours: None,
            body_colours: None,
            music: None,
            roar: None,
            hit: None,
            tail_places: None,
            swish: None,
            bound: None,
            shake: None,
            backdrop: None,
            getaway: None,
            parts: None,
            rib_reveal: None,
            hurt_refresh: None,
        }
    }

    fn ordinary_picture(mut self, picture: FightPictureInputs) -> Self {
        self.hurt_refresh = picture.flash.refresh();
        if self.ridley.phase.moving() {
            let ridley = &mut self.ridley;
            ridley.wings = ridley.wings.ran(ridley.speed);
            self.rib_reveal = ridley.ribs.run();
            let tail = ridley
                .tail()
                .map(TailIntent::resting)
                .or_else(|| ridley.flight_tail.as_ref().map(TailIntent::in_flight));
            self.parts = Some(FightParts::at_anchor(
                ridley.wings,
                ridley.position,
                tail,
                picture,
            ));
        }
        self
    }

    fn holding_the_baby(ridley: CeresRidley, random: u16) -> Self {
        let baby = ridley.baby.run(ridley.position, random);
        Self {
            cry: baby.cry,
            colours: baby.colours,
            ..Self::handoff(CeresRidley {
                baby: baby.baby,
                ..ridley
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn<L> {
    pub look: L,
    pub position: Pair<Px>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RidleyDrawing {
    pub ridley: Option<Drawn<RidleyLook>>,
    pub baby: Option<Drawn<BabyLook>>,
    pub tail: Option<Pair<Px>>,
}

impl CeresRidley {
    pub const SHOWN: bool = true;
    pub const SOLID: bool = false;

    #[must_use]
    pub const fn place(outcome: RidleyOutcome) -> Option<RidleyPlacing> {
        if matches!(outcome, RidleyOutcome::Defeated) {
            return None;
        }
        Some(RidleyPlacing {
            ridley: Self {
                clock: ActorClock::PLACED,
                phase: RidleyPhase::Holding,
                look: None,
                position: PLACE,
                fraction: NO_FRACTION,
                speed: STILL,
                takeoff: None,
                hover_runs: HoverRuns::NONE,
                baby: Baby::NEW,
                curl: TailCurl::PLACED,
                flight_tail: None,
                wings: FightWings::PLACED,
                ribs: FightRibs::PLACED,
            },
            boss: Boss::CeresRidley,
            music: RIDLEY_PLACED,
            shake: ShakeStop,
            stage: Stage::Calm,
        })
    }

    #[must_use]
    pub fn run(
        self,
        frame: RidleyFrame,
        (random, her, fight): (u16, Option<&Her>, Fight),
        (content, rules): (&RidleyContent, &Rules),
    ) -> RidleyRun {
        let mut run = match self.phase.run(frame.passage, content, rules) {
            PhaseStep::Waking(phase) => self
                .waking(phase, (random, her), rules)
                .ordinary_picture(frame.picture),
            PhaseStep::TakesOff => self
                .took_off(random, her, rules)
                .ordinary_picture(frame.picture),
            PhaseStep::Flies(phase) => {
                self.flying((phase, fight), (random, her, rules), frame.picture)
            }
            PhaseStep::PullsAway => self
                .pulls_away(random, her, rules)
                .ordinary_picture(frame.picture),
            PhaseStep::Coasts(runs) => self.coasting(
                &Steered::coasts(runs, self.speed, self.hover_runs),
                (random, her, rules),
                (frame.picture, &content.getaway),
            ),
            PhaseStep::Flyby(state) => self.flyby(state, frame.finished, &content.flyby),
            PhaseStep::HandedOver => RidleyRun::handoff(self),
        };
        run.ridley.clock.advance(Participation::Ran);
        run
    }

    fn coasting(
        self,
        steered: &Steered,
        (random, her, rules): (u16, Option<&Her>, &Rules),
        (picture, content): (FightPictureInputs, &GetawayContent),
    ) -> RidleyRun {
        let backdrop = if steered.phase == RidleyPhase::GETAWAY_START {
            Some(content.prepare())
        } else {
            None
        };
        RidleyRun {
            backdrop,
            ..self
                .moved(steered, (random, her), rules)
                .ordinary_picture(picture)
        }
    }

    fn flyby(
        self,
        state: GetawayState,
        finished: GameFrames,
        content: &flyby::FlybyContent,
    ) -> RidleyRun {
        let Some((state, effects)) = flyby::step(state, finished, content) else {
            return RidleyRun::handoff(self);
        };
        RidleyRun {
            getaway: Some(effects),
            ..RidleyRun::handoff(Self {
                phase: RidleyPhase::Getaway(state),
                ..self
            })
        }
    }

    fn waking(
        self,
        phase: PhaseRun,
        (random, her): (u16, Option<&Her>),
        rules: &Rules,
    ) -> RidleyRun {
        let tail_runs = phase.phase.tail_at_rest();
        let ridley = Self {
            phase: phase.phase,
            look: Some(phase.look),
            curl: if tail_runs {
                self.curl.curled(random)
            } else {
                self.curl
            },
            ..self
        };
        let run = RidleyRun::holding_the_baby(ridley, random);
        RidleyRun {
            eye_colours: phase.eye,
            body_colours: phase.body,
            music: phase.music,
            roar: phase.roar,
            hit: run.ridley.tail_hit(her, rules),
            ..run
        }
    }

    fn took_off(self, random: u16, her: Option<&Her>, rules: &Rules) -> RidleyRun {
        Self {
            look: Some(TakeOffFigure::START.look()),
            takeoff: Some(TakeOffFigure::START),
            flight_tail: Some(FlightTail::comes_loose(self.position)),
            wings: self.wings.starting_takeoff(),
            ..self
        }
        .moved(
            &Steered {
                phase: RidleyPhase::InFlight(FlightPhase::TakingOff),
                speed: STILL,
                hover_runs: self.hover_runs,
            },
            (random, her),
            rules,
        )
    }

    fn flying(
        self,
        (phase, fight): (FlightPhase, Fight),
        (random, her, rules): (u16, Option<&Her>, &Rules),
        picture: FightPictureInputs,
    ) -> RidleyRun {
        match self.flight_rule(phase, fight, random) {
            Ruled::PullAway => self
                .pulls_away(random, her, rules)
                .ordinary_picture(picture),
            Ruled::FakeHandoff => RidleyRun {
                hurt_refresh: picture.flash.refresh(),
                ..RidleyRun::handoff(Self {
                    phase: RidleyPhase::FakeRetreat,
                    ..self
                })
            },
            Ruled::FliesOn(steered) => {
                let run = self
                    .moved(&steered, (random, her), rules)
                    .ordinary_picture(picture);
                RidleyRun {
                    ridley: run.ridley.figure_stepped(),
                    ..run
                }
            }
        }
    }

    fn flight_rule(&self, phase: FlightPhase, fight: Fight, random: u16) -> Ruled {
        let (position, speed, hover_runs) = (self.position, self.speed, self.hover_runs);
        match phase {
            FlightPhase::TakingOff => Ruled::FliesOn(Steered::flying(phase, STILL, hover_runs)),
            FlightPhase::Rising => Ruled::FliesOn(rising(position.y, speed, hover_runs)),
            FlightPhase::Slowing => Ruled::FliesOn(slowed(position.y, speed, hover_runs)),
            FlightPhase::Hovering => {
                fight.hover_rule(|| hover(position, speed, hover_runs, random))
            }
        }
    }

    fn pulls_away(self, random: u16, her: Option<&Her>, rules: &Rules) -> RidleyRun {
        let steered = Steered::pulls_away(self.position, self.speed, self.hover_runs);
        self.moved(&steered, (random, her), rules)
    }

    fn moved(
        self,
        steered: &Steered,
        (random, her): (u16, Option<&Her>),
        rules: &Rules,
    ) -> RidleyRun {
        let moved = flown(self.position, self.fraction, steered);
        let curl = self.curl.curled(random);
        let mut tail = self.flight_tail();
        let swish = tail.run(
            (moved.position, curl),
            TailAim {
                phase: steered.phase,
                random,
            },
            her,
        );
        let tail_places = tail.places();
        let hit = tail_hit(
            steered.phase,
            her,
            tail_places[TAIL_SEGMENTS - 1],
            rules.tail_reach,
        );
        let ridley = Self {
            curl,
            flight_tail: Some(tail),
            phase: steered.phase,
            hover_runs: steered.hover_runs,
            position: moved.position,
            fraction: moved.fraction,
            speed: moved.speed,
            ..self
        };
        RidleyRun {
            bound: moved.bound,
            shake: moved.shake,
            hit,
            tail_places: Some(tail_places),
            swish,
            ..RidleyRun::holding_the_baby(ridley, random)
        }
    }

    fn flight_tail(&self) -> FlightTail {
        let Some(tail) = self.flight_tail else {
            return FlightTail::comes_loose(self.position);
        };
        tail
    }

    fn figure_stepped(self) -> Self {
        let Some(figure) = self.takeoff.map(TakeOffFigure::ran) else {
            return self;
        };
        let stepped = Self {
            takeoff: Some(figure),
            look: Some(figure.look()),
            ..self
        };
        match figure.starts() {
            Some(TakeOffStart::Hop(hop)) => Self {
                position: hopped(self.position, hop),
                ..stepped
            },
            Some(TakeOffStart::LiftOff) => Self {
                phase: RidleyPhase::InFlight(FlightPhase::Rising),
                speed: LIFT_OFF,
                ..stepped
            },
            None => stepped,
        }
    }

    #[must_use]
    pub fn tail(&self) -> Option<Pair<Px>> {
        if !self.phase.tail_at_rest() {
            return None;
        }
        Some(place_at_rest(self.position))
    }

    fn tail_hit(&self, her: Option<&Her>, rules: &Rules) -> Option<Hit> {
        tail_hit(self.phase, her, self.tail()?, rules.tail_reach)
    }

    #[must_use]
    pub const fn picture_order(&self) -> FightPictureOrder {
        self.picture_stage().order()
    }

    const fn picture_stage(&self) -> FightPictureStage {
        if matches!(
            self.phase,
            RidleyPhase::Getaway(GetawayState::FlyingPast(_) | GetawayState::WarningReady)
        ) {
            FightPictureStage::Getaway
        } else if self.phase.moving() {
            FightPictureStage::Fighting
        } else {
            FightPictureStage::BeforeOrdinaryAnimation
        }
    }

    #[must_use]
    pub fn drawing(&self) -> RidleyDrawing {
        if self.picture_stage() == FightPictureStage::Getaway {
            return RidleyDrawing {
                ridley: None,
                baby: None,
                tail: None,
            };
        }
        RidleyDrawing {
            ridley: self.look.map(|look| Drawn {
                look,
                position: self.position,
            }),
            baby: self
                .baby
                .routine
                .look()
                .zip(self.baby.position)
                .map(|(look, position)| Drawn { look, position }),
            tail: self.tail(),
        }
    }
}

fn rising(y: Px, speed: Pair<Speed>, hover_runs: HoverRuns) -> Steered {
    let speed = Pair {
        y: speed.y - RISE_PULL,
        ..speed
    };
    if short_of(y, SLOWS_ABOVE) {
        return slowed(y, speed, hover_runs);
    }
    Steered::flying(FlightPhase::Rising, speed, hover_runs)
}
