pub mod picture;
pub mod schedule;
pub mod state;
pub mod text;

use crate::bosses::ridley::outcome::CeresDefeat;
use crate::population::inputs::GameFrames;
use crate::warning::state::{
    HeadingHold, WarningArtProgress, WarningGlow, WarningPhase, WarningState, WarningTypingProgress,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningInputs {
    pub mode: WarningTurnMode,
    pub finished: GameFrames,
    pub fade_steps: FadeSteps,
    pub language: Language,
    pub foreground: WarningForeground,
}

impl WarningInputs {
    const fn can_glow(self) -> bool {
        !self.fade_steps.is_under_way()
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
        match WarningArtProgress::new(loaded.saturating_add(1), content.schedule.len()) {
            Some(progress) => WarningPhase::SettingArt(progress),
            None => {
                self.picture.words = Some(WarningTextWrite {
                    palette: WarningPalette::HeadingText,
                    cells: content.heading,
                });
                self.music = Some(WARNING_ART);
                WarningPhase::Heading(HeadingHold::FULL)
            }
        }
    }

    fn advance_text(
        &mut self,
        subtitle: Cursor,
        english: Cursor,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        let Some(subtitle_program) = content.subtitle else {
            return self.type_next(english, None, content);
        };
        let ran = subtitle_program.run(subtitle);
        let next_subtitle = match ran.handed.first() {
            Some(program::Event::Show { shows, .. }) => {
                self.picture.words = Some(WarningTextWrite {
                    palette: WarningPalette::Japanese,
                    cells: shows,
                });
                None
            }
            Some(program::Event::Signal(_) | program::Event::Spawn(_)) | None => ran.after,
        };
        self.type_next(english, next_subtitle, content)
    }

    fn type_next(
        &mut self,
        english: Cursor,
        subtitle: Option<Cursor>,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        let ran = clip::run(english, &content.english.cells);
        if let Some(&program::Event::Show {
            shows: &WarningEnglishCell::Letter { glyph, stroke },
            ..
        }) = ran.handed.first()
        {
            self.picture.show_letter(glyph);
            self.stroke = stroke.map(|WarningStroke| EffectOffer::usual(CueId::WarningStroke));
        }
        match (ran.after, subtitle) {
            (Some(original), Some(translated)) => WarningPhase::SubtitleWait {
                subtitle: translated,
                english: original,
            },
            (Some(original), None) => {
                WarningPhase::Typing(WarningTypingProgress::Running(original))
            }
            (None, Some(_)) => WarningPhase::Typing(WarningTypingProgress::EarlyEnd(
                content.english.terminal_rest,
            )),
            (None, None) => WarningPhase::EscapeReady,
        }
    }

    fn next_phase(
        &mut self,
        phase: WarningPhase,
        inputs: WarningInputs,
        content: &WarningContent<'a, T>,
    ) -> WarningPhase {
        match phase {
            WarningPhase::WarningReady => {
                self.picture.copy_colours(inputs.foreground);
                self.load_art(0, content)
            }
            WarningPhase::SettingArt(progress) => self.load_art(progress.get(), content),
            WarningPhase::Heading(left) => hold_heading(left, inputs.language, content.subtitle),
            WarningPhase::SubtitleWait { subtitle, english } => {
                self.advance_text(subtitle, english, content)
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
                self.type_next(english, None, content)
            }
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => match rest.spend() {
                Some(left) => WarningPhase::Typing(WarningTypingProgress::EarlyEnd(left)),
                None => WarningPhase::EscapeReady,
            },
            WarningPhase::EscapeReady => self.start_escape(),
            WarningPhase::Escape => WarningPhase::Escape,
        }
    }

    const fn start_escape(&mut self) -> WarningPhase {
        self.activation = Some(START_ESCAPE);
        WarningPhase::Escape
    }
}

#[must_use]
pub fn step_warning<'a, T>(
    state: &mut WarningState,
    inputs: WarningInputs,
    content: &WarningContent<'a, T>,
) -> WarningEffects<'a, T> {
    let mut effects = WarningEffects::quiet();
    if inputs.mode != WarningTurnMode::Held {
        let glow = state
            .step_glow(inputs)
            .and_then(|look| content.glow_palettes.get(usize::from(look.get())));
        if let Some(&colours) = glow {
            effects.picture.glow_colours(colours);
        }
        state.enter_phase(effects.next_phase(state.phase, inputs, content));
    }
    effects
}

impl WarningState {
    const fn enter_phase(&mut self, phase: WarningPhase) {
        self.phase = phase;
    }

    fn step_glow(&mut self, inputs: WarningInputs) -> Option<WarningGlow> {
        if matches!(
            self.phase,
            WarningPhase::WarningReady | WarningPhase::SettingArt(_)
        ) || !inputs.can_glow()
        {
            None
        } else {
            self.glow = self.glow.advance();
            Some(self.glow)
        }
    }
}

const fn hold_heading(
    left: HeadingHold,
    language: Language,
    subtitle: Option<&WarningSubtitle>,
) -> WarningPhase {
    match left.spend() {
        Some(remaining) => WarningPhase::Heading(remaining),
        None => match (language, subtitle) {
            (Language::Japanese, Some(translated)) => WarningPhase::SubtitleWait {
                subtitle: translated.start(),
                english: clip::START,
            },
            _ => WarningPhase::Typing(WarningTypingProgress::Running(clip::START)),
        },
    }
}
