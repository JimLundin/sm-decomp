use render::{PALETTE_SLOTS, Palettes};
use types::{Heading, Position, Set, px, set_of};

use crate::doors::colours::{ColourGroup, FadeTime, fade, head_for_dark, light_visor};
use crate::doors::io::{
    Activity, Exports, Finishing, HerSound, Inputs, Report, RoomCall, RoomSound, Scene, SlideScreen,
};
use crate::doors::passage::{
    Arrival, Door, Doors, Fetching, LAST_BEFORE_THE_SLIDE, LAST_LANDING, Passage, Phase, WorkFrames,
};
use crate::doors::rules::{Axis, Rules};
use crate::doors::view;
use crate::placement;

impl Doors {
    #[must_use]
    pub fn step(self, scene: Scene, inputs: &Inputs, rules: &Rules) -> Exports {
        match self {
            Self::Play => Exports {
                doors: inputs
                    .play
                    .door_gone_through()
                    .map_or(Self::Play, |door| Self::Passing(Passage::through(door))),
                scene,
                report: Report::play(),
            },
            Self::Passing(passage) => passage.step(scene, inputs, rules),
        }
    }
}

impl Passage {
    fn step(mut self, mut scene: Scene, inputs: &Inputs, rules: &Rules) -> Exports {
        let mut report = Report::of_passage();
        report.finishing = self.finishing(inputs.publishes);

        if let Phase::Arriving { placed, fetching } = self.phase {
            if !placed {
                scene.her = self
                    .arrival
                    .and_then(|arrival| arrival.spawn)
                    .unwrap_or_else(|| placement::on_screen(scene.her, scene.camera));
                scene.seen = view::pixels(scene.her);
                self.phase = Phase::Arriving {
                    placed: true,
                    fetching,
                };
            } else if !self.slide_ended(rules) {
                self.slide(&mut scene, &mut report, rules);
            }
        }

        let turn_ready = if self.phase.waits_for_slide() {
            self.slide_ended(rules)
        } else {
            inputs.turn_ready
        };
        let doors = if turn_ready {
            self.take_turn(&mut scene, &mut report, inputs, rules)
                .map_or(Doors::Play, |phase| Doors::Passing(Self { phase, ..self }))
        } else {
            Doors::Passing(self)
        };
        Exports {
            doors,
            scene,
            report,
        }
    }

    fn take_turn(
        &mut self,
        scene: &mut Scene,
        report: &mut Report,
        inputs: &Inputs,
        rules: &Rules,
    ) -> Option<Phase> {
        let steps = rules.fade_steps;
        report.runs = self.phase.what_runs(self.door, inputs.timer_running, steps);
        match self.phase {
            Phase::Quieting { asked: false } => {
                Some(leave(&mut scene.palettes, report, self.door, inputs))
            }
            Phase::Quieting { asked: true } => Some(if inputs.sounds_sent {
                Phase::Darkening(FadeTime::START)
            } else {
                self.phase
            }),
            Phase::Darkening(t) => {
                fade(&mut scene.palettes, t, steps);
                Some(t.next(steps).map_or(Phase::Squaring, Phase::Darkening))
            }
            Phase::Squaring => Some(self.square(&mut scene.camera, inputs.doorway, report)),
            Phase::BeforeTheSlide(n) => Some(self.before_the_slide(n, scene, report, rules)),
            Phase::Arriving { placed, fetching } => Some(fetch(
                placed,
                fetching,
                &mut scene.palettes,
                &inputs.groups,
                report,
            )),
            Phase::Landing(n) => Some(self.land(n, &mut scene.her, report)),
            Phase::Music { started } => Some(music(started, &mut scene.her, inputs, report)),
            Phase::Brightening(t) => brighten(t, &mut scene.palettes, report, steps),
        }
    }

    fn square(
        &mut self,
        camera: &mut Position,
        doorway: Option<Arrival>,
        report: &mut Report,
    ) -> Phase {
        let Some(arrival) = self.arrival else {
            if doorway.is_some() {
                self.arrival = doorway;
                report.call = Some(RoomCall::LeaveRoom);
            }
            return Phase::Squaring;
        };
        let Some(crept) = view::squared(*camera, arrival.way) else {
            return Phase::BeforeTheSlide(WorkFrames::LOWEST);
        };
        *camera = crept;
        Phase::Squaring
    }

    fn before_the_slide(
        &mut self,
        n: WorkFrames<LAST_BEFORE_THE_SLIDE>,
        scene: &mut Scene,
        report: &mut Report,
        rules: &Rules,
    ) -> Phase {
        match n.successor() {
            Some(next) if n == WorkFrames::LOWEST => {
                if self
                    .arrival
                    .is_some_and(|arrival| arrival.way == Heading::Up)
                {
                    report.call = Some(RoomCall::DrawTopRow);
                    self.slide(scene, report, rules);
                }
                Phase::BeforeTheSlide(next)
            }
            Some(next) => {
                report.call = Some(RoomCall::BuildRoom(self.door.doorway));
                Phase::BeforeTheSlide(next)
            }
            None => {
                if let Some(arrival) = self.arrival.as_mut() {
                    scene.camera = view::setting_off(arrival, scene.camera);
                }
                self.slide(scene, report, rules);
                Phase::Arriving {
                    placed: false,
                    fetching: Fetching::Tiles,
                }
            }
        }
    }

    fn slide(&mut self, scene: &mut Scene, report: &mut Report, rules: &Rules) {
        let Some(arrival) = self.arrival else {
            return;
        };
        let axis = Axis::of(arrival.way);
        let moves = self.slide_frames > 0 || first_frame_moves(axis);
        self.slide_frames = self.slide_frames.saturating_add(1);
        if moves {
            let step = view::toward(arrival.way, px(rules.slide_step));
            scene.camera = view::plus(scene.camera, step);
            report.layer_2 = Some(step);
            let speed = arrival.speed.unwrap_or(rules.carry_speed[axis]);
            scene.her = view::plus(scene.her, view::toward(arrival.way, speed));
            scene.seen = view::pixels(scene.her);
        }
        if self.slide_frames >= rules.slide_length[axis] {
            scene.camera = placement::at_pixels(arrival.view, scene.camera);
        }
    }

    fn slide_ended(&self, rules: &Rules) -> bool {
        self.arrival
            .is_none_or(|arrival| self.slide_frames >= rules.slide_length[Axis::of(arrival.way)])
    }

    fn land(&self, n: WorkFrames<LAST_LANDING>, her: &mut Position, report: &mut Report) -> Phase {
        let Some(next) = n.successor() else {
            report.call = Some(RoomCall::AnimateTiles);
            return Phase::Music { started: false };
        };
        if let Some(arrival) = self.arrival {
            *her = placement::settled(*her, arrival.way);
        }
        Phase::Landing(next)
    }
}

const fn first_frame_moves(axis: Axis) -> bool {
    match axis {
        Axis::Across => true,
        Axis::DownUp => false,
    }
}

fn leave(palettes: &mut Palettes, report: &mut Report, door: Door, inputs: &Inputs) -> Phase {
    head_for_dark(
        palettes,
        &inputs.groups,
        kept_lit(door, inputs.timer_running),
    );
    report.room_sounds = set_of([RoomSound::Silence, RoomSound::Held]);
    report.her_sound = Some(HerSound::AtTheDoor);
    report.minimap_on = true;
    Phase::Quieting { asked: true }
}

fn kept_lit(door: Door, timer_running: bool) -> Set<ColourGroup> {
    let mut kept = set_of([ColourGroup::Lit]);
    kept[ColourGroup::Icon] = !door.items_dark;
    kept[ColourGroup::Timer] = !door.items_dark && timer_running;
    kept
}

fn fetch(
    placed: bool,
    fetching: Fetching,
    palettes: &mut Palettes,
    groups: &[ColourGroup; PALETTE_SLOTS],
    report: &mut Report,
) -> Phase {
    match fetching {
        Fetching::Tiles => {
            report.call = Some(RoomCall::FetchTiles);
            Phase::Arriving {
                placed,
                fetching: Fetching::Contents,
            }
        }
        Fetching::Contents => {
            report.call = Some(RoomCall::FetchContents);
            Phase::Arriving {
                placed,
                fetching: Fetching::Done,
            }
        }
        Fetching::Done => {
            light_visor(palettes, groups);
            Phase::Landing(WorkFrames::LOWEST)
        }
    }
}

fn music(started: bool, her: &mut Position, inputs: &Inputs, report: &mut Report) -> Phase {
    if started {
        *her = placement::stepped_clear(*her);
        report.call = Some(RoomCall::ReadLiquid);
        Phase::Brightening(FadeTime::START)
    } else if inputs.music_ready {
        report.call = Some(RoomCall::PlayMusic);
        Phase::Music { started: true }
    } else {
        Phase::Music { started: false }
    }
}

fn brighten(t: FadeTime, palettes: &mut Palettes, report: &mut Report, steps: u8) -> Option<Phase> {
    fade(palettes, t, steps);
    let next = t.next(steps);
    if next.is_none() {
        report.room_sounds = set_of([RoomSound::LetThrough]);
        report.her_sound = Some(HerSound::SpinAgain);
    }
    next.map(Phase::Brightening)
}

impl Passage {
    const fn finishing(&self, publishes: bool) -> Finishing {
        if matches!(
            self.phase,
            Phase::Arriving { placed: true, .. } | Phase::Landing(_) | Phase::Music { .. }
        ) {
            Finishing::Restarts(SlideScreen::below_the_hud(self.door.items_dark))
        } else if publishes {
            Finishing::Finished
        } else {
            Finishing::Overrun
        }
    }
}

impl Phase {
    const fn waits_for_slide(self) -> bool {
        matches!(
            self,
            Self::Arriving {
                fetching: Fetching::Done,
                ..
            }
        )
    }

    fn what_runs(self, door: Door, timer_running: bool, steps: u8) -> Set<Activity> {
        let mut runs = match self {
            Self::Quieting { .. } => set_of([Activity::Drawn, Activity::Enemies]),
            Self::Darkening(t) if !t.is_last(steps) => set_of([Activity::Drawn, Activity::Enemies]),
            Self::Brightening(_) => set_of([
                Activity::Drawn,
                Activity::Enemies,
                Activity::Projectiles,
                Activity::Tiles,
            ]),
            Self::Landing(n) if n.successor().is_none() => set_of([Activity::Tiles]),
            Self::Arriving {
                fetching: Fetching::Done,
                ..
            } => set_of([Activity::Blocks]),
            Self::Darkening(_)
            | Self::Landing(_)
            | Self::Arriving { .. }
            | Self::BeforeTheSlide(_)
            | Self::Music { .. }
            | Self::Squaring => Set::default(),
        };
        runs[Activity::Timer] = timer_running && self.draws_timer(door.items_dark);
        runs
    }

    const fn draws_timer(self, items_dark: bool) -> bool {
        match self {
            Self::Quieting { asked: false } => !items_dark,
            Self::Arriving {
                fetching: Fetching::Contents | Fetching::Done,
                ..
            } => false,
            Self::Quieting { asked: true }
            | Self::Darkening(_)
            | Self::Squaring
            | Self::BeforeTheSlide(_)
            | Self::Arriving {
                fetching: Fetching::Tiles,
                ..
            }
            | Self::Landing(_)
            | Self::Music { .. }
            | Self::Brightening(_) => true,
        }
    }
}

impl SlideScreen {
    const fn below_the_hud(items_dark: bool) -> Self {
        if items_dark {
            Self::Sprites
        } else {
            Self::FrontAndSprites
        }
    }
}
