use data::assets::zebes::Zebes;
use effects::palette::Request;
use render::colour_effects::ColourEffectsState;
use scenes::zebes::content::SubtitleChoice;
use scenes::zebes::{
    ColourEffectRequest, LandingHandoff, RestoreFullEnergy, ZebesReport, ZebesStage,
};
use serde::{Deserialize, Serialize};
use types::NamedStart;

use crate::exact::checkpoint::StoredSubtitles;
use crate::exact::encode::colours;
pub use crate::production::systems::zebes::Cut;
use crate::state::video::{CgramWord, NmiBatch, Oam};
use data::spritemap::{Spritemap, wrapping_column};
use render::budget::{Placing, Rules as SpriteRules};
use render::piece::PieceOffset;
use render::sprite::{
    self, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrameOrder,
    SpriteLayer,
};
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
    pub health: player::health::State,
    pub colours: Colours,
    pub oam: Oam,
    pub subtitles: SubtitleChoice,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub scene: scenes::zebes::ZebesState,
    pub flow: Flow,
    pub health: player::health::State,
    pub oam: Oam,
    japanese_subtitles: StoredSubtitles,
    pub colours: crate::production::played::zebes::Colours,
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
        (frame, clock): (Frame, &mut super::frame::State),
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
            clock.finished_frames = clock.finished_frames.wrapping_add(1);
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
        let request = request.map(|request| match request {
            ColourEffectRequest::ReplaceActive { accent, .. } => Request::ReplaceActive(accent),
            ColourEffectRequest::CaptionBrightens(effect)
            | ColourEffectRequest::CaptionDims(effect) => Request::Start(effect),
        });
        let frames = u8::from(frame.cut.finished());
        let Colours { palette, effects } = &mut self.colours;
        effects::palette::play_cut(
            effects,
            palette,
            effects::palette::Cut {
                content,
                rules: frame.rules.effects,
                requests: request.as_slice(),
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
            let (_, map) = content
                .pictures
                .iter()
                .find(|(id, _)| *id == intent.picture)
                .ok_or(Fault::Sprite)?;
            append_picture(&mut batch, map, *intent)?;
        }
        batch.finalise_oam();
        self.oam = batch.oam;
        Ok(())
    }
}

fn append_picture(
    batch: &mut NmiBatch,
    map: &Spritemap,
    intent: scenes::zebes::SpriteDraw,
) -> Result<(), Fault> {
    let palette = u8::try_from(intent.palette.0)
        .ok()
        .and_then(SpriteColourRow::new)
        .ok_or(Fault::Sprite)?;
    let pieces = map.entries.iter().map(|entry| {
        let mut piece = entry.wrapping_piece()?;
        let point = intent.piece_position(piece.offset);
        piece.offset = PieceOffset::new(
            wrapping_column(point.x),
            point.y.to_le_bytes()[0].cast_signed(),
        )?;
        Some(piece)
    });
    let figure = SpriteFigure::new(pieces.collect::<Option<_>>().ok_or(Fault::Sprite)?)
        .ok_or(Fault::Sprite)?;
    let request = SpriteDrawRequest {
        colours: SpriteColours::Replaced(palette),
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::SceneObjects,
            &figure,
            Pair { x: 0, y: 0 },
            Placing::Wrapping,
        )
    };
    let placement = sprite::contribution(
        SpriteRules::REFERENCE,
        &SpriteFrameOrder::ANY_OTHER_SCREEN,
        batch.sprites,
        &[request],
    )
    .map_err(|_| Fault::Sprites(crate::production::sprite_budget::Refusal::PastTheReach))?;
    batch
        .append_sprite_writes(&placement)
        .map_err(Fault::Sprites)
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

#[cfg(test)]
pub(super) mod tests;
