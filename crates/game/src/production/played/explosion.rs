use data::assets::art::{AffineTileIndex, TileSheet};
use data::assets::explosion::{Station, StationMap};
use effects::palette::Request;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use render::plane::PlaneTransform;
use render::sprite::SpriteFrame;
use scenes::blackout::{CompletedFrames, FinishedPasses};
use scenes::explosion::state::{ExplosionStage, ExplosionState, MapDrawing};
use scenes::explosion::{
    Explosion, ExplosionRefusal, ExplosionReport, FrameAdvance, MapRegion, SceneEvent, StationState,
};
use scenes::zebes::content::SubtitleChoice;
use serde::Deserialize;
use sound::MusicReply;
use types::NamedStart;
use types::Pair;

use crate::exact::checkpoint::station::{SavedState, StoredStation};
use crate::state::video::{NmiBatch, Oam};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    Unfinished,
    Finished { music: MusicReply, frames: u8 },
}

struct CutWork<'a> {
    advance: FrameAdvance<'a>,
    frames: u8,
}

impl CutWork<'_> {
    const UNFINISHED: Self = Self {
        advance: FrameAdvance::Unfinished,
        frames: 0,
    };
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

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(from = "SavedState<StoredStation<ExplosionState, Oam, Palette, ColourEffectsState>>")]
pub struct State {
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

pub(crate) struct StationScope<'a> {
    pub content: &'a Station,
    pub rules: Rules,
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

    fn install_map(
        &mut self,
        content: &Station,
        drawing: &MapDrawing,
        region: MapRegion,
    ) -> Result<(), Fault> {
        match region {
            MapRegion::Upper if drawing == &content.scene.ship_front => {
                self.ship_page(MapRegion::Upper, &content.art.ship_front);
                Ok(())
            }
            MapRegion::Lower if drawing == &content.scene.empty_drawing => {
                self.ship_page(MapRegion::Lower, &content.art.empty_map);
                Ok(())
            }
            MapRegion::Upper | MapRegion::Lower => Err(Fault::Artwork),
        }
    }
}

impl State {
    #[must_use]
    pub const fn subtitles(&self) -> SubtitleChoice {
        self.model.carried.subtitles
    }

    pub(crate) fn validate(&self, content: &Station, rules: Rules) -> Result<(), Fault> {
        if self.model.carried.destination == NamedStart::LandingSite {
            self.model
                .validate_bursts(Some(&content.scene.tracks))
                .map_err(Fault::Scene)?;
            effects::palette::check_state(&self.model.places, &content.art.effects, rules.effects)
                .map_err(Fault::ColourEffect)
        } else {
            Err(Fault::State)
        }
    }

    pub(crate) fn advance(
        &mut self,
        StationScope { content, rules }: StationScope<'_>,
        clock: &mut super::frame::State,
        cut: &Cut,
    ) -> Result<Output, Fault> {
        if self.model.scene.stage == ExplosionStage::Complete {
            return Err(Fault::ZebesFlight);
        }
        let CutWork { advance, frames } = cut_work(cut)?;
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
        let effects = next.receive_all(content, &report.events)?;
        next.play_colour_effects(effects::palette::Cut {
            content: &content.art.effects,
            rules: rules.effects,
            requests: effects.requests,
            finished_frames: frames,
        })?;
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

    fn play_colour_effects(&mut self, cut: effects::palette::Cut<'_>) -> Result<(), Fault> {
        effects::palette::play_cut(&mut self.model.places, &mut self.model.carried.palette, cut)
            .map_err(Fault::ColourEffect)
    }

    fn receive_all(
        &mut self,
        content: &Station,
        events: &[SceneEvent],
    ) -> Result<EventEffects, Fault> {
        let mut effects = EventEffects::default();
        for event in events {
            self.receive(content, event, &mut effects)?;
        }
        Ok(effects)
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
                Ok(())
            }
            SceneEvent::ReplaceSpacePalette(id) if id == &content.scene.space_palette => {
                self.show_space_palette(content);
                Ok(())
            }
            SceneEvent::StopColourEffects => {
                effects.requests.push(Request::StopAll);
                Ok(())
            }
            &SceneEvent::StartColourEffect(effect) => {
                effects.requests.push(Request::Start(effect));
                Ok(())
            }
            SceneEvent::InstallMapDrawing { drawing, region } => {
                effects.install_map(content, drawing, *region)
            }
            SceneEvent::StartStationFlash { style, center: _ }
                if style == &content.scene.flash_style =>
            {
                Ok(())
            }
            SceneEvent::Music(_) | SceneEvent::BeginZebesFlight => Ok(()),
            SceneEvent::InstallArt(_)
            | SceneEvent::ReplaceSpacePalette(_)
            | SceneEvent::StartStationFlash {
                style: _,
                center: _,
            } => Err(Fault::Artwork),
        }
    }

    fn show_space_palette(&mut self, content: &Station) {
        self.model
            .carried
            .palette
            .as_mut()
            .clone_from(&content.art.palette);
    }

    fn draw(&mut self, sprite_frame: &SpriteFrame) -> Result<(), Fault> {
        let mut batch = NmiBatch {
            oam: self.model.carried.sprites,
            sprites: render::budget::Cursor::start(sprite_frame.rules),
            ..NmiBatch::default()
        };
        batch
            .prepare_sprite_frame(sprite_frame)
            .map_err(Fault::Sprites)?;
        self.model.carried.show_sprites(batch.oam);
        Ok(())
    }
}

fn cut_work(cut: &Cut) -> Result<CutWork<'_>, Fault> {
    match cut {
        Cut::Unfinished => Ok(CutWork::UNFINISHED),
        Cut::Finished { music, frames } => Ok(CutWork {
            advance: FrameAdvance::Finished {
                completed: CompletedFrames::new(u16::from(*frames)).ok_or(Fault::State)?,
                music,
            },
            frames: *frames,
        }),
    }
}
