//! The production flight to Zebes, from the station blackout to the Landing Site load request.

use canonical::{
    Canonical,
    model::{Model, Pinned},
};
use data::assets::zebes::Zebes;
use screens_zebes::{ColourEffectRequest, FrameAdvance, FrameReport, Handoff, RestoreFullEnergy};
use types::colour_effects::ColourEffectsState;
use types::zebes::{SubtitleChoice, ZebesStage, ZebesState};
use world_palette_effects::Request;

use crate::intent::SpriteDraw;
use crate::state::owned::ColourEffectsPin;
use crate::state::video::{Colour, NmiBatch, Oam};
use types::Pair;
use types::sprite_budget::Placing;

/// Canonical representation of the complete clean flight owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenePin;

impl Pinned for ScenePin {
    type State = ZebesState;
    const NAME: &'static str = "production-zebes-scene";
    const SHAPE: u64 = 0x9197_892A_716D_DFAC;
}

/// Destination held by the scheduler before the room loader selects an entrance.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadDestination {
    /// The Landing Site cutscene station on Zebes.
    LandingSite,
    /// The station where a new game starts on Ceres.
    CeresStart,
}

/// Pending scheduler work and its carried destination.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// The flight is still running.
    Flight(LoadDestination),
    /// The scene has published its load request.
    Loading(LoadDestination),
}

impl Flow {
    /// The context the room loader will read.
    #[must_use]
    pub const fn destination(self) -> LoadDestination {
        match self {
            Self::Flight(destination) | Self::Loading(destination) => destination,
        }
    }
}

/// The rules of the flight's scene and of the colour effects it requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The flight's scene.
    pub scene: screens_zebes::Rules,
    /// The colour effects.
    pub effects: world_palette_effects::Rules,
}

impl Rules {
    /// The original game's settings.
    pub const REFERENCE: Self = Self {
        scene: screens_zebes::Rules::REFERENCE,
        effects: world_palette_effects::Rules::REFERENCE,
    };
}

/// The colours the flight receives: the screen's palette and the colour effects running on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colours {
    /// The published palette.
    pub palette: [Colour; types::PALETTE_SLOTS],
    /// The colour effects' places.
    pub effects: ColourEffectsState,
}

/// Complete carried scene, colour effects, drawing and receiving owners through the hand-off.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The complete F4 model state.
    pub scene: Model<ScenePin>,
    /// What the scheduler will dispatch.
    pub flow: Flow,
    /// The scheduler's carried count of finished work.
    pub finished: u16,
    /// Complete carried Health, including its energy and protection.
    pub health: Model<crate::production::health_tail::HealthPin>,
    /// The stored energy capacity.
    pub maximum: u16,
    /// Current published palette.
    pub palette: [Colour; 256],
    /// The current sprite buffer.
    pub oam: Oam,
    japanese_subtitles: bool,
    /// The colour effects' complete State: the places of the running effects.
    pub effects: Model<ColourEffectsPin>,
}

/// Fresh scene and consumer outputs for one cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// F4's complete publication and owner requests.
    pub scene: FrameReport,
    /// The three ordered writes installed by the drawing owner on setup.
    pub pages: Option<Box<Pages>>,
}

/// Resolved drawing writes. The affine map writes only the low byte of each cell word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pages {
    /// Rear ship map, addressed in Mode 7 map-cell order.
    pub ship_map: Vec<u8>,
    /// Mode 7 graphics shared with the preceding scene and kept installed.
    pub inherited_ship_tiles: Vec<u8>,
    /// The flat page's tile words.
    pub flat_map: Vec<u16>,
    /// Graphics words used by the flat page and sprites.
    pub zebes_tiles: Vec<u16>,
}

/// The dependencies that can stop the flight recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The requested drawing pages are absent or differ from the imported references.
    Pages,
    /// The requested picture or its palette is absent.
    Sprite,
    /// The sprite budget can't place a picture.
    Sprites(crate::production::sprite_budget::Refusal),
    /// The colour effects refused the cut's requests or their State.
    ColourEffect(world_palette_effects::Unsupported),
    /// The palette holds a word that is not a colour.
    Palette,
    /// The flight cannot start with this loading context.
    Destination(LoadDestination),
    /// The scene's references or inherited state do not match the admitted recipe.
    State,
    /// The next scheduled frame needs the Landing Site loader.
    LandingSiteLoader,
}

impl State {
    /// Accept the station's blank hand-off, carrying energy, colours and the running colour
    /// effects unchanged.
    #[must_use]
    pub fn start(
        finished: u16,
        health: samus_health::State,
        maximum: u16,
        colours: Colours,
        oam: Oam,
        subtitles: SubtitleChoice,
        destination: LoadDestination,
    ) -> Self {
        let Colours { palette, effects } = colours;
        Self {
            scene: Model(ZebesState::pending()),
            flow: Flow::Flight(destination),
            finished,
            health: Model(health),
            maximum,
            palette,
            oam,
            japanese_subtitles: subtitles == SubtitleChoice::WithJapanese,
            effects: Model(effects),
        }
    }

    /// The carried caption option used by the flight.
    #[must_use]
    pub const fn subtitles_enabled(&self) -> bool {
        self.japanese_subtitles
    }

    pub(crate) fn validate(&self, content: &Zebes) -> Result<(), Fault> {
        if self.flow.destination() != LoadDestination::LandingSite {
            return Err(Fault::Destination(self.flow.destination()));
        }
        if matches!(self.flow, Flow::Loading(_)) != (self.scene.0.stage == ZebesStage::Complete)
            || samus_health::WholeEnergy::new(self.maximum).is_none()
        {
            return Err(Fault::State);
        }
        // A cut with no requests and no finished frame changes nothing; the model checks the
        // carried State whole before it would. No request reads the rules.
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

    /// Advance the scheduled flight and publish the model, palette, sprite and hand-off outputs.
    ///
    /// # Errors
    /// The loader is outside this recipe. Missing consumer content rejects the frame.
    pub(crate) fn advance(
        &mut self,
        content: &Zebes,
        rules: Rules,
        cut: FrameAdvance,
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
        let scene = screens_zebes::step(
            &mut self.scene.0,
            &content.scene,
            rules.scene,
            subtitles,
            cut,
        );
        self.play_colours(content, rules.effects, scene.requests.colour_effect, cut)?;
        if cut == FrameAdvance::Finished {
            self.finished = self.finished.wrapping_add(1);
            self.draw(content, &scene)?;
        }
        if let Some(Handoff {
            health: RestoreFullEnergy,
            ..
        }) = scene.requests.handoff
        {
            let capacity = samus_health::WholeEnergy::new(self.maximum).ok_or(Fault::State)?;
            self.health.0 = self.health.0.refilled(capacity);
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

    /// Hands the cut's colour effect request and finished frame to the colour effects, which
    /// write the carried palette.
    fn play_colours(
        &mut self,
        content: &Zebes,
        rules: world_palette_effects::Rules,
        request: Option<ColourEffectRequest>,
        cut: FrameAdvance,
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
        let frames = u8::from(cut == FrameAdvance::Finished);
        let mut palette = self.clean_palette()?;
        world_palette_effects::play_cut(
            &mut self.effects.0,
            &content.effects,
            rules,
            &requests,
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
                // Preserve OAM slots and move out-of-range pieces outside the visible picture.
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
    /// Install the flight's three drawing writes in live VRAM. Shared ship graphics are inherited.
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
mod tests {
    use super::Rules;
    use super::{Colours, Flow, LoadDestination, State};
    use crate::state::video::{Colour, Oam};
    use data::assets::zebes::{EffectContent, Zebes};
    use enum_map::EnumMap;
    use samus_health::{EnergyAmount, EnergyLoss, ProtectionFrames, Warning, WholeEnergy};
    use screens_zebes::FrameAdvance;
    use types::colour_effects::ColourEffectsState;
    use types::zebes::{
        CaptionContent, CaptionHolds, ColourEffectRef, DrawingPages, PageRefs, PaletteRef,
        PixelPoint, PlacedPicture, PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField,
        SubtitleChoice, TileGraphicsRef, TileMapRef, ZebesScene, ZebesStage,
    };

    /// Content with nothing to draw or fade: the hand-off cut reads none of it.
    fn bare_content() -> Zebes {
        let picture = PlacedPicture {
            picture: SpritePictureRef(0),
            palette: PaletteRef(0),
            anchor: PixelPoint { x: 0, y: 0 },
        };
        let page = PageRefs {
            map: TileMapRef(0),
            graphics: TileGraphicsRef(0),
        };
        let hold = core::num::NonZeroU16::MIN;
        let pages = DrawingPages {
            flat: page,
            ship: page,
            ship_origin: PixelPoint { x: 0, y: 0 },
            sprite_graphics: SpriteGraphicsRef(0),
        };
        let pictures = PlanetPictures {
            planet: picture,
            star_fields: EnumMap::from_fn(|_| picture),
            last_field: StarField::First,
        };
        let label = CaptionContent {
            english: picture,
            japanese: None,
            holds: CaptionHolds {
                hidden_lead: hold,
                english_lead: hold,
                full_caption: hold,
                fading_caption: hold,
            },
            brightening: ColourEffectRef(0),
            dimming: ColourEffectRef(0),
        };
        Zebes {
            scene: ZebesScene {
                pages,
                planet: pictures,
                caption: label,
                engine_accent: ColourEffectRef(0),
            },
            ship_map: Vec::new(),
            ship_tiles: Vec::new(),
            flat_map: Vec::new(),
            zebes_tiles: Vec::new(),
            pictures: Vec::new(),
            effects: EffectContent::new(),
            navigation_light: ColourEffectRef(0),
        }
    }

    #[test]
    fn handoff_refill_brings_energy_above_capacity_down_and_keeps_the_rest() {
        let health = samus_health::State {
            energy: EnergyAmount {
                whole: WholeEnergy::new(100).unwrap(),
                fraction: 0x1234,
            },
            pending_loss: EnergyLoss {
                whole: WholeEnergy::new(2).unwrap(),
                fraction: 0x0800,
            },
            warning: Warning::On,
            protection: ProtectionFrames::new(5).unwrap(),
        };
        let mut flight = State::start(
            0,
            health,
            99,
            Colours {
                palette: [Colour(0); 256],
                effects: ColourEffectsState::all_free(),
            },
            Oam::default(),
            SubtitleChoice::EnglishOnly,
            LoadDestination::LandingSite,
        );
        flight.scene.0.stage = ZebesStage::Leaving;
        let content = bare_content();
        assert_eq!(flight.validate(&content), Ok(()));

        let out = flight
            .advance(&content, Rules::REFERENCE, FrameAdvance::Finished)
            .unwrap();
        assert!(out.scene.requests.handoff.is_some());
        assert_eq!(flight.flow, Flow::Loading(LoadDestination::LandingSite));
        assert_eq!(
            flight.health.0,
            samus_health::State {
                energy: EnergyAmount {
                    whole: WholeEnergy::new(99).unwrap(),
                    ..health.energy
                },
                ..health
            }
        );
        assert_eq!(flight.validate(&content), Ok(()));
    }

    #[test]
    fn distinct_seed_contexts_survive_checkpoint_encoding() {
        let health = samus_health::State {
            energy: EnergyAmount::ZERO,
            pending_loss: EnergyLoss::ZERO,
            warning: Warning::Off,
            protection: ProtectionFrames::ZERO,
        };
        for destination in [LoadDestination::LandingSite, LoadDestination::CeresStart] {
            let seeded = State::start(
                0,
                health,
                99,
                Colours {
                    palette: [Colour(0); 256],
                    effects: ColourEffectsState::all_free(),
                },
                Oam::default(),
                SubtitleChoice::EnglishOnly,
                destination,
            );
            let encoded = canonical::to_bytes(&seeded);
            let restored: State = canonical::from_bytes(&encoded).unwrap();
            assert_eq!(restored.flow, Flow::Flight(destination));
        }
    }
}
