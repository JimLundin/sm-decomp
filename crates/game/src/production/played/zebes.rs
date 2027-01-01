use data::assets::zebes::Zebes;
use effects::palette::Request;
use render::colour_effects::ColourEffectsState;
use scenes::zebes::content::SubtitleChoice;
use scenes::zebes::{ColourEffectRequest, EnergyRequest, LandingHandoff, ZebesReport, ZebesStage};
use serde::{Deserialize, Serialize};
use types::NamedStart;

use crate::exact::encode::{colours, tiles};
pub use crate::production::systems::zebes::Cut;
use crate::state::video::{CgramWord, NmiBatch, Oam, Video};

use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::SpriteFrameOrder;
use render::sprite::{SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteLayer};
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

    const fn landing(self) -> Result<(), Fault> {
        match self.destination() {
            NamedStart::LandingSite => Ok(()),
            elsewhere @ (NamedStart::StationStart | NamedStart::Elsewhere) => {
                Err(Fault::Destination(elsewhere))
            }
        }
    }

    const fn flying(self) -> Result<(), Fault> {
        match self {
            Self::Flight(_) => Ok(()),
            Self::Loading(NamedStart::LandingSite) => Err(Fault::LandingSiteLoader),
            Self::Loading(destination @ (NamedStart::StationStart | NamedStart::Elsewhere)) => {
                Err(Fault::Destination(destination))
            }
        }
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub sprites: render::budget::Rules,
    pub scene: scenes::zebes::Rules,
    pub effects: effects::palette::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        sprites: render::budget::Rules::REFERENCE,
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
    pub capacity: types::WholeEnergy,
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
    subtitles: SubtitleChoice,
    pub colours: crate::production::played::zebes::Colours,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub scene: ZebesReport,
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
    pub const fn leave(&mut self) {
        self.scene = scenes::zebes::ZebesState {
            stage: scenes::zebes::ZebesStage::Leaving,
            ..self.scene
        };
    }

    #[must_use]
    pub fn start(seed: SceneSeed, destination: NamedStart) -> Self {
        Self {
            scene: scenes::zebes::ZebesState::pending(),
            flow: Flow::Flight(destination),
            health: seed.health,
            oam: seed.oam,
            subtitles: seed.subtitles,
            colours: seed.colours,
        }
    }

    #[must_use]
    pub const fn subtitles(&self) -> SubtitleChoice {
        self.subtitles
    }

    pub(crate) fn validate(&self, content: &Zebes, rules: Rules) -> Result<(), Fault> {
        self.flow.landing()?;
        if matches!(self.flow, Flow::Loading(_)) == (self.scene.stage == ZebesStage::Complete) {
            effects::palette::check_state(
                &self.colours.effects,
                &content.art.effects,
                rules.effects,
            )
            .map_err(Fault::ColourEffect)
        } else {
            Err(Fault::State)
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        super::frame::Screen { video, clock }: super::frame::Screen<'_>,
        content: &Zebes,
        frame: Frame,
    ) -> Result<Output, Fault> {
        self.flow.flying()?;
        let Frame {
            rules,
            cut,
            capacity,
        } = frame;
        let scene = crate::production::systems::zebes::step(
            &mut self.scene,
            &content.scene,
            crate::production::systems::zebes::Presentation {
                rules: rules.scene,
                subtitles: self.subtitles,
            },
            cut,
        );
        self.play_colours(&content.art.effects, scene.requests.colour_effect, frame)?;
        if cut.is_finished() {
            clock.finish_frame();
            self.draw(content, &scene, rules.sprites)?;
            let _ = scene
                .requests
                .pages
                .map(|pages| install_pages(video, content, pages))
                .transpose()?;
            super::departure::display::flight(video, self, &scene);
        }
        self.take_handoff(scene.requests.handoff.as_ref(), capacity);
        Ok(Output { scene })
    }

    const fn take_handoff(
        &mut self,
        handoff: Option<&LandingHandoff>,
        capacity: types::WholeEnergy,
    ) {
        if let Some(LandingHandoff {
            health: EnergyRequest::RestoreFull,
            ..
        }) = handoff
        {
            self.health = self.health.refilled(capacity);
            self.flow = Flow::Loading(self.flow.destination());
        }
    }

    fn play_colours(
        &mut self,
        content: &data::assets::zebes::EffectContent,
        request: Option<ColourEffectRequest>,
        frame: Frame,
    ) -> Result<(), Fault> {
        let mapped = request.map(|action| match action {
            ColourEffectRequest::ReplaceActive { accent, .. } => Request::ReplaceActive(accent),
            ColourEffectRequest::CaptionBrightens(effect)
            | ColourEffectRequest::CaptionDims(effect) => Request::Start(effect),
        });
        let Colours { palette, effects } = &mut self.colours;
        effects::palette::play_cut(
            effects,
            palette,
            effects::palette::Cut {
                content,
                rules: frame.rules.effects,
                requests: Vec::from_iter(mapped),
                finished_frames: frame.cut.finished_frames(),
            },
        )
        .map_err(Fault::ColourEffect)
    }

    fn draw(
        &mut self,
        content: &Zebes,
        report: &ZebesReport,
        sprites: render::budget::Rules,
    ) -> Result<(), Fault> {
        let mut batch = NmiBatch {
            oam: self.oam,
            sprites: render::budget::Cursor::start(sprites),
            ..NmiBatch::default()
        };
        let sets = report.picture.sprite_owners().ok_or(Fault::Sprite)?;
        let requests = report
            .picture
            .sprites
            .iter()
            .map(|&intent| picture_request(content, intent))
            .collect::<Result<Vec<_>, _>>()?;
        let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
        let _ = batch
            .compose_frame(&sets, &order, &requests)
            .map_err(Fault::Sprites)?;
        self.oam = batch.oam;
        Ok(())
    }
}

fn placed_piece(
    entry: data::spritemap::SpritemapEntry,
    intent: scenes::zebes::SpriteDraw,
) -> Option<render::sprite::SpritePiece> {
    let piece = entry.wrapping_piece()?;
    let point = intent.piece_position(piece.offset);
    let offset = PieceOffset::from_plane(point.x, point.y);
    Some(render::sprite::SpritePiece { offset, ..piece })
}

fn picture_request(
    content: &Zebes,
    intent: scenes::zebes::SpriteDraw,
) -> Result<SpriteDrawRequest, Fault> {
    let map = content.art.picture(intent.picture).ok_or(Fault::Sprite)?;
    let pieces = map.entries.iter().map(|&entry| placed_piece(entry, intent));
    let figure = SpriteFigure::new(Option::from_iter(pieces).ok_or(Fault::Sprite)?, Vec::new())
        .ok_or(Fault::Sprite)?;
    let request = SpriteDrawRequest {
        colours: SpriteColours::Owner(intent.colour_owner().ok_or(Fault::Sprite)?),
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::SceneObjects,
            figure,
            Pair { x: 0, y: 0 },
            Placing::Wrapping,
        )
    };
    Ok(request)
}

fn install_pages(
    video: &mut Video,
    content: &Zebes,
    pages: scenes::zebes::content::DrawingPages,
) -> Result<(), Fault> {
    if pages == content.scene.pages {
        tiles::zebes_pages(video, &content.art).map_err(|_| Fault::Pages)
    } else {
        Err(Fault::Pages)
    }
}

impl super::frame::State {
    const fn finish_frame(&mut self) {
        self.finished_frames = types::bounded::add_words(self.finished_frames, 1)
            .value
            .get();
    }
}

#[cfg(test)]
pub(super) mod tests;
