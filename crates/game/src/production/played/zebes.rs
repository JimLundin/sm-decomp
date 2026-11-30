use data::assets::zebes::Zebes;
use screens_zebes::{ColourEffectRequest, FrameReport, Handoff, RestoreFullEnergy, ZebesStage};
use serde::{Deserialize, Serialize};
use types::colour_effects::ColourEffectsState;
use types::zebes::SubtitleChoice;
use world_palette_effects::Request;

use crate::intent::SpriteDraw;
pub use crate::production::systems::zebes::Cut;
use crate::state::video::{Colour, NmiBatch, Oam};
use types::Pair;
use types::sprite_budget::Placing;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadDestination {
    LandingSite,
    CeresStart,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Flight(LoadDestination),
    Loading(LoadDestination),
}

impl Flow {
    #[must_use]
    pub const fn destination(self) -> LoadDestination {
        match self {
            Self::Flight(destination) | Self::Loading(destination) => destination,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub scene: screens_zebes::Rules,
    pub effects: world_palette_effects::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        scene: screens_zebes::Rules::REFERENCE,
        effects: world_palette_effects::Rules::REFERENCE,
    };
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colours {
    pub palette: types::Palette,
    pub effects: ColourEffectsState,
}

impl Colours {
    #[must_use]
    pub fn cgram(&self) -> [Colour; types::PALETTE_SLOTS] {
        self.palette.0.map(|colour| Colour(colour.bits()))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub scene: screens_zebes::ZebesState,
    pub flow: Flow,
    pub finished: u16,
    pub health: samus_health::State,
    pub maximum: u16,
    pub oam: Oam,
    japanese_subtitles: bool,
    pub colours: crate::production::played::zebes::Colours,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub scene: FrameReport,
    pub pages: Option<Box<Pages>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pages {
    pub ship_map: Vec<u8>,
    pub inherited_ship_tiles: Vec<u8>,
    pub flat_map: Vec<u16>,
    pub zebes_tiles: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Pages,
    Sprite,
    Sprites(crate::production::sprite_budget::Refusal),
    ColourEffect(world_palette_effects::Unsupported),
    Destination(LoadDestination),
    State,
    LandingSiteLoader,
}

impl State {
    #[must_use]
    pub fn start(
        finished: u16,
        health: samus_health::State,
        capacity: types::WholeEnergy,
        colours: Colours,
        oam: Oam,
        subtitles: SubtitleChoice,
        destination: LoadDestination,
    ) -> Self {
        Self {
            scene: screens_zebes::ZebesState::pending(),
            flow: Flow::Flight(destination),
            finished,
            health,
            maximum: capacity.get(),
            oam,
            japanese_subtitles: subtitles == SubtitleChoice::WithJapanese,
            colours,
        }
    }

    #[must_use]
    pub const fn subtitles_enabled(&self) -> bool {
        self.japanese_subtitles
    }

    pub(crate) fn validate(&self, content: &Zebes) -> Result<(), Fault> {
        if self.flow.destination() != LoadDestination::LandingSite {
            return Err(Fault::Destination(self.flow.destination()));
        }
        if matches!(self.flow, Flow::Loading(_)) != (self.scene.stage == ZebesStage::Complete)
            || types::WholeEnergy::new(self.maximum).is_none()
        {
            return Err(Fault::State);
        }
        world_palette_effects::check_state(
            &self.colours.effects,
            &content.effects,
            world_palette_effects::Rules::REFERENCE,
        )
        .map_err(Fault::ColourEffect)
    }

    pub(in crate::production) fn advance(
        &mut self,
        content: &Zebes,
        rules: Rules,
        cut: Cut,
    ) -> Result<Output, Fault> {
        if let Flow::Loading(destination) = self.flow {
            return Err(match destination {
                LoadDestination::LandingSite => Fault::LandingSiteLoader,
                LoadDestination::CeresStart => Fault::Destination(destination),
            });
        }
        let subtitles = if self.japanese_subtitles {
            SubtitleChoice::WithJapanese
        } else {
            SubtitleChoice::EnglishOnly
        };
        let scene = crate::production::systems::zebes::step(
            &mut self.scene,
            &content.scene,
            rules.scene,
            subtitles,
            cut,
        );
        self.play_colours(content, rules.effects, scene.requests.colour_effect, cut)?;
        if cut.finished() {
            self.finished = self.finished.wrapping_add(1);
            self.draw(content, &scene)?;
        }
        if let Some(Handoff {
            health: RestoreFullEnergy,
            ..
        }) = scene.requests.handoff
        {
            let capacity = types::WholeEnergy::new(self.maximum).ok_or(Fault::State)?;
            self.health = self.health.refilled(capacity);
            self.flow = Flow::Loading(self.flow.destination());
        }
        let pages = scene
            .requests
            .pages
            .map(|pages| {
                if pages != content.scene.pages {
                    return Err(Fault::Pages);
                }
                Ok(Box::new(Pages {
                    ship_map: content.ship_map.clone(),
                    inherited_ship_tiles: content.ship_tiles.clone(),
                    flat_map: content.flat_map.clone(),
                    zebes_tiles: content.zebes_tiles.clone(),
                }))
            })
            .transpose()?;
        Ok(Output { scene, pages })
    }

    fn play_colours(
        &mut self,
        content: &Zebes,
        rules: world_palette_effects::Rules,
        request: Option<ColourEffectRequest>,
        cut: Cut,
    ) -> Result<(), Fault> {
        let requests = match request {
            Some(ColourEffectRequest::ReplaceActive { accent, .. }) => {
                vec![Request::StopAll, Request::Start(accent)]
            }
            Some(
                ColourEffectRequest::CaptionBrightens(effect)
                | ColourEffectRequest::CaptionDims(effect),
            ) => vec![Request::Start(effect)],
            None => Vec::new(),
        };
        let frames = u8::from(cut.finished());
        let Colours { palette, effects } = &mut self.colours;
        world_palette_effects::play_cut(
            effects,
            &content.effects,
            rules,
            &requests,
            frames,
            palette,
        )
        .map_err(Fault::ColourEffect)
    }

    fn draw(&mut self, content: &Zebes, report: &FrameReport) -> Result<(), Fault> {
        let mut batch = NmiBatch {
            oam: self.oam,
            ..NmiBatch::default()
        };
        batch.clear_high_oam();
        for intent in &report.picture.sprites {
            let mut drawn = SpriteDraw::default();
            drawn.place(
                &content
                    .pictures
                    .iter()
                    .find(|(id, _)| *id == intent.picture)
                    .ok_or(Fault::Sprite)?
                    .1,
                Pair {
                    x: i32::from(intent.anchor.x),
                    y: i32::from(intent.anchor.y),
                },
            );
            let palette = u8::try_from(intent.palette.0)
                .ok()
                .filter(|&p| p < 8)
                .ok_or(Fault::Sprite)?;
            for piece in &mut drawn.pieces {
                piece.look.palette = palette;
                if !(-32..224).contains(&piece.at.y) {
                    piece.at = Pair { x: 384, y: 224 };
                }
            }
            batch
                .draw_sprites(Placing::Wrapping, &drawn)
                .map_err(Fault::Sprites)?;
        }
        batch.finalise_oam();
        self.oam = batch.oam;
        Ok(())
    }
}

impl Pages {
    pub fn install(&self, vram: &mut [u16]) {
        use crate::commit::write_words;
        use crate::state::video::VramWord;

        for (word, &low) in vram.iter_mut().zip(&self.ship_map) {
            let [_, high] = word.to_le_bytes();
            *word = u16::from_le_bytes([low, high]);
        }
        write_words(vram, VramWord(0x5c00), 1, self.flat_map.iter().copied());
        write_words(vram, VramWord(0x6000), 1, self.zebes_tiles.iter().copied());
    }
}

#[cfg(test)]
mod tests;
