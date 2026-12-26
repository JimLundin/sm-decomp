use crate::spritemap::Spritemap;
use render::sprite::{SpriteColourRow, SpriteFigure};
use scenes::discovery::scene::{DiscoveryScene, DrawingRef, PaletteRef, SpriteRef};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::Arc;
use types::program::clip::Clip;
use types::program::{Program, Step};

pub type Scene = super::Scene<DiscoveryScene, Vec<Spritemap>>;

impl Scene {
    const INVALID_PICTURE: &str = "discovery picture";

    pub fn validate_pictures(&self) -> Result<(), &'static str> {
        self.prepare_pictures().map(|_| ())
    }

    pub fn prepare_pictures(&self) -> Result<BTreeMap<u16, Arc<SpriteFigure>>, &'static str> {
        let content = &self.scene;
        let shows = [&content.shell.hatch, &content.baby, &content.splash]
            .into_iter()
            .flat_map(Program::steps)
            .filter_map(picture);
        let sprites = [content.shell.closed, content.shell.spent]
            .into_iter()
            .chain(content.fragments.iter().map(|part| part.sprite))
            .chain(content.droplets.iter().map(|part| part.sprite))
            .chain(shows);
        let mut figures = BTreeMap::new();
        for sprite in sprites {
            self.prepare_sprite(sprite, &mut figures)?;
        }
        Ok(figures)
    }

    fn prepare_sprite(
        &self,
        SpriteRef {
            drawing: DrawingRef(drawing),
            palette: PaletteRef(palette),
        }: SpriteRef,
        figures: &mut BTreeMap<u16, Arc<SpriteFigure>>,
    ) -> Result<(), &'static str> {
        let _ = u8::try_from(palette)
            .ok()
            .and_then(SpriteColourRow::new)
            .ok_or(Self::INVALID_PICTURE)?;
        if let Entry::Vacant(slot) = figures.entry(drawing) {
            let figure = self
                .art
                .get(usize::from(drawing))
                .and_then(Spritemap::wrapping_figure)
                .filter(|figure| !figure.pieces().is_empty())
                .ok_or(Self::INVALID_PICTURE)?;
            let _ = slot.insert(Arc::new(figure));
        }
        Ok(())
    }
}

const fn picture(step: &Step<Clip<SpriteRef>>) -> Option<SpriteRef> {
    let Step::Show { shows, .. } = step else {
        return None;
    };
    Some(*shows)
}
