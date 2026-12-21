use crate::spritemap::Spritemap;
use scenes::discovery::scene::{DiscoveryScene, SpriteRef};
use types::program::Step;
use types::program::clip::Clip;

pub type Scene = super::Scene<DiscoveryScene, Vec<Spritemap>>;

impl Scene {
    pub fn validate_pictures(&self) -> Result<(), &'static str> {
        let content = &self.scene;
        let shows = [&content.shell.hatch, &content.baby, &content.splash]
            .into_iter()
            .flat_map(|clip| &clip.0)
            .filter_map(picture);
        let resolves = [content.shell.closed, content.shell.spent]
            .into_iter()
            .chain(content.fragments.iter().map(|part| part.sprite))
            .chain(content.droplets.iter().map(|part| part.sprite))
            .chain(shows)
            .all(|sprite| {
                usize::from(sprite.drawing.0) < self.art.len()
                    && u8::try_from(sprite.palette.0)
                        .ok()
                        .and_then(render::sprite::SpriteColourRow::new)
                        .is_some()
            });
        if resolves {
            Ok(())
        } else {
            Err("discovery picture")
        }
    }
}

const fn picture(step: &Step<Clip<SpriteRef>>) -> Option<SpriteRef> {
    let Step::Show { shows, .. } = step else {
        return None;
    };
    Some(*shows)
}
