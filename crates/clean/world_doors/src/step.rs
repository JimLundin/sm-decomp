//! The step: one frame of the doors, from the state a caller holds and what the frame brings to
//! what the frame answers.

use types::{Heading, Position, Set, px, set_of};

use crate::colours::{ColourGroup, FadeTime, Palette, fade, head_for_dark, light_visor};
use crate::io::{
    Activity, Exports, Finishing, HerSound, Inputs, Report, RoomCall, RoomSound, Scene, SlideScreen,
};
use crate::passage::{
    Arrival, Door, Doors, Fetching, LAST_BEFORE_THE_SLIDE, LAST_LANDING, Passage, Phase, WorkFrames,
};
use crate::rules::{Axis, Rules};
use crate::view;

impl Doors {
    /// One frame of the doors: the state at the frame's start, the scene as the frame before
    /// left it and what this frame brings, to the state at its end, the scene as it leaves it and
    /// what it reports.
    ///
    /// In play, reaching a door to a doorway lets the frame play out as usual and starts the
    /// passage on the next, holding the door she goes through (`TheTouch`). While passing,
    /// nothing she touches is read.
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
    /// `PassageTime`: place her or step the slide first, then run the phase's turn only when
    /// ready. The slide wait becomes ready at the slide's end.
    /// `FinishedFrames`: count on publication, independently of readiness. Forced restarts
    /// depend on the phase at the frame's start, before placing or advancing the turn.
    fn step(mut self, mut scene: Scene, inputs: &Inputs, rules: &Rules) -> Exports {
        let mut report = Report::of_passage();
        report.finishing = self.finishing(inputs.publishes);

        // Every frame, whatever the work: the placing, then the slide.
        if let Phase::Arriving { placed, fetching } = self.phase {
            if !placed {
                scene.her = view::place(scene.her, scene.camera);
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

    /// A ready turn reports what runs and applies the phase's entry, preparing any colours and
    /// returning the next phase, or none when play goes on (`PassageTime`).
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
                Some(leave(&mut scene.palette, report, self.door, inputs))
            }
            Phase::Quieting { asked: true } => Some(if inputs.sounds_sent {
                Phase::Darkening(FadeTime::START)
            } else {
                self.phase
            }),
            Phase::Darkening(t) => {
                fade(&mut scene.palette, t, steps);
                Some(t.next(steps).map_or(Phase::Squaring, Phase::Darkening))
            }
            Phase::Squaring => Some(self.square(&mut scene.camera, inputs.doorway, report)),
            Phase::BeforeTheSlide(n) => Some(self.before_the_slide(n, scene, report, rules)),
            Phase::Arriving { placed, fetching } => Some(fetch(
                placed,
                fetching,
                &mut scene.palette,
                &inputs.groups,
                report,
            )),
            Phase::Landing(n) => Some(self.land(n, &mut scene.her, report)),
            Phase::Music { started } => Some(music(started, &mut scene.her, inputs, report)),
            Phase::Brightening(t) => brighten(t, &mut scene.palette, report, steps),
        }
    }

    /// `Squaring`: with no arrival held, the doorway's is taken and held and the line effects'
    /// objects are let go (with no doorway given, it waits); then each frame of work creeps the
    /// view a pixel toward a screen's edge, and the one that finds it on an edge ends the
    /// squaring.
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
            return Phase::BeforeTheSlide(WorkFrames::FIRST);
        };
        *camera = crept;
        Phase::Squaring
    }

    /// `Building`: the first frame of work after the squaring prepares a slide up, the second
    /// builds the next room, and the third sets the view off (`SettingOff`).
    fn before_the_slide(
        &mut self,
        n: WorkFrames<LAST_BEFORE_THE_SLIDE>,
        scene: &mut Scene,
        report: &mut Report,
        rules: &Rules,
    ) -> Phase {
        match n.next() {
            Some(next) if n == WorkFrames::FIRST => {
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

    /// `Sliding`, `Carrying`: one slide frame, which counts on the slide's frames.
    ///
    /// Each frame but a slide down or up's frame 0 moves the view the slide's step the way she
    /// leaves, layer 2 with it, and carries her that way at the doorway's speed or the passage's
    /// own; the camera sees her where she is carried. The frame that brings the count to the
    /// slide's length puts the view on the arrival, wherever the steps left it: the slide ends.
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
            scene.camera = view::at_pixels(arrival.view, scene.camera);
        }
    }

    /// `Sliding`: whether the slide has ended, its frames at its length; with no arrival there
    /// is no slide to wait for.
    fn slide_ended(&self, rules: &Rules) -> bool {
        self.arrival
            .is_none_or(|arrival| self.slide_frames >= rules.slide_length[Axis::of(arrival.way)])
    }

    /// `Landing`: the first frame of work after the slide settles her across (`WhereSheLands`);
    /// the second runs the animated tiles once, and the dark room waits for its track.
    fn land(&self, n: WorkFrames<LAST_LANDING>, her: &mut Position, report: &mut Report) -> Phase {
        let Some(next) = n.next() else {
            report.call = Some(RoomCall::AnimateTiles);
            return Phase::Music { started: false };
        };
        if let Some(arrival) = self.arrival {
            *her = view::settled(*her, arrival.way);
        }
        Phase::Landing(next)
    }
}

/// `Sliding`: whether a slide's frame 0 moves the view: left or right it does; down or up it is a
/// still frame.
const fn first_frame_moves(axis: Axis) -> bool {
    match axis {
        Axis::Across => true,
        Axis::DownUp => false,
    }
}

/// `Quieting`, `TheFades`: the first frame of work. The silence is asked for and sounds are held
/// off until play goes on, her sound at the door is asked for, the mini-map is turned on, and the
/// colours head for the dark ones.
fn leave(palette: &mut Palette, report: &mut Report, door: Door, inputs: &Inputs) -> Phase {
    head_for_dark(
        palette,
        &inputs.groups,
        kept_lit(door, inputs.timer_running),
    );
    report.room_sounds = set_of([RoomSound::Silence, RoomSound::Held]);
    report.her_sound = Some(HerSound::AtTheDoor);
    report.minimap_on = true;
    Phase::Quieting { asked: true }
}

/// `TheFades`: the HUD's groups that keep their colours as the room goes dark: the always-lit
/// ones; the icons too unless the door keeps the items dark; and the escape timer's while it
/// runs, unless the door keeps the items dark.
fn kept_lit(door: Door, timer_running: bool) -> Set<ColourGroup> {
    let mut kept = set_of([ColourGroup::Lit]);
    kept[ColourGroup::Icon] = !door.items_dark;
    kept[ColourGroup::Timer] = !door.items_dark && timer_running;
    kept
}

/// `Arriving`: the tileset is fetched, then the room's contents; the frame of work that waits
/// for the slide ends with it, and lights her visor at once as she lands.
fn fetch(
    placed: bool,
    fetching: Fetching,
    palette: &mut Palette,
    groups: &[ColourGroup; crate::colours::COLOURS],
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
            light_visor(palette, groups);
            Phase::Landing(WorkFrames::FIRST)
        }
    }
}

/// `Landing`: the next room's track starts on the first frame of work that finds the music
/// ready; on the next she steps clear (`WhereSheLands`), her liquid is read and the fade in
/// begins.
fn music(started: bool, her: &mut Position, inputs: &Inputs, report: &mut Report) -> Phase {
    if started {
        *her = view::stepped_clear(*her);
        report.call = Some(RoomCall::ReadLiquid);
        Phase::Brightening(FadeTime::START)
    } else if inputs.music_ready {
        report.call = Some(RoomCall::PlayMusic);
        Phase::Music { started: true }
    } else {
        Phase::Music { started: false }
    }
}

/// `TheFades`: a step of the fade in; after its last, play goes on, sounds are let through again
/// and her spin's sound is asked for again.
fn brighten(t: FadeTime, palette: &mut Palette, report: &mut Report, steps: u8) -> Option<Phase> {
    fade(palette, t, steps);
    let next = t.next(steps);
    if next.is_none() {
        report.room_sounds = set_of([RoomSound::LetThrough]);
        report.her_sound = Some(HerSound::SpinAgain);
    }
    next.map(Phase::Brightening)
}

impl Passage {
    /// `FinishedFrames`: after placing through stepping clear, count and restart every frame,
    /// showing below the HUD what the door's items dark allow. Outside those phases, count only
    /// on publication, even if no turn ran this frame.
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
    /// `PassageTime`: `Arriving` with fetching `Done` waits for the slide's end rather than
    /// taking its readiness from the platform.
    const fn waits_for_slide(self) -> bool {
        matches!(
            self,
            Self::Arriving {
                fetching: Fetching::Done,
                ..
            }
        )
    }

    /// `WhatRuns`: what runs or is drawn on this phase's frame of work. While the room is lit,
    /// as it goes dark, the enemies run and all is drawn, still; as the new room's colours come
    /// up the animated tiles, the enemies and their projectiles run; the tiles run once as she
    /// lands and the blocks once as she arrives; nothing else of play runs.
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
            Self::Landing(n) if n.next().is_none() => set_of([Activity::Tiles]),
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

    /// `WhatRuns`: whether this phase's frame of work draws the escape's timer while it runs:
    /// every one but the contents', and the first only while the door doesn't keep the items
    /// dark.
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
    /// `FinishedFrames`: what is shown below the HUD on a frame that restarts the count: the
    /// front layer and the sprites, or only the sprites when the door keeps the items dark.
    const fn below_the_hud(items_dark: bool) -> Self {
        if items_dark {
            Self::Sprites
        } else {
            Self::FrontAndSprites
        }
    }
}
