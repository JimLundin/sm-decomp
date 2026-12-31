use actors::clock::Participation;
use core::convert::Infallible;
use core::num::Wrapping;
use data::assets::{discovery, intro::CARET_COLOUR_ROW};
use data::spritemap::Spritemap;
use render::sprite::SpriteFrameInputs;
use render::sprite::{
    self, SpriteDrawRequest, SpriteFigure, SpriteFrame, SpriteFrameOrder, SpriteLayer, SpriteRank,
};
use render::{ActorOwner, SpriteSet};
use scenes::CinematicSpritePolicy;
use scenes::discovery::scene::{
    DiscoveryScene, DrawingRef, PaletteRef, ProductionError, SpriteRef,
};
pub use scenes::discovery::state::{DiscoveryOrder, DiscoveryState};
pub use scenes::discovery::{Cut, CutEnd, DiscoveryReply, DiscoveryRequest, RoomView};
use scenes::discovery::{DiscoveryColours, DiscoveryDrawing, Encounter, PictureGroup};
use scenes::intro::ShownPicture;
use std::collections::BTreeMap;
use types::Pair;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Discovery {
    encounter: Encounter,
    maps: Vec<Spritemap>,
    figures: BTreeMap<u16, SpriteFigure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DiscoveryError {
    #[error("discovery production refused")]
    Production(#[from] ProductionError),
    #[error("discovery picture refused")]
    Picture(#[from] discovery::PictureError),
}

impl Discovery {
    pub fn new(scene: discovery::Scene) -> Result<Self, DiscoveryError> {
        scene.scene.validate_production()?;
        let figures = scene.prepare_pictures()?;
        Ok(Self {
            encounter: Encounter::new(scene.scene),
            maps: scene.art,
            figures,
        })
    }

    #[must_use]
    pub const fn scene(&self) -> &DiscoveryScene {
        &self.encounter.scene
    }

    #[must_use]
    pub fn can_accept_state(&self, state: &DiscoveryState) -> bool {
        self.scene().can_accept_state(state)
    }

    pub fn turn<E>(
        &self,
        state: &mut DiscoveryState,
        cut: Cut,
        turn: impl FnOnce() -> Result<RoomView, E>,
    ) -> Result<Publication, E> {
        let mut participation = Participation::Skipped;
        let report = self
            .encounter
            .step(state, cut, || participation.run(turn))?;
        state.commit(report.state);
        let picture = match report.picture {
            scenes::discovery::Publication::Unpublished => None,
            scenes::discovery::Publication::Empty => Some(ScenePicture::EMPTY),
            scenes::discovery::Publication::Visible { groups, scroll } => Some(ScenePicture {
                scroll,
                groups: groups
                    .into_iter()
                    .map(|group| match group {
                        PictureGroup::Encounter(figures) => {
                            DrawGroup::Encounter(self.draw(figures, scroll))
                        }
                        PictureGroup::Room => DrawGroup::Room,
                    })
                    .collect(),
            }),
        };
        Ok(Publication {
            room: participation,
            sounds: report.sounds,
            reply: report.reply,
            picture,
            caret: None,
        })
    }

    fn draw(&self, figures: Vec<DiscoveryDrawing>, scroll: Pair<i32>) -> Vec<SceneFigure> {
        figures
            .into_iter()
            .filter_map(|drawing| self.placed(drawing, scroll))
            .collect()
    }

    fn placed(&self, drawing: DiscoveryDrawing, scroll: Pair<i32>) -> Option<SceneFigure> {
        let SpriteRef {
            drawing: DrawingRef(id),
            palette: PaletteRef(row),
        } = drawing.sprite;
        let figure = self.figures.get(&id)?.clone();
        let position = drawing.on_screen(scroll);
        Some(SceneFigure {
            figure,
            place: Pair {
                x: scene_coordinate(position.x),
                y: scene_coordinate(position.y),
            },
            owner: drawing.figure.colour_owner()?,
            row: u8::try_from(row).ok().and_then(SpriteSet::new)?,
        })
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub cut: CutEnd,
    pub request: Option<DiscoveryRequest>,
    pub room: RoomView,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SceneFigure {
    figure: SpriteFigure,
    place: Pair<i16>,
    owner: ActorOwner,
    row: SpriteSet,
}

const fn scene_coordinate(coordinate: i32) -> i16 {
    let [low, high, ..] = coordinate.to_le_bytes();
    i16::from_le_bytes([low, high])
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum DrawGroup {
    Encounter(Vec<SceneFigure>),
    Room,
}

struct GroupDraw {
    layers: Vec<SpriteLayer>,
    requests: Vec<SpriteDrawRequest>,
}

impl DrawGroup {
    fn draw(
        &self,
        room: &[SpriteDrawRequest],
        colours: &mut DiscoveryColours,
    ) -> Option<GroupDraw> {
        Some(match self {
            Self::Encounter(figures) => GroupDraw {
                layers: Vec::from([CinematicSpritePolicy::LAYER]),
                requests: figures
                    .iter()
                    .enumerate()
                    .map(|(rank, figure)| scene_request(rank, figure, colours))
                    .collect::<Option<_>>()?,
            },
            Self::Room => GroupDraw {
                layers: Vec::from([SpriteLayer::Samus, SpriteLayer::SamusShots]),
                requests: room
                    .iter()
                    .cloned()
                    .map(DiscoveryColours::room_request)
                    .collect::<Option<_>>()?,
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Publication {
    pub room: Participation,
    pub sounds: Vec<sound::EffectOffer>,
    pub reply: DiscoveryReply,
    picture: Option<ScenePicture>,
    caret: Option<ShownPicture>,
}

impl Publication {
    pub(crate) fn with_caret(self, caret: Option<ShownPicture>) -> Self {
        Self { caret, ..self }
    }

    #[must_use]
    pub const fn caret(&self) -> Option<&ShownPicture> {
        self.caret.as_ref()
    }

    #[must_use]
    pub fn sprites(
        &self,
        inputs: SpriteFrameInputs<'_>,
        room: &[SpriteDrawRequest],
        caret_figure: Option<&SpriteFigure>,
    ) -> Option<SpriteFrame> {
        let picture = self.picture.as_ref()?;
        let mut colours = DiscoveryColours::new(inputs.sets, CARET_COLOUR_ROW)?;
        let caret = self
            .caret
            .as_ref()
            .zip(caret_figure)
            .map(|(shown, figure)| caret_request(shown, figure, picture.scroll));
        let draws: Vec<GroupDraw> = picture
            .groups
            .iter()
            .map(|group| group.draw(room, &mut colours))
            .collect::<Option<_>>()?;
        let drawn_layers: Vec<SpriteLayer> = draws
            .iter()
            .flat_map(|draw| draw.layers.iter().copied())
            .collect();
        let layers = if drawn_layers.is_empty() {
            Vec::from([CinematicSpritePolicy::LAYER])
        } else {
            drawn_layers
        };
        let requests: Vec<SpriteDrawRequest> = caret
            .into_iter()
            .chain(draws.into_iter().flat_map(|draw| draw.requests))
            .collect();
        let order = SpriteFrameOrder::new(layers)?;
        sprite::frame(inputs.rules, &colours.sets, &order, &requests).ok()
    }
}

fn caret_request(
    shown: &ShownPicture,
    figure: &SpriteFigure,
    scroll: Pair<i32>,
) -> SpriteDrawRequest {
    let Wrapping(x) = shown.place.x;
    let Wrapping(y) = shown.place.y;
    let place = Pair {
        x: scene_coordinate(i32::from(x.cast_signed()).wrapping_sub(scroll.x)),
        y: scene_coordinate(i32::from(y.cast_signed()).wrapping_sub(scroll.y)),
    };
    CinematicSpritePolicy::windowed(SpriteRank::of::<0>()).request(
        figure.clone(),
        place,
        DiscoveryColours::CARET_OWNER,
    )
}

fn scene_request(
    rank: usize,
    figure: &SceneFigure,
    colours: &mut DiscoveryColours,
) -> Option<SpriteDrawRequest> {
    let sprite_rank = SpriteRank::new(u8::try_from(rank.checked_add(1)?).ok()?)?;
    Some(CinematicSpritePolicy::windowed(sprite_rank).request(
        figure.figure.clone(),
        figure.place,
        colours.assign(figure.owner, figure.row)?,
    ))
}

#[cfg(test)]
mod tests;
