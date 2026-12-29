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
    Bound, Fight, HoverInputs, HoverRuns, Ruled, STILL, Speed, Steered, flown, is_before_edge,
    slowed,
};
use crate::bosses::ridley::flyby::GetawayEffects;
use crate::bosses::ridley::getaway::GetawayBackdrop;
use crate::bosses::ridley::phase::{
    FlightPhase, PhaseRun, PhaseStep, RidleyPassage, RidleyPhase, RoarTurn,
};
use crate::bosses::ridley::picture_program::{
    PictureAdvance, PictureProgramKind, PictureProgress, PictureSignal, RidleyPicture,
    RidleyPictureShow, RoarPresence,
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
pub struct RidleyFrame<'a> {
    pub random: u16,
    pub her: Option<&'a Her>,
    pub fight: Fight,
    pub passage: RidleyPassage,
    pub finished: GameFrames,
    pub picture: FightPictureInputs,
}

#[derive(Clone, Copy)]
pub struct RidleySetup<'a> {
    pub content: &'a RidleyContent,
    pub rules: &'a Rules,
    pub door_program: &'a DoorProgram,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureCry {
    pub order: RoomLayerOrder,
    pub cry: EffectOffer,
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

#[derive(Default)]
struct HeldBabyEffects {
    cry: Option<EffectOffer>,
    colours: Option<BabyColours>,
}

struct TakeoffMotion {
    position: Pair<Px>,
    phase: RidleyPhase,
    speed: Pair<Speed>,
}

impl TakeoffMotion {
    const fn respond(self, signal: PictureSignal) -> Self {
        match signal {
            PictureSignal::Hop(hop) => Self {
                position: self.position.shifted(hop),
                ..self
            },
            PictureSignal::Lift(speed) => Self {
                phase: RidleyPhase::InFlight(FlightPhase::Rising),
                speed: Pair {
                    y: Wrapping(speed),
                    ..STILL
                },
                ..self
            },
            PictureSignal::Roar => self,
        }
    }
}

struct OrdinaryPicturePose {
    ridley: CeresRidley,
    reveal: Option<RibLook>,
    parts: FightParts,
}

impl CeresRidley {
    fn picture_pose(mut self, picture: FightPictureInputs) -> OrdinaryPicturePose {
        let wings = self.wings.ran(self.speed);
        let reveal = self.ribs.run();
        let ridley = Self { wings, ..self };
        let tail = ridley
            .tail()
            .map(TailIntent::resting)
            .or_else(|| ridley.flight_tail.as_ref().map(TailIntent::in_flight));
        OrdinaryPicturePose {
            ridley,
            reveal,
            parts: FightParts::at_anchor(wings, ridley.position, tail, picture),
        }
    }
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
    pub const fn baby_picture_sound(&self) -> Option<PictureCry> {
        let order = self.ridley.picture_order();
        match (order.baby, self.baby_cry) {
            (BabyPicture::WithRidley, Some(cry)) => Some(PictureCry {
                order: order.opportunity,
                cry,
            }),
            _ => None,
        }
    }

    fn ordinary_picture(self, picture: FightPictureInputs) -> Self {
        let hurt_refresh = picture.flash.refresh();
        if self.ridley.phase.is_moving() {
            let next = self.ridley.picture_pose(picture);
            Self {
                ridley: next.ridley,
                rib_reveal: next.reveal,
                parts: Some(next.parts),
                hurt_refresh,
                ..self
            }
        } else {
            Self {
                hurt_refresh,
                ..self
            }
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
            None
        } else {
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
    }

    #[must_use]
    pub fn restore(self, content: &RidleyContent) -> Option<Self> {
        let _ = self.baby.restore(&content.baby_program)?;
        let expected = match self.phase {
            RidleyPhase::Roaring { .. } => Some(PictureProgramKind::Roar),
            RidleyPhase::InFlight(_)
            | RidleyPhase::Attacking(_)
            | RidleyPhase::Retreating
            | RidleyPhase::CoastingAbove(_)
            | RidleyPhase::FakeRetreat
            | RidleyPhase::Getaway(_) => Some(PictureProgramKind::Takeoff),
            RidleyPhase::Awake
            | RidleyPhase::BodyFading { .. }
            | RidleyPhase::EyeFading { .. }
            | RidleyPhase::Holding
            | RidleyPhase::ReadyToRoar { .. }
            | RidleyPhase::Waiting { .. } => None,
        };
        match (self.picture, expected) {
            (None, None) => Some(self),
            (None, Some(_)) => None,
            (Some(picture), _) => self.restore_picture(picture, expected, content),
        }
    }

    fn restore_picture(
        self,
        picture: RidleyPicture,
        expected: Option<PictureProgramKind>,
        content: &RidleyContent,
    ) -> Option<Self> {
        let program = content.picture_program(picture.program);
        if Some(picture.program) != expected
            || self.look.is_some()
            || (picture.program == PictureProgramKind::Takeoff
                && program.is_before_lift(picture.progress)
                    != (self.phase == RidleyPhase::InFlight(FlightPhase::TakingOff)))
        {
            None
        } else {
            program.showing(picture.progress).map(|_| self)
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
    pub fn is_roaring(&self, content: &RidleyContent) -> bool {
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
    pub fn run(self, frame: RidleyFrame<'_>, setup: RidleySetup<'_>) -> RidleyRun {
        let mut run = match self.phase.run(frame.passage, setup.content, setup.rules) {
            PhaseStep::Waking(phase) => Self {
                look: Some(RidleyLook::Rest),
                ..self
            }
            .waking(phase, frame, setup)
            .ordinary_picture(frame.picture),
            PhaseStep::Roars(turn) => self
                .roar_turn(turn, frame, setup)
                .ordinary_picture(frame.picture),
            PhaseStep::TakesOff => self.took_off(frame, setup).ordinary_picture(frame.picture),
            PhaseStep::Flies(phase) => self.flying(phase, frame, setup),
            PhaseStep::PullsAway => self
                .pulls_away(frame, setup)
                .ordinary_picture(frame.picture),
            PhaseStep::Coasts(runs) => self.coasting(
                &Steered::coasts(runs, self.speed, self.hover_runs),
                frame,
                setup,
            ),
            PhaseStep::Flyby(state) => self.flyby(state, frame.finished, &setup.content.flyby),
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
        let mut ridley = self;
        let signals = ridley.baby.run(self.position, random, program);
        let effects = signals
            .into_iter()
            .fold(HeldBabyEffects::default(), |effects, signal| match signal {
                BabySignal::Cry => HeldBabyEffects {
                    cry: Some(EffectOffer::usual(CueId::CeresBabyCry)),
                    ..effects
                },
                BabySignal::Colours(colours) => HeldBabyEffects {
                    colours: Some(colours),
                    ..effects
                },
            });
        RidleyRun {
            sounds,
            baby_cry: effects.cry,
            colours: effects.colours,
            ..RidleyRun::handoff(ridley)
        }
    }

    fn coasting(
        self,
        steered: &Steered,
        frame: RidleyFrame<'_>,
        setup: RidleySetup<'_>,
    ) -> RidleyRun {
        let backdrop = if steered.phase == RidleyPhase::GETAWAY_START {
            Some(setup.content.getaway.prepare(setup.door_program))
        } else {
            None
        };
        RidleyRun {
            backdrop,
            ..self
                .moved(steered, frame, setup)
                .ordinary_picture(frame.picture)
        }
    }

    fn flyby(
        self,
        state: GetawayState,
        finished: GameFrames,
        content: &flyby::FlybyContent,
    ) -> RidleyRun {
        let Some(flyby::FlybyStep { next, effects }) = flyby::step(state, finished, content) else {
            return RidleyRun::handoff(self);
        };
        RidleyRun {
            getaway: Some(effects),
            ..RidleyRun::handoff(Self {
                phase: RidleyPhase::Getaway(next),
                ..self
            })
        }
    }

    fn waking(self, phase: PhaseRun, frame: RidleyFrame<'_>, setup: RidleySetup<'_>) -> RidleyRun {
        let tail_runs = phase.phase.is_tail_resting();
        let ridley = Self {
            phase: phase.phase,
            curl: if tail_runs {
                self.curl.curled(frame.random)
            } else {
                self.curl
            },
            ..self
        };
        let run = ridley.hold_baby(frame.random, &setup.content.baby_program);
        RidleyRun {
            eye_colours: phase.eye,
            body_colours: phase.body,
            music: phase.music,
            hit: run.ridley.tail_hit(frame.her, setup.rules),
            ..run
        }
    }

    fn started_roar(content: &RidleyContent) -> PictureAdvance<Vec<EffectOffer>> {
        PictureAdvance {
            progress: content.picture_program(PictureProgramKind::Roar).start(),
            effects: Vec::new(),
        }
    }

    fn advanced_roar(&self, content: &RidleyContent) -> PictureAdvance<Vec<EffectOffer>> {
        let program = PictureProgramKind::Roar;
        match self.picture_progress(program) {
            Some(progress) => {
                content
                    .picture_program(program)
                    .advance(progress, Vec::new(), record_roar)
            }
            None => PictureAdvance {
                progress: None,
                effects: Vec::new(),
            },
        }
    }

    fn roar_turn(
        self,
        turn: RoarTurn,
        frame: RidleyFrame<'_>,
        setup: RidleySetup<'_>,
    ) -> RidleyRun {
        let program = PictureProgramKind::Roar;
        let wait = match turn {
            RoarTurn::Starts => RoarWait::FULL,
            RoarTurn::Advances(wait) => wait,
        };
        let advance = match turn {
            RoarTurn::Starts => Self::started_roar(setup.content),
            RoarTurn::Advances(_) => self.advanced_roar(setup.content),
        };
        let PictureAdvance {
            progress,
            effects: mut sounds,
        } = advance;
        let ridley = Self {
            look: None,
            picture: progress.map(|position| RidleyPicture {
                program,
                progress: position,
            }),
            ..self
        };
        let mut run = ridley.waking(
            PhaseRun::at_rest(RidleyPhase::Roaring { wait }),
            frame,
            setup,
        );
        sounds.append(&mut run.sounds);
        RidleyRun { sounds, ..run }
    }

    fn took_off(self, frame: RidleyFrame<'_>, setup: RidleySetup<'_>) -> RidleyRun {
        Self {
            look: None,
            picture: setup
                .content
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
            frame,
            setup,
        )
    }

    fn flying(
        self,
        phase: FlightPhase,
        frame: RidleyFrame<'_>,
        setup: RidleySetup<'_>,
    ) -> RidleyRun {
        match self.flight_rule(phase, frame.fight, frame.random) {
            Ruled::PullAway => self
                .pulls_away(frame, setup)
                .ordinary_picture(frame.picture),
            Ruled::FakeHandoff => RidleyRun {
                hurt_refresh: frame.picture.flash.refresh(),
                ..RidleyRun::handoff(Self {
                    phase: RidleyPhase::FakeRetreat,
                    ..self
                })
            },
            Ruled::FliesOn(steered) => {
                let run = self
                    .moved(&steered, frame, setup)
                    .ordinary_picture(frame.picture);
                RidleyRun {
                    ridley: run.ridley.advance_takeoff(setup.content),
                    ..run
                }
            }
        }
    }

    fn flight_rule(&self, phase: FlightPhase, fight: Fight, random: u16) -> Ruled {
        let &Self {
            position,
            speed,
            hover_runs,
            ..
        } = self;
        match phase {
            FlightPhase::TakingOff => Ruled::FliesOn(Steered::flying(phase, STILL, hover_runs)),
            FlightPhase::Rising => Ruled::FliesOn(rising(position.y, speed, hover_runs)),
            FlightPhase::Slowing => Ruled::FliesOn(slowed(position.y, speed, hover_runs)),
            FlightPhase::Hovering => fight.hover_rule(&HoverInputs {
                position,
                speed,
                hover_runs,
                random,
            }),
        }
    }

    fn pulls_away(self, frame: RidleyFrame<'_>, setup: RidleySetup<'_>) -> RidleyRun {
        let steered = Steered::pulls_away(self.position, self.speed, self.hover_runs);
        self.moved(&steered, frame, setup)
    }

    fn moved(self, steered: &Steered, frame: RidleyFrame<'_>, setup: RidleySetup<'_>) -> RidleyRun {
        let RidleyFrame { random, her, .. } = frame;
        let moved = flown(self.position, self.fraction, steered);
        let curl = self.curl.curled(random);
        let mut tail = self.flight_tail();
        let swish = tail.run(
            curl,
            TailAim {
                origin: moved.position,
                phase: steered.phase,
                random,
            },
            her,
        );
        let tail_places = tail.places();
        let [.., tip] = tail_places;
        let hit = tail_hit(steered.phase, her, tip, setup.rules.tail_reach);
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
            ..ridley.hold_baby_after(
                random,
                &setup.content.baby_program,
                swish.into_iter().collect(),
            )
        }
    }

    fn flight_tail(&self) -> FlightTail {
        let Some(tail) = self.flight_tail else {
            return FlightTail::comes_loose(self.position);
        };
        tail
    }

    fn advance_takeoff(self, content: &RidleyContent) -> Self {
        let program = PictureProgramKind::Takeoff;
        let Some(progress) = self.picture_progress(program) else {
            return self;
        };
        let PictureAdvance {
            progress: next,
            effects,
        } = content.picture_program(program).advance(
            progress,
            TakeoffMotion {
                position: self.position,
                phase: self.phase,
                speed: self.speed,
            },
            TakeoffMotion::respond,
        );
        Self {
            position: effects.position,
            phase: effects.phase,
            speed: effects.speed,
            picture: next.map(|position| RidleyPicture {
                program,
                progress: position,
            }),
            ..self
        }
    }

    #[must_use]
    pub fn tail(&self) -> Option<Pair<Px>> {
        if self.phase.is_tail_resting() {
            Some(place_at_rest(self.position))
        } else {
            None
        }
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
        } else if self.phase.is_moving() {
            FightPictureStage::Fighting
        } else {
            FightPictureStage::BeforeOrdinaryAnimation
        }
    }

    #[must_use]
    pub fn drawing(&self, content: &RidleyContent) -> RidleyDrawing {
        if self.picture_stage() == FightPictureStage::Getaway {
            RidleyDrawing {
                ridley: None,
                baby: None,
                tail: None,
            }
        } else {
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
}

fn record_roar(mut sounds: Vec<EffectOffer>, signal: PictureSignal) -> Vec<EffectOffer> {
    sounds.extend(match signal {
        PictureSignal::Roar => Some(EffectOffer::usual(CueId::RidleyRoar)),
        PictureSignal::Hop(_) | PictureSignal::Lift(_) => None,
    });
    sounds
}

fn rising(y: Px, speed: Pair<Speed>, hover_runs: HoverRuns) -> Steered {
    let flight_speed = Pair {
        y: speed.y - RISE_PULL,
        ..speed
    };
    if is_before_edge(y, SLOWS_ABOVE) {
        slowed(y, flight_speed, hover_runs)
    } else {
        Steered::flying(FlightPhase::Rising, flight_speed, hover_runs)
    }
}
