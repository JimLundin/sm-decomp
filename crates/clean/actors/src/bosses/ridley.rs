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
pub mod picture_program;
pub mod roar;
pub mod tail;
pub mod wait;
pub mod waking;

use super::Boss;
use core::num::Wrapping;

use crate::bosses::ridley::fight::RibLook;
use crate::bosses::ridley::getaway::progress::GetawayState;
use crate::bosses::ridley::outcome::RidleyOutcome;
use crate::clock::{ActorClock, Participation};
use crate::population::inputs::GameFrames;
use sound::{CueId, EffectOffer, MusicRequest};
use types::{Hit, Pair, Px};

use crate::bosses::ridley::baby::{Baby, BabyColours, BabyLook, BabyProgram, BabySignal};
use crate::bosses::ridley::fight::picture::{
    BabyPicture, FightParts, FightPictureInputs, FightPictureOrder, FightPictureStage,
    RoomLayerOrder, TailIntent,
};
use crate::bosses::ridley::fight::ribs::FightRibs;
use crate::bosses::ridley::fight::wings::FightWings;
use crate::bosses::ridley::flight::{
    Bound, Fight, HoverRuns, Ruled, STILL, Speed, Steered, flown, hover, short_of, slowed,
};
use crate::bosses::ridley::flyby::GetawayEffects;
use crate::bosses::ridley::getaway::GetawayBackdrop;
use crate::bosses::ridley::phase::{
    FlightPhase, PhaseRun, PhaseStep, RidleyPassage, RidleyPhase, RoarTurn,
};
use crate::bosses::ridley::picture_program::{
    PictureProgramKind, PictureProgress, PictureSignal, RidleyPicture, RidleyPictureShow,
    RoarPresence,
};
use crate::bosses::ridley::roar::RidleyLook;
use crate::bosses::ridley::tail::aim::TailAim;
use crate::bosses::ridley::tail::flight::{FlightTail, TAIL_SEGMENTS};
use crate::bosses::ridley::tail::{TailCurl, place_at_rest, tail_hit};
use crate::bosses::ridley::waking::{BodyColours, EyeColours, RidleyContent, RoarWait};
use crate::door::DoorProgram;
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
    pub picture: Option<RidleyPicture>,
    pub hover_runs: HoverRuns,
    pub baby: Baby,
    pub curl: TailCurl,
    pub flight_tail: Option<FlightTail>,
    pub wings: FightWings,
    pub ribs: FightRibs,
}

const RIDLEY_PLACED: MusicRequest = MusicRequest::stop();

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
    pub sounds: Vec<EffectOffer>,
    pub baby_cry: Option<EffectOffer>,
    pub colours: Option<BabyColours>,
    pub eye_colours: Option<EyeColours>,
    pub body_colours: Option<BodyColours>,
    pub music: Option<MusicRequest>,
    pub hit: Option<Hit>,
    pub tail_places: Option<[Pair<Px>; TAIL_SEGMENTS]>,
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
            sounds: Vec::new(),
            baby_cry: None,
            colours: None,
            eye_colours: None,
            body_colours: None,
            music: None,
            hit: None,
            tail_places: None,
            bound: None,
            shake: None,
            backdrop: None,
            getaway: None,
            parts: None,
            rib_reveal: None,
            hurt_refresh: None,
        }
    }

    #[must_use]
    pub const fn baby_picture_sound(&self) -> Option<(RoomLayerOrder, EffectOffer)> {
        let order = self.ridley.picture_order();
        match (order.baby, self.baby_cry) {
            (BabyPicture::WithRidley, Some(cry)) => Some((order.opportunity, cry)),
            _ => None,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum RidleyVisibility {
    Shown,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum RidleySolidity {
    Passable,
    Solid,
}

impl CeresRidley {
    pub const VISIBILITY: RidleyVisibility = RidleyVisibility::Shown;
    pub const SOLIDITY: RidleySolidity = RidleySolidity::Passable;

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
                picture: None,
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
    pub fn restore(self, content: &RidleyContent) -> Option<Self> {
        self.baby.restore(&content.baby_program)?;
        let picture = match (self.phase, self.picture) {
            (RidleyPhase::Roaring { .. } | RidleyPhase::InFlight(FlightPhase::TakingOff), None) => {
                return None;
            }
            (_, None) => return Some(self),
            (_, Some(picture)) => picture,
        };
        let program = content.picture_program(picture.program);
        let phase_matches = match self.phase {
            RidleyPhase::Roaring { .. } => picture.program == PictureProgramKind::Roar,
            RidleyPhase::InFlight(FlightPhase::TakingOff) => {
                picture.program == PictureProgramKind::Takeoff
                    && program.before_lift(picture.progress)
            }
            RidleyPhase::InFlight(_)
            | RidleyPhase::Attacking(_)
            | RidleyPhase::Retreating
            | RidleyPhase::CoastingAbove(_)
            | RidleyPhase::FakeRetreat
            | RidleyPhase::Getaway(_) => {
                picture.program == PictureProgramKind::Takeoff
                    && !program.before_lift(picture.progress)
            }
            RidleyPhase::Awake
            | RidleyPhase::BodyFading { .. }
            | RidleyPhase::EyeFading { .. }
            | RidleyPhase::Holding
            | RidleyPhase::ReadyToRoar { .. }
            | RidleyPhase::Waiting { .. } => false,
        };
        if phase_matches && self.look.is_none() {
            program.showing(picture.progress).map(|_| self)
        } else {
            None
        }
    }

    #[must_use]
    pub fn look(&self, content: &RidleyContent) -> Option<RidleyLook> {
        match self.picture {
            Some(_) => self.shown_picture(content).map(|show| show.look),
            None => self.look,
        }
    }

    #[must_use]
    pub fn roaring(&self, content: &RidleyContent) -> bool {
        matches!(self.phase, RidleyPhase::Roaring { .. })
            && matches!(
                self.shown_picture(content),
                Some(RidleyPictureShow {
                    roaring: RoarPresence::Voiced,
                    ..
                })
            )
    }

    fn shown_picture(&self, content: &RidleyContent) -> Option<RidleyPictureShow> {
        let picture = self.picture?;
        content
            .picture_program(picture.program)
            .showing(picture.progress)
    }

    fn picture_progress(&self, program: PictureProgramKind) -> Option<PictureProgress> {
        self.picture
            .filter(|picture| picture.program == program)
            .map(|picture| picture.progress)
    }

    #[must_use]
    pub fn run(
        self,
        frame: RidleyFrame,
        (random, her, fight): (u16, Option<&Her>, Fight),
        (content, rules, door_program): (&RidleyContent, &Rules, &DoorProgram),
    ) -> RidleyRun {
        let mut run = match self.phase.run(frame.passage, content, rules) {
            PhaseStep::Waking(phase) => Self {
                look: Some(RidleyLook::Rest),
                ..self
            }
            .waking(phase, (random, her), (rules, &content.baby_program))
            .ordinary_picture(frame.picture),
            PhaseStep::Roars(turn) => self
                .roar_turn(turn, (random, her), (content, rules))
                .ordinary_picture(frame.picture),
            PhaseStep::TakesOff => self
                .took_off(random, her, (content, rules))
                .ordinary_picture(frame.picture),
            PhaseStep::Flies(phase) => self.flying(
                (phase, fight),
                (random, her, rules),
                (frame.picture, content),
            ),
            PhaseStep::PullsAway => self
                .pulls_away(random, her, (rules, &content.baby_program))
                .ordinary_picture(frame.picture),
            PhaseStep::Coasts(runs) => self.coasting(
                &Steered::coasts(runs, self.speed, self.hover_runs),
                (random, her, rules),
                (frame.picture, content, door_program),
            ),
            PhaseStep::Flyby(state) => self.flyby(state, frame.finished, &content.flyby),
            PhaseStep::HandedOver => RidleyRun::handoff(self),
        };
        run.ridley.clock.advance(Participation::Ran);
        run
    }

    #[must_use]
    pub fn hold_baby(self, random: u16, program: &BabyProgram) -> RidleyRun {
        self.hold_baby_after(random, program, Vec::new())
    }

    fn hold_baby_after(
        self,
        random: u16,
        program: &BabyProgram,
        sounds: Vec<EffectOffer>,
    ) -> RidleyRun {
        let mut run = RidleyRun {
            sounds,
            ..RidleyRun::handoff(self)
        };
        for signal in run.ridley.baby.run(self.position, random, program) {
            match signal {
                BabySignal::Cry => run.baby_cry = Some(EffectOffer::usual(CueId::CeresBabyCry)),
                BabySignal::Colours(colours) => run.colours = Some(colours),
            }
        }
        run
    }

    fn coasting(
        self,
        steered: &Steered,
        (random, her, rules): (u16, Option<&Her>, &Rules),
        (picture, content, door_program): (FightPictureInputs, &RidleyContent, &DoorProgram),
    ) -> RidleyRun {
        let backdrop = if steered.phase == RidleyPhase::GETAWAY_START {
            Some(content.getaway.prepare(door_program))
        } else {
            None
        };
        RidleyRun {
            backdrop,
            ..self
                .moved(steered, (random, her), (rules, &content.baby_program))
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
        (rules, baby_program): (&Rules, &BabyProgram),
    ) -> RidleyRun {
        let tail_runs = phase.phase.tail_at_rest();
        let ridley = Self {
            phase: phase.phase,
            curl: if tail_runs {
                self.curl.curled(random)
            } else {
                self.curl
            },
            ..self
        };
        let run = ridley.hold_baby(random, baby_program);
        RidleyRun {
            eye_colours: phase.eye,
            body_colours: phase.body,
            music: phase.music,
            hit: run.ridley.tail_hit(her, rules),
            ..run
        }
    }

    fn roar_turn(
        self,
        turn: RoarTurn,
        (random, her): (u16, Option<&Her>),
        (content, rules): (&RidleyContent, &Rules),
    ) -> RidleyRun {
        let program = PictureProgramKind::Roar;
        let mut sounds = Vec::new();
        let mut record_cue = |signal| {
            sounds.extend(match signal {
                PictureSignal::Roar => Some(EffectOffer::usual(CueId::RidleyRoar)),
                PictureSignal::Hop(_) | PictureSignal::Lift(_) => None,
            });
        };
        let (wait, progress) = match turn {
            RoarTurn::Starts => (RoarWait::FULL, content.picture_program(program).start()),
            RoarTurn::Advances(wait) => (
                wait,
                self.picture_progress(program).and_then(|progress| {
                    content
                        .picture_program(program)
                        .advance(progress, &mut record_cue)
                }),
            ),
        };
        let ridley = Self {
            look: None,
            picture: progress.map(|progress| RidleyPicture { program, progress }),
            ..self
        };
        let mut run = ridley.waking(
            PhaseRun::at_rest(RidleyPhase::Roaring { wait }),
            (random, her),
            (rules, &content.baby_program),
        );
        sounds.append(&mut run.sounds);
        RidleyRun { sounds, ..run }
    }

    fn took_off(
        self,
        random: u16,
        her: Option<&Her>,
        (content, rules): (&RidleyContent, &Rules),
    ) -> RidleyRun {
        Self {
            look: None,
            picture: content
                .picture_program(PictureProgramKind::Takeoff)
                .start()
                .map(|progress| RidleyPicture {
                    program: PictureProgramKind::Takeoff,
                    progress,
                }),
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
            (rules, &content.baby_program),
        )
    }

    fn flying(
        self,
        (phase, fight): (FlightPhase, Fight),
        (random, her, rules): (u16, Option<&Her>, &Rules),
        (picture, content): (FightPictureInputs, &RidleyContent),
    ) -> RidleyRun {
        match self.flight_rule(phase, fight, random) {
            Ruled::PullAway => self
                .pulls_away(random, her, (rules, &content.baby_program))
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
                    .moved(&steered, (random, her), (rules, &content.baby_program))
                    .ordinary_picture(picture);
                RidleyRun {
                    ridley: run.ridley.advance_takeoff(content),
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

    fn pulls_away(
        self,
        random: u16,
        her: Option<&Her>,
        rules: (&Rules, &BabyProgram),
    ) -> RidleyRun {
        let steered = Steered::pulls_away(self.position, self.speed, self.hover_runs);
        self.moved(&steered, (random, her), rules)
    }

    fn moved(
        self,
        steered: &Steered,
        (random, her): (u16, Option<&Her>),
        (rules, baby_program): (&Rules, &BabyProgram),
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
            ..ridley.hold_baby_after(random, baby_program, swish.into_iter().collect())
        }
    }

    fn flight_tail(&self) -> FlightTail {
        let Some(tail) = self.flight_tail else {
            return FlightTail::comes_loose(self.position);
        };
        tail
    }

    fn advance_takeoff(mut self, content: &RidleyContent) -> Self {
        let program = PictureProgramKind::Takeoff;
        let Some(progress) = self.picture_progress(program) else {
            return self;
        };
        let next = content
            .picture_program(program)
            .advance(progress, |signal| match signal {
                PictureSignal::Hop(hop) => {
                    self.position = Pair {
                        x: Wrapping(self.position.x.0.wrapping_add_signed(hop.x)),
                        y: Wrapping(self.position.y.0.wrapping_add_signed(hop.y)),
                    };
                }
                PictureSignal::Lift(speed) => {
                    self.phase = RidleyPhase::InFlight(FlightPhase::Rising);
                    self.speed = Pair {
                        y: Wrapping(speed),
                        ..STILL
                    };
                }
                PictureSignal::Roar => {}
            });
        self.picture = next.map(|progress| RidleyPicture { program, progress });
        self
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
    pub fn drawing(&self, content: &RidleyContent) -> RidleyDrawing {
        if self.picture_stage() == FightPictureStage::Getaway {
            return RidleyDrawing {
                ridley: None,
                baby: None,
                tail: None,
            };
        }
        RidleyDrawing {
            ridley: self.look(content).map(|look| Drawn {
                look,
                position: self.position,
            }),
            baby: self
                .baby
                .showing(&content.baby_program)
                .map(|show| show.look)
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
