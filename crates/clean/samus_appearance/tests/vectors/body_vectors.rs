//! Runs her ordinary body pictures, the push time her drawing reads and her body in a passage.

use core::num;

use samus_appearance::{
    ArtDisplacement, BodyContent, BodyDraw, BodyDrawing, BodyLook, BodyObject, BodyPiece,
    ChestPiece, Figure, MissingLook, ObjectSize, ObjectStyle, PassageDrawing, ProtectionTime,
    PushTime, RotatingView, ScreenPiece, ShaftView, Step, StepPicture,
};
use serde::Deserialize;
use types::sprite_budget::Placing;
use types::{Pair, Parity};

use super::{figure, read_file};

/// A look as the file writes it: a figure and its displayed step.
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

/// A piece as the file writes it: `[x, y, tile, palette, size, priority, flip_x, flip_y]`.
#[derive(Clone, Copy, Deserialize)]
struct Piece(i32, i32, u16, u8, Size, u8, bool, bool);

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
                x: self.6,
                y: self.7,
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
        let signed = |value: i32| {
            i16::try_from(value).unwrap_or_else(|_| panic!("expected a screen position, {value}"))
        };
        BodyObject {
            position: Pair {
                x: signed(self.0),
                y: signed(self.1),
            },
            style: self.style(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chest {
    left: i32,
    up: i32,
    tile: u16,
    palette: u8,
    priority: u8,
    flip_x: bool,
    flip_y: bool,
}

/// One invented step picture of a vector's content.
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
                    x: chest.flip_x,
                    y: chest.flip_y,
                },
            }),
            lower: self.lower.as_ref().map(map),
        }
    }
}

/// A vector's invented body content: step pictures by look, and half-sizes by figure.
#[derive(Default)]
pub struct ArtContent {
    pub(super) pictures: Vec<(BodyLook, StepPicture)>,
    pub(super) half_heights: Vec<(Figure, u16)>,
}

impl BodyContent for ArtContent {
    fn step_picture(&self, look: &BodyLook) -> Option<&StepPicture> {
        self.pictures
            .iter()
            .find(|(given, _)| given == look)
            .map(|(_, picture)| picture)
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
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    look: Look,
    centre: [u16; 2],
    camera: [u16; 2],
    rotating: Option<Rotating>,
    art: Vec<Art>,
    draws: Option<Vec<Draw>>,
    #[serde(default)]
    missing: bool,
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
            pictures: self
                .art
                .iter()
                .map(|art| (art.look.look(), art.picture()))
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
        let expected = if self.missing {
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
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied body picture vectors executed"
)]
fn body_picture_vectors() {
    let (file, _) = read_file();
    for vector in &file.body_picture {
        vector.run();
    }
    println!("{} body picture vectors passed", file.body_picture.len());
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PushVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    start: u8,
    hit: Option<num::NonZeroU8>,
    at_draw: u8,
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied push vectors executed"
)]
fn push_at_the_draw_vectors() {
    let (file, _) = read_file();
    for vector in &file.push_at_draw {
        assert_eq!(
            PushTime(vector.start).at_the_draw(vector.hit),
            PushTime(vector.at_draw),
            "{} ({}): push time at the draw",
            vector.id,
            vector.source
        );
    }
    println!("{} push vectors passed", file.push_at_draw.len());
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    protection: u16,
    push: u8,
    parity: Parity,
    ordinary: bool,
    held: bool,
}

/// The invented held look of every passage vector, and its one-piece picture.
const HELD_LOOK: &str = "Upright Running Right Forward";

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied passage vectors executed"
)]
fn passage_body_vectors() {
    let (file, _) = read_file();
    let look = Look(HELD_LOOK.to_owned(), 1).look();
    let piece = Piece(-8, -16, 1, 0, Size::Large, 2, false, false);
    let content = ArtContent {
        pictures: vec![(
            look,
            StepPicture {
                displacement: ArtDisplacement(0),
                upper: Some(vec![piece.art()]),
                chest: None,
                lower: None,
            },
        )],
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
            protection: ProtectionTime(vector.protection),
            push: PushTime(vector.push),
            timed_special_colour: false,
            finished_frame_parity: vector.parity,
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
            vector.ordinary,
            "{id} ({source}): her ordinary body"
        );
        assert_eq!(
            !bodies.held.is_empty(),
            vector.held,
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
    println!("{} passage vectors passed", file.passage_body.len());
}
