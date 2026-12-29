#![cfg(test)]

use core::convert::Infallible;
use std::collections::BTreeMap;

use scenes::clip;
use scenes::discovery::scene::{
    DiscoveryScene, DrawingRef, DropletContent, FragmentContent, PaletteRef, PictureShow,
    ShellPictures, SpriteRef, Track,
};
use scenes::discovery::state::{
    BabyMotion, Coord, DiscoveryOrder, DiscoveryState, Egg, Hatchling, Offset, Pulse, Slime, Speed,
};
use scenes::discovery::{
    Cut, CutEnd, DiscoveryRoom, Encounter, Figure, PictureGroup, Publication, RoomView,
};
use serde::Deserialize;
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectDisposition, EffectOccasion, EffectOffer,
    EffectSender, OfferCurrent, SoundGroup,
};
use types::Pair;
use types::program::clip::show;
use types::program::{Frames, Program, Step};

const SUBPIXELS_PER_PIXEL: i32 = 65_536;
const SAMUS_X: i32 = 180;
const SAMUS_Y: i32 = 149;
const QUIVER: SpriteRef = sprite(1);
const OPEN: SpriteRef = sprite(2);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    scene: Scene,
    vector: vector_file::NonEmpty<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scene {
    hatch: Vec<HatchRow>,
    scatter_at: u16,
    release_at: u16,
    hatch_sound: CueId,
    cry_sound: CueId,
}

#[derive(Deserialize)]
struct HatchRow {
    picture: HatchPicture,
    hold: u16,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum HatchPicture {
    Quiver,
    Open,
}

impl HatchPicture {
    const fn sprite(self) -> SpriteRef {
        match self {
            Self::Quiver => QUIVER,
            Self::Open => OPEN,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    finished: CutEnd,
    #[serde(default)]
    rules: SoundChoices,
    after: After,
    queues: BTreeMap<SoundGroup, Vec<CueId>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SoundChoices {
    hatch_sound: Option<CueId>,
    cry_sound: Option<CueId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    hatch_age: u16,
    baby: String,
    baby_y: Option<i32>,
    samus_y: Option<i32>,
    speed: Option<i8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    hatch_age: u16,
    shown: Option<HatchPicture>,
    baby: String,
    fragments_placed: FragmentPlacement,
    offered: Vec<CueId>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum FragmentPlacement {
    Missing,
    Placed,
}

struct Room {
    samus_y: i32,
}

impl DiscoveryRoom for Room {
    type Error = Infallible;
    type Figures = ();

    fn turn(&mut self) -> Result<RoomView, Self::Error> {
        Ok(RoomView {
            centre: Pair {
                x: SAMUS_X,
                y: self.samus_y,
            },
            scroll: Pair { x: 0, y: 0 },
        })
    }

    fn figures(&mut self) -> Self::Figures {}
}

const fn sprite(drawing: u16) -> SpriteRef {
    SpriteRef {
        drawing: DrawingRef(drawing),
        palette: PaletteRef(0),
    }
}

const fn whole(pixels: i32) -> Coord {
    Coord(pixels.wrapping_mul(SUBPIXELS_PER_PIXEL))
}

fn still_picture(sprite: SpriteRef) -> PictureShow {
    Program(Vec::from([
        show(sprite, Frames::new(1).unwrap()),
        Step::End,
    ]))
}

impl Scene {
    fn encounter(&self, choices: &SoundChoices) -> Encounter {
        let home = Pair {
            x: whole(90),
            y: whole(154),
        };
        let stationary = Track::new(::std::vec::Vec::from([Offset(0)])).unwrap();
        Encounter::new(DiscoveryScene {
            home,
            shell: self.shell(),
            baby: still_picture(sprite(5)),
            fragments: Vec::from([FragmentContent {
                sprite: sprite(6),
                anchor: home,
                drift: Offset(0),
                track: stationary.clone(),
            }]),
            droplets: Vec::from([DropletContent {
                sprite: sprite(7),
                drift: Offset(0),
                track: stationary,
            }]),
            splash: still_picture(sprite(8)),
            hatch_sound: EffectOffer::usual(match choices.hatch_sound {
                Some(sound) => sound,
                None => self.hatch_sound,
            }),
            cry_sound: EffectOffer::usual(match choices.cry_sound {
                Some(sound) => sound,
                None => self.cry_sound,
            }),
        })
    }

    fn shell(&self) -> ShellPictures {
        let hatch = self
            .hatch
            .iter()
            .map(|row| show(row.picture.sprite(), Frames::new(row.hold).unwrap()))
            .chain([Step::End])
            .collect();
        ShellPictures {
            closed: sprite(3),
            hatch: Program(hatch),
            spent: sprite(4),
            scatter_at: self.scatter_at,
            release_at: self.release_at,
        }
    }
}

fn motion(name: &str, speed: Option<i8>) -> BabyMotion {
    let found = match name {
        "Inside" => Some(BabyMotion::Inside),
        "Rising" => Some(BabyMotion::Rising {
            vertical: Speed(speed.expect("the rising fixture gives a speed")),
            slime: Slime::Clinging,
        }),
        _ => None,
    };
    assert_ne!(found, None, "unknown baby motion {name}");
    found.expect("unknown baby motion")
}

impl Before {
    fn restore(&self, scene: &DiscoveryScene) -> DiscoveryState {
        let place = Pair {
            x: scene.home.x,
            y: match self.baby_y {
                Some(y) => whole(y),
                None => scene.home.y,
            },
        };
        DiscoveryState {
            egg: Egg::Hatching {
                age: self.hatch_age,
                show: clip::at_age(&scene.shell.hatch, self.hatch_age).unwrap(),
            },
            baby: Some(Hatchling {
                place,
                motion: motion(&self.baby, self.speed),
                pulse: Pulse::Unseen,
            }),
            order: DiscoveryOrder::SceneFirst,
            ..DiscoveryState::dormant()
        }
    }
}

fn hatch_in(picture: &Publication<()>) -> Result<Option<SpriteRef>, &Publication<()>> {
    match picture {
        Publication::Unpublished => Ok(None),
        Publication::Visible {
            groups: [PictureGroup::Encounter(figures), PictureGroup::Room(())],
            ..
        } => Ok(figures
            .iter()
            .find(|drawing| drawing.figure == Figure::Shell)
            .map(|drawing| drawing.sprite)),
        other @ (Publication::Empty | Publication::Visible { .. }) => Err(other),
    }
}

fn shown_hatch(picture: &Publication<()>) -> Option<SpriteRef> {
    let found = hatch_in(picture);
    assert_eq!(found.err(), None, "unexpected picture {picture:?}");
    found.expect("unexpected picture")
}

fn baby_motion(state: &DiscoveryState) -> &str {
    let motion = state.baby.expect("the case leaves a baby").motion;
    let name = match motion {
        BabyMotion::Inside => Some("Inside"),
        BabyMotion::Rising { .. } => Some("Rising"),
        BabyMotion::Hovering { .. } | BabyMotion::Following { .. } => None,
    };
    assert_ne!(name, None, "unexpected baby motion {motion:?}");
    name.expect("unexpected baby motion")
}

fn effect_bank() -> EffectBank {
    EffectBank::new(&[
        EffectBankRow::new(
            CueId::DiscoveryHatch,
            SoundGroup::Ambient,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            CueId::DiscoveryCry,
            SoundGroup::Contact,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
    ])
    .unwrap()
}

fn check_queues(bank: &EffectBank, vector: &Vector, offers: Vec<EffectOffer>) {
    let mut sender = EffectSender::new(bank, OfferCurrent::ENABLED);
    for offer in offers {
        let admitted = sender.offer(offer).unwrap();
        assert_eq!(admitted.result, EffectDisposition::Joined, "{}", vector.id);
    }
    for group in SoundGroup::IN_TURN_ORDER {
        let expected = vector
            .queues
            .get(&group)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let queued: Vec<CueId> = sender.state().senders[group]
            .queue
            .cues()
            .iter()
            .copied()
            .collect();
        assert_eq!(queued, expected, "{}: {group:?} queue", vector.id);
    }
}

impl After {
    fn check_hatch(&self, egg: Egg, hatch: &PictureShow, id: &str) {
        let age = self.hatch_age;
        assert_eq!(
            Some(egg),
            clip::at_age(hatch, age).map(|show| Egg::Hatching { age, show }),
            "{id}: expected a hatching egg at its hatch age and cursor"
        );
    }
}

fn fragment_placement(state: &DiscoveryState) -> FragmentPlacement {
    if state.fragments.as_slice().is_empty() {
        FragmentPlacement::Missing
    } else {
        FragmentPlacement::Placed
    }
}

fn check_vector(scene: &Scene, bank: &EffectBank, vector: &Vector) {
    let encounter = scene.encounter(&vector.rules);
    let before = vector.before.restore(&encounter.scene);
    let mut room = Room {
        samus_y: vector.before.samus_y.unwrap_or(SAMUS_Y),
    };
    let cut = Cut {
        end: vector.finished,
        request: None,
    };
    let report = encounter.step(&before, &mut room, cut).unwrap();
    let state = &report.state;
    let after = &vector.after;
    after.check_hatch(state.egg, &encounter.scene.shell.hatch, &vector.id);
    assert_eq!(
        shown_hatch(&report.picture),
        after.shown.map(HatchPicture::sprite),
        "{}: shown hatch",
        vector.id
    );
    assert_eq!(baby_motion(state), after.baby, "{}: baby motion", vector.id);
    assert_eq!(
        fragment_placement(state),
        after.fragments_placed,
        "{}: fragments placed",
        vector.id
    );
    let expected: Vec<EffectOffer> = after
        .offered
        .iter()
        .copied()
        .map(EffectOffer::usual)
        .collect();
    assert_eq!(report.sounds, expected, "{}: ordered offers", vector.id);
    check_queues(bank, vector, report.sounds);
}

#[test]
fn every_vector_passes() {
    let vectors: Vectors =
        toml::from_str(&vector_file::read("screens-discovery-sound").unwrap()).unwrap();
    let bank = effect_bank();
    for vector in &vectors.vector {
        check_vector(&vectors.scene, &bank, vector);
    }
}
