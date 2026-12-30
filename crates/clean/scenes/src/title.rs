pub use crate::menu::FrameEnd;
pub use render::light::{FadeCount, Level, Levels, ScreenLight};
pub use state::{DemoCountdown, DemoWait, LeavePace, TitleStage, TitleState};
pub use types::ControllerButton;

pub use end::{end_frame, finish_work};
pub use frame::{TitleReport, UnsupportedStage};
pub use rules::Rules;

mod state;

mod rules {
    use crate::fading::FadeBothWays;
    use crate::title::state::{DemoWait, LeavePace};
    use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Way};

    const REFERENCE_FAST_STEP: u8 = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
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
                at_end: AtEnd::BlackCountsDown,
            }
        }
    }
}

mod frame {
    use crate::title::state::{TitleStage, TitleState};
    use sound::MusicRequest;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct TitleReport {
        pub state: TitleState,
        pub music: Vec<MusicRequest>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct UnsupportedStage {
        pub stage: TitleStage,
    }
}

mod end {
    use crate::menu::FrameEnd;
    use crate::title::state::{DemoCountdown, TitleStage, TitleState};
    use render::light::{FadeCount, Progress, ScreenLight, fade};
    use types::{ControllerButton, Set, set_of};

    use crate::title::frame::{TitleReport, UnsupportedStage};
    use crate::title::rules::Rules;
    use sound::{MusicAdmission, MusicChange, MusicPasses, MusicRequest, MusicSet, MusicTrack};

    const TITLE_LOADS: [MusicRequest; 2] = MusicRequest::set_then_track(
        MusicSet::TITLE,
        MusicTrack::OPENING_THEME,
        MusicPasses::MINIMUM,
        MusicAdmission::DropAtSeven,
    );

    const SKIP_DIMS: MusicRequest =
        MusicRequest::usual(MusicChange::Track(MusicTrack::TITLE_THEME));

    pub fn end_frame(
        state: TitleState,
        rules: Rules,
        frame_end: &FrameEnd,
    ) -> Result<TitleReport, UnsupportedStage> {
        let finished = finished(frame_end);
        let mut report = TitleReport {
            state: if finished.is_empty() {
                still_working(state)?
            } else {
                state
            },
            music: Vec::new(),
        };
        for pressed in finished {
            report.advance(rules, pressed)?;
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
                Err(UnsupportedStage { stage: state.stage })
            }
            TitleStage::Begun
            | TitleStage::SkipDimming
            | TitleStage::Preparing
            | TitleStage::Brightening
            | TitleStage::TitleScreen { .. }
            | TitleStage::Leaving { .. } => Ok(state),
        }
    }

    pub fn finish_work(
        state: TitleState,
        rules: Rules,
        pressed: &Set<ControllerButton>,
    ) -> Result<TitleReport, UnsupportedStage> {
        let mut report = TitleReport {
            state,
            music: Vec::new(),
        };
        report.advance(rules, pressed)?;
        Ok(report)
    }

    impl TitleReport {
        fn advance(
            &mut self,
            rules: Rules,
            pressed: &Set<ControllerButton>,
        ) -> Result<(), UnsupportedStage> {
            self.state = finish(self.state, rules, pressed, &mut self.music)?;
            Ok(())
        }
    }

    fn finish(
        state: TitleState,
        rules: Rules,
        pressed: &Set<ControllerButton>,
        music: &mut Vec<MusicRequest>,
    ) -> Result<TitleState, UnsupportedStage> {
        match state.stage {
            TitleStage::Begun => Ok(TitleState {
                stage: TitleStage::Loading,
                screen: state.screen,
            }),
            TitleStage::Loading => Ok(finish_load(music, rules, pressed)),
            TitleStage::SkipDimming => Ok(skip_dim(state.screen, music, rules)),
            TitleStage::Preparing => Ok(TitleState {
                stage: TitleStage::Brightening,
                screen: state.screen,
            }),
            TitleStage::Brightening => Ok(brighten(state.screen, rules)),
            TitleStage::TitleScreen { countdown } => Ok(TitleState {
                stage: waiting_stage(rules, countdown, pressed),
                screen: state.screen,
            }),
            TitleStage::Leaving {
                countdown,
                next_dim,
            } => Ok(leave(state.screen, rules, countdown, next_dim)),
            TitleStage::OpeningPlays | TitleStage::DemoBegins | TitleStage::FileSelectBegins => {
                Err(UnsupportedStage { stage: state.stage })
            }
        }
    }

    const fn finished(frame_end: &FrameEnd) -> &[Set<ControllerButton>] {
        match frame_end {
            FrameEnd::NoneFinished => &[],
            FrameEnd::OneFinished(pressed) => core::slice::from_ref(pressed),
            FrameEnd::TwoFinished(pressed) => pressed,
        }
    }

    fn has_skip_input(pressed: &Set<ControllerButton>) -> bool {
        pressed.intersects(&set_of([
            ControllerButton::A,
            ControllerButton::B,
            ControllerButton::Start,
        ]))
    }

    fn finish_load(
        music: &mut Vec<MusicRequest>,
        rules: Rules,
        pressed: &Set<ControllerButton>,
    ) -> TitleState {
        music.extend(TITLE_LOADS);
        if has_skip_input(pressed) {
            skip_dim(ScreenLight::FULL, music, rules)
        } else {
            TitleState {
                stage: TitleStage::OpeningPlays,
                screen: ScreenLight::FULL,
            }
        }
    }

    fn skip_dim(screen: ScreenLight, music: &mut Vec<MusicRequest>, rules: Rules) -> TitleState {
        let faded = fade(screen, FadeCount::ZERO, rules.skip_dims());
        let stage = match faded.progress {
            Progress::Going => TitleStage::SkipDimming,
            Progress::Done => {
                music.push(SKIP_DIMS);
                TitleStage::Preparing
            }
        };
        TitleState {
            stage,
            screen: faded.light,
        }
    }

    const fn brighten(screen: ScreenLight, rules: Rules) -> TitleState {
        let faded = fade(screen, FadeCount::ZERO, rules.title_brightens());
        let stage = match faded.progress {
            Progress::Going => TitleStage::Brightening,
            Progress::Done => TitleStage::TitleScreen {
                countdown: DemoCountdown::whole(rules.demo_wait),
            },
        };
        TitleState {
            stage,
            screen: faded.light,
        }
    }

    fn waiting_stage(
        rules: Rules,
        countdown: DemoCountdown,
        pressed: &Set<ControllerButton>,
    ) -> TitleStage {
        let remaining = countdown.counted_down();
        if remaining == DemoCountdown::RAN_OUT {
            TitleStage::DemoBegins
        } else {
            counting_stage(rules, remaining, pressed)
        }
    }

    fn counting_stage(
        rules: Rules,
        remaining: DemoCountdown,
        pressed: &Set<ControllerButton>,
    ) -> TitleStage {
        if has_skip_input(pressed) {
            TitleStage::Leaving {
                countdown: remaining,
                next_dim: rules.title_leaves().begins(),
            }
        } else {
            TitleStage::TitleScreen {
                countdown: remaining,
            }
        }
    }

    fn leave(
        screen: ScreenLight,
        rules: Rules,
        countdown: DemoCountdown,
        next_dim: FadeCount,
    ) -> TitleState {
        let fading = fade(screen, next_dim, rules.title_leaves());
        let stage = match fading.progress {
            Progress::Going => TitleStage::Leaving {
                countdown,
                next_dim: fading.count,
            },
            Progress::Done => TitleStage::FileSelectBegins,
        };
        TitleState {
            stage,
            screen: fading.light,
        }
    }
}
