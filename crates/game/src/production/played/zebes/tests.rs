use super::Rules;
use super::{Colours, Flow, LoadDestination, State};
use crate::state::video::Oam;
use data::assets::zebes::{EffectContent, Zebes};
use enum_map::EnumMap;
use samus_health::{EnergyAmount, EnergyLoss, ProtectionFrames, Warning};
use screens_zebes::FrameAdvance;
use types::WholeEnergy;
use types::colour_effects::{ColourEffectRef, ColourEffectsState};
use types::zebes::{
    CaptionContent, CaptionHolds, DrawingPages, PageRefs, PaletteRef, PixelPoint, PlacedPicture,
    PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, SubtitleChoice,
    TileGraphicsRef, TileMapRef, ZebesScene, ZebesStage,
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
        WholeEnergy::new(99).unwrap(),
        Colours {
            palette: types::Palette([types::Colour::BLACK; types::PALETTE_SLOTS]),
            effects: ColourEffectsState::all_free(Rules::REFERENCE.effects.places),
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
            WholeEnergy::new(99).unwrap(),
            Colours {
                palette: types::Palette([types::Colour::BLACK; types::PALETTE_SLOTS]),
                effects: ColourEffectsState::all_free(Rules::REFERENCE.effects.places),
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
