use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use player::appearance::{
    Admission, BodyHalf, BodyLook, BodyPiece, Clip, ElevatorArt, Figure, FrameTiles, MountedFrame,
    Paces, StandingLook, StandingPoseArt, StandingStepArt, Step, StepPicture, TilesId,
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
        let steps = (0..=u8::MAX)
            .map(Step)
            .take(entry.clip.program().steps().len());
        for step in steps {
            self.validate_frame(entry, step)?;
        }
        Ok(())
    }

    fn validate_frame(&self, entry: &FigureClip, step: Step) -> Result<(), InvalidContent> {
        let look = BodyLook {
            figure: entry.figure,
            step,
        };
        let frame = entry
            .clip
            .frame(step)
            .ok_or(InvalidContent::BodyFrame(look))?;
        self.validate_drawing(frame, look)
    }

    fn validate_drawing(&self, frame: &MountedFrame, look: BodyLook) -> Result<(), InvalidContent> {
        let invalid = InvalidContent::BodyFrame(look);
        match frame
            .picture
            .as_ref()
            .filter(|picture| !is_picture_drawable(picture))
        {
            Some(_) => Err(invalid),
            None => Ok(()),
        }?;
        if let Some(tiles) = frame.tiles {
            self.validate_uploads(tiles, invalid)?;
        }
        Ok(())
    }

    fn validate_uploads(
        &self,
        tiles: FrameTiles,
        invalid: InvalidContent,
    ) -> Result<(), InvalidContent> {
        for TilesId(index) in std::iter::once(tiles.top).chain(tiles.bottom) {
            let _ = self.uploads.get(usize::from(index)).ok_or(invalid)?;
        }
        Ok(())
    }
}

fn is_picture_drawable(picture: &StepPicture) -> bool {
    picture
        .upper
        .iter()
        .chain(&picture.lower)
        .flatten()
        .all(is_piece_drawable)
        && picture
            .chest
            .into_iter()
            .all(|chest| is_style_drawable(chest.tile, chest.palette, chest.priority))
}

const fn is_piece_drawable(piece: &BodyPiece) -> bool {
    let style = piece.style;
    is_style_drawable(style.tile, style.palette, style.priority)
}

const fn is_style_drawable(tile: u16, palette: u8, priority: u8) -> bool {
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

const fn clip_figure(entry: &FigureClip) -> Figure {
    entry.figure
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

impl FigureClip {
    fn validate(&self, native: &map::NativeFigures, paces: &Paces) -> Result<(), InvalidContent> {
        if native.has_figure(self.figure)
            && self.clip.admits(self.figure, paces) == Admission::Admitted
        {
            Ok(())
        } else {
            Err(InvalidContent::SamusClip(self.figure))
        }
    }
}

impl Clips {
    pub fn new(figures: Vec<FigureClip>, paces: Paces) -> Result<Self, Figure> {
        let by_figure = super::super::positions(&figures, clip_figure)?;
        Ok(Self {
            figures,
            paces,
            by_figure,
        })
    }

    fn validate(&self) -> Result<(), InvalidContent> {
        let native = map::NativeFigures::from_map().map_err(InvalidContent::SamusClip)?;
        for entry in &self.figures {
            entry.validate(&native, &self.paces)?;
        }
        for entry in &map::MAP {
            let figure = entry.figure();
            let _ = self.get(figure).ok_or(InvalidContent::SamusClip(figure))?;
        }
        Ok(())
    }

    #[must_use]
    pub fn get(&self, figure: Figure) -> Option<&Clip> {
        let entry = self.figures.get(self.by_figure.get(&figure).copied()?)?;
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
        match (clip.hold(look.step), painting) {
            (Some(_), Some(drawing)) => {
                self.validate_half(look, &drawing.upper)?;
                self.validate_half(look, &drawing.lower)
            }
            (None, None) => Ok(()),
            (Some(_), None) | (None, Some(_)) => Err(InvalidContent::StandingLook(look)),
        }
    }

    fn validate_half(
        &self,
        look: StandingLook,
        half: &BodyHalf<StandingStripId>,
    ) -> Result<(), InvalidContent> {
        match half.pieces.iter().find(|piece| !is_piece_drawable(piece)) {
            Some(_) => Err(InvalidContent::StandingLook(look)),
            None => Ok(()),
        }?;
        for strip in std::iter::once(half.first_strip).chain(half.second_strip) {
            let _ = self
                .uploads
                .get(&strip)
                .ok_or(InvalidContent::StandingStrip(strip))?;
        }
        Ok(())
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct StandingStripId(pub u16);
