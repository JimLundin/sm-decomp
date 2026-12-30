use core::num::Wrapping;

use render::Palettes;
use sound::{CueId, EffectOffer, MusicWaiting};
use types::{Fixed, Heading, Pair, Position, Px, Set, px, set_of};

use crate::doors::ItemVisibility;
use crate::doors::colours::{ColourGroup, FadeTime, fade, head_for_dark, light_visor};
use crate::doors::contents::{ContentsOpportunity, ContentsProgress};
use crate::doors::io::{
    Activity, Exports, Finishing, Inputs, PassageMiniMap, PassagePublication,
    PassageSoundPermission, PassageSounds, PassageTimer, PassageWork, Report, SamusSound, Scene,
    SlideScreen,
};
use crate::doors::passage::{
    Arrival, ArrivalMusic, ArrivalPlacement, Door, Doors, LAST_ARRIVING, LAST_BEFORE_SLIDE,
    LAST_LANDING, Passage, Phase, SilenceRequest, WorkFrames,
};
use crate::doors::rules::{Axis, Rules};
use crate::doors::view;
use crate::placement;

impl Doors {
    #[must_use]
    pub fn step(self, scene: Scene, inputs: &Inputs, rules: &Rules) -> Exports {
        match self {
            Self::Play => Exports::of_step(Self::from_play(inputs), scene, Report::play(), None),
            Self::Passing(passage) => passage.step(scene, inputs, rules),
        }
    }

    fn from_play(inputs: &Inputs) -> Self {
        let Some(door) = inputs.play.door_gone_through() else {
            return Self::Play;
        };
        Self::Passing(Passage::through(door))
    }
}

impl Scene {
    fn place_samus(&mut self, position: Position) {
        self.samus = position;
        self.seen = view::pixels(self.samus);
    }

    const fn move_samus(&mut self, samus: Position) {
        self.samus = samus;
    }

    const fn move_camera(&mut self, camera: Position) {
        self.camera = camera;
    }
}

struct PassageChange<'a> {
    scene: &'a mut Scene,
    report: &'a mut Report,
}

struct SlideMotion {
    view_step: Pair<Fixed>,
    carried_by: Pair<Fixed>,
}

impl Arrival {
    fn slide_motion(self, axis: Axis, frames: u16, rules: &Rules) -> Option<SlideMotion> {
        if frames > 0 || has_immediate_motion(axis) {
            let speed = match self.speed {
                Some(speed) => speed,
                None => rules.carry_speed[axis],
            };
            Some(SlideMotion {
                view_step: view::toward(self.way, px(rules.slide_step)),
                carried_by: view::toward(self.way, speed),
            })
        } else {
            None
        }
    }
}

impl Scene {
    fn slide_along(&mut self, motion: &SlideMotion, report: &mut Report) {
        self.camera = view::plus(self.camera, motion.view_step);
        report.slid(motion.view_step, self.camera);
        self.place_samus(view::plus(self.samus, motion.carried_by));
    }
}

struct SetOff {
    back: Px,
    lowered: Px,
}

const fn set_off(way: Heading) -> SetOff {
    match way {
        Heading::Down => SetOff {
            back: Wrapping(224),
            lowered: Wrapping(0),
        },
        Heading::Left | Heading::Right => SetOff {
            back: Wrapping(256),
            lowered: Wrapping(0),
        },
        Heading::Up => SetOff {
            back: Wrapping(255),
            lowered: Wrapping(32),
        },
    }
}

struct SlideDeparture {
    arrival: Arrival,
    view: Position,
}

fn setting_off(arrival: Arrival, camera: Position) -> SlideDeparture {
    let SetOff { back, lowered } = set_off(arrival.way);
    let view = view::plus(
        placement::at_pixels(arrival.view, camera),
        view::toward(arrival.way, -px(back)),
    );
    let destination = Pair {
        x: arrival.view.x,
        y: arrival.view.y + lowered,
    };
    SlideDeparture {
        arrival: Arrival {
            view: destination,
            ..arrival
        },
        view,
    }
}

impl Passage {
    fn step(self, scene: Scene, inputs: &Inputs, rules: &Rules) -> Exports {
        let arriving = self.arrival;
        let mut exports = self.cut(scene, inputs, rules);
        if matches!(arriving, Some(arrival) if arrival.is_shaft_descent(inputs.escape)) {
            exports.report.down_the_shaft();
        }
        exports
    }

    fn cut(mut self, mut scene: Scene, inputs: &Inputs, rules: &Rules) -> Exports {
        let mut report = Report::of_passage(self.finishing(inputs.publishes), self.phase.picture());

        self.while_arriving(&mut scene, &mut report, rules);
        if self.phase == Phase::CONTENTS_WORK {
            self.contents_work(&mut report, inputs);
        }

        let turn_ready = if self.phase.should_await_slide() {
            self.has_slide_ended(rules)
        } else {
            inputs.turn_ready == PassageWork::Ready
        };
        let asked_load = if turn_ready && self.should_request_room() {
            Some(self.door.doorway)
        } else {
            None
        };
        let doors = if turn_ready {
            match self.take_turn(
                PassageChange {
                    scene: &mut scene,
                    report: &mut report,
                },
                inputs,
                rules,
            ) {
                Some(phase) => Doors::Passing(Self { phase, ..self }),
                None => Doors::Play,
            }
        } else {
            Doors::Passing(self)
        };
        Exports::of_step(doors, scene, report, asked_load)
    }

    fn while_arriving(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) {
        match self.phase {
            Phase::Arriving {
                placed: ArrivalPlacement::Pending,
                n,
            } => {
                let samus = match self.arrival.and_then(|arrival| arrival.spawn) {
                    Some(spawn) => spawn,
                    None => placement::on_screen(scene.samus, scene.camera),
                };
                scene.place_samus(samus);
                self.phase = Phase::Arriving {
                    placed: ArrivalPlacement::Placed,
                    n,
                };
            }
            Phase::Arriving {
                placed: ArrivalPlacement::Placed,
                ..
            } => self.keep_sliding(scene, report, rules),
            Phase::BeforeTheSlide(_)
            | Phase::Brightening(_)
            | Phase::Darkening(_)
            | Phase::Landing(_)
            | Phase::Music { .. }
            | Phase::Quieting { .. }
            | Phase::Squaring => {}
        }
    }

    fn keep_sliding(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) {
        if !self.has_slide_ended(rules) {
            self.slide(scene, report, rules);
        }
    }

    fn should_request_room(&self) -> bool {
        self.phase == Phase::BUILDING
    }

    fn contents_work(&mut self, report: &mut Report, inputs: &Inputs) {
        let observed = if inputs.turn_ready == PassageWork::Ready {
            ContentsProgress::Population
        } else {
            inputs.contents
        };
        let transition = self.contents.advance(observed);
        self.contents = transition.progress;
        report.offer(&transition);
        for &opportunity in &transition.opportunities {
            self.offer_contents(opportunity, report, inputs);
        }
    }

    fn offer_contents(
        &mut self,
        opportunity: ContentsOpportunity,
        report: &mut Report,
        inputs: &Inputs,
    ) {
        let requests = match opportunity {
            ContentsOpportunity::RoomSet => inputs.room_music.set_requests(inputs.music_reply),
            ContentsOpportunity::Population => {
                report.draw_population(
                    &mut self.pending_music,
                    std::mem::take(&mut self.pending_draws),
                );
                None
            }
        };
        if let Some(set_requests) = requests {
            report.music.extend(set_requests);
        }
    }

    fn take_turn(
        &mut self,
        PassageChange { scene, report }: PassageChange<'_>,
        inputs: &Inputs,
        rules: &Rules,
    ) -> Option<Phase> {
        let steps = rules.fade_steps;
        report.run(self.phase.what_runs(self.door, inputs.timer_running, steps));
        match self.phase {
            Phase::Quieting {
                asked: SilenceRequest::Unsent,
            } => Some(leave(&mut scene.palettes, report, self.door, inputs)),
            Phase::Quieting {
                asked: SilenceRequest::Asked,
            } => Some(if inputs.sounds_sent == PassageSounds::Sent {
                Phase::Darkening(FadeTime::START)
            } else {
                self.phase
            }),
            Phase::Darkening(t) => {
                fade(&mut scene.palettes, t, steps);
                Some(darkened_phase(t, steps))
            }
            Phase::Squaring => Some(self.square(scene, inputs.doorway, report)),
            Phase::BeforeTheSlide(n) => {
                Some(self.before_the_slide(n, PassageChange { scene, report }, rules))
            }
            Phase::Arriving { placed, n } => Some(arrive(placed, n, &mut scene.palettes, inputs)),
            Phase::Landing(n) => Some(self.land(n, scene)),
            Phase::Music { started } => Some(music(started, scene, inputs, report)),
            Phase::Brightening(t) => brighten(t, &mut scene.palettes, report, steps),
        }
    }

    fn square(
        &mut self,
        scene: &mut Scene,
        doorway: Option<Arrival>,
        report: &mut Report,
    ) -> Phase {
        if self.arrival.is_none() && doorway.is_some() {
            self.arrival = doorway;
            report.end_lines();
            Phase::Squaring
        } else {
            self.creep(scene)
        }
    }

    fn creep(&self, scene: &mut Scene) -> Phase {
        let Some(arrival) = self.arrival else {
            return Phase::Squaring;
        };
        let Some(crept) = view::squared(scene.camera, arrival.way) else {
            return Phase::BeforeTheSlide(WorkFrames::LOWEST);
        };
        scene.move_camera(crept);
        Phase::Squaring
    }

    fn before_the_slide(
        &mut self,
        n: WorkFrames<LAST_BEFORE_SLIDE>,
        PassageChange { scene, report }: PassageChange<'_>,
        rules: &Rules,
    ) -> Phase {
        match n.successor() {
            Some(next) => {
                self.hold_before_slide(scene, report, rules);
                Phase::BeforeTheSlide(next)
            }
            None => self.start_the_slide(scene, report, rules),
        }
    }

    fn start_the_slide(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) -> Phase {
        match self.arrival {
            Some(arrival) => {
                let departure = setting_off(arrival, scene.camera);
                self.arrival = Some(departure.arrival);
                scene.move_camera(departure.view);
                self.slide(scene, report, rules);
                report.set_off(departure.view, departure.arrival.way);
            }
            None => self.slide(scene, report, rules),
        }
        Phase::Arriving {
            placed: ArrivalPlacement::Pending,
            n: WorkFrames::LOWEST,
        }
    }

    fn hold_before_slide(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) {
        if self.should_request_room() {
            report.ask_load(self.door.doorway);
        } else {
            self.slide_up(scene, report, rules);
        }
    }

    fn slide_up(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) {
        if matches!(self.arrival, Some(arrival) if arrival.way == Heading::Up) {
            self.slide(scene, report, rules);
        }
    }

    fn slide(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) {
        if let Some(arrival) = self.arrival {
            self.slide_toward(arrival, PassageChange { scene, report }, rules);
        }
    }

    fn slide_toward(
        &mut self,
        arrival: Arrival,
        PassageChange { scene, report }: PassageChange<'_>,
        rules: &Rules,
    ) {
        let axis = Axis::of(arrival.way);
        let frames = self.slide_frames;
        let next_frame = frames.saturating_add(1);
        self.slide_frames = next_frame;
        if let Some(advance) = arrival.slide_motion(axis, frames, rules) {
            scene.slide_along(&advance, report);
        }
        if next_frame >= rules.slide_length[axis] {
            scene.move_camera(placement::at_pixels(arrival.view, scene.camera));
        }
    }

    fn has_slide_ended(&self, rules: &Rules) -> bool {
        !matches!(
            self.arrival,
            Some(arrival) if self.slide_frames < rules.slide_length[Axis::of(arrival.way)]
        )
    }

    fn land(&self, n: WorkFrames<LAST_LANDING>, scene: &mut Scene) -> Phase {
        let Some(next) = n.successor() else {
            return Phase::Music {
                started: ArrivalMusic::Waiting,
            };
        };
        if let Some(arrival) = self.arrival {
            scene.move_samus(placement::settled(scene.samus, arrival.way));
        }
        Phase::Landing(next)
    }
}

const fn has_immediate_motion(axis: Axis) -> bool {
    matches!(axis, Axis::Across)
}

enum PassageBoundary {
    Departed,
    Resumed,
}

impl Report {
    const fn crossed(&mut self, boundary: &PassageBoundary) {
        match boundary {
            PassageBoundary::Departed => {
                self.sound_offer = Some(EffectOffer::usual(CueId::BackgroundSilence));
                self.sound_permission = Some(PassageSoundPermission::Hold);
                self.samus_sound = Some(SamusSound::AtTheDoor);
                self.minimap_on = PassageMiniMap::TurnOn;
            }
            PassageBoundary::Resumed => {
                self.sound_permission = Some(PassageSoundPermission::Release);
                self.samus_sound = Some(SamusSound::SpinAgain);
            }
        }
    }
}

fn leave(palettes: &mut Palettes, report: &mut Report, door: Door, inputs: &Inputs) -> Phase {
    head_for_dark(
        palettes,
        &inputs.groups,
        kept_lit(door, inputs.timer_running),
    );
    report.crossed(&PassageBoundary::Departed);
    Phase::Quieting {
        asked: SilenceRequest::Asked,
    }
}

fn kept_lit(door: Door, timer_running: PassageTimer) -> Set<ColourGroup> {
    match (door.items_dark, timer_running) {
        (ItemVisibility::Dark, _) => set_of([ColourGroup::Lit]),
        (ItemVisibility::Visible, PassageTimer::Dormant) => {
            set_of([ColourGroup::Lit, ColourGroup::Icon])
        }
        (ItemVisibility::Visible, PassageTimer::Running) => {
            set_of([ColourGroup::Lit, ColourGroup::Icon, ColourGroup::Timer])
        }
    }
}

fn arrive(
    placed: ArrivalPlacement,
    n: WorkFrames<LAST_ARRIVING>,
    palettes: &mut Palettes,
    inputs: &Inputs,
) -> Phase {
    match n.successor() {
        Some(next) => Phase::Arriving { placed, n: next },
        None => {
            light_visor(palettes, &inputs.groups);
            Phase::Landing(WorkFrames::LOWEST)
        }
    }
}

fn music(started: ArrivalMusic, scene: &mut Scene, inputs: &Inputs, report: &mut Report) -> Phase {
    match (started, inputs.music_reply.waiting) {
        (ArrivalMusic::Started, _) => {
            scene.move_samus(placement::stepped_clear(scene.samus));
            Phase::Brightening(FadeTime::START)
        }
        (ArrivalMusic::Waiting, MusicWaiting::Pending) => Phase::Music {
            started: ArrivalMusic::Waiting,
        },
        (ArrivalMusic::Waiting, MusicWaiting::Ready) => {
            report
                .music
                .extend(inputs.room_music.track_request(inputs.music_reply));
            Phase::Music {
                started: ArrivalMusic::Started,
            }
        }
    }
}

fn darkened_phase(t: FadeTime, steps: u8) -> Phase {
    let Some(next) = t.next(steps) else {
        return Phase::Squaring;
    };
    Phase::Darkening(next)
}

fn brighten(t: FadeTime, palettes: &mut Palettes, report: &mut Report, steps: u8) -> Option<Phase> {
    fade(palettes, t, steps);
    let next = t.next(steps);
    if next.is_none() {
        report.crossed(&PassageBoundary::Resumed);
    }
    next.map(Phase::Brightening)
}

impl Passage {
    const fn finishing(&self, publishes: PassagePublication) -> Finishing {
        match (self.phase, publishes) {
            (
                Phase::Arriving {
                    placed: ArrivalPlacement::Placed,
                    ..
                }
                | Phase::Landing(_)
                | Phase::Music { .. },
                _,
            ) => Finishing::Restarts(SlideScreen::below_the_hud(self.door.items_dark)),
            (_, PassagePublication::Publishes) => Finishing::Finished,
            (_, PassagePublication::Held) => Finishing::Overrun,
        }
    }
}

impl Phase {
    const fn should_await_slide(self) -> bool {
        matches!(
            self,
            Self::Arriving {
                n: WorkFrames::<LAST_ARRIVING>::HIGHEST,
                ..
            }
        )
    }

    fn what_runs(self, door: Door, timer_running: PassageTimer, steps: u8) -> Set<Activity> {
        let mut runs = match self {
            Self::Quieting { .. } => set_of([Activity::Drawn, Activity::Enemies]),
            Self::Darkening(t) => darkening_runs(t, steps),
            Self::Brightening(_) => set_of([
                Activity::Drawn,
                Activity::Enemies,
                Activity::Projectiles,
                Activity::Tiles,
            ]),
            Self::Landing(WorkFrames::<LAST_LANDING>::HIGHEST) => set_of([Activity::Tiles]),
            Self::Arriving {
                n: WorkFrames::<LAST_ARRIVING>::HIGHEST,
                ..
            } => set_of([Activity::Blocks]),
            Self::Landing(_)
            | Self::Arriving { .. }
            | Self::BeforeTheSlide(_)
            | Self::Music { .. }
            | Self::Squaring => Set::default(),
        };
        if timer_running == PassageTimer::Running && self.should_draw_timer(door.items_dark) {
            runs.insert(Activity::Timer);
        }
        runs
    }

    fn should_draw_timer(self, items_dark: ItemVisibility) -> bool {
        match self {
            Self::Quieting {
                asked: SilenceRequest::Unsent,
            } => !items_dark.is_dark(),
            Self::Arriving { n, .. } => n == WorkFrames::LOWEST,
            Self::Quieting {
                asked: SilenceRequest::Asked,
            }
            | Self::Darkening(_)
            | Self::Squaring
            | Self::BeforeTheSlide(_)
            | Self::Landing(_)
            | Self::Music { .. }
            | Self::Brightening(_) => true,
        }
    }
}

fn darkening_runs(t: FadeTime, steps: u8) -> Set<Activity> {
    if t.is_last(steps) {
        Set::default()
    } else {
        set_of([Activity::Drawn, Activity::Enemies])
    }
}

impl SlideScreen {
    const fn below_the_hud(items_dark: ItemVisibility) -> Self {
        if items_dark.is_dark() {
            Self::Sprites
        } else {
            Self::Front
        }
    }
}
