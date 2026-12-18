use actors::actor::Participation;
use core::convert::Infallible;
use data::assets::discovery as assets;
use data::spritemap::Spritemap;
use render::budget::{Placing, Rules};
use render::sprite::{
    self, SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrame,
    SpriteFrameOrder, SpriteLayer, SpritePicture, SpriteRank, SpriteSpan, SpriteWindow,
};
use scenes::discovery::scene::{DiscoveryScene, SoundOffer};
pub use scenes::discovery::state::{DiscoveryOrder, DiscoveryState};
pub use scenes::discovery::{Cut, CutEnd, DiscoveryReply, DiscoveryRequest, RoomView};
use scenes::discovery::{
    DiscoveryDrawing, DiscoveryRoom, Encounter, PictureGroup, Publication as Pictures,
};
use scenes::intro::ShownPicture;
use types::Pair;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Discovery {
    encounter: Encounter,
    maps: Vec<Spritemap>,
}

impl Discovery {
    pub fn new(scene: assets::Scene) -> Result<Self, &'static str> {
        scene.validate_pictures()?;
        Ok(Self {
            encounter: Encounter::new(scene.content),
            maps: scene.drawings,
        })
    }

    #[must_use]
    pub const fn scene(&self) -> &DiscoveryScene {
        &self.encounter.scene
    }

    pub fn turn<E>(
        &self,
        state: &mut DiscoveryState,
        cut: Cut,
        turn: impl FnMut() -> Result<RoomView, E>,
    ) -> Result<Publication, E> {
        let mut room = RoomTurn {
            turn,
            participation: Participation::Skipped,
        };
        let report = self.encounter.step(state, &mut room, cut)?;
        let picture = match report.picture {
            Pictures::Unpublished => None,
            Pictures::Empty => Some(ScenePicture::EMPTY),
            Pictures::Visible { groups, scroll } => Some(ScenePicture {
                scroll,
                groups: groups
                    .into_iter()
                    .map(|group| match group {
                        PictureGroup::Encounter(figures) => {
                            DrawGroup::Encounter(self.draw(figures, scroll))
                        }
                        PictureGroup::Room(()) => DrawGroup::Room,
                    })
                    .collect(),
            }),
        };
        Ok(Publication {
            room: room.participation,
            sounds: report.sounds,
            reply: report.reply,
            picture,
            caret: None,
        })
    }

    fn draw(&self, figures: Vec<DiscoveryDrawing>, scroll: Pair<i32>) -> Vec<SceneFigure> {
        figures
            .into_iter()
            .filter_map(|drawing| {
                let art = self.maps.get(usize::from(drawing.sprite.drawing.0))?;
                let position = drawing.on_screen(scroll);
                Some(SceneFigure {
                    figure: art.wrapping_figure()?,
                    place: Pair {
                        x: scene_coordinate(position.x),
                        y: scene_coordinate(position.y),
                    },
                    row: SpriteColourRow::new(drawing.sprite.palette.0.to_le_bytes()[0] & 7)?,
                })
            })
            .collect()
    }

    pub(crate) fn scoped(&self, state: &mut DiscoveryState, frame: Frame) -> Publication {
        let result = self.turn(
            state,
            Cut {
                end: frame.cut,
                request: frame.request,
            },
            || Ok::<_, Infallible>(frame.room),
        );
        let Ok(output) = result;
        output
    }
}

pub(crate) const fn room_continues(state: &DiscoveryState) -> bool {
    Encounter::room_turn_pending(state)
}

struct RoomTurn<T> {
    turn: T,
    participation: Participation,
}

impl<E, T: FnMut() -> Result<RoomView, E>> DiscoveryRoom for RoomTurn<T> {
    type Error = E;
    type Figures = ();

    fn turn(&mut self) -> Result<RoomView, E> {
        self.participation = Participation::Ran;
        (self.turn)()
    }

    fn figures(&mut self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub cut: CutEnd,
    pub request: Option<DiscoveryRequest>,
    pub room: RoomView,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SceneFigure {
    figure: SpriteFigure,
    place: Pair<i16>,
    row: SpriteColourRow,
}

const fn scene_coordinate(coordinate: i32) -> i16 {
    let [low, high, ..] = coordinate.to_le_bytes();
    i16::from_le_bytes([low, high])
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DrawGroup {
    Encounter(Vec<SceneFigure>),
    Room,
}

impl DrawGroup {
    fn append<'figure>(
        &'figure self,
        layers: &mut Vec<SpriteLayer>,
        requests: &mut Vec<SpriteDrawRequest<'figure>>,
        room: &[SpriteDrawRequest<'figure>],
    ) {
        match self {
            Self::Encounter(figures) => {
                layers.push(SpriteLayer::SceneObjects);
                requests.extend(figures.iter().enumerate().filter_map(scene_request));
            }
            Self::Room => {
                layers.extend(ROOM_LAYERS);
                requests.extend_from_slice(room);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ScenePicture {
    groups: Vec<DrawGroup>,
    scroll: Pair<i32>,
}

impl ScenePicture {
    const EMPTY: Self = Self {
        groups: Vec::new(),
        scroll: Pair { x: 0, y: 0 },
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    pub room: Participation,
    pub sounds: Vec<SoundOffer>,
    pub reply: DiscoveryReply,
    picture: Option<ScenePicture>,
    caret: Option<ShownPicture>,
}

const SCENE_ROWS: SpriteSpan = SpriteSpan {
    from: -128,
    to: 382,
};
const CARET_ROW: SpriteColourRow =
    SpriteColourRow::new(6).expect("the caret's palette row is in range");
const ROOM_LAYERS: [SpriteLayer; 2] = [SpriteLayer::Samus, SpriteLayer::SamusShots];

impl Publication {
    pub(crate) fn show_caret(&mut self, caret: Option<ShownPicture>) {
        self.caret = caret;
    }

    #[must_use]
    pub const fn caret(&self) -> Option<&ShownPicture> {
        self.caret.as_ref()
    }

    #[must_use]
    pub fn sprites(
        &self,
        room: &[SpriteDrawRequest<'_>],
        caret_figure: Option<&SpriteFigure>,
    ) -> Option<SpriteFrame> {
        let picture = self.picture.as_ref()?;
        let mut layers = Vec::new();
        let caret = self
            .caret
            .as_ref()
            .zip(caret_figure)
            .map(|(shown, figure)| {
                let place = Pair {
                    x: scene_coordinate(
                        i32::from(shown.place.x.0.cast_signed()).wrapping_sub(picture.scroll.x),
                    ),
                    y: scene_coordinate(
                        i32::from(shown.place.y.0.cast_signed()).wrapping_sub(picture.scroll.y),
                    ),
                };
                cinematic_request(SpriteRank::of::<0>(), figure, place, CARET_ROW)
            });
        let mut requests: Vec<_> = caret.into_iter().collect();
        for group in &picture.groups {
            group.append(&mut layers, &mut requests, room);
        }
        if layers.is_empty() {
            layers.push(SpriteLayer::SceneObjects);
        }
        let order = SpriteFrameOrder::new(layers)?;
        Some(sprite::frame(Rules::REFERENCE, &order, &requests))
    }
}

fn scene_request((rank, figure): (usize, &SceneFigure)) -> Option<SpriteDrawRequest<'_>> {
    let rank = SpriteRank::new(u8::try_from(rank.checked_add(1)?).ok()?)?;
    Some(cinematic_request(
        rank,
        &figure.figure,
        figure.place,
        figure.row,
    ))
}

const fn cinematic_request(
    rank: SpriteRank,
    figure: &SpriteFigure,
    place: Pair<i16>,
    row: SpriteColourRow,
) -> SpriteDrawRequest<'_> {
    SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank,
        figure,
        place,
        colours: SpriteColours::Replaced(row),
        art_base: SpritePicture::FIRST,
        placing: Placing::Capped,
        clip: SpriteClip::Parks,
        window: Some(SpriteWindow {
            rows: SCENE_ROWS,
            columns: None,
        }),
    }
}
