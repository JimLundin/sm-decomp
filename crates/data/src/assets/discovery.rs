use crate::spritemap::Spritemap;
use scenes::discovery::scene::DiscoveryScene;
use types::program::Step;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub drawings: Vec<Spritemap>,
    pub content: DiscoveryScene,
}

impl Scene {
    #[must_use]
    pub fn pictures_resolve(&self) -> bool {
        let content = &self.content;
        let shows = [&content.shell.hatch, &content.baby, &content.splash]
            .into_iter()
            .flat_map(|clip| &clip.0)
            .filter_map(|step| {
                if let Step::Show { shows, .. } = step {
                    Some(*shows)
                } else {
                    None
                }
            });
        [content.shell.closed, content.shell.spent]
            .into_iter()
            .chain(content.fragments.iter().map(|part| part.sprite))
            .chain(content.droplets.iter().map(|part| part.sprite))
            .chain(shows)
            .all(|sprite| usize::from(sprite.drawing.0) < self.drawings.len())
    }
}
