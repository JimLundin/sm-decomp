#![cfg(not(doctest))]

pub use types::light::{Level, ScreenLight};
pub use types::title::{DemoCountdown, DemoWait, DimDelay, LeavePace, TitleStage, TitleState};
pub use types::{ControllerButton, FrameEnd};

pub use frame::{FrameReport, TuneRequest, Unsupported};
pub use rules::{FastStep, Rules};
pub use title::end_frame;

mod rules {
    use types::title::{DemoWait, LeavePace};

    const LARGEST_FAST_STEP: u8 = 15;
    const REFERENCE_FAST_STEP: u8 = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FastStep(u8);

    impl FastStep {
        pub const REFERENCE: Self = Self(REFERENCE_FAST_STEP);

        #[must_use]
        pub const fn new(levels: u8) -> Option<Self> {
            if levels >= 1 && levels <= LARGEST_FAST_STEP {
                Some(Self(levels))
            } else {
                None
            }
        }

        #[must_use]
        pub const fn get(self) -> u8 {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Rules {
        pub fast_step: FastStep,
        pub demo_wait: DemoWait,
        pub leave_pace: LeavePace,
    }

    impl Rules {
        pub const REFERENCE: Self = Self {
            fast_step: FastStep::REFERENCE,
            demo_wait: DemoWait::REFERENCE,
            leave_pace: LeavePace::REFERENCE,
        };
    }
}

mod frame {
    use types::title::TitleState;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum TuneRequest {
        TitleMusic,
        OpeningTheme,
        TitleTheme,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct FrameReport {
        pub state: TitleState,
        pub tunes: Vec<TuneRequest>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Unsupported;
}

mod title {
    use types::light::{Level, ScreenLight};
    use types::title::{DemoCountdown, DimDelay, TitleStage, TitleState};
    use types::{ControllerButton, FrameEnd, Members, Set, set_of};

    use crate::frame::{FrameReport, TuneRequest, Unsupported};
    use crate::rules::Rules;

    const LEAVE_STEP: u8 = 1;

    pub fn end_frame(
        state: TitleState,
        rules: Rules,
        frame_end: &FrameEnd,
    ) -> Result<FrameReport, Unsupported> {
        let mut report = FrameReport {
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

    const fn still_working(state: TitleState) -> Result<TitleState, Unsupported> {
        match state.stage {
            TitleStage::Loading => Ok(TitleState {
                stage: TitleStage::Loading,
                screen: ScreenLight::Blank(Level::BLACK),
            }),
            TitleStage::OpeningPlays | TitleStage::DemoBegins | TitleStage::FileSelectBegins => {
                Err(Unsupported)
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
        report: &mut FrameReport,
        rules: Rules,
        pressed: &Set<ControllerButton>,
    ) -> Result<(), Unsupported> {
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
                return Err(Unsupported);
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

    fn finish_load(report: &mut FrameReport, rules: Rules, pressed: &Set<ControllerButton>) {
        report
            .tunes
            .extend([TuneRequest::TitleMusic, TuneRequest::OpeningTheme]);
        report.state.screen = ScreenLight::Lit(Level::FULL);
        if skip_pressed(pressed) {
            skip_dim(&mut report.state, &mut report.tunes, rules);
        } else {
            report.state.stage = TitleStage::OpeningPlays;
        }
    }

    fn skip_dim(state: &mut TitleState, tunes: &mut Vec<TuneRequest>, rules: Rules) {
        *state = dimmed(state.screen.level(), rules.fast_step.get()).map_or_else(
            || {
                tunes.push(TuneRequest::TitleTheme);
                TitleState {
                    stage: TitleStage::Preparing,
                    screen: ScreenLight::Blank(Level::BLACK),
                }
            },
            |level| TitleState {
                stage: TitleStage::SkipDimming,
                screen: ScreenLight::Lit(level),
            },
        );
    }

    fn brighten(state: &mut TitleState, rules: Rules) {
        let level = match state.screen {
            ScreenLight::Blank(_) => Level::BLACK,
            ScreenLight::Lit(level) => level,
        };
        *state = brightened(level, rules.fast_step.get()).map_or_else(
            || TitleState {
                stage: TitleStage::TitleScreen {
                    countdown: DemoCountdown::whole(rules.demo_wait),
                },
                screen: ScreenLight::Lit(Level::FULL),
            },
            |level| TitleState {
                stage: TitleStage::Brightening,
                screen: ScreenLight::Lit(level),
            },
        );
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
                next_dim: DimDelay::whole(rules.leave_pace),
            }
        } else {
            TitleStage::TitleScreen { countdown }
        };
    }

    fn leave(state: &mut TitleState, rules: Rules, countdown: DemoCountdown, next_dim: DimDelay) {
        *state = match (
            next_dim.counted_down(),
            dimmed(state.screen.level(), LEAVE_STEP),
        ) {
            (Some(next_dim), _) => TitleState {
                stage: TitleStage::Leaving {
                    countdown,
                    next_dim,
                },
                screen: state.screen,
            },
            (None, Some(level)) => TitleState {
                stage: TitleStage::Leaving {
                    countdown,
                    next_dim: DimDelay::whole(rules.leave_pace),
                },
                screen: ScreenLight::Lit(level),
            },
            (None, None) => TitleState {
                stage: TitleStage::FileSelectBegins,
                screen: ScreenLight::Blank(Level::BLACK),
            },
        };
    }

    fn dimmed(level: Level, step: u8) -> Option<Level> {
        level
            .get()
            .checked_sub(step)
            .and_then(Level::new)
            .filter(|&level| level != Level::BLACK)
    }

    fn brightened(level: Level, step: u8) -> Option<Level> {
        Level::new(level.get().saturating_add(step)).filter(|&level| level != Level::FULL)
    }
}

#[cfg(test)]
mod tests;
