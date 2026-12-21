use super::Rules;
use super::{Colours, Cut, Flow, Frame, SceneSeed, State};
use crate::state::video::{Oam, Video};
use data::assets::zebes::{EffectContent, Zebes};
use enum_map::EnumMap;
use player::health::{EnergyAmount, ProtectionFrames, Warning};
use render::colour_effects::{ColourEffectRef, ColourEffectsState};
use scenes::zebes::content::{
    CaptionContent, CaptionHolds, DrawingPages, PageRefs, PaletteRef, PixelPoint, PlacedPicture,
    PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, SubtitleChoice,
    TileGraphicsRef, TileMapRef, ZebesScene,
};
use types::NamedStart;
use types::WholeEnergy;

pub(in crate::production::played) fn bare_content() -> Zebes {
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
        art: data::assets::zebes::Art {
            ship_map: Vec::new(),
            flat_map: Vec::new(),
            zebes_tiles: data::assets::art::TileSheet::default(),
            pictures: Vec::new(),
            effects: EffectContent::new(),
            navigation_light: ColourEffectRef(0),
        },
    }
}

#[test]
fn handoff_refill_brings_energy_above_capacity_down_and_keeps_the_rest() {
    let health = player::health::State {
        energy: EnergyAmount {
            whole: WholeEnergy::new(100).unwrap(),
            fraction: 0x1234,
        },
        pending_loss: EnergyAmount {
            whole: WholeEnergy::new(2).unwrap(),
            fraction: 0x0800,
        },
        warning: Warning::On,
        protection: ProtectionFrames::new(5).unwrap(),
    };
    let mut flight = State::start(
        SceneSeed {
            health,
            colours: Colours {
                palette: render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]),
                effects: ColourEffectsState::all_free(Rules::REFERENCE.effects.places),
            },
            oam: Oam::default(),
            subtitles: SubtitleChoice::EnglishOnly,
        },
        NamedStart::LandingSite,
    );
    flight.scene.stage = scenes::zebes::ZebesStage::Leaving;
    let content = bare_content();
    let capacity = WholeEnergy::new(99).unwrap();
    let restored: State =
        canonical::from_bytes(&canonical::try_to_bytes(&flight).unwrap()).unwrap();
    for mut live in [flight, restored] {
        let mut clock = crate::production::played::tests::clock();
        assert_eq!(live.validate(&content), Ok(()));
        let out = live
            .advance(
                (&mut Video::default(), &content),
                (
                    Frame {
                        rules: Rules::REFERENCE,
                        cut: Cut::Finished,
                    },
                    &mut clock,
                ),
                capacity,
            )
            .unwrap();
        assert!(out.scene.requests.handoff.is_some());
        assert_eq!(live.flow, Flow::Loading(NamedStart::LandingSite));
        assert_eq!(live.health, health.refilled(capacity));
        assert_eq!(live.validate(&content), Ok(()));
    }
}

#[test]
fn distinct_seed_contexts_survive_checkpoint_encoding() {
    let health = player::health::State {
        energy: EnergyAmount::ZERO,
        pending_loss: EnergyAmount::ZERO,
        warning: Warning::Off,
        protection: ProtectionFrames::ZERO,
    };
    for destination in [NamedStart::LandingSite, NamedStart::StationStart] {
        let seeded = State::start(
            SceneSeed {
                health,
                colours: Colours {
                    palette: render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]),
                    effects: ColourEffectsState::all_free(Rules::REFERENCE.effects.places),
                },
                oam: Oam::default(),
                subtitles: SubtitleChoice::EnglishOnly,
            },
            destination,
        );
        let encoded = canonical::try_to_bytes(&seeded).unwrap();
        let restored: State = canonical::from_bytes(&encoded).unwrap();
        assert_eq!(restored, seeded);
        assert_eq!(restored.flow, Flow::Flight(destination));
    }
}
