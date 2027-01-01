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

const MINUTE: u16 = 60;
const LAST_SECOND: u16 = 5999;
pub(crate) type Seconds = types::bounded::Bounded<u16, 0, LAST_SECOND>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarningRules {
    pub(crate) track: &'static MusicTrack,
    pub(crate) countdown: CountdownStart,
    pub(crate) defeat: CeresDefeat,
}

impl WarningRules {
    pub const REFERENCE: Self = Self {
        track: &MusicTrack::ESCAPE,
        countdown: CountdownStart {
            minutes: 1,
            seconds: 0,
            hundredths: 0,
        },
        defeat: CeresDefeat::MainBoss,
    };

    #[must_use]
    pub const fn track(self) -> &'static MusicTrack {
        self.track
    }

    #[must_use]
    pub const fn activation(self) -> EscapeActivation {
        EscapeActivation {
            stage: Stage::Escape,
            defeat: self.defeat,
            countdown: self.countdown,
        }
    }
}

impl CountdownStart {
    pub(crate) fn from_seconds(duration: Seconds) -> Option<Self> {
        let seconds = duration.get();
        Some(Self {
            minutes: u8::try_from(seconds / MINUTE).ok()?,
            seconds: u8::try_from(seconds % MINUTE).ok()?,
            hundredths: 0,
        })
    }
}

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
            && self.finished.is_multiple_of(GLOW_PERIOD)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct WarningEffects<'a, T> {
    pub picture: WarningPictureUpdates<'a, T>,
    pub music: Option<MusicRequest>,
    pub stroke: Option<EffectOffer>,
    pub activation: Option<EscapeActivation>,
}

impl<T> WarningEffects<'_, T> {
    const fn quiet() -> Self {
        Self {
            picture: WarningPictureUpdates::unchanged(),
            music: None,
            stroke: None,
            activation: None,
        }
    }

    fn offer_music(&mut self, request: MusicRequest) {
        self.music = Some(request);
    }

    const fn offer_stroke(&mut self, stroke: Option<EffectOffer>) {
        self.stroke = stroke;
    }

    const fn start_escape(&mut self, rules: WarningRules) -> WarningPhase {
        self.activation = Some(rules.activation());
        WarningPhase::Escape
    }
}

struct WarningStep<'a, T> {
    rules: WarningRules,
    content: &'a WarningContent<'a, T>,
    effects: WarningEffects<'a, T>,
}

impl<T> WarningStep<'_, T> {
    fn load_art(&mut self, loaded: usize) -> WarningPhase {
        let Some(batch) = self.content.schedule.get(loaded) else {
            return WarningPhase::WarningReady;
        };
        self.effects.picture.show_art(batch);
        match WarningArtProgress::new(loaded.saturating_add(1), self.content.schedule.len()) {
            Some(progress) => WarningPhase::SettingArt(progress),
            None => {
                self.effects.picture.write_words(WarningTextWrite {
                    palette: WarningPalette::HeadingText,
                    cells: self.content.heading,
                });
                self.effects
                    .offer_music(MusicRequest::usual(MusicChange::Track(
                        self.rules.track.clone(),
                    )));
                WarningPhase::Heading(HeadingHold::FULL)
            }
        }
    }

    fn advance_text(&mut self, subtitle: Cursor, english: Cursor) -> WarningPhase {
        let Some(subtitle_program) = self.content.subtitle else {
            return self.type_next(english, None);
        };
        let ran = subtitle_program.run(subtitle);
        let next_subtitle = match ran.handed.first() {
            Some(program::Event::Show { shows, .. }) => {
                self.effects.picture.write_words(WarningTextWrite {
                    palette: WarningPalette::Japanese,
                    cells: shows,
                });
                None
            }
            Some(program::Event::Signal(_) | program::Event::Spawn(_)) | None => ran.after,
        };
        self.type_next(english, next_subtitle)
    }

    fn type_next(&mut self, english: Cursor, subtitle: Option<Cursor>) -> WarningPhase {
        let ran = clip::run(english, self.content.english.cells());
        if let Some(&program::Event::Show {
            shows: &WarningEnglishCell::Letter { glyph, stroke },
            ..
        }) = ran.handed.first()
        {
            self.effects.picture.show_letter(glyph);
            self.effects.offer_stroke(match stroke {
                WarningStroke::Silent => None,
                WarningStroke::Offered => Some(EffectOffer::usual(CueId::WarningStroke)),
            });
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
                self.content.english.terminal_rest(),
            )),
            (None, None) => WarningPhase::EscapeReady,
        }
    }

    fn next_phase(&mut self, phase: WarningPhase, inputs: WarningInputs) -> WarningPhase {
        match phase {
            WarningPhase::WarningReady => {
                self.effects.picture.copy_colours(inputs.foreground);
                self.load_art(0)
            }
            WarningPhase::SettingArt(progress) => self.load_art(progress.get()),
            WarningPhase::Heading(left) => {
                hold_heading(left, inputs.language, self.content.subtitle)
            }
            WarningPhase::SubtitleWait { subtitle, english } => {
                self.advance_text(subtitle, english)
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
                self.type_next(english, None)
            }
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => match rest.spend() {
                Some(left) => WarningPhase::Typing(WarningTypingProgress::EarlyEnd(left)),
                None => WarningPhase::EscapeReady,
            },
            WarningPhase::EscapeReady => self.effects.start_escape(self.rules),
            WarningPhase::Escape => WarningPhase::Escape,
        }
    }
}

#[must_use]
pub fn step_warning<'a, T>(
    state: &mut WarningState,
    inputs: WarningInputs,
    content: &'a WarningContent<'a, T>,
) -> WarningEffects<'a, T> {
    step_with_rules(state, inputs, content, WarningRules::REFERENCE)
}

#[must_use]
pub fn step_with_rules<'a, T>(
    state: &mut WarningState,
    inputs: WarningInputs,
    content: &'a WarningContent<'a, T>,
    rules: WarningRules,
) -> WarningEffects<'a, T> {
    let mut step = WarningStep {
        rules,
        content,
        effects: WarningEffects::quiet(),
    };
    if inputs.mode != WarningTurnMode::Held {
        if let Some(sample) = state.step_glow(inputs, content.glow) {
            step.effects.picture.show_glow(sample);
        }
        state.enter_phase(step.next_phase(state.phase, inputs));
    }
    step.effects
}

impl WarningState {
    const fn enter_phase(&mut self, phase: WarningPhase) {
        self.phase = phase;
    }

    fn step_glow<'a>(
        &mut self,
        inputs: WarningInputs,
        effect: &'a render::colour_effects::ColourEffect<render::ColourBand>,
    ) -> Option<render::colour_effects::Sample<'a>> {
        if matches!(
            self.phase,
            WarningPhase::WarningReady | WarningPhase::SettingArt(_)
        ) || !inputs.can_glow()
        {
            return None;
        }
        let next = effect.advance(self.glow)?;
        let program::At::On(step) = next.at else {
            return None;
        };
        self.glow = next;
        effect.sample(step)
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
