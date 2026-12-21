use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use player::appearance::{
    BodyHalf, BodyLook, Clip, ElevatorArt, Figure, MountedFrame, Paces, StandingLook,
    StandingPoseArt, StandingStepArt, Step, StepPicture,
};

use super::super::InvalidContent;
use super::{TileStrip, TileUpload, map};
use player::pose::Sprite;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub clips: Arc<Clips>,
    pub uploads: Arc<[TileUpload]>,
}

impl Body {
    pub(crate) fn validate(&self) -> Result<(), InvalidContent> {
        self.clips.validate()?;
        for entry in &self.clips.figures {
            self.validate_frames(entry)?;
        }
        Ok(())
    }

    fn validate_frames(&self, entry: &FigureClip) -> Result<(), InvalidContent> {
        if let Some(step) = (0..=u8::MAX)
            .map(Step)
            .take(entry.clip.program().0.len())
            .find(|&step| !matches!(entry.clip.frame(step), Some(frame) if self.frame_fits(frame)))
        {
            return Err(InvalidContent::BodyFrame(BodyLook {
                figure: entry.figure,
                step,
            }));
        }
        Ok(())
    }

    fn frame_fits(&self, frame: &MountedFrame) -> bool {
        if let Some(picture) = &frame.picture
            && !picture_fits(picture)
        {
            return false;
        }
        let Some(tiles) = frame.tiles else {
            return true;
        };
        let has_upload =
            |tile: player::appearance::TilesId| self.uploads.get(usize::from(tile.0)).is_some();
        std::iter::once(tiles.top)
            .chain(tiles.bottom)
            .all(has_upload)
    }
}

fn picture_fits(picture: &StepPicture) -> bool {
    let pieces_fit = picture
        .upper
        .iter()
        .chain(&picture.lower)
        .flatten()
        .all(|piece| {
            sprite_style_fits(piece.style.tile, piece.style.palette, piece.style.priority)
        });
    pieces_fit
        && picture
            .chest
            .into_iter()
            .all(|chest| sprite_style_fits(chest.tile, chest.palette, chest.priority))
}

const fn sprite_style_fits(tile: u16, palette: u8, priority: u8) -> bool {
    use render::sprite::{SpriteColourRow, SpritePicture, SpritePriority};
    SpritePicture::new(tile).is_some()
        && SpriteColourRow::new(palette).is_some()
        && SpritePriority::new(priority).is_some()
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct FigureClip {
    pub figure: Figure,
    pub clip: Clip,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "ClipRows")]
pub struct Clips {
    figures: Vec<FigureClip>,
    pub paces: Paces,
    #[serde(skip)]
    by_figure: HashMap<Figure, usize>,
}

#[derive(serde::Deserialize)]
struct ClipRows {
    figures: Vec<FigureClip>,
    paces: Paces,
}

impl TryFrom<ClipRows> for Clips {
    type Error = &'static str;

    fn try_from(rows: ClipRows) -> Result<Self, Self::Error> {
        Self::new(rows.figures, rows.paces).map_err(|_| "duplicate Samus clip")
    }
}

impl Clips {
    pub fn new(figures: Vec<FigureClip>, paces: Paces) -> Result<Self, Figure> {
        let mut by_figure = HashMap::with_capacity(figures.len());
        for (position, entry) in figures.iter().enumerate() {
            if by_figure.insert(entry.figure, position).is_some() {
                return Err(entry.figure);
            }
        }
        Ok(Self {
            figures,
            paces,
            by_figure,
        })
    }

    fn validate(&self) -> Result<(), InvalidContent> {
        if let Some(entry) = self.figures.iter().find(|entry| {
            !map::has_figure(entry.figure) || !entry.clip.admits(entry.figure, &self.paces)
        }) {
            return Err(InvalidContent::SamusClip(entry.figure));
        }
        if let Some(figure) = map::MAP
            .iter()
            .map(|entry| entry.figure())
            .find(|&figure| self.get(figure).is_none())
        {
            return Err(InvalidContent::SamusClip(figure));
        }
        Ok(())
    }

    #[must_use]
    pub fn get(&self, figure: Figure) -> Option<&Clip> {
        let entry = self.figures.get(*self.by_figure.get(&figure)?)?;
        Some(&entry.clip)
    }

    #[must_use]
    pub fn frame(&self, look: BodyLook) -> Option<&MountedFrame> {
        self.get(map::shown_figure(look.figure))?.frame(look.step)
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Standing {
    pub pictures: ElevatorArt<StandingStripId>,
    pub uploads: BTreeMap<StandingStripId, TileStrip>,
}

impl Standing {
    pub(crate) fn validate(&self, body: &Body) -> Result<(), InvalidContent> {
        use types::Side;

        self.validate_pose(body, Side::Left, &self.pictures.left)?;
        self.validate_pose(body, Side::Right, &self.pictures.right)
    }

    fn validate_pose(
        &self,
        body: &Body,
        side: types::Side,
        pose_art: &StandingPoseArt<StandingStripId>,
    ) -> Result<(), InvalidContent> {
        let clip = body
            .clips
            .get(Figure {
                pose: StandingLook::pose(side),
                sprite: Sprite::Plain,
            })
            .ok_or(InvalidContent::StandingLook(StandingLook {
                side,
                step: Step::FIRST,
            }))?;
        for step in (0..=u8::MAX).map(Step) {
            self.validate_step(StandingLook { side, step }, clip, pose_art.steps.get(&step))?;
        }
        Ok(())
    }

    fn validate_step(
        &self,
        look: StandingLook,
        clip: &Clip,
        painting: Option<&StandingStepArt<StandingStripId>>,
    ) -> Result<(), InvalidContent> {
        if clip.hold(look.step).is_some() != painting.is_some() {
            return Err(InvalidContent::StandingLook(look));
        }
        if let Some(painting) = painting {
            self.validate_half(look, &painting.upper)?;
            self.validate_half(look, &painting.lower)?;
        }
        Ok(())
    }

    fn validate_half(
        &self,
        look: StandingLook,
        half: &BodyHalf<StandingStripId>,
    ) -> Result<(), InvalidContent> {
        if !half.pieces.iter().all(|piece| {
            sprite_style_fits(piece.style.tile, piece.style.palette, piece.style.priority)
        }) {
            return Err(InvalidContent::StandingLook(look));
        }
        if let Some(strip) = std::iter::once(half.first_strip)
            .chain(half.second_strip)
            .find(|strip| !self.uploads.contains_key(strip))
        {
            return Err(InvalidContent::StandingStrip(strip));
        }
        Ok(())
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct StandingStripId(pub u16);
