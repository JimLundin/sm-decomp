use super::AppearanceVectors;
use super::{BodyLookup, Drawn};
use core::num;

use player::appearance::{
    ArtDisplacement, BodyDraw, BodyDrawing, BodyLook, BodyObject, BodyPiece, ChestPiece, Figure,
    MissingLook, MountedFrame, OrdinaryBodyDraw, PassageDrawing, RotatingView, ScreenPiece,
    ShaftView, Step, StepPicture, push_at_draw,
};
use player::health::ProtectionFrames;
use render::SpriteSet;
use render::budget::Placing;
use render::sprite::{SpriteLook, SpritePicture, SpritePriority, SpriteSize};
use serde::Deserialize;
use types::{Flip, Pair, Parity, PushFrames};

use super::read_file;

#[derive(Clone, Deserialize)]
pub(crate) struct Look {
    figure: Figure,
    step: u8,
}

impl Look {
    fn look(&self) -> BodyLook {
        BodyLook {
            figure: self.figure,
            step: Step(self.step),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum Size {
    Small,
    Large,
}

#[derive(Clone, Copy, Deserialize)]
struct Piece {
    x: i32,
    y: i32,
    tile: SpritePicture,
    palette: SpriteSet,
    size: Size,
    priority: SpritePriority,
    flip: Flip,
}

impl Piece {
    const fn style(self) -> SpriteLook {
        SpriteLook {
            picture: self.tile,
            colour_row: self.palette,
            size: match self.size {
                Size::Small => SpriteSize::Small,
                Size::Large => SpriteSize::Large,
            },
            priority: self.priority,
            flip: self.flip,
        }
    }

    const fn art(self) -> BodyPiece {
        BodyObject {
            position: Pair {
                x: self.x,
                y: self.y,
            },
            style: self.style(),
        }
    }

    fn on_screen(self) -> ScreenPiece {
        BodyObject {
            position: Pair {
                x: signed(self.x),
                y: signed(self.y),
            },
            style: self.style(),
        }
    }
}

fn signed(value: i32) -> i16 {
    let signed = i16::try_from(value);
    assert_eq!(signed.err(), None, "expected a screen position, {value}");
    signed.unwrap()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chest {
    left: i32,
    up: i32,
    tile: SpritePicture,
    palette: SpriteSet,
    priority: SpritePriority,
    flip: Flip,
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
                flip: chest.flip,
            }),
            lower: self.lower.as_ref().map(map),
        }
    }
}

#[derive(Default)]
pub(crate) struct ArtContent {
    frames: Vec<MountedArt>,
    half_heights: Vec<HalfHeight>,
}

#[derive(Clone, Copy, Deserialize)]
pub(crate) struct HalfHeight {
    figure: Figure,
    half: u16,
}

struct MountedArt {
    look: BodyLook,
    frame: MountedFrame,
}

impl ArtContent {
    pub(crate) fn with_half_heights(half_heights: Vec<HalfHeight>) -> Self {
        Self {
            half_heights,
            ..Self::default()
        }
    }
}

impl MountedArt {
    fn with_picture(look: BodyLook, picture: StepPicture) -> Self {
        Self {
            look,
            frame: MountedFrame {
                picture: Some(picture),
                tiles: None,
            },
        }
    }
}

impl ArtContent {
    pub(crate) fn mounted_frame(&self, look: BodyLook) -> Option<&MountedFrame> {
        self.frames
            .iter()
            .find(|art| art.look == look)
            .map(|art| &art.frame)
    }

    pub(crate) fn half_height(&self, figure: Figure) -> Option<u16> {
        self.half_heights
            .iter()
            .find(|given| given.figure == figure)
            .map(|given| given.half)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rotating {
    pivot: [u16; 2],
    view: [i16; 2],
}

impl Rotating {
    const fn view(&self) -> RotatingView {
        let [diagonal, cross] = self.view;
        RotatingView {
            pivot: point(self.pivot),
            view: ShaftView { diagonal, cross },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draw {
    placing: Placing,
    pieces: Vec<Piece>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BodyPictureVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    look: Look,
    centre: [u16; 2],
    camera: [u16; 2],
    rotating: Option<Rotating>,
    art: Vec<Art>,
    draws: Option<Vec<Draw>>,
    missing: BodyLookup,
}

pub(crate) const fn point([x, y]: [u16; 2]) -> Pair<num::Wrapping<u16>> {
    Pair {
        x: num::Wrapping(x),
        y: num::Wrapping(y),
    }
}

impl BodyPictureVector {
    fn content(&self) -> ArtContent {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        ArtContent {
            frames: self
                .art
                .iter()
                .map(|art| MountedArt::with_picture(art.look.look(), art.picture()))
                .collect(),
            half_heights: Vec::new(),
        }
    }

    fn run(&self) {
        let content = self.content();
        let drawing = BodyDrawing {
            look: self.look.look(),
            centre: point(self.centre),
            layer_origin: point(self.camera),
            rotating: self.rotating.as_ref().map(Rotating::view),
        };
        let expected = if self.missing == BodyLookup::Missing {
            assert_eq!(
                self.draws.as_ref().map(Vec::len),
                None,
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
            drawing.picture(content.mounted_frame(drawing.look)),
            expected,
            "{} ({}): her body picture",
            self.id,
            self.source
        );
    }
}

#[test]
fn body_picture_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.body_picture {
        vector.run();
    }
    assert_ne!(
        file.body_picture.len(),
        0,
        "file.body_picture must not be empty"
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PushVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    start: PushFrames,
    hit: Option<PushFrames>,
    at_draw: PushFrames,
}

#[test]
fn push_at_the_draw_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.push_at_draw {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        assert_eq!(
            push_at_draw(vector.start, vector.hit),
            vector.at_draw,
            "{} ({}): push time at the draw",
            vector.id,
            vector.source
        );
    }
    assert_ne!(
        file.push_at_draw.len(),
        0,
        "file.push_at_draw must not be empty"
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PassageVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    protection: ProtectionFrames,
    push: PushFrames,
    parity: Parity,
    ordinary: Drawn,
    held: Drawn,
}

fn passage_content(look: BodyLook) -> ArtContent {
    let piece = Piece {
        x: -8,
        y: -16,
        tile: SpritePicture::from_wrapped(1),
        palette: SpriteSet::FIRST,
        size: Size::Large,
        priority: SpritePriority::new(2).unwrap(),
        flip: Flip::None,
    };
    ArtContent {
        frames: Vec::from([MountedArt::with_picture(
            look,
            StepPicture {
                displacement: ArtDisplacement(0),
                upper: Some(Vec::from([piece.art()])),
                chest: None,
                lower: None,
            },
        )]),
        half_heights: Vec::new(),
    }
}

fn check_passage(vector: &PassageVector, look: BodyLook, content: &ArtContent) {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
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
    let frame = content.mounted_frame(look);
    let bodies = drawing
        .bodies(frame)
        .expect("expected the held look's picture");
    let set = drawing.body.picture(frame).expect("expected the picture");
    let PassageVector { id, source, .. } = vector;
    assert_eq!(
        bodies.ordinary.is_some(),
        vector.ordinary == Drawn::Visible,
        "{id} ({source}): her ordinary body"
    );
    assert_eq!(
        !bodies.held.is_empty(),
        vector.held == Drawn::Visible,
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

#[test]
fn passage_body_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    let look = Look {
        figure: super::upright(player::pose::Action::Running),
        step: 1,
    }
    .look();
    let content = passage_content(look);
    for vector in &file.passage_body {
        check_passage(vector, look, &content);
    }
    assert_ne!(
        file.passage_body.len(),
        0,
        "file.passage_body must not be empty"
    );
}
