use super::Rules;
use super::{Colours, Cut, Flow, Frame, SceneSeed, State};
use crate::production::played::frame::Screen;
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

const fn bare_caption(picture: PlacedPicture, hold: core::num::NonZeroU16) -> CaptionContent {
    CaptionContent {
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
    }
}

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
        star_fields: EnumMap::from_array(std::array::repeat(picture)),
        last_field: StarField::First,
    };
    let label = bare_caption(picture, hold);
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

fn standalone_flight_seed(health: player::health::State) -> SceneSeed {
    SceneSeed {
        health,
        colours: Colours {
            palette: render::Palette::BLACK,
            effects: ColourEffectsState::all_free(Rules::REFERENCE.effects.places),
        },
        oam: Oam::default(),
        subtitles: SubtitleChoice::EnglishOnly,
    }
}

fn overfull_health() -> player::health::State {
    player::health::State {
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
    }
}

#[test]
fn handoff_refill_brings_energy_above_capacity_down_and_keeps_the_rest() {
    let health = overfull_health();
    let started = State::start(standalone_flight_seed(health), NamedStart::LandingSite);
    let scene = started.scene;
    let flight = State {
        scene: scenes::zebes::ZebesState {
            stage: scenes::zebes::ZebesStage::Leaving,
            ..scene
        },
        ..started
    };
    let content = bare_content();
    let capacity = WholeEnergy::new(99).unwrap();
    let restored: State =
        canonical::from_bytes(&canonical::try_to_bytes(&flight).unwrap()).unwrap();
    for mut live in [flight, restored] {
        assert_eq!(live.validate(&content, Rules::REFERENCE), Ok(()));
        let out = finish_flight_frame(&mut live, &content, capacity);
        assert_ne!(
            out.scene.requests.handoff, None,
            "out.scene.requests.handoff must not be None"
        );
        assert_eq!(live.flow, Flow::Loading(NamedStart::LandingSite));
        assert_eq!(live.health, health.refilled(capacity));
        assert_eq!(live.validate(&content, Rules::REFERENCE), Ok(()));
    }
}

fn finish_flight_frame(live: &mut State, content: &Zebes, capacity: WholeEnergy) -> super::Output {
    let mut clock = crate::production::played::tests::clock();
    live.advance(
        Screen {
            video: &mut Video::default(),
            clock: &mut clock,
        },
        content,
        Frame {
            rules: Rules::REFERENCE,
            cut: Cut::Finished,
            capacity,
        },
    )
    .unwrap()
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
        let seeded = State::start(standalone_flight_seed(health), destination);
        let encoded = canonical::try_to_bytes(&seeded).unwrap();
        let restored: State = canonical::from_bytes(&encoded).unwrap();
        assert_eq!(restored, seeded);
        assert_eq!(restored.flow, Flow::Flight(destination));
    }
}

const fn binding(
    picture: SpritePictureRef,
    map: data::spritemap::Spritemap,
) -> data::assets::zebes::PictureBinding {
    data::assets::zebes::PictureBinding { picture, map }
}

#[test]
fn draw_requires_one_nonempty_binding_for_each_reached_picture() {
    let content = bare_content();
    let mut flight = depleted_flight();
    let sprites = Rules::REFERENCE.sprites;
    let reached = SpritePictureRef(41);
    let unused_key = SpritePictureRef(42);
    let report = two_sprite_report(&flight, &content.scene, reached);
    let valid = binding(reached, one_entry_map());
    let empty = binding(reached, data::spritemap::Spritemap::default());
    let unused = binding(unused_key, data::spritemap::Spritemap::default());
    for pictures in [
        Vec::new(),
        Vec::from_iter([empty.clone()]),
        Vec::from_iter([valid.clone(), empty.clone()]),
        Vec::from_iter([empty, valid.clone()]),
        Vec::from_iter([valid.clone(), valid.clone()]),
    ] {
        assert_eq!(
            flight.draw(&with_pictures(&content, pictures), &report, sprites),
            Err(super::Fault::Sprite)
        );
        assert_eq!(flight.oam, Oam::default());
    }
    let untouched = flight.clone();
    let first_valid = with_pictures(
        &content,
        Vec::from([valid.clone(), unused.clone(), unused.clone()]),
    );
    assert_eq!(flight.draw(&first_valid, &report, sprites), Ok(()));
    let [first, second, ..] = &flight.oam.low;
    assert_eq!([first.x, second.x], [23, 61]);
    assert_eq!([first.y, second.y], [37, 79]);
    assert_eq!([first.attributes, second.attributes], [2, 10]);
    let mut reordered = untouched;
    let last_valid = with_pictures(&content, Vec::from_iter([unused.clone(), unused, valid]));
    assert_eq!(reordered.draw(&last_valid, &report, sprites), Ok(()));
    assert_eq!(reordered.oam, flight.oam);
}

fn with_pictures(content: &Zebes, pictures: Vec<data::assets::zebes::PictureBinding>) -> Zebes {
    Zebes {
        art: data::assets::zebes::Art {
            pictures,
            ..content.art.clone()
        },
        ..content.clone()
    }
}

fn depleted_flight() -> State {
    State::start(
        standalone_flight_seed(player::health::State {
            energy: EnergyAmount::ZERO,
            pending_loss: EnergyAmount::ZERO,
            warning: Warning::Off,
            protection: ProtectionFrames::ZERO,
        }),
        NamedStart::LandingSite,
    )
}

fn two_sprite_report(
    flight: &State,
    scene: &ZebesScene,
    reached: SpritePictureRef,
) -> scenes::zebes::ZebesReport {
    let intent = scenes::zebes::report::SpriteDraw {
        which: scenes::zebes::ZebesPicture::Planet,
        picture: reached,
        palette: PaletteRef(1),
        anchor: PixelPoint { x: 23, y: 37 },
    };
    let later = scenes::zebes::report::SpriteDraw {
        which: scenes::zebes::ZebesPicture::English,
        palette: PaletteRef(5),
        anchor: PixelPoint { x: 61, y: 79 },
        ..intent
    };
    let publication = scenes::zebes::report::publish(&flight.scene, scene);
    scenes::zebes::ZebesReport {
        picture: scenes::zebes::report::ZebesPublication {
            sprites: Vec::from_iter([intent, later]),
            ..publication
        },
        requests: scenes::zebes::report::Requests::NONE,
    }
}

fn one_entry_map() -> data::spritemap::Spritemap {
    data::spritemap::Spritemap {
        entries: Vec::from_iter([data::spritemap::SpritemapEntry::default()]),
    }
}

#[test]
fn the_station_budget_reaches_the_flight_encoder() {
    use crate::production::played::departure;
    use render::budget::TableSize;
    let mut flight = depleted_flight();
    let key = SpritePictureRef(41);
    let content = with_pictures(&bare_content(), Vec::from([binding(key, one_entry_map())]));
    let report = two_sprite_report(&flight, &content.scene, key);
    let sprites = render::budget::Rules {
        slots: TableSize::new(256).unwrap(),
    };
    let rules = departure::Rules::REFERENCE.with_sprites(sprites);
    assert_eq!(rules.station.sprites, sprites);
    let before = flight.clone();
    let limit = crate::exact::sprites::Unencodable::OutsideTheTable;
    assert_eq!(
        flight.draw(&content, &report, rules.flight.sprites),
        Err(super::Fault::Sprites(
            crate::production::sprite_budget::Refusal::Unencodable(limit)
        ))
    );
    assert_eq!(flight, before);
}
