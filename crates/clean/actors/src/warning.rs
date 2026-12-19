pub mod picture;
pub mod schedule;
pub mod state;

use crate::bosses::ridley::outcome::CeresDefeat;
use crate::population::inputs::GameFrames;
use crate::warning::state::{
    HeadingHold, StrokeBeat, SubtitleHold, TypingWait, WarningArtProgress, WarningPhase,
    WarningState, WarningTypingProgress,
};
use sound::{MusicChange, MusicDelay, MusicRequest, MusicTrack};
use types::options::Language;

use crate::passage_fade::FadeSteps;
use crate::population::stage::Stage;
use crate::warning::picture::{
    PositionedGlyph, WarningContent, WarningForeground, WarningPalette, WarningPictureUpdates,
    WarningTextWrite,
};

const GLOW_PERIOD: u16 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownStart {
    pub minutes: u8,
    pub seconds: u8,
    pub hundredths: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EscapeActivation {
    pub stage: Stage,
    pub defeat: CeresDefeat,
    pub countdown: CountdownStart,
}

const START_ESCAPE: EscapeActivation = EscapeActivation {
    stage: Stage::Escape,
    defeat: CeresDefeat::MainBoss,
    countdown: CountdownStart {
        minutes: 1,
        seconds: 0,
        hundredths: 0,
    },
};

const WARNING_ART: MusicRequest = MusicRequest {
    change: MusicChange::Track(MusicTrack::ESCAPE),
    delay: MusicDelay::Usual,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningStroke;

impl WarningStroke {
    pub const EFFECTS_CHANNEL: u8 = 2;
    pub const QUEUE_LIMIT: u8 = 3;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningTurnMode {
    Held,
    Playing,
    PlayingThroughPassage,
}

impl From<bool> for WarningTurnMode {
    fn from(ordinary: bool) -> Self {
        if ordinary { Self::Playing } else { Self::Held }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningInputs {
    pub mode: WarningTurnMode,
    pub finished: GameFrames,
    pub fade_steps: FadeSteps,
    pub language: Language,
    pub foreground: WarningForeground,
}

impl WarningInputs {
    const fn allows_glow(self) -> bool {
        !self.fade_steps.under_way()
            && matches!(self.mode, WarningTurnMode::Playing)
            && self.finished.0.is_multiple_of(GLOW_PERIOD)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarningEffects<'a, T> {
    pub picture: WarningPictureUpdates<'a, T>,
    pub music: Option<MusicRequest>,
    pub stroke: Option<WarningStroke>,
    pub activation: Option<EscapeActivation>,
}

impl<'a, T> WarningEffects<'a, T> {
    const fn quiet() -> Self {
        Self {
            picture: WarningPictureUpdates::unchanged(),
            music: None,
            stroke: None,
            activation: None,
        }
    }

    fn load_art(&mut self, loaded: usize, content: &WarningContent<'a, T>) -> WarningPhase {
        let Some(batch) = content.schedule.get(loaded) else {
            return WarningPhase::WarningReady;
        };
        self.picture.art = batch;
        if let Some(progress) =
            WarningArtProgress::new(loaded.saturating_add(1), content.schedule.len())
        {
            return WarningPhase::SettingArt(progress);
        }
        self.picture.words = Some(WarningTextWrite {
            palette: WarningPalette::HeadingText,
            cells: content.heading,
        });
        self.music = Some(WARNING_ART);
        WarningPhase::Heading(HeadingHold::FULL)
    }

    fn subtitle_and_type(
        &mut self,
        left: SubtitleHold,
        typing: WarningTypingProgress,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        let hold = left.spend();
        if hold.is_none() {
            self.picture.words = Some(WarningTextWrite {
                palette: WarningPalette::Japanese,
                cells: content.subtitle,
            });
        }
        self.type_next(typing, hold, content)
    }

    fn type_next(
        &mut self,
        mut typing: WarningTypingProgress,
        hold: Option<SubtitleHold>,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        if let Some(wait) = typing.wait.spend() {
            typing.wait = wait;
            return typing_phase(typing, hold);
        }
        let cell = content.english.get(typing.consumed);
        if cell.is_none() && hold.is_none() {
            return WarningPhase::EscapeReady;
        }
        let Some(cell) = cell else {
            typing.wait = TypingWait::TwoRuns;
            return WarningPhase::Typing(typing);
        };
        typing.wait = if typing.consumed == 0 {
            TypingWait::Ready
        } else {
            TypingWait::TwoRuns
        };
        typing.consumed = typing.consumed.saturating_add(1);
        if let Some(glyph) = cell.glyph {
            self.picture.letter = Some(PositionedGlyph {
                cell: cell.cell,
                glyph,
            });
            self.stroke = match typing.beat {
                StrokeBeat::Audible => Some(WarningStroke),
                StrokeBeat::Silent => None,
            };
            typing.beat = typing.beat.flip();
        }
        typing_phase(typing, hold)
    }
}

const fn typing_phase(typing: WarningTypingProgress, hold: Option<SubtitleHold>) -> WarningPhase {
    let Some(left) = hold else {
        return WarningPhase::Typing(typing);
    };
    WarningPhase::SubtitleWait { left, typing }
}

#[must_use]
pub fn step_warning<'a, T>(
    state: &mut WarningState,
    inputs: WarningInputs,
    content: &WarningContent<'a, T>,
) -> WarningEffects<'a, T> {
    let mut effects = WarningEffects::quiet();
    if inputs.mode == WarningTurnMode::Held {
        return effects;
    }
    step_glow(state, inputs, content, &mut effects.picture);
    state.phase = match state.phase {
        WarningPhase::WarningReady => {
            effects.picture.copy_colours(inputs.foreground);
            effects.load_art(0, content)
        }
        WarningPhase::SettingArt(progress) => effects.load_art(progress.get(), content),
        WarningPhase::Heading(left) => hold_heading(left, inputs.language),
        WarningPhase::SubtitleWait { left, typing } => {
            effects.subtitle_and_type(left, typing, content)
        }
        WarningPhase::Typing(typing) => effects.type_next(typing, None, content),
        WarningPhase::EscapeReady => {
            effects.activation = Some(START_ESCAPE);
            WarningPhase::Escape
        }
        WarningPhase::Escape => WarningPhase::Escape,
    };
    effects
}

fn step_glow<'a, T>(
    state: &mut WarningState,
    inputs: WarningInputs,
    content: &WarningContent<'a, T>,
    picture: &mut WarningPictureUpdates<'a, T>,
) {
    if matches!(
        state.phase,
        WarningPhase::WarningReady | WarningPhase::SettingArt(_)
    ) || !inputs.allows_glow()
    {
        return;
    }
    state.glow = state.glow.advance();
    if let Some(colours) = content.glow_palettes.get(usize::from(state.glow.get())) {
        picture.glow_colours(*colours);
    }
}

const fn hold_heading(left: HeadingHold, language: Language) -> WarningPhase {
    if let Some(left) = left.spend() {
        return WarningPhase::Heading(left);
    }
    let typing = WarningTypingProgress::START;
    match language {
        Language::English => WarningPhase::Typing(typing),
        Language::Japanese => WarningPhase::SubtitleWait {
            left: SubtitleHold::FULL,
            typing,
        },
    }
}
