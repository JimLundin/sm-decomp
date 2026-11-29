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
