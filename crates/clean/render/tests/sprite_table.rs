use render::budget::{Placing, Rules, SlotsUsed, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteDrawRequest, SpriteEntry, SpriteFigure, SpriteFrameInputs, SpriteFrameOrder, SpriteLayer,
    SpriteLook, SpritePicture, SpritePiece, SpritePriority, SpriteSettings, SpriteSize,
    SpriteTable, SpriteTableError, contribution, frame,
};
use render::{OwnerSets, SpriteSet};
use types::{Flip, Pair};

const SETS: OwnerSets = OwnerSets {
    beam: SpriteSet::FIRST,
    suit: SpriteSet::FIRST,
    flashing: SpriteSet::FIRST,
    common: SpriteSet::FIRST,
    actors_by_number: Vec::new(),
};

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;
const OLD: SpriteEntry = SpriteEntry {
    column: 265,
    row: 71,
    look: SpriteLook {
        size: SpriteSize::Large,
        picture: SpritePicture::FIRST,
        colour_row: SpriteSet::FIRST,
        priority: SpritePriority::BEHIND_ALL,
        flip: Flip::None,
    },
};
fn table() -> Check<SpriteTable> {
    Ok(SpriteTable::restore(
        Rules {
            slots: TableSize::new(16).ok_or("size")?,
        },
        vec![OLD; 16],
    )?)
}
fn request(mode: Placing, count: usize, x: i16, y: i16) -> Check<SpriteDrawRequest> {
    let piece = SpritePiece {
        offset: PieceOffset::new(0, 0).ok_or("offset")?,
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::from_wrapped(11),
            ..OLD.look
        },
    };
    Ok(SpriteDrawRequest::unclipped(
        SpriteLayer::Effects,
        SpriteFigure::new(vec![piece; count], vec![]).ok_or("figure")?,
        Pair { x, y },
        mode,
    ))
}
fn order() -> SpriteFrameOrder {
    SpriteFrameOrder::only(SpriteLayer::Effects)
}
#[test]
fn lone_replaces_the_group_after_a_full_picture() -> Check {
    let mut t = table()?;
    let plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[
            request(Placing::Capped, 16, 265, 71)?,
            request(Placing::Lone, 1, 300, 26)?,
        ],
    )
    .map_err(|_| "frame")?;
    t.apply_frame(&plan, SpriteSettings::Carry)?;
    let small = SpriteSize::Small;
    let large = SpriteSize::Large;
    let expected = [
        (9, small),
        (265, large),
        (9, large),
        (9, small),
        (9, large),
        (9, large),
        (265, small),
        (9, small),
        (265, large),
        (9, large),
        (9, small),
        (9, small),
        (9, small),
        (9, small),
        (9, small),
        (9, small),
    ];
    for (entry, (column, size)) in t.entries().iter().zip(expected) {
        assert_eq!(
            *entry,
            SpriteEntry {
                column,
                row: 71,
                look: SpriteLook {
                    size,
                    picture: SpritePicture::from_wrapped(11),
                    ..OLD.look
                }
            }
        );
    }
    Ok(())
}
#[test]
fn horizontal_reuse_reset_and_cleanup() -> Check {
    let displayed = table()?;
    let mut t = displayed.clone();
    t.horizontal(SlotsUsed(0), 0)?;
    assert_eq!(
        t.entries().first(),
        Some(&SpriteEntry {
            column: 256,
            row: 0,
            ..OLD
        })
    );
    let plan = contribution(
        SpriteFrameInputs {
            rules: t.rules(),
            sets: &SETS,
        },
        &order(),
        SlotsUsed(0),
        &[request(Placing::Lone, 2, 20, 18)?],
    )
    .map_err(|_| "append")?;
    t.append(&plan, SpriteSettings::Reset(&[1]))?;
    let look = SpriteLook {
        picture: SpritePicture::from_wrapped(11),
        ..OLD.look
    };
    assert_eq!(
        t.entries().first(),
        Some(&SpriteEntry {
            column: 276,
            row: 18,
            look
        })
    );
    assert_eq!(
        t.entries().get(1),
        Some(&SpriteEntry {
            column: 20,
            row: 18,
            look: SpriteLook {
                size: SpriteSize::Small,
                ..look
            }
        })
    );
    assert_eq!(plan.next, SlotsUsed(2));
    t.horizontal(plan.next, 255)?;
    t.finish(plan.next)?;
    assert_eq!(
        t.entries().get(2),
        Some(&SpriteEntry {
            column: 511,
            row: 240,
            ..OLD
        })
    );
    assert_eq!(displayed, table()?);
    Ok(())
}
#[test]
fn fresh_wrap_keeps_hidden_low_fields() -> Check {
    let mut t = table()?;
    let plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[request(Placing::Wrapping, 16, 27, 91)?],
    )
    .map_err(|_| "frame")?;
    t.apply_frame(&plan, SpriteSettings::Fresh)?;
    assert_eq!(
        t.entries(),
        [SpriteEntry {
            column: 27,
            row: 240,
            look: SpriteLook {
                size: SpriteSize::Small,
                picture: SpritePicture::from_wrapped(11),
                ..OLD.look
            }
        }; 16]
    );
    Ok(())
}
#[test]
fn refusal_and_restore() -> Check {
    let mut t = table()?;
    let saved = toml::to_string(&t)?;
    assert_eq!(toml::from_str::<SpriteTable>(&saved)?, t);
    assert!(toml::from_str::<SpriteTable>(&saved.replace("slots = 16", "slots = 32")).is_err());
    let plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[request(Placing::Lone, 18, 1, 2)?],
    )
    .map_err(|_| "frame")?;
    assert_eq!(
        t.apply_frame(&plan, SpriteSettings::Fresh),
        Err(SpriteTableError::Reach)
    );
    assert!(t.finish(SlotsUsed(18)).is_err());
    assert_eq!(t, table()?);
    Ok(())
}

#[test]
fn wrapping_joins_replaced_settings_before_hiding() -> Check {
    let mut t = table()?;
    let mut plan = contribution(
        SpriteFrameInputs {
            rules: t.rules(),
            sets: &SETS,
        },
        &order(),
        SlotsUsed(16),
        &[request(Placing::Wrapping, 2, 262, 7)?],
    )
    .map_err(|_| "append")?;
    let first = plan.writes.first_mut().ok_or("write")?;
    first.decoded = render::sprite::SpriteDecodedPlace::Point(Pair { x: 11, y: 4 });
    first.look = SpriteLook {
        picture: SpritePicture::from_wrapped(261),
        colour_row: SpriteSet::of::<5>(),
        priority: SpritePriority::from_wrapped(1),
        flip: Flip::Down,
        ..OLD.look
    };
    assert!(t.append(&plan, SpriteSettings::Reset(&[0, 16])).is_err());
    assert_eq!(t, table()?);
    t.append(&plan, SpriteSettings::Carry)?;
    t.finish(plan.next)?;
    assert_eq!(t.entries().first(), Some(&OLD));
    assert_eq!(
        t.entries().get(1),
        Some(&SpriteEntry {
            column: 262,
            row: 7,
            look: SpriteLook {
                picture: SpritePicture::from_wrapped(11),
                ..OLD.look
            }
        })
    );
    let hidden = SpriteEntry { row: 240, ..OLD };
    let near = SpriteEntry {
        column: 9,
        ..hidden
    };
    assert_eq!(
        t.entries().get(12..),
        Some(
            [
                hidden,
                near,
                SpriteEntry {
                    look: SpriteLook {
                        size: SpriteSize::Small,
                        ..OLD.look
                    },
                    ..hidden
                },
                near
            ]
            .as_slice()
        )
    );
    Ok(())
}
