use core::num::Wrapping;
use std::collections::BTreeMap;

use actors::ColourRun;
use actors::bosses::ridley::art::{
    ArtFigure, ArtPiece, BodyPart, LinkFigure, PictureFigure, PiecePalette, PieceSize, PieceX,
    RidleyArt, TIP_LOOKS, WING_BEATS, WingFigures,
};
use actors::bosses::ridley::baby::{BabyColours, BabyLook};
use actors::bosses::ridley::colours::RidleyColours;
use actors::bosses::ridley::fight::WingBeat;
use actors::bosses::ridley::fight::picture::{
    FightColours, FightParts, FightPictureInputs, FightPictureOrder, RoomLayerOrder, TailIntent,
    TailTipLook, WingIntent,
};
use actors::bosses::ridley::flyby::{FlybyZoom, GetawayEffects, GetawayView};
use actors::bosses::ridley::getaway::GetawayBackdrop;
use actors::bosses::ridley::picture::{
    BodyShake, BodyShakeFrames, HisPicture, PictureDraw, RoomAsDrawn,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::waking::{BodyColours, EyeColours, FadeSets, RidleyContent};
use actors::bosses::ridley::{CeresRidley, Drawn, RidleyRun};
use actors::clock::ActorClock;
use actors::door::{CeresDoor, DoorKind};
use actors::population::stage::Stage;
use enum_map::enum_map;
use render::budget::Placing;
use render::{Colour, SeenColours};
use serde::Deserialize;
use types::{Pair, Px, Side};

use super::population::{OwnerName, PALETTE_OWNERS};
use super::source::Source;

use crate::flag::RecordedFlag;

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
    before: RecordedFlag,
    after: RecordedFlag,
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
    baby: RecordedFlag,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyShakeRow {
    frames: u8,
    runs: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DrawRow {
    figure: String,
    placing: Placing,
    pieces: Vec<(i16, i16, String, u8)>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ColourRow {
    set: RidleyColours,
    over: OwnerName,
    colours: Vec<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct SetsRow {
    baby: Option<Vec<u16>>,
    eye: Option<Vec<u16>>,
    body: Option<Vec<u16>>,
    #[serde(default)]
    eye_steps: Vec<Vec<u16>>,
    getaway_body: Option<Vec<u16>>,
    walls: Option<Vec<u16>>,
    flyby_body: Option<Vec<u16>>,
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
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "frame")]
    _frame: Option<u32>,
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
    colours: Option<Vec<RidleyColours>>,
    sets: Option<SetsRow>,
    after: PictureAfter,
}

fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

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
    pub fn check(&self) -> Option<String> {
        if let Some(shown) = &self.colours {
            return self.check_colours(shown);
        }
        let actual = self.picture();
        if actual == self.after {
            return None;
        }
        Some(format!(
            "{}: expected {:?}, got {actual:?}",
            self.id, self.after
        ))
    }

    fn check_colours(&self, shown: &[RidleyColours]) -> Option<String> {
        let sets = self
            .sets
            .as_ref()
            .expect("ColoursWhere's vectors give sets");
        let content = ridley_content(sets);
        let run = shown_run(sets, &content);
        let mut actual = run.colour_runs(&content, PALETTE_OWNERS);
        if let Some(flyby) = run.flyby_colours(PALETTE_OWNERS) {
            actual.push((RidleyColours::FlybyBody, flyby));
        }
        let mut actual_sets = actual.iter().map(|(set, _)| *set).collect::<Vec<_>>();
        actual_sets.dedup();
        assert_eq!(actual_sets, shown);
        let expected: Vec<(RidleyColours, ColourRun)> = self
            .after
            .colours
            .iter()
            .flatten()
            .map(|row| {
                let laid = ColourRun {
                    over: row.over.owner(),
                    colours: colours(&row.colours),
                };
                (row.set, laid)
            })
            .collect();
        if actual == expected {
            return None;
        }
        Some(format!(
            "{}: expected {expected:?}, got {actual:?}",
            self.id
        ))
    }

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
                    .into_iter()
                    .flatten()
                    .map(PieceRow::piece)
                    .collect();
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
                baby: order.baby.is_set().into(),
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

    fn door(&self, when: RoomLayerOrder) -> Option<Pair<Px>> {
        let door = self.door.as_ref()?;
        let drawn = match when {
            RoomLayerOrder::Before => door.before,
            RoomLayerOrder::After => door.after,
        };
        if drawn.is_set() {
            Some(point(door.position))
        } else {
            None
        }
    }

    fn draws(&self, art: &RidleyArt<'_, &str>) -> PictureAfter {
        let picture = self.his_picture();
        let view = point(self.view);
        let mut room_before = RoomAsDrawn {
            view,
            door: self.door(RoomLayerOrder::Before),
            shaking: self.shaking,
        };
        if let Some(before) = self.view_before {
            room_before.view = point(before);
        }
        let early = picture.early_draws(art, room_before);
        let mut shake = BodyShake {
            frames_left: BodyShakeFrames::NONE,
            runs: 0,
        };
        if let Some(row) = &self.body_shake {
            shake.frames_left = BodyShakeFrames::new(row.frames).expect("his shake is 0 to 64");
            shake.runs = row.runs;
        }
        let body = body_with_clock(picture, art, view, shake);
        let late = picture.late_draws(
            art,
            RoomAsDrawn {
                view,
                door: self.door(RoomLayerOrder::After),
                shaking: self.shaking,
            },
        );
        let body_shake = if shake.frames_left.get() > 0 {
            Some(body.frames_left.get())
        } else {
            None
        };
        PictureAfter {
            early: early.iter().map(draw_row).collect(),
            body: body.draw.as_ref().map(draw_row),
            late: late.iter().map(draw_row).collect(),
            body_shake,
            colours: None,
        }
    }
}

fn body_with_clock<'a>(
    picture: HisPicture,
    art: &RidleyArt<'_, &'a str>,
    view: Pair<Px>,
    shake: BodyShake,
) -> actors::bosses::ridley::picture::BodyDraw<&'a str> {
    let mut clock = ActorClock {
        count: shake.runs,
        shake: u16::from(shake.frames_left.get()),
    };
    let body = picture
        .body_draw_with_clock(art, view, &mut clock)
        .expect("the clock holds a bounded shake");
    assert_eq!(body, picture.body_draw(art, view, shake));
    assert_eq!(clock.shake, u16::from(body.frames_left.get()));
    assert_eq!(clock.count, shake.runs);
    body
}

#[test]
fn body_draw_rejects_a_shake_beyond_64_before_touching_the_clock() {
    let art = RidleyArt::<()> {
        tips: [&[]; TIP_LOOKS],
        links: enum_map! { _ => &[] },
        wings: WingFigures {
            left: [&[]; WING_BEATS],
            right: [&[]; WING_BEATS],
        },
        babies: enum_map! { _ => &[] },
        door: &[],
        bodies: enum_map! { _ => &[] },
    };
    let picture = HisPicture {
        parts: None,
        order: actors::bosses::ridley::fight::picture::FightPictureStage::Getaway.order(),
        body: None,
        baby: None,
    };
    let view = point([0, 0]);
    for shake in [64, 65, 256] {
        let before = ActorClock { count: 3, shake };
        let mut clock = before;
        let result = picture.body_draw_with_clock(&art, view, &mut clock);
        assert_eq!(result.is_some(), shake == 64);
        assert_eq!(clock, before);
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
            .map(|(_, parts)| parts.as_slice())
            .unwrap_or_default()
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

const BABY_SHOWN: BabyColours = BabyColours::Glow2;

fn colours(row: &[u16]) -> Vec<Colour> {
    row.iter()
        .map(|&bits| Colour::new(bits).expect("a set's colour is a colour"))
        .collect()
}

fn set<const LENGTH: usize>(row: &[u16]) -> [Colour; LENGTH] {
    colours(row).try_into().expect("a set has its length")
}

fn ridley_content(sets: &SetsRow) -> RidleyContent {
    let stand_in = crate::ridley_content(&crate::stand_in_content());
    let eye_steps = sets
        .eye_steps
        .iter()
        .map(|step| EyeColours(set(step)))
        .collect();
    let eye_steps = match FadeSets::new(eye_steps) {
        Some(steps) => steps,
        None => stand_in.eye_steps.clone(),
    };
    let mut getaway = stand_in.getaway;
    if let Some(row) = sets.getaway_body.as_deref() {
        getaway.body_colours = set(row);
    }
    if let Some(row) = sets.walls.as_deref() {
        getaway.wall_colours = set(row);
    }
    RidleyContent {
        baby_sets: enum_map! {
            shown => match sets.baby.as_deref() {
                Some(row) if shown == BABY_SHOWN => SeenColours(set(row)),
                Some(_) | None => SeenColours::BLACK,
            },
        },
        eye_steps,
        getaway,
        ..stand_in
    }
}

fn shown_run(sets: &SetsRow, content: &RidleyContent) -> RidleyRun {
    let wall =
        |side, position| CeresDoor::place(DoorKind::GetawayWall, side, position, Stage::Calm);
    let getaway = &content.getaway;
    let backdrop = if sets.getaway_body.is_some() || sets.walls.is_some() {
        Some(GetawayBackdrop {
            left_wall: wall(Side::Left, getaway.left_wall),
            right_wall: wall(Side::Right, getaway.right_wall),
        })
    } else {
        None
    };
    let flyby = sets.flyby_body.as_deref().map(|row| GetawayEffects {
        stage: None,
        sound: None,
        push: None,
        quake: None,
        view: GetawayView::Flyby {
            transform: GetawayView::Room.transform(),
            zoom: FlybyZoom::new(0).expect("no zoom is a zoom"),
            body_colours: set(row),
            baby_look: None,
            wing_look: None,
        },
    });
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .expect("placed")
        .ridley;
    RidleyRun {
        colours: sets.baby.as_ref().map(|_| BABY_SHOWN),
        eye_colours: sets.eye.as_deref().map(set).map(EyeColours),
        body_colours: sets.body.as_deref().map(set).map(BodyColours),
        backdrop,
        getaway: flyby,
        ..crate::picture_turn(placed, FightPictureInputs::LEFT_UNHURT)
    }
}
