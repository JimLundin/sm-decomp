pub mod picture;
pub mod schedule;
pub mod state;
pub mod text;

use crate::bosses::ridley::outcome::CeresDefeat;
use crate::population::inputs::GameFrames;
use crate::warning::state::{
    HeadingHold, WarningArtProgress, WarningPhase, WarningState, WarningTypingProgress,
};
use sound::{CueId, EffectOffer, MusicChange, MusicRequest, MusicTrack};
use types::options::Language;
use types::program::{self, Cursor, clip};

use crate::passage_fade::FadeSteps;
use crate::population::stage::Stage;
use crate::warning::picture::{
    WarningContent, WarningForeground, WarningPalette, WarningPictureUpdates, WarningTextWrite,
};

pub use crate::warning::text::WarningStroke;
use crate::warning::text::{WarningEnglishCell, WarningSubtitle};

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

const WARNING_ART: MusicRequest = MusicRequest::usual(MusicChange::Track(MusicTrack::ESCAPE));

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
    pub stroke: Option<EffectOffer>,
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
        subtitle: Cursor,
        english: Cursor,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        let Some(subtitle_program) = content.subtitle else {
            return self.type_next(english, None, content);
        };
        let ran = subtitle_program.run(subtitle);
        let subtitle = if let Some(program::Event::Show { shows, .. }) = ran.handed.first() {
            self.picture.words = Some(WarningTextWrite {
                palette: WarningPalette::Japanese,
                cells: shows,
            });
            None
        } else {
            ran.after
        };
        self.type_next(english, subtitle, content)
    }

    fn type_next(
        &mut self,
        english: Cursor,
        subtitle: Option<Cursor>,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        let ran = clip::run(english, &content.english.cells);
        if let Some(program::Event::Show {
            shows: WarningEnglishCell::Letter { glyph, stroke },
            ..
        }) = ran.handed.first()
        {
            self.picture.letter = Some(*glyph);
            self.stroke = stroke.map(|WarningStroke| EffectOffer::usual(CueId::WarningStroke));
        }
        match (ran.after, subtitle) {
            (Some(english), Some(subtitle)) => WarningPhase::SubtitleWait { subtitle, english },
            (Some(english), None) => WarningPhase::Typing(WarningTypingProgress::Running(english)),
            (None, Some(_)) => WarningPhase::Typing(WarningTypingProgress::EarlyEnd(
                content.english.terminal_rest,
            )),
            (None, None) => WarningPhase::EscapeReady,
        }
    }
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
        WarningPhase::Heading(left) => hold_heading(left, inputs.language, content.subtitle),
        WarningPhase::SubtitleWait { subtitle, english } => {
            effects.subtitle_and_type(subtitle, english, content)
        }
        WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
            effects.type_next(english, None, content)
        }
        WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => {
            let Some(left) = rest.spend() else {
                state.phase = WarningPhase::EscapeReady;
                return effects;
            };
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(left))
        }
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

const fn hold_heading(
    left: HeadingHold,
    language: Language,
    subtitle: Option<&WarningSubtitle>,
) -> WarningPhase {
    if let Some(left) = left.spend() {
        return WarningPhase::Heading(left);
    }
    let english = clip::START;
    match (language, subtitle) {
        (Language::Japanese, Some(subtitle)) => WarningPhase::SubtitleWait {
            subtitle: subtitle.start(),
            english,
        },
        _ => WarningPhase::Typing(WarningTypingProgress::Running(english)),
    }
}
