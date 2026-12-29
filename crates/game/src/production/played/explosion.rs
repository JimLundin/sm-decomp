use data::assets::art::{AffineTileIndex, TileSheet};
use data::assets::explosion::{Station, StationMap};
use effects::palette::Request;
use render::plane::PlaneTransform;
use render::sprite::SpriteFrame;
use scenes::blackout::{CompletedFrames, FinishedPasses};
use scenes::explosion::state::ExplosionStage;
use scenes::explosion::{
    Explosion, ExplosionRefusal, ExplosionReport, FrameAdvance, MapRegion, SceneEvent, StationState,
};
use scenes::zebes::content::SubtitleChoice;
use serde::{Deserialize, Serialize};
use sound::MusicReply;
use types::NamedStart;
use types::Pair;

use crate::state::video::{NmiBatch, Oam};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    Unfinished,
    Finished { music: MusicReply, frames: u8 },
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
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
    #[serde(with = "crate::exact::checkpoint::station")]
    pub model: StationState<player::health::State, Oam>,
}

pub struct AffinePlane {
    pub transform: PlaneTransform,
    pub pivot: Pair<i16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pages {
    Station {
        map: StationMap,
        graphics: TileSheet,
        sprites: TileSheet,
    },
    Ship(MapRegion, Vec<AffineTileIndex>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub scene: ExplosionReport,
    pub pages: Vec<Pages>,
    pivot: Pair<i16>,
}

impl Output {
    #[must_use]
    pub fn plane(&self) -> Option<AffinePlane> {
        self.scene.picture.as_ref().map(|picture| AffinePlane {
            transform: picture.plane,
            pivot: self.pivot,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    ZebesFlight,
    Artwork,
    State,
    Scene(ExplosionRefusal),
    ColourEffect(effects::palette::Unsupported),
    Sprites(crate::production::sprite_budget::Refusal),
}

#[derive(Default)]
struct EventEffects {
    pages: Vec<Pages>,
    requests: Vec<Request>,
}

impl EventEffects {
    fn station_pages(&mut self, art: &data::assets::explosion::Art) {
        self.pages.push(Pages::Station {
            map: art.station_map.clone(),
            graphics: art.plane_tiles.clone(),
            sprites: art.sprite_tiles.clone(),
        });
    }

    fn ship_page(&mut self, region: MapRegion, map: &[AffineTileIndex]) {
        self.pages.push(Pages::Ship(region, map.to_vec()));
    }
}

impl State {
    #[must_use]
    pub const fn subtitles(&self) -> SubtitleChoice {
        self.model.carried.subtitles
    }

    pub(crate) fn validate(&self, content: &Station, rules: Rules) -> Result<(), Fault> {
        let NamedStart::LandingSite = self.model.carried.destination else {
            return Err(Fault::State);
        };
        self.model
            .validate_bursts(Some(&content.scene.tracks))
            .map_err(Fault::Scene)?;
        effects::palette::check_state(&self.model.places, &content.art.effects, rules.effects)
            .map_err(Fault::ColourEffect)
    }

    const fn in_flight(&self) -> Result<(), Fault> {
        match self.model.scene.stage {
            ExplosionStage::Complete => Err(Fault::ZebesFlight),
            ExplosionStage::Pending(_)
            | ExplosionStage::WaitingForMusic
            | ExplosionStage::Revealing
            | ExplosionStage::Station
            | ExplosionStage::Departing
            | ExplosionStage::Holding(_)
            | ExplosionStage::Dimming => Ok(()),
        }
    }

    pub(crate) fn advance(
        &mut self,
        content: &Station,
        (rules, clock): (Rules, &mut super::frame::State),
        cut: &Cut,
    ) -> Result<Output, Fault> {
        self.in_flight()?;
        let (advance, frames) = match cut {
            Cut::Unfinished => (FrameAdvance::Unfinished, 0),
            &Cut::Finished { ref music, frames } => (
                FrameAdvance::Finished {
                    completed: CompletedFrames::new(u16::from(frames)).ok_or(Fault::State)?,
                    music,
                },
                frames,
            ),
        };
        let mut next = self.clone();
        let mut finished = FinishedPasses(clock.finished_frames);
        let explosion = Explosion {
            scene: &content.scene,
            rules: rules.scene,
            sprite_budget: rules.sprites,
        };
        let report = explosion
            .step(&mut next.model, &mut finished, advance)
            .map_err(Fault::Scene)?;
        let mut effects = EventEffects::default();
        for event in &report.events {
            next.receive(content, event, &mut effects)?;
        }
        effects::palette::play_cut(
            &mut next.model.places,
            &mut next.model.carried.palette,
            effects::palette::Cut {
                content: &content.art.effects,
                rules: rules.effects,
                requests: &effects.requests,
                finished_frames: frames,
            },
        )
        .map_err(Fault::ColourEffect)?;
        if let Some(picture) = &report.picture {
            next.draw(&picture.sprite_frame)?;
        }
        clock.finish_passes(finished);
        *self = next;
        Ok(Output {
            scene: report,
            pivot: content.scene.pivot,
            pages: effects.pages,
        })
    }

    fn receive(
        &mut self,
        content: &Station,
        event: &SceneEvent,
        effects: &mut EventEffects,
    ) -> Result<(), Fault> {
        match event {
            SceneEvent::InstallArt(id) if id == &content.scene.art => {
                effects.station_pages(&content.art);
            }
            SceneEvent::ReplaceSpacePalette(id) if id == &content.scene.space_palette => {
                self.model
                    .carried
                    .palette
                    .as_mut()
                    .clone_from(&content.art.palette);
            }
            SceneEvent::StopColourEffects => effects.requests.push(Request::StopAll),
            &SceneEvent::StartColourEffect(effect) => effects.requests.push(Request::Start(effect)),
            SceneEvent::InstallMapDrawing {
                drawing,
                region: MapRegion::Upper,
            } if drawing == &content.scene.ship_front => {
                effects.ship_page(MapRegion::Upper, &content.art.ship_front);
            }
            SceneEvent::InstallMapDrawing {
                drawing,
                region: MapRegion::Lower,
            } if drawing == &content.scene.empty_drawing => {
                effects.ship_page(MapRegion::Lower, &content.art.empty_map);
            }
            SceneEvent::StartStationFlash { style, .. } if style == &content.scene.flash_style => {}
            SceneEvent::Music(_) | SceneEvent::BeginZebesFlight => {}
            SceneEvent::InstallArt(_)
            | SceneEvent::ReplaceSpacePalette(_)
            | SceneEvent::InstallMapDrawing { .. }
            | SceneEvent::StartStationFlash { .. } => return Err(Fault::Artwork),
        }
        Ok(())
    }

    fn draw(&mut self, sprite_frame: &SpriteFrame) -> Result<(), Fault> {
        let mut batch = NmiBatch {
            oam: self.model.carried.sprites,
            ..NmiBatch::default()
        };
        batch
            .write_sprite_frame(sprite_frame)
            .map_err(Fault::Sprites)?;
        self.model.carried.sprites = batch.oam;
        Ok(())
    }
}
