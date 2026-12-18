use crate::exact::vram_map::{VideoLayout, ZebesTarget, place};
use data::assets::zebes::Zebes;
use effects::palette::Request;
use render::colour_effects::ColourEffectsState;
use rooms::NamedStart;
use scenes::zebes::content::SubtitleChoice;
use scenes::zebes::{
    ColourEffectRequest, LandingHandoff, RestoreFullEnergy, ZebesReport, ZebesStage,
};
use serde::{Deserialize, Serialize};

use crate::exact::checkpoint::StoredSubtitles;
use crate::exact::encode::colours;
use crate::intent::SpriteDraw;
pub use crate::production::systems::zebes::Cut;
use crate::state::video::{CgramWord, NmiBatch, Oam};
use render::budget::Placing;
use types::Pair;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Flight(NamedStart),
    Loading(NamedStart),
}

impl Flow {
    #[must_use]
    pub const fn destination(self) -> NamedStart {
        match self {
            Self::Flight(destination) | Self::Loading(destination) => destination,
        }
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub scene: scenes::zebes::Rules,
    pub effects: effects::palette::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        scene: scenes::zebes::Rules::PLANET_REFERENCE,
        effects: effects::palette::Rules::REFERENCE,
    };
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colours {
    pub palette: render::Palette,
    pub effects: ColourEffectsState,
}

impl Colours {
    #[must_use]
    pub fn cgram(&self) -> [CgramWord; render::PALETTE_SLOTS] {
        colours::palette(&self.palette)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub rules: Rules,
    pub cut: Cut,
}

pub struct SceneSeed {
    pub finished: u16,
    pub health: player::health::State,
    pub colours: Colours,
    pub oam: Oam,
    pub subtitles: SubtitleChoice,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub scene: scenes::zebes::ZebesState,
    pub flow: Flow,
    pub finished: u16,
    pub health: player::health::State,
    pub oam: Oam,
    japanese_subtitles: StoredSubtitles,
    pub colours: crate::production::played::zebes::Colours,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Alone {
    pub flight: State,
    pub capacity: types::WholeEnergy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub scene: ZebesReport,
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
    ColourEffect(effects::palette::Unsupported),
    Destination(NamedStart),
    State,
    LandingSiteLoader,
}

impl State {
    #[must_use]
    pub fn start(seed: SceneSeed, destination: NamedStart) -> Self {
        Self {
            scene: scenes::zebes::ZebesState::pending(),
            flow: Flow::Flight(destination),
            finished: seed.finished,
            health: seed.health,
            oam: seed.oam,
            japanese_subtitles: StoredSubtitles(seed.subtitles),
            colours: seed.colours,
        }
    }

    #[must_use]
    pub fn subtitles_enabled(&self) -> bool {
        self.japanese_subtitles.into()
    }

    pub(crate) fn validate(&self, content: &Zebes) -> Result<(), Fault> {
        if self.flow.destination() != NamedStart::LandingSite {
            return Err(Fault::Destination(self.flow.destination()));
        }
        if matches!(self.flow, Flow::Loading(_)) != (self.scene.stage == ZebesStage::Complete) {
            return Err(Fault::State);
        }
        effects::palette::check_state(
            &self.colours.effects,
            &content.effects,
            effects::palette::Rules::REFERENCE,
        )
        .map_err(Fault::ColourEffect)
    }

    pub(in crate::production) fn advance(
        &mut self,
        content: &Zebes,
        frame: Frame,
        capacity: types::WholeEnergy,
    ) -> Result<Output, Fault> {
        if let Flow::Loading(destination) = self.flow {
            return Err(match destination {
                NamedStart::LandingSite => Fault::LandingSiteLoader,
                NamedStart::StationStart | NamedStart::Elsewhere => Fault::Destination(destination),
            });
        }
        let Frame { rules, cut } = frame;
        let scene = crate::production::systems::zebes::step(
            &mut self.scene,
            &content.scene,
            crate::production::systems::zebes::Presentation {
                rules: rules.scene,
                subtitles: self.japanese_subtitles.0,
            },
            cut,
        );
        self.play_colours(&content.effects, scene.requests.colour_effect, frame)?;
        if cut.finished() {
            self.finished = self.finished.wrapping_add(1);
            self.draw(content, &scene)?;
        }
        if let Some(LandingHandoff {
            health: RestoreFullEnergy,
            ..
        }) = scene.requests.handoff
        {
            self.health = self.health.refilled(capacity);
            self.flow = Flow::Loading(self.flow.destination());
        }
        let pages = scene
            .requests
            .pages
            .map(|pages| load_pages(content, pages))
            .transpose()?;
        Ok(Output { scene, pages })
    }

    fn play_colours(
        &mut self,
        content: &data::assets::zebes::EffectContent,
        request: Option<ColourEffectRequest>,
        frame: Frame,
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
        let frames = u8::from(frame.cut.finished());
        let Colours { palette, effects } = &mut self.colours;
        effects::palette::play_cut(
            effects,
            palette,
            effects::palette::Cut {
                content,
                rules: frame.rules.effects,
                requests: &requests,
                finished_frames: frames,
            },
        )
        .map_err(Fault::ColourEffect)
    }

    fn draw(&mut self, content: &Zebes, report: &ZebesReport) -> Result<(), Fault> {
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
            crate::exact::oam::place_flight_pieces(&mut drawn, palette);
            batch
                .draw_sprites(Placing::Wrapping, &drawn)
                .map_err(Fault::Sprites)?;
        }
        batch.finalise_oam();
        self.oam = batch.oam;
        Ok(())
    }
}

fn load_pages(
    content: &Zebes,
    pages: scenes::zebes::content::DrawingPages,
) -> Result<Box<Pages>, Fault> {
    if pages != content.scene.pages {
        return Err(Fault::Pages);
    }
    Ok(Box::new(Pages {
        ship_map: content.ship_map.clone(),
        inherited_ship_tiles: content.ship_tiles.clone(),
        flat_map: content.flat_map.clone(),
        zebes_tiles: content.zebes_tiles.clone(),
    }))
}

impl Pages {
    pub fn install(&self, vram: &mut [u16]) {
        use crate::commit::write_words;

        for (word, &low) in vram.iter_mut().zip(&self.ship_map) {
            let [_, high] = word.to_le_bytes();
            *word = u16::from_le_bytes([low, high]);
        }
        write_words(
            vram,
            place(VideoLayout::Zebes(ZebesTarget::FlatMap)),
            1,
            self.flat_map.iter().copied(),
        );
        write_words(
            vram,
            place(VideoLayout::Zebes(ZebesTarget::Tiles)),
            1,
            self.zebes_tiles.iter().copied(),
        );
    }
}

#[cfg(test)]
pub(super) mod tests;
