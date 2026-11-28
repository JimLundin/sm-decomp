//! The station cinematic after the elevator's blackout, including its settled drawing outputs.

use canonical::{
    Canonical,
    model::{Model, Pinned},
};
use data::assets::explosion::Station;
use screens_explosion::{
    FrameCompletion, MapRegion, OriginOutsideRows, PiecePlace, SceneDraw, SceneEvent,
};
use types::Pair;
use types::explosion::{ExplosionStage, ExplosionState};
use types::sprite_budget::{Draw, Placing};
use world_palette_effects::Request;

use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::owned::ColourEffectsPin;
use crate::state::video::{Colour, NmiBatch, Oam};

/// The complete clean scene's checkpoint representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenePin;
impl Pinned for ScenePin {
    type State = ExplosionState;
    const NAME: &'static str = "production-station-explosion";
    const SHAPE: u64 = 0x0378_5035_0A22_E6BB;
}

/// Independently scheduled completion and the post-service music reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// The scene work is still underway.
    Unfinished,
    /// Work finished, with the audio service's current busy reply.
    Finished {
        /// A song request still waits in the queue.
        music_busy: bool,
        /// T1's count of the frames the cut finished, 1 or more. How many a cut takes is T1's
        /// (#1049); until T1 models it, the caller observes it.
        frames: u8,
    },
}

struct Music(Cut);
impl screens_explosion::MusicService for Music {
    fn music_busy(&self) -> bool {
        matches!(
            self.0,
            Cut::Finished {
                music_busy: true,
                ..
            }
        )
    }
}

/// The rules of the station's scene and of the colour effects it requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The station's scene.
    pub scene: screens_explosion::Rules,
    /// The colour effects.
    pub effects: world_palette_effects::Rules,
}

impl Rules {
    /// The original game's settings.
    pub const REFERENCE: Self = Self {
        scene: screens_explosion::Rules::REFERENCE,
        effects: world_palette_effects::Rules::REFERENCE,
    };
}

/// Destination carried from the elevator through both cinematics.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    /// The marked station at the Landing Site.
    LandingSite,
    /// The station marking the beginning of Ceres.
    CeresStart,
}

/// The complete scene and the receiving owners carried from the elevator.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The clean model's whole state.
    pub scene: Model<ScenePin>,
    /// Destination selected by the incoming scheduler.
    pub destination: Destination,
    /// Number of completed frames.
    pub finished: u16,
    /// Health crossing the station and flight.
    pub health: Model<crate::production::health_tail::HealthPin>,
    /// Energy capacity.
    pub maximum: u16,
    /// Options selecting the flight's caption.
    pub japanese_subtitles: bool,
    /// The display's colours, including the navigation lights.
    pub palette: [Colour; 256],
    /// The published sprite buffer.
    pub oam: Oam,
    /// The colour effects' complete State: the places of the running effects.
    pub effects: Model<ColourEffectsPin>,
}

/// Exact drawing regions published on a settled transfer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pages {
    /// Complete mode 7 map and graphics, followed by the installed sprite tiles.
    Station {
        /// The low byte of each mode 7 word.
        map: Vec<u8>,
        /// The high byte of each mode 7 word.
        graphics: Vec<u8>,
        /// Sprite VRAM after the common graphics overlay.
        sprites: Vec<u8>,
    },
    /// One of the two regions replaced at breakup.
    Ship(MapRegion, Vec<u8>),
}

/// Publications during this cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// Ordered requests from the scene to its consumers.
    pub events: Vec<SceneEvent>,
    /// The clean model's sprite draws, first in front.
    pub draws: Vec<SceneDraw>,
    /// The published affine matrix, scroll and pivot.
    pub plane: Option<(screens_flight::PlaneTransform, Pair<i16>, Pair<i16>)>,
    /// Ordered settled writes to drawing memory.
    pub pages: Vec<Pages>,
}

/// An unavailable consumer or invalid admitted state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The following flight must take over the next dispatched cut.
    ZebesFlight,
    /// The consumed drawing or palette is unavailable.
    Artwork,
    /// A restored scene is inconsistent with its scheduler or content.
    State,
    /// The scene refused the step: a draw's origin would leave rows 0 to 255.
    Origin(OriginOutsideRows),
    /// The colour effects refused the cut's requests or their State.
    ColourEffect(world_palette_effects::Unsupported),
    /// The palette holds a word that is not a colour.
    Palette,
    /// The sprite budget can't place a drawing.
    Sprites(crate::production::sprite_budget::Refusal),
}

impl State {
    /// Accept the elevator's completed save and blackout for a Landing Site destination, with
    /// the colour effects running at the hand-off.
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
        let super::zebes::Colours { palette, effects } = colours;
        Self {
            scene: Model(ExplosionState::begun()),
            finished,
            health: Model(health),
            maximum,
            destination,
            japanese_subtitles,
            palette,
            oam,
            effects: Model(effects),
        }
    }

    pub(crate) fn validate(&self, content: &Station) -> Result<(), Fault> {
        if self.destination != Destination::LandingSite || self.maximum > i16::MAX.cast_unsigned() {
            return Err(Fault::State);
        }
        // A cut with no requests and no finished frame changes nothing; the model checks the
        // carried State whole before it would.
        let mut effects = self.effects.0.clone();
        let mut palette = self.clean_palette()?;
        world_palette_effects::play_cut(
            &mut effects,
            &content.effects,
            world_palette_effects::Rules::REFERENCE,
            &[],
            0,
            &mut palette,
        )
        .map_err(Fault::ColourEffect)
    }

    pub(crate) fn advance(
        &mut self,
        content: &Station,
        rules: Rules,
        cut: Cut,
    ) -> Result<Output, Fault> {
        if self.scene.0.stage == ExplosionStage::Complete {
            return Err(Fault::ZebesFlight);
        }
        let (completion, frames) = match cut {
            Cut::Unfinished => (FrameCompletion::Stalled, 0),
            Cut::Finished { frames: 0, .. } => return Err(Fault::State),
            Cut::Finished { frames, .. } => (FrameCompletion::Finished, frames),
        };
        let mut next = self.clone();
        let report = screens_explosion::step(
            &mut next.scene.0,
            completion,
            &Music(cut),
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
        if completion == FrameCompletion::Finished
            && !matches!(next.scene.0.stage, ExplosionStage::Pending(_))
        {
            next.draw(content, &report.draws)?;
        }
        let plane = if matches!(next.scene.0.stage, ExplosionStage::Pending(_)) {
            None
        } else {
            use types::flight::{Angle, Plane, Zoom, whole_pixels};
            let pose = next.scene.0.pose;
            let plane = Plane {
                angle: Angle(pose.angle.0),
                zoom: Zoom::new(pose.zoom.0).ok_or(Fault::State)?,
                position: Pair {
                    x: std::num::Wrapping(pose.scroll.x.0.cast_unsigned()),
                    y: std::num::Wrapping(pose.scroll.y.0.cast_unsigned()),
                },
            };
            Some((
                screens_flight::transform(&plane),
                whole_pixels(plane.position),
                content.scene.pivot,
            ))
        };
        *self = next;
        Ok(Output {
            events: report.events,
            draws: report.draws,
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
                self.palette = content.palette.map(Colour);
            }
            SceneEvent::StopColourEffects => requests.push(Request::StopAll),
            SceneEvent::StartColourEffect(effect) if effect == &content.scene.navigation_light => {
                requests.push(Request::Start(content.navigation_light));
            }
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
            | SceneEvent::StartColourEffect(_)
            | SceneEvent::InstallMapDrawing { .. }
            | SceneEvent::StartStationFlash { .. } => return Err(Fault::Artwork),
        }
        Ok(())
    }

    /// Hands the cut's colour effect requests and finished frames to the colour effects, which
    /// write the carried palette.
    fn play_colours(
        &mut self,
        content: &Station,
        rules: world_palette_effects::Rules,
        requests: &[Request],
        frames: u8,
    ) -> Result<(), Fault> {
        let mut palette = self.clean_palette()?;
        world_palette_effects::play_cut(
            &mut self.effects.0,
            &content.effects,
            rules,
            requests,
            frames,
            &mut palette,
        )
        .map_err(Fault::ColourEffect)?;
        for (slot, colour) in self.palette.iter_mut().zip(palette.0) {
            *slot = Colour(colour.bits());
        }
        Ok(())
    }

    fn clean_palette(&self) -> Result<types::Palette, Fault> {
        let mut palette = types::Palette([types::Colour::BLACK; types::PALETTE_SLOTS]);
        for (slot, colour) in palette.0.iter_mut().zip(&self.palette) {
            *slot = types::Colour::new(colour.0).ok_or(Fault::Palette)?;
        }
        Ok(palette)
    }

    /// Encodes the scene's draws, in its order, each placed as the sprite budget answers.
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

/// One draw's pieces as the encoder writes them: each piece's tile, size and flips from the
/// drawing, its colour group from the draw's colours, at the place the scene gives it.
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
