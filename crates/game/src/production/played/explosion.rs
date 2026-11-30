use data::assets::explosion::Station;
use screens_explosion::{
    FrameCompletion, MapRegion, MusicBusy, OriginOutsideRows, PiecePlace, PublishedPicture,
    SceneDraw, SceneEvent,
};
use serde::{Deserialize, Serialize};
use types::Pair;
use types::explosion::{ExplosionStage, ExplosionState};
use types::sprite_budget::{Draw, Placing};
use world_palette_effects::Request;

use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::video::{NmiBatch, Oam};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Unfinished,
    Finished { music_busy: bool, frames: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub scene: screens_explosion::Rules,
    pub effects: world_palette_effects::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        scene: screens_explosion::Rules::REFERENCE,
        effects: world_palette_effects::Rules::REFERENCE,
    };
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    LandingSite,
    CeresStart,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub scene: ExplosionState,
    pub destination: Destination,
    pub finished: u16,
    pub health: samus_health::State,
    pub maximum: u16,
    pub japanese_subtitles: bool,
    pub oam: Oam,
    pub colours: crate::production::played::zebes::Colours,
}

pub type AffinePlane = (screens_flight::PlaneTransform, Pair<i16>, Pair<i16>);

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
    pub picture: PublishedPicture,
    pub plane: Option<AffinePlane>,
    pub pages: Vec<Pages>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    ZebesFlight,
    Artwork,
    State,
    Origin(OriginOutsideRows),
    ColourEffect(world_palette_effects::Unsupported),
    Sprites(crate::production::sprite_budget::Refusal),
}

impl State {
    #[must_use]
    pub fn start(
        finished: u16,
        health: samus_health::State,
        maximum: u16,
        destination: Destination,
        japanese_subtitles: bool,
        colours: super::zebes::Colours,
        oam: Oam,
    ) -> Self {
        Self {
            scene: ExplosionState::begun(),
            finished,
            health,
            maximum,
            destination,
            japanese_subtitles,
            oam,
            colours,
        }
    }

    pub(crate) fn validate(&self, content: &Station) -> Result<(), Fault> {
        if self.destination != Destination::LandingSite || self.maximum > i16::MAX.cast_unsigned() {
            return Err(Fault::State);
        }
        world_palette_effects::check_state(
            &self.colours.effects,
            &content.effects,
            world_palette_effects::Rules::REFERENCE,
        )
        .map_err(Fault::ColourEffect)
    }

    pub(crate) fn advance(
        &mut self,
        content: &Station,
        rules: Rules,
        cut: Cut,
    ) -> Result<Output, Fault> {
        if self.scene.stage == ExplosionStage::Complete {
            return Err(Fault::ZebesFlight);
        }
        let (completion, music, frames) = match cut {
            Cut::Unfinished => (FrameCompletion::Stalled, MusicBusy(false), 0),
            Cut::Finished { frames: 0, .. } => return Err(Fault::State),
            Cut::Finished { music_busy, frames } => {
                (FrameCompletion::Finished, MusicBusy(music_busy), frames)
            }
        };
        let mut next = self.clone();
        let report = screens_explosion::step(
            &mut next.scene,
            completion,
            music,
            &content.scene,
            rules.scene,
        )
        .map_err(Fault::Origin)?;
        next.finished = next.finished.wrapping_add(u16::from(frames));
        let mut pages = Vec::new();
        let mut requests = Vec::new();
        for event in &report.events {
            next.receive(content, event, &mut pages, &mut requests)?;
        }
        next.play_colours(content, rules.effects, &requests, frames)?;
        let plane = match &report.picture {
            PublishedPicture::Draws(draws) => {
                next.draw(content, draws)?;
                Some(next.plane(content)?)
            }
            PublishedPicture::None => None,
        };
        *self = next;
        Ok(Output {
            events: report.events,
            picture: report.picture,
            plane,
            pages,
        })
    }

    fn plane(&self, content: &Station) -> Result<AffinePlane, Fault> {
        use types::flight::{Angle, Plane, Zoom, whole_pixels};
        let pose = self.scene.pose;
        let plane = Plane {
            angle: Angle(pose.angle.0),
            zoom: Zoom::new(pose.zoom.0).ok_or(Fault::State)?,
            position: Pair {
                x: std::num::Wrapping(pose.scroll.x.0.cast_unsigned()),
                y: std::num::Wrapping(pose.scroll.y.0.cast_unsigned()),
            },
        };
        Ok((
            screens_flight::transform(&plane),
            whole_pixels(plane.position),
            content.scene.pivot,
        ))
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
            SceneEvent::RequestMusic { .. } | SceneEvent::BeginZebesFlight => {}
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
        rules: world_palette_effects::Rules,
        requests: &[Request],
        frames: u8,
    ) -> Result<(), Fault> {
        let super::zebes::Colours { palette, effects } = &mut self.colours;
        world_palette_effects::play_cut(effects, &content.effects, rules, requests, frames, palette)
            .map_err(Fault::ColourEffect)
    }

    fn draw(&mut self, content: &Station, draws: &[SceneDraw]) -> Result<(), Fault> {
        let mut batch = NmiBatch {
            oam: self.oam,
            ..NmiBatch::default()
        };
        batch.clear_high_oam();
        for draw in draws {
            let Draw::Capped(_) = draw.budget() else {
                return Err(Fault::Artwork);
            };
            batch
                .draw_sprites(Placing::Capped, &encoded(content, draw)?)
                .map_err(Fault::Sprites)?;
        }
        batch.finalise_oam();
        self.oam = batch.oam;
        Ok(())
    }
}

fn encoded(content: &Station, draw: &SceneDraw) -> Result<SpriteDraw, Fault> {
    let (_, map) = content
        .drawings
        .iter()
        .find(|(reference, _)| reference == &draw.drawing)
        .ok_or(Fault::Artwork)?;
    let (_, group) = content
        .colours
        .iter()
        .find(|(colours, _)| colours == &draw.colours)
        .ok_or(Fault::Artwork)?;
    if map.entries.len() != draw.pieces.len() {
        return Err(Fault::Artwork);
    }
    let mut sprite = SpriteDraw::default();
    for (entry, place) in map.entries.iter().zip(&draw.pieces) {
        let mut look = entry.attributes;
        look.palette = *group;
        sprite.pieces.push(SpritePiece {
            at: match *place {
                PiecePlace::Shown { column, row } => Pair {
                    x: column.get(),
                    y: i32::from(row.get()),
                },
                PiecePlace::Hidden => crate::exact::oam::PARKED,
            },
            look,
            placing: intent::Placing::Mapped(entry.size),
        });
    }
    Ok(sprite)
}
