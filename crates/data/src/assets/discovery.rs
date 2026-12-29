use crate::spritemap::Spritemap;
use render::sprite::{SpriteColourRow, SpriteFigure};
use scenes::discovery::scene::{DiscoveryScene, DrawingRef, PaletteRef, SpriteRef};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::Arc;
use types::program::clip::Clip;
use types::program::{Program, Step};

pub type Scene = super::Scene<DiscoveryScene, Vec<Spritemap>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("discovery picture")]
    Palette,
    #[error("discovery picture")]
    Drawing,
}

impl Scene {
    pub fn validate_pictures(&self) -> Result<(), PictureError> {
        let _ = self.prepare_pictures()?;
        Ok(())
    }

    pub fn prepare_pictures(&self) -> Result<BTreeMap<u16, Arc<SpriteFigure>>, PictureError> {
        let content = &self.scene;
        let shows = [&content.shell.hatch, &content.baby, &content.splash]
            .into_iter()
            .flat_map(Program::steps)
            .filter_map(picture);
        [content.shell.closed, content.shell.spent]
            .into_iter()
            .chain(content.fragments.iter().map(|part| part.sprite))
            .chain(content.droplets.iter().map(|part| part.sprite))
            .chain(shows)
            .try_fold(BTreeMap::new(), |map, item| self.prepare_sprite(item, map))
    }

    fn prepare_sprite(
        &self,
        SpriteRef {
            drawing: DrawingRef(drawing),
            palette: PaletteRef(palette),
        }: SpriteRef,
        mut figures: BTreeMap<u16, Arc<SpriteFigure>>,
    ) -> Result<BTreeMap<u16, Arc<SpriteFigure>>, PictureError> {
        let _ = u8::try_from(palette)
            .ok()
            .and_then(SpriteColourRow::new)
            .ok_or(PictureError::Palette)?;
        if let Entry::Vacant(slot) = figures.entry(drawing) {
            let figure = self
                .art
                .get(usize::from(drawing))
                .and_then(Spritemap::wrapping_figure)
                .filter(|figure| !figure.pieces().is_empty())
                .ok_or(PictureError::Drawing)?;
            let _ = slot.insert(Arc::new(figure));
        }
        Ok(figures)
    }
}

const fn picture(step: &Step<Clip<SpriteRef>>) -> Option<SpriteRef> {
    let &Step::Show { shows, .. } = step else {
        return None;
    };
    Some(shows)
}
