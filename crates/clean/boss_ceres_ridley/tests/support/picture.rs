//! `[[ridley_picture]]` vectors: one picture of his room, its early draws, his body's draw and
//! its late draws (part 7), or where the colour sets his turns show go (`ColoursWhere`).

use core::num::Wrapping;
use std::collections::BTreeMap;

use boss_ceres_ridley::{
    ArtFigure, ArtPiece, BabyLook, BodyPart, BodyShake, BodyShakeFrames, DoorBeside, Drawn,
    FightColours, FightParts, FightPictureOrder, HisPicture, LinkFigure, PaletteBank, PictureDraw,
    PictureFigure, PiecePalette, PieceSize, PieceX, RidleyArt, RidleyColours, RidleyLook,
    RoomAsDrawn, RoomLayerOrder, TIP_LOOKS, TailIntent, TailTipLook, WING_BEATS, WingFigures,
    WingIntent,
};
use enum_map::enum_map;
use serde::Deserialize;
use types::ceres_fight::WingBeat;
use types::sprite_budget::Placing;
use types::{Pair, Px, Side};

use super::source::Source;

/// A piece as the vectors write it: `[x word, y offset, look]`, or with its own palette.
#[derive(Deserialize)]
#[serde(untagged)]
enum PieceRow {
    Plain(u16, i8, String),
    Coloured(u16, i8, String, u8),
}

impl PieceRow {
    fn piece(&self) -> ArtPiece<&str> {
        let (word, y, look, palette) = match self {
            Self::Plain(word, y, look) => (*word, *y, look, 0),
            Self::Coloured(word, y, look, palette) => (*word, *y, look, *palette),
        };
        ArtPiece {
            x: PieceX::new(word).expect("an x word is 0 to 511"),
            y,
            size: PieceSize::Small,
            look: look.as_str(),
            palette: PiecePalette::new(palette).expect("a piece palette is 0 to 7"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartRow {
    offset: [i16; 2],
    pieces: Vec<PieceRow>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum BodyName {
    Rest,
    Open,
    Wide,
    TakeOff1,
    TakeOff2,
}

const fn ridley_look(name: BodyName) -> RidleyLook {
    match name {
        BodyName::Rest => RidleyLook::Rest,
        BodyName::Open => RidleyLook::Open,
        BodyName::Wide => RidleyLook::Wide,
        BodyName::TakeOff1 => RidleyLook::TakeOff1,
        BodyName::TakeOff2 => RidleyLook::TakeOff2,
    }
}

#[derive(Deserialize, Clone, Copy)]
enum BabyName {
    First,
    Second,
    Third,
}

const fn baby_look(name: BabyName) -> BabyLook {
    match name {
        BabyName::First => BabyLook::First,
        BabyName::Second => BabyLook::Second,
        BabyName::Third => BabyLook::Third,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacedRow<N> {
    look: N,
    position: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TailRow {
    tip: u8,
    places: [[u16; 2]; 7],
}

#[derive(Deserialize, Clone, Copy)]
enum SideName {
    Left,
    Right,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WingRow {
    side: SideName,
    beat: u8,
    anchor: [u16; 2],
}

#[derive(Deserialize, Clone, Copy)]
enum ColoursName {
    Normal,
    Hurt,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartsRow {
    tail: Option<TailRow>,
    wing: Option<WingRow>,
    colours: ColoursName,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorRow {
    position: [u16; 2],
    before: bool,
    after: bool,
}

#[derive(Deserialize, Clone, Copy)]
enum OpportunityName {
    Before,
    After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrderRow {
    opportunity: OpportunityName,
    baby: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyShakeRow {
    frames: u8,
    runs: u16,
}

/// A draw as the vectors write it: each piece `[x, y, look, palette]` on the screen.
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DrawRow {
    figure: String,
    placing: Placing,
    pieces: Vec<(i16, i16, String, u8)>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum SetName {
    Baby,
    Eye,
    Body,
    GetawayBody,
    GetawayWalls,
    GetawaySpriteWalls,
    FlybyBody,
}

const fn colour_set(name: SetName) -> RidleyColours {
    match name {
        SetName::Baby => RidleyColours::Baby,
        SetName::Eye => RidleyColours::Eye,
        SetName::Body => RidleyColours::Body,
        SetName::GetawayBody => RidleyColours::GetawayBody,
        SetName::GetawayWalls => RidleyColours::GetawayWalls,
        SetName::GetawaySpriteWalls => RidleyColours::GetawaySpriteWalls,
        SetName::FlybyBody => RidleyColours::FlybyBody,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum BankName {
    Background,
    Sprite,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ColourRow {
    set: SetName,
    palette: (BankName, u8),
    first: u8,
    last: u8,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
struct PictureAfter {
    #[serde(default)]
    early: Vec<DrawRow>,
    body: Option<DrawRow>,
    #[serde(default)]
    late: Vec<DrawRow>,
    body_shake: Option<u8>,
    colours: Option<Vec<ColourRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureVector {
    pub id: String,
    pub source: Source,
    pub entries: Vec<String>,
    #[expect(dead_code, reason = "the record's row names the cut, for the observer")]
    row: Option<String>,
    #[expect(
        dead_code,
        reason = "the record's frame names the cut, for the observer"
    )]
    frame: Option<u32>,
    #[serde(default)]
    view: [u16; 2],
    view_before: Option<[u16; 2]>,
    #[serde(default)]
    shaking: u16,
    body_shake: Option<BodyShakeRow>,
    #[serde(default)]
    figures: BTreeMap<String, Vec<PieceRow>>,
    #[serde(default)]
    bodies: BTreeMap<BodyName, Vec<PartRow>>,
    parts: Option<PartsRow>,
    body: Option<PlacedRow<BodyName>>,
    baby: Option<PlacedRow<BabyName>>,
    door: Option<DoorRow>,
    order: Option<OrderRow>,
    colours: Option<Vec<SetName>>,
    after: PictureAfter,
}

fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

/// Every figure name the vectors may give, and the figure each names.
fn figure_names() -> Vec<(String, PictureFigure)> {
    let tips = (0..TIP_LOOKS).map(|look| {
        let look = u8::try_from(look).unwrap();
        (
            format!("Tip{look}"),
            PictureFigure::Tip(TailTipLook::new(look).unwrap()),
        )
    });
    let links = [
        ("Outer", LinkFigure::Outer),
        ("Middle", LinkFigure::Middle),
        ("Base", LinkFigure::Base),
    ]
    .map(|(name, link)| (name.to_owned(), PictureFigure::Link(link)));
    let wings = [Side::Left, Side::Right].into_iter().flat_map(|facing| {
        (0..WING_BEATS).map(move |beat| {
            let beat = WingBeat::new(u8::try_from(beat).unwrap()).unwrap();
            let figure = PictureFigure::Wings { facing, beat };
            (figure_name(figure), figure)
        })
    });
    let babies = [BabyLook::First, BabyLook::Second, BabyLook::Third].map(|look| {
        (
            figure_name(PictureFigure::Baby(look)),
            PictureFigure::Baby(look),
        )
    });
    tips.chain(links)
        .chain(wings)
        .chain(babies)
        .chain([("Door".to_owned(), PictureFigure::Door)])
        .collect()
}

/// A figure's name as the vectors write it.
fn figure_name(figure: PictureFigure) -> String {
    match figure {
        PictureFigure::Tip(look) => format!("Tip{}", look.get()),
        PictureFigure::Link(link) => format!("{link:?}"),
        PictureFigure::Wings { facing, beat } => format!("Wing{facing:?}{}", beat.get()),
        PictureFigure::Baby(look) => format!("Baby{look:?}"),
        PictureFigure::Door => "Door".to_owned(),
        PictureFigure::Body(look) => format!("Body{look:?}"),
    }
}

fn draw_row(draw: &PictureDraw<&str>) -> DrawRow {
    DrawRow {
        figure: figure_name(draw.figure),
        placing: draw.placing,
        pieces: draw
            .pieces
            .iter()
            .map(|piece| {
                (
                    piece.place.x,
                    piece.place.y,
                    piece.look.to_owned(),
                    piece.palette.number(),
                )
            })
            .collect(),
    }
}

impl PictureVector {
    /// The vector's check: compares its colour sets' palettes, or its picture's draws.
    pub fn check(&self) -> Option<String> {
        let actual = self
            .colours
            .as_ref()
            .map_or_else(|| self.picture(), |sets| colours_where(sets));
        (actual != self.after)
            .then(|| format!("{}: expected {:?}, got {actual:?}", self.id, self.after))
    }

    /// The content's figures, each by name, empty where the vector gives none.
    fn figure_pieces(&self) -> Vec<(PictureFigure, Vec<ArtPiece<&str>>)> {
        let names = figure_names();
        for name in self.figures.keys() {
            assert!(
                names.iter().any(|(known, _)| known == name),
                "{}: no figure {name}",
                self.id
            );
        }
        names
            .into_iter()
            .map(|(name, figure)| {
                let pieces = self
                    .figures
                    .get(&name)
                    .map(|rows| rows.iter().map(PieceRow::piece).collect())
                    .unwrap_or_default();
                (figure, pieces)
            })
            .collect()
    }

    fn picture(&self) -> PictureAfter {
        let figures = self.figure_pieces();
        let body_pieces: Vec<(BodyName, Vec<Vec<ArtPiece<&str>>>)> = self
            .bodies
            .iter()
            .map(|(name, parts)| {
                let pieces = parts
                    .iter()
                    .map(|part| part.pieces.iter().map(PieceRow::piece).collect())
                    .collect();
                (*name, pieces)
            })
            .collect();
        let bodies: Vec<(RidleyLook, Vec<BodyPart<&str>>)> = body_pieces
            .iter()
            .zip(self.bodies.values())
            .map(|((name, pieces), rows)| {
                let parts = rows
                    .iter()
                    .zip(pieces)
                    .map(|(row, pieces)| BodyPart {
                        offset: Pair {
                            x: row.offset[0],
                            y: row.offset[1],
                        },
                        pieces,
                    })
                    .collect();
                (ridley_look(*name), parts)
            })
            .collect();
        let art = art(&figures, &bodies);
        self.draws(&art)
    }

    fn his_picture(&self) -> HisPicture {
        let order = self.order.as_ref().expect("a picture names its order");
        HisPicture {
            parts: self.parts.as_ref().map(parts),
            order: FightPictureOrder {
                opportunity: match order.opportunity {
                    OpportunityName::Before => RoomLayerOrder::Before,
                    OpportunityName::After => RoomLayerOrder::After,
                },
                baby: order.baby,
                door: self.door.is_some(),
            },
            body: self.body.as_ref().map(|body| Drawn {
                look: ridley_look(body.look),
                position: point(body.position),
            }),
            baby: self.baby.as_ref().map(|baby| Drawn {
                look: baby_look(baby.look),
                position: point(baby.position),
            }),
        }
    }

    /// The door beside him as a draw finds it, before or after its turn.
    fn door(&self, after_its_turn: bool) -> Option<DoorBeside> {
        self.door.as_ref().map(|door| DoorBeside {
            position: point(door.position),
            drawn_with_him: if after_its_turn {
                door.after
            } else {
                door.before
            },
        })
    }

    fn draws(&self, art: &RidleyArt<'_, &str>) -> PictureAfter {
        let picture = self.his_picture();
        let view = point(self.view);
        let early = picture.early_draws(
            art,
            RoomAsDrawn {
                view: self.view_before.map_or(view, point),
                door: self.door(false),
                shaking: self.shaking,
            },
        );
        let shake = self.body_shake.as_ref().map_or(
            BodyShake {
                frames_left: BodyShakeFrames::NONE,
                runs: 0,
            },
            |row| BodyShake {
                frames_left: BodyShakeFrames::new(row.frames).expect("his shake is 0 to 64"),
                runs: row.runs,
            },
        );
        let body = picture.body_draw(art, view, shake);
        let late = picture.late_draws(
            art,
            RoomAsDrawn {
                view,
                door: self.door(true),
                shaking: self.shaking,
            },
        );
        PictureAfter {
            early: early.iter().map(draw_row).collect(),
            body: body.draw.as_ref().map(draw_row),
            late: late.iter().map(draw_row).collect(),
            body_shake: (shake.frames_left.get() > 0).then_some(body.frames_left.get()),
            colours: None,
        }
    }
}

fn parts(row: &PartsRow) -> FightParts {
    FightParts {
        tail: row.tail.as_ref().map(|tail| TailIntent {
            anchors: tail.places.map(point),
            tip: TailTipLook::new(tail.tip).expect("the tip's look is 0 to 15"),
        }),
        wing: row.wing.as_ref().map(|wing| WingIntent {
            facing: match wing.side {
                SideName::Left => Side::Left,
                SideName::Right => Side::Right,
            },
            beat: WingBeat::new(wing.beat).expect("a wing beat is 0 to 9"),
            anchor: point(wing.anchor),
        }),
        colours: match row.colours {
            ColoursName::Normal => FightColours::Normal,
            ColoursName::Hurt => FightColours::Hurt,
        },
    }
}

/// The content from the vector's figures and bodies.
fn art<'a>(
    figures: &'a [(PictureFigure, Vec<ArtPiece<&'a str>>)],
    bodies: &'a [(RidleyLook, Vec<BodyPart<'a, &'a str>>)],
) -> RidleyArt<'a, &'a str> {
    let figure = |wanted: PictureFigure| -> ArtFigure<'a, &'a str> {
        figures
            .iter()
            .find(|(figure, _)| *figure == wanted)
            .map(|(_, pieces)| pieces.as_slice())
            .unwrap()
    };
    let body = |wanted: RidleyLook| -> &'a [BodyPart<'a, &'a str>] {
        bodies
            .iter()
            .find(|(look, _)| *look == wanted)
            .map_or(&[], |(_, parts)| parts.as_slice())
    };
    let wings = |facing: Side| {
        core::array::from_fn(|beat| {
            let beat = WingBeat::new(u8::try_from(beat).unwrap()).unwrap();
            figure(PictureFigure::Wings { facing, beat })
        })
    };
    RidleyArt {
        tips: core::array::from_fn(|look| {
            figure(PictureFigure::Tip(
                TailTipLook::new(u8::try_from(look).unwrap()).unwrap(),
            ))
        }),
        links: enum_map! { link => figure(PictureFigure::Link(link)) },
        wings: WingFigures {
            left: wings(Side::Left),
            right: wings(Side::Right),
        },
        babies: enum_map! { look => figure(PictureFigure::Baby(look)) },
        door: figure(PictureFigure::Door),
        bodies: enum_map! { look => body(look) },
    }
}

/// `ColoursWhere`: where each set goes, in the order the sets are shown.
fn colours_where(sets: &[SetName]) -> PictureAfter {
    let colours = sets
        .iter()
        .flat_map(|&set| {
            colour_set(set)
                .colours_where()
                .iter()
                .map(move |colours| ColourRow {
                    set,
                    palette: (
                        match colours.bank {
                            PaletteBank::Backgrounds => BankName::Background,
                            PaletteBank::Pieces => BankName::Sprite,
                        },
                        colours.palette,
                    ),
                    first: colours.first,
                    last: colours.last,
                })
        })
        .collect();
    PictureAfter {
        colours: Some(colours),
        ..PictureAfter::default()
    }
}
