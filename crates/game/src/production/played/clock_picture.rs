//! Encode the countdown's part of each prepared and published sprite buffer.

use canonical::Canonical;
use data::assets::countdown::Figures;
use interface_hud::CountdownPicture;

use crate::production::hud::CountdownFigures;
use crate::state::video::NmiBatch;

/// Timer sprites in OAM order. Each piece carries four low bytes and its two high bits.
#[derive(Canonical, Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockPicture {
    /// Timer sprites prepared by room or passage work.
    pub prepared: Vec<[u8; 5]>,
    /// Timer sprites copied to physical OAM at publication.
    pub published: Vec<[u8; 5]>,
}

impl ClockPicture {
    pub(super) fn play(
        &self,
        figures: Option<&Figures>,
        picture: CountdownPicture,
        publishes: bool,
    ) -> Option<Self> {
        let mut drawn = self.clone();
        drawn.prepare(figures, picture)?;
        if publishes {
            drawn.publish();
        }
        Some(drawn)
    }

    /// Spec: `CountdownShown`, `CountdownLayout`. Prepare `picture`: a shown countdown is drawn
    /// anew, an absent one leaves no timer sprites, and one kept leaves the prepared sprites as
    /// they are.
    pub(super) fn prepare(
        &mut self,
        figures: Option<&Figures>,
        picture: CountdownPicture,
    ) -> Option<()> {
        if picture == CountdownPicture::Kept {
            return Some(());
        }
        let drawn = match (figures, picture) {
            (Some(figures), _) => CountdownFigures::new(figures).ok()?.sprites(picture),
            (None, CountdownPicture::Shown { .. }) => return None,
            (None, CountdownPicture::Absent | CountdownPicture::Kept) => None,
        };
        self.prepared = match drawn {
            Some((draw, sprites)) => {
                let mut batch = NmiBatch::default();
                batch.draw_counted(draw, &sprites).ok()?;
                batch
                    .oam
                    .low
                    .iter()
                    .take(sprites.pieces.len())
                    .enumerate()
                    .map(|(i, entry)| {
                        let high = (batch.oam.high.get(i / 4).copied().unwrap_or_default()
                            >> (i % 4).wrapping_mul(2))
                            & 3;
                        [entry.x, entry.y, entry.tile, entry.attributes, high]
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        Some(())
    }

    /// A step outside play: `picture` is the HUD's for the step, by what the doors draw.
    pub(super) fn passage(
        &self,
        figures: Option<&Figures>,
        picture: CountdownPicture,
        timing: &super::Passing,
    ) -> Option<Self> {
        let mut drawn = self.clone();
        drawn.prepare(figures, picture)?;
        if timing.publishes {
            drawn.publish();
        }
        Some(drawn)
    }

    pub(super) fn publish(&mut self) {
        self.published.clone_from(&self.prepared);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_ready_picture_publishes_without_drawing_it_again() {
        use data::spritemap::{Spritemap, SpritemapEntry};
        use interface_hud::TimeLeft;
        use types::Pair;

        let digit = |tile| Spritemap {
            entries: vec![SpritemapEntry {
                attributes: data::spritemap::SpriteAttributes {
                    tile,
                    ..Default::default()
                },
                ..Default::default()
            }],
        };
        let figures = Figures {
            frame: digit(11),
            digits: core::array::from_fn(|i| digit(u16::try_from(i).unwrap())),
        };
        let picture = |seconds| CountdownPicture::Shown {
            place: interface_hud::PicturePlace::new(Pair { x: 128, y: 48 }).unwrap(),
            time: TimeLeft::new(0, seconds, 0).unwrap(),
        };
        let mut direct = ClockPicture::default();
        direct.prepare(Some(&figures), picture(59)).unwrap();
        direct.publish();
        direct.prepare(Some(&figures), picture(58)).unwrap();
        assert_ne!(direct.prepared, direct.published);
        let saved = canonical::to_bytes(&direct);
        let mut restored: ClockPicture = canonical::from_bytes(&saved).unwrap();
        direct.publish();
        restored.publish();
        assert_eq!(restored, direct);
        assert_eq!(restored.prepared, restored.published);
        restored
            .prepare(Some(&figures), CountdownPicture::Absent)
            .unwrap();
        assert_eq!(restored.prepared, Vec::<[u8; 5]>::new());
        assert_ne!(restored.published, Vec::<[u8; 5]>::new());
        restored.publish();
        assert_eq!(restored.published, Vec::<[u8; 5]>::new());
    }
}
