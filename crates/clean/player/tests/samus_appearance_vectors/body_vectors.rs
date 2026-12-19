use super::{BodyLookup, Drawn, SpriteFlip};
use core::num;

use player::appearance::{
    ArtDisplacement, BodyContent, BodyDraw, BodyDrawing, BodyLook, BodyObject, BodyPiece,
    ChestPiece, Figure, MissingLook, MountedFrame, ObjectSize, ObjectStyle, OrdinaryBodyDraw,
    PassageDrawing, RotatingView, ScreenPiece, ShaftView, Step, StepPicture, push_at_the_draw,
};
use player::health::ProtectionFrames;
use render::budget::Placing;
use serde::Deserialize;
use types::{Pair, Parity, PushFrames};

use super::{figure, read_file};

#[derive(Clone, Deserialize)]
pub struct Look(String, u8);

impl Look {
    fn look(&self) -> BodyLook {
        BodyLook {
            figure: figure(&self.0),
            step: Step(self.1),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum Size {
    Small,
    Large,
}

#[derive(Clone, Copy, Deserialize)]
struct Piece(i32, i32, u16, u8, Size, u8, SpriteFlip, SpriteFlip);

impl Piece {
    const fn style(self) -> ObjectStyle {
        ObjectStyle {
            tile: self.2,
            palette: self.3,
            size: match self.4 {
                Size::Small => ObjectSize::Small,
                Size::Large => ObjectSize::Large,
            },
            priority: self.5,
            flips: Pair {
                x: !matches!(self.6, SpriteFlip::Normal),
                y: !matches!(self.7, SpriteFlip::Normal),
            },
        }
    }

    const fn art(self) -> BodyPiece {
        BodyObject {
            position: Pair {
                x: self.0,
                y: self.1,
            },
            style: self.style(),
        }
    }

    fn on_screen(self) -> ScreenPiece {
        BodyObject {
            position: Pair {
                x: signed(self.0),
                y: signed(self.1),
            },
            style: self.style(),
        }
    }
}

fn signed(value: i32) -> i16 {
    let Ok(signed) = i16::try_from(value) else {
        panic!("expected a screen position, {value}");
    };
    signed
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chest {
    left: i32,
    up: i32,
    tile: u16,
    palette: u8,
    priority: u8,
    flip_x: SpriteFlip,
    flip_y: SpriteFlip,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Art {
    look: Look,
    displacement: i32,
    upper: Option<Vec<Piece>>,
    chest: Option<Chest>,
    lower: Option<Vec<Piece>>,
}

impl Art {
    fn picture(&self) -> StepPicture {
        let map = |pieces: &Vec<Piece>| pieces.iter().map(|piece| piece.art()).collect();
        StepPicture {
            displacement: ArtDisplacement(self.displacement),
            upper: self.upper.as_ref().map(map),
            chest: self.chest.as_ref().map(|chest| ChestPiece {
                left: chest.left,
                up: chest.up,
                tile: chest.tile,
                palette: chest.palette,
                priority: chest.priority,
                flips: Pair {
                    x: chest.flip_x.into(),
                    y: chest.flip_y.into(),
                },
            }),
            lower: self.lower.as_ref().map(map),
        }
    }
}

#[derive(Default)]
pub struct ArtContent {
    pub(super) frames: Vec<(BodyLook, MountedFrame)>,
    pub(super) half_heights: Vec<(Figure, u16)>,
}

fn body_only(picture: StepPicture) -> MountedFrame {
    MountedFrame {
        picture: Some(picture),
        tiles: None,
    }
}

impl BodyContent for ArtContent {
    fn mounted_frame(&self, look: &BodyLook) -> Option<&MountedFrame> {
        self.frames
            .iter()
            .find(|(given, _)| given == look)
            .map(|(_, frame)| frame)
    }

    fn half_height(&self, figure: &Figure) -> Option<u16> {
        self.half_heights
            .iter()
            .find(|(given, _)| given == figure)
            .map(|&(_, half_height)| half_height)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rotating {
    pivot: [u16; 2],
    view: [i16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draw {
    placing: Placing,
    pieces: Vec<Piece>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyPictureVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    look: Look,
    centre: [u16; 2],
    camera: [u16; 2],
    rotating: Option<Rotating>,
    art: Vec<Art>,
    draws: Option<Vec<Draw>>,
    #[serde(default)]
    missing: BodyLookup,
}

pub const fn point([x, y]: [u16; 2]) -> Pair<num::Wrapping<u16>> {
    Pair {
        x: num::Wrapping(x),
        y: num::Wrapping(y),
    }
}

impl BodyPictureVector {
    fn run(&self) {
        let content = ArtContent {
            frames: self
                .art
                .iter()
                .map(|art| (art.look.look(), body_only(art.picture())))
                .collect(),
            half_heights: Vec::new(),
        };
        let drawing = BodyDrawing {
            look: self.look.look(),
            centre: point(self.centre),
            layer_origin: point(self.camera),
            rotating: self.rotating.as_ref().map(|rotating| RotatingView {
                pivot: point(rotating.pivot),
                view: ShaftView {
                    diagonal: rotating.view[0],
                    cross: rotating.view[1],
                },
            }),
        };
        let expected = if self.missing == BodyLookup::Missing {
            assert!(
                self.draws.is_none(),
                "{}: a missing look has no draws",
                self.id
            );
            Err(MissingLook(drawing.look))
        } else {
            let draws = self.draws.as_ref().expect("expected the picture's draws");
            Ok(draws
                .iter()
                .map(|draw| BodyDraw {
                    placing: draw.placing,
                    pieces: draw.pieces.iter().map(|piece| piece.on_screen()).collect(),
                })
                .collect())
        };
        assert_eq!(
            drawing.picture(&content),
            expected,
            "{} ({}): her body picture",
            self.id,
            self.source
        );
    }
}

#[test]
fn body_picture_vectors() {
    let (file, _) = read_file();
    for vector in &file.body_picture {
        vector.run();
    }
    super::report(format_args!(
        "{} body picture vectors passed",
        file.body_picture.len()
    ));
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PushVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    start: PushFrames,
    hit: Option<PushFrames>,
    at_draw: PushFrames,
}

#[test]
fn push_at_the_draw_vectors() {
    let (file, _) = read_file();
    for vector in &file.push_at_draw {
        assert_eq!(
            push_at_the_draw(vector.start, vector.hit),
            vector.at_draw,
            "{} ({}): push time at the draw",
            vector.id,
            vector.source
        );
    }
    super::report(format_args!(
        "{} push vectors passed",
        file.push_at_draw.len()
    ));
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    protection: ProtectionFrames,
    push: PushFrames,
    parity: Parity,
    ordinary: Drawn,
    held: Drawn,
}

const HELD_LOOK: &str = "Upright Running Right Forward";

#[test]
fn passage_body_vectors() {
    let (file, _) = read_file();
    let look = Look(HELD_LOOK.to_owned(), 1).look();
    let piece = Piece(
        -8,
        -16,
        1,
        0,
        Size::Large,
        2,
        SpriteFlip::Normal,
        SpriteFlip::Normal,
    );
    let content = ArtContent {
        frames: Vec::from([(
            look,
            body_only(StepPicture {
                displacement: ArtDisplacement(0),
                upper: Some(Vec::from([piece.art()])),
                chest: None,
                lower: None,
            }),
        )]),
        half_heights: Vec::new(),
    };
    for vector in &file.passage_body {
        let drawing = PassageDrawing {
            body: BodyDrawing {
                look,
                centre: point([100, 100]),
                layer_origin: point([0, 0]),
                rotating: None,
            },
            flicker: OrdinaryBodyDraw {
                protection_while_drawn: vector.protection,
                push_time: vector.push,
                timed_special_colour: player::appearance::TimedSpecialColour::Inactive,
                finished_frame_parity: vector.parity,
            },
        };
        let bodies = drawing
            .bodies(&content)
            .expect("expected the held look's picture");
        let set = drawing
            .body
            .picture(&content)
            .expect("expected the picture");
        let (id, source) = (&vector.id, &vector.source);
        assert_eq!(
            bodies.ordinary.is_some(),
            bool::from(vector.ordinary),
            "{id} ({source}): her ordinary body"
        );
        assert_eq!(
            !bodies.held.is_empty(),
            bool::from(vector.held),
            "{id} ({source}): her held body"
        );
        assert_eq!(
            bodies.held, set,
            "{id}: the held body is the look's picture"
        );
        if let Some(ordinary) = bodies.ordinary {
            assert_eq!(ordinary, set, "{id}: the ordinary body is the same picture");
        }
    }
    super::report(format_args!(
        "{} passage vectors passed",
        file.passage_body.len()
    ));
}
