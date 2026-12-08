pub use crate::menu::FrameEnd;
pub use render::light::{FadeCount, Level, Levels, ScreenLight};
pub use state::{DemoCountdown, DemoWait, LeavePace, TitleStage, TitleState};
pub use types::ControllerButton;

pub use end::end_frame;
pub use frame::{TitleReport, UnsupportedStage};
pub use rules::Rules;

mod state;

mod rules {
    use crate::fading::FadeBothWays;
    use crate::title::state::{DemoWait, LeavePace};
    use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Way};

    const REFERENCE_FAST_STEP: u8 = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Rules {
        pub fast_step: Levels,
        pub demo_wait: DemoWait,
        pub leave_pace: LeavePace,
    }

    impl Rules {
        pub const REFERENCE: Self = Self {
            fast_step: Levels::new(REFERENCE_FAST_STEP).expect("the reference step is in range"),
            demo_wait: DemoWait::REFERENCE,
            leave_pace: LeavePace::REFERENCE,
        };

        pub(super) const fn skip_dims(self) -> FadeRow {
            FadeBothWays::every_frame(self.fast_step).darkens()
        }

        pub(super) const fn title_brightens(self) -> FadeRow {
            FadeBothWays::every_frame(self.fast_step).brightens()
        }

        pub(super) fn title_leaves(self) -> FadeRow {
            FadeRow {
                way: Way::Darken,
                step: Levels::ONE,
                pace: Pace {
                    restart: FadeCount::from(self.leave_pace.get()),
                    due: Due::AtOne,
                },
                at_end: AtEnd::CountLeftAtBlack,
            }
        }
    }
}

mod frame {
    use crate::title::state::TitleState;
    use sound::MusicRequest;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct TitleReport {
        pub state: TitleState,
        pub tunes: Vec<MusicRequest>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct UnsupportedStage;
}

mod end {
    use crate::fading::fades_without_count;
    use crate::menu::FrameEnd;
    use crate::title::state::{DemoCountdown, TitleStage, TitleState};
    use render::light::{FadeCount, Progress, ScreenLight, fade};
    use types::{ControllerButton, Members, Set, set_of};

    use crate::title::frame::{TitleReport, UnsupportedStage};
    use crate::title::rules::Rules;
    use sound::{MusicChange, MusicDelay, MusicRequest, MusicSet, MusicTrack};

    const TITLE_LOADS: [MusicRequest; 2] = [
        MusicRequest {
            change: MusicChange::Set(MusicSet::TITLE),
            delay: MusicDelay::Usual,
        },
        MusicRequest {
            change: MusicChange::Track(MusicTrack::OPENING_THEME),
            delay: MusicDelay::Usual,
        },
    ];

    const SKIP_DIMS: MusicRequest = MusicRequest {
        change: MusicChange::Track(MusicTrack::TITLE_THEME),
        delay: MusicDelay::Usual,
    };

    pub fn end_frame(
        state: TitleState,
        rules: Rules,
        frame_end: &FrameEnd,
    ) -> Result<TitleReport, UnsupportedStage> {
        let mut report = TitleReport {
            state,
            tunes: Vec::new(),
        };
        match finished(frame_end) {
            [] => report.state = still_working(state)?,
            finished => {
                for pressed in finished {
                    finish_frame(&mut report, rules, pressed)?;
                }
            }
        }
        Ok(report)
    }

    const fn still_working(state: TitleState) -> Result<TitleState, UnsupportedStage> {
        match state.stage {
            TitleStage::Loading => Ok(TitleState {
                stage: TitleStage::Loading,
                screen: ScreenLight::BLACK,
            }),
            TitleStage::OpeningPlays | TitleStage::DemoBegins | TitleStage::FileSelectBegins => {
                Err(UnsupportedStage)
            }
            TitleStage::Begun
            | TitleStage::SkipDimming
            | TitleStage::Preparing
            | TitleStage::Brightening
            | TitleStage::TitleScreen { .. }
            | TitleStage::Leaving { .. } => Ok(state),
        }
    }

    fn finish_frame(
        report: &mut TitleReport,
        rules: Rules,
        pressed: &Set<ControllerButton>,
    ) -> Result<(), UnsupportedStage> {
        let state = &mut report.state;
        match state.stage {
            TitleStage::Begun => state.stage = TitleStage::Loading,
            TitleStage::Loading => finish_load(report, rules, pressed),
            TitleStage::SkipDimming => skip_dim(state, &mut report.tunes, rules),
            TitleStage::Preparing => state.stage = TitleStage::Brightening,
            TitleStage::Brightening => brighten(state, rules),
            TitleStage::TitleScreen { countdown } => wait(state, rules, countdown, pressed),
            TitleStage::Leaving {
                countdown,
                next_dim,
            } => leave(state, rules, countdown, next_dim),
            TitleStage::OpeningPlays | TitleStage::DemoBegins | TitleStage::FileSelectBegins => {
                return Err(UnsupportedStage);
            }
        }
        Ok(())
    }

    const fn finished(frame_end: &FrameEnd) -> &[Set<ControllerButton>] {
        match frame_end {
            FrameEnd::NoneFinished => &[],
            FrameEnd::OneFinished(pressed) => core::slice::from_ref(pressed),
            FrameEnd::TwoFinished(pressed) => pressed,
        }
    }

    fn skip_pressed(pressed: &Set<ControllerButton>) -> bool {
        pressed.intersects(&set_of([
            ControllerButton::A,
            ControllerButton::B,
            ControllerButton::Start,
        ]))
    }

    fn finish_load(report: &mut TitleReport, rules: Rules, pressed: &Set<ControllerButton>) {
        report.tunes.extend(TITLE_LOADS);
        report.state.screen = ScreenLight::FULL;
        if skip_pressed(pressed) {
            skip_dim(&mut report.state, &mut report.tunes, rules);
        } else {
            report.state.stage = TitleStage::OpeningPlays;
        }
    }

    fn skip_dim(state: &mut TitleState, tunes: &mut Vec<MusicRequest>, rules: Rules) {
        state.stage = match fades_without_count(&mut state.screen, rules.skip_dims()) {
            Progress::Going => TitleStage::SkipDimming,
            Progress::Done => {
                tunes.push(SKIP_DIMS);
                TitleStage::Preparing
            }
        };
    }

    fn brighten(state: &mut TitleState, rules: Rules) {
        if fades_without_count(&mut state.screen, rules.title_brightens()) == Progress::Done {
            state.stage = TitleStage::TitleScreen {
                countdown: DemoCountdown::whole(rules.demo_wait),
            };
        }
    }

    fn wait(
        state: &mut TitleState,
        rules: Rules,
        countdown: DemoCountdown,
        pressed: &Set<ControllerButton>,
    ) {
        let countdown = countdown.counted_down();
        state.stage = if countdown == DemoCountdown::RAN_OUT {
            TitleStage::DemoBegins
        } else if skip_pressed(pressed) {
            TitleStage::Leaving {
                countdown,
                next_dim: rules.title_leaves().begins(),
            }
        } else {
            TitleStage::TitleScreen { countdown }
        };
    }

    fn leave(state: &mut TitleState, rules: Rules, countdown: DemoCountdown, next_dim: FadeCount) {
        let fading = fade(state.screen, next_dim, rules.title_leaves());
        state.screen = fading.light;
        state.stage = match fading.progress {
            Progress::Going => TitleStage::Leaving {
                countdown,
                next_dim: fading.count,
            },
            Progress::Done => TitleStage::FileSelectBegins,
        };
    }
}
