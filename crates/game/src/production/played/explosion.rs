use data::assets::explosion::Station;
use effects::palette::Request;
use render::plane::PlaneTransform;
use render::sprite::SpriteFrame;
use rooms::NamedStart;
use scenes::explosion::state::{ExplosionStage, ExplosionState};
use scenes::explosion::{CutEnd, MapRegion, OriginOutsideRows, PublishedPicture, SceneEvent};
use serde::{Deserialize, Serialize};
use sound::MusicReply;
use types::Pair;

use crate::state::video::{NmiBatch, Oam};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    Unfinished { music: MusicReply },
    Finished { music: MusicReply, frames: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub scene: scenes::explosion::Rules,
    pub effects: effects::palette::Rules,
    pub sprites: render::budget::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        scene: scenes::explosion::Rules::SPACE_REFERENCE,
        effects: effects::palette::Rules::REFERENCE,
        sprites: render::budget::Rules::REFERENCE,
    };
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub scene: ExplosionState,
    pub destination: NamedStart,
    pub finished: u16,
    pub health: player::health::State,
    pub japanese_subtitles: bool,
    pub oam: Oam,
    pub colours: crate::production::played::zebes::Colours,
}

pub type AffinePlane = (PlaneTransform, Pair<i16>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pages {
    Station {
        map: Vec<u8>,
        graphics: Vec<u8>,
        sprites: Vec<u8>,
    },
    Ship(MapRegion, Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub events: Vec<SceneEvent>,
    pub picture: Option<SpriteFrame>,
    pub plane: Option<AffinePlane>,
    pub pages: Vec<Pages>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    ZebesFlight,
    Artwork,
    State,
    Origin(OriginOutsideRows),
    ColourEffect(effects::palette::Unsupported),
    Sprites(crate::production::sprite_budget::Refusal),
}

impl State {
    #[must_use]
    pub fn start(
        finished: u16,
        health: player::health::State,
        destination: NamedStart,
        japanese_subtitles: bool,
        colours: super::zebes::Colours,
        oam: Oam,
    ) -> Self {
        Self {
            scene: ExplosionState::begun(),
            finished,
            health,
            destination,
            japanese_subtitles,
            oam,
            colours,
        }
    }

    pub(crate) fn validate(&self, content: &Station) -> Result<(), Fault> {
        if self.destination != NamedStart::LandingSite {
            return Err(Fault::State);
        }
        effects::palette::check_state(
            &self.colours.effects,
            &content.effects,
            effects::palette::Rules::REFERENCE,
        )
        .map_err(Fault::ColourEffect)
    }

    pub(crate) fn advance(
        &mut self,
        content: &Station,
        rules: Rules,
        cut: &Cut,
    ) -> Result<Output, Fault> {
        if self.scene.stage == ExplosionStage::Complete {
            return Err(Fault::ZebesFlight);
        }
        let (completion, music, frames) = match cut {
            Cut::Unfinished { music } => (CutEnd::Unfinished, music, 0),
            Cut::Finished { frames: 0, .. } => return Err(Fault::State),
            Cut::Finished { music, frames } => (CutEnd::Finished, music, *frames),
        };
        let mut next = self.clone();
        let advance = scenes::explosion::FrameAdvance::from_cut(
            completion,
            music,
            rules.scene,
            rules.sprites,
        );
        let report = scenes::explosion::step(&mut next.scene, &content.scene, advance)
            .map_err(Fault::Origin)?;
        next.finished = next.finished.wrapping_add(u16::from(frames));
        let mut pages = Vec::new();
        let mut requests = Vec::new();
        for event in &report.events {
            next.receive(content, event, &mut pages, &mut requests)?;
        }
        next.play_colours(content, rules.effects, &requests, frames)?;
        let picture = match report.picture {
            PublishedPicture::Draws { sprite_frame, .. } => Some(sprite_frame),
            PublishedPicture::None => None,
        };
        if let Some(sprite_frame) = &picture {
            next.draw(sprite_frame)?;
        }
        let plane = report
            .plane
            .map(|transform| (transform, content.scene.pivot));
        *self = next;
        Ok(Output {
            events: report.events,
            picture,
            plane,
            pages,
        })
    }

    fn receive(
        &mut self,
        content: &Station,
        event: &SceneEvent,
        pages: &mut Vec<Pages>,
        requests: &mut Vec<Request>,
    ) -> Result<(), Fault> {
        match event {
            SceneEvent::InstallArt(id) if id == &content.scene.art => {
                pages.push(Pages::Station {
                    map: content.station_map.clone(),
                    graphics: content.plane_tiles.clone(),
                    sprites: content.sprite_tiles.clone(),
                });
            }
            SceneEvent::ReplaceSpacePalette(id) if id == &content.scene.space_palette => {
                self.colours.palette = content.palette.clone();
            }
            SceneEvent::StopColourEffects => requests.push(Request::StopAll),
            SceneEvent::StartColourEffect(effect) => requests.push(Request::Start(*effect)),
            SceneEvent::InstallMapDrawing {
                drawing,
                region: MapRegion::Upper,
            } if drawing == &content.scene.ship_front => {
                pages.push(Pages::Ship(MapRegion::Upper, content.ship_front.clone()));
            }
            SceneEvent::InstallMapDrawing {
                drawing,
                region: MapRegion::Lower,
            } if drawing == &content.scene.empty_drawing => {
                pages.push(Pages::Ship(MapRegion::Lower, content.empty_map.clone()));
            }
            SceneEvent::StartStationFlash { style, .. } if style == &content.scene.flash_style => {}
            SceneEvent::RequestMusic(_) | SceneEvent::BeginZebesFlight => {}
            SceneEvent::InstallArt(_)
            | SceneEvent::ReplaceSpacePalette(_)
            | SceneEvent::InstallMapDrawing { .. }
            | SceneEvent::StartStationFlash { .. } => return Err(Fault::Artwork),
        }
        Ok(())
    }

    fn play_colours(
        &mut self,
        content: &Station,
        rules: effects::palette::Rules,
        requests: &[Request],
        frames: u8,
    ) -> Result<(), Fault> {
        let super::zebes::Colours { palette, effects } = &mut self.colours;
        effects::palette::play_cut(
            effects,
            palette,
            effects::palette::Cut {
                content: &content.effects,
                rules,
                requests: requests,
                finished_frames: frames,
            },
        )
        .map_err(Fault::ColourEffect)
    }

    fn draw(&mut self, sprite_frame: &SpriteFrame) -> Result<(), Fault> {
        let mut batch = NmiBatch {
            oam: self.oam,
            ..NmiBatch::default()
        };
        batch
            .write_sprite_frame(sprite_frame)
            .map_err(Fault::Sprites)?;
        self.oam = batch.oam;
        Ok(())
    }
}
