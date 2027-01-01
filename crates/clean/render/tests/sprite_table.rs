#![cfg(test)]

use render::budget::{Placing, Rules, SlotsUsed, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteContribution, SpriteDrawRequest, SpriteEntry, SpriteFigure, SpriteFrameInputs,
    SpriteFrameOrder, SpriteHalf, SpriteLayer, SpriteLook, SpritePicture, SpritePiece,
    SpritePriority, SpritePublication, SpriteReplacement, SpriteSetting, SpriteSettings,
    SpriteSize, SpriteTable, SpriteTableError, contribution, frame,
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
fn table() -> SpriteTable {
    SpriteTable::restore(
        Rules {
            slots: TableSize::new(16).unwrap(),
        },
        std::iter::repeat_n(OLD, 16).collect(),
    )
    .unwrap()
}
fn request(mode: Placing, count: usize, x: i16, y: i16) -> SpriteDrawRequest {
    let piece = SpritePiece {
        offset: PieceOffset::new(0, 0).unwrap(),
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::from_wrapped(11),
            ..OLD.look
        },
    };
    SpriteDrawRequest::unclipped(
        SpriteLayer::Effects,
        SpriteFigure::new(std::iter::repeat_n(piece, count).collect(), Vec::new()).unwrap(),
        Pair { x, y },
        mode,
    )
}
fn order() -> SpriteFrameOrder {
    SpriteFrameOrder::only(SpriteLayer::Effects)
}
#[test]
fn lone_replaces_the_group_after_a_full_picture() {
    let mut t = table();
    let plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[
            request(Placing::Capped, 16, 265, 71),
            request(Placing::Lone, 1, 300, 26),
        ],
    )
    .unwrap();

    t.apply_frame(&plan, publication(&[LONE])).unwrap();
    assert_eq!(t.entries(), lone_expected());
}
const NEAR: SpriteSetting = SpriteSetting {
    half: SpriteHalf::Near,
    size: SpriteSize::Small,
};
const FAR: SpriteSetting = SpriteSetting {
    half: SpriteHalf::Far,
    ..NEAR
};
const BIG: SpriteSetting = SpriteSetting {
    size: SpriteSize::Large,
    ..NEAR
};
const BOTH: SpriteSetting = SpriteSetting {
    size: SpriteSize::Large,
    ..FAR
};
const LONE: SpriteReplacement = [
    NEAR, BOTH, BIG, NEAR, BIG, BIG, FAR, NEAR, BOTH, BIG, NEAR, NEAR, NEAR, NEAR, NEAR, NEAR,
];
fn publication(replacements: &[SpriteReplacement]) -> SpritePublication<'_> {
    SpritePublication {
        replacements,
        ..SpriteSettings::Carry.into()
    }
}
const fn drawn(column: u16, row: u8, size: SpriteSize) -> SpriteEntry {
    SpriteEntry {
        column,
        row,
        look: SpriteLook {
            size,
            picture: SpritePicture::from_wrapped(11),
            ..OLD.look
        },
    }
}
const fn lone_expected() -> [SpriteEntry; 16] {
    let small = drawn(9, 71, SpriteSize::Small);
    let large = drawn(9, 71, SpriteSize::Large);
    let far = drawn(265, 71, SpriteSize::Small);
    let both = drawn(265, 71, SpriteSize::Large);
    [
        small, both, large, small, large, large, far, small, both, large, small, small, small,
        small, small, small,
    ]
}
#[test]
fn horizontal_reuse_reset_and_cleanup() {
    let displayed = table();
    let mut t = displayed.clone();
    prepare_horizontal_slot(&mut t);
    let next = append_reset(&mut t);
    check_cleanup(&mut t, next);
    assert_eq!(displayed, table());
}
fn prepare_horizontal_slot(t: &mut SpriteTable) {
    t.horizontal(SlotsUsed::NONE, 0).unwrap();
    assert_eq!(
        t.entries().first(),
        Some(&SpriteEntry {
            column: 256,
            row: 0,
            ..OLD
        })
    );
}

fn append_reset(t: &mut SpriteTable) -> SlotsUsed {
    let plan = contribution(
        SpriteFrameInputs {
            rules: t.rules(),
            sets: &SETS,
        },
        &order(),
        SlotsUsed::NONE,
        &[request(Placing::Lone, 2, 20, 18)],
    )
    .unwrap();
    t.append(&plan, SpriteSettings::Reset(&[1]).into()).unwrap();

    assert_eq!(
        t.entries().first(),
        Some(&drawn(276, 18, SpriteSize::Large))
    );
    assert_eq!(t.entries().get(1), Some(&drawn(20, 18, SpriteSize::Small)));
    assert_eq!(plan.next().count(), 2);
    plan.next()
}

fn check_cleanup(t: &mut SpriteTable, next: SlotsUsed) {
    t.horizontal(next, 255).unwrap();
    t.finish(next).unwrap();
    assert_eq!(
        t.entries().get(2),
        Some(&SpriteEntry {
            column: 511,
            row: 240,
            ..OLD
        })
    );
}
#[test]
fn fresh_wrap_keeps_hidden_low_fields() {
    let mut t = table();
    let plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[request(Placing::Wrapping, 16, 27, 91)],
    )
    .unwrap();
    t.apply_frame(&plan, SpriteSettings::Fresh.into()).unwrap();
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
}
#[test]
fn refusal_and_restore() {
    let mut t = table();
    let saved = toml::to_string(&t).unwrap();
    assert_eq!(toml::from_str::<SpriteTable>(&saved).unwrap(), t);
    assert_eq!(
        toml::from_str::<SpriteTable>(&saved.replace("slots = 16", "slots = 32")).ok(),
        None
    );
    let plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[request(Placing::Lone, 18, 1, 2)],
    )
    .unwrap();
    assert_eq!(
        t.apply_frame(&plan, SpriteSettings::Fresh.into()),
        Err(SpriteTableError::Reach)
    );
    assert_eq!(
        t.finish(SlotsUsed::restore(Rules::REFERENCE, 18).unwrap()),
        Err(SpriteTableError::Reach)
    );
    assert_eq!(t, table());
}

fn run(rules: Rules, start: u16, draw: SpriteDrawRequest) -> SpriteContribution {
    contribution(
        SpriteFrameInputs { rules, sets: &SETS },
        &order(),
        SlotsUsed::restore(rules, start).unwrap(),
        &[draw],
    )
    .unwrap()
}
const WRAP: SpriteReplacement = [
    BOTH, BIG, NEAR, NEAR, NEAR, FAR, NEAR, NEAR, FAR, FAR, NEAR, NEAR, BOTH, BIG, FAR, BIG,
];

#[test]
fn wrapping_joins_replaced_settings_before_hiding() {
    let mut t = table();
    let plan = run(t.rules(), 16, request(Placing::Wrapping, 2, 262, 7));
    assert_eq!(
        t.append(
            &plan,
            SpritePublication {
                initial: SpriteSettings::Reset(&[0, 16]),
                ..publication(&[WRAP])
            }
        ),
        Err(SpriteTableError::Outside)
    );
    assert_eq!(t, table());
    t.append(&plan, publication(&[WRAP])).unwrap();
    t.finish(plan.next()).unwrap();
    assert_eq!(t.entries(), wrapped_expected());
}
const fn wrapped_expected() -> [SpriteEntry; 16] {
    let hidden = SpriteEntry { row: 240, ..OLD };
    let near = SpriteEntry {
        column: 9,
        ..hidden
    };
    let far = SpriteEntry {
        look: SpriteLook {
            size: SpriteSize::Small,
            ..OLD.look
        },
        ..hidden
    };
    let small = SpriteEntry { column: 9, ..far };
    [
        OLD,
        drawn(262, 7, SpriteSize::Large),
        small,
        small,
        small,
        far,
        small,
        small,
        far,
        far,
        small,
        small,
        hidden,
        near,
        far,
        near,
    ]
}

#[test]
fn repeated_groups_require_one_replacement_per_visit() {
    let mut t = table();
    let mut plan = run(t.rules(), 15, request(Placing::Lone, 2, 20, 18));
    plan.writes.push(*plan.writes.last().unwrap());
    for replacements in [[LONE].as_slice(), [LONE, WRAP, LONE].as_slice()] {
        assert_eq!(
            t.append(
                &plan,
                SpritePublication {
                    initial: SpriteSettings::Fresh,
                    ..publication(replacements)
                }
            ),
            Err(SpriteTableError::Dimensions)
        );
        assert_eq!(t, table());
    }
    t.append(&plan, publication(&[LONE, WRAP])).unwrap();
    assert_eq!(t.entries().get(15), Some(&drawn(20, 18, SpriteSize::Large)));
}

#[test]
fn later_owner_can_reset_only_its_slot() {
    let mut carried = table();
    let first = run(carried.rules(), 0, request(Placing::Capped, 2, 265, 71));
    carried
        .append(&first, SpriteSettings::Carry.into())
        .unwrap();
    let mut reset = carried.clone();
    let second = run(reset.rules(), 0, request(Placing::Capped, 1, 20, 18));
    carried
        .append(&second, SpriteSettings::Carry.into())
        .unwrap();
    reset
        .append(&second, SpriteSettings::Reset(&[0]).into())
        .unwrap();
    assert_eq!(
        carried.entries().first(),
        Some(&drawn(276, 18, SpriteSize::Large))
    );
    assert_eq!(
        reset.entries().first(),
        Some(&drawn(20, 18, SpriteSize::Small))
    );
    for t in [reset, carried] {
        assert_eq!(t.entries().get(1), Some(&drawn(265, 71, SpriteSize::Large)));
    }
}

#[test]
fn reset_between_wrap_and_reuse_keeps_new_size() {
    let mut t = table();
    let mut plan = frame(
        t.rules(),
        &SETS,
        &order(),
        &[
            request(Placing::Wrapping, 16, 265, 71),
            request(Placing::Capped, 1, 20, 18),
        ],
    )
    .unwrap();
    let last = plan.writes.last_mut().unwrap();
    *last = render::sprite::SpritePlacedPiece {
        look: SpriteLook {
            size: SpriteSize::Large,
            ..last.look
        },
        ..*last
    };
    t.apply_frame(
        &plan,
        SpritePublication {
            reset_before_write: &[16],
            ..SpriteSettings::Fresh.into()
        },
    )
    .unwrap();
    assert_eq!(t.entries().first(), Some(&drawn(20, 18, SpriteSize::Large)));
    assert_eq!(
        t.entries().get(1),
        Some(&drawn(265, 240, SpriteSize::Small))
    );
}

#[test]
fn invalid_tail_preserves_prepared_slots() {
    let mut t = table();
    t.horizontal(SlotsUsed::restore(t.rules(), 1).unwrap(), 42)
        .unwrap();
    let prepared = t.clone();
    let mut plan = run(t.rules(), 0, request(Placing::Capped, 1, 20, 18));
    let outside = run(Rules::REFERENCE, 16, request(Placing::Capped, 1, 27, 19));
    plan.writes.extend(outside.writes);
    assert_eq!(
        t.append(&plan, SpriteSettings::Reset(&[0, 1]).into()),
        Err(SpriteTableError::Outside)
    );
    assert_eq!(t, prepared);
}

#[test]
fn wrapping_publication_joins_the_second_column() {
    let mut t = table();
    let plan = run(t.rules(), 16, request(Placing::Wrapping, 2, 262, 7));
    let supplied = [
        BOTH, FAR, NEAR, NEAR, NEAR, FAR, NEAR, NEAR, FAR, FAR, NEAR, NEAR, NEAR, NEAR, NEAR, NEAR,
    ];
    t.append(&plan, publication(&[supplied])).unwrap();
    t.finish(plan.next()).unwrap();
    check_second_column(&t);
}

fn check_second_column(t: &SpriteTable) {
    let near = SpriteEntry {
        column: 9,
        row: 240,
        look: SpriteLook {
            size: SpriteSize::Small,
            ..OLD.look
        },
    };
    let far = SpriteEntry {
        column: 265,
        ..near
    };
    assert_eq!(
        t.entries(),
        [
            OLD,
            drawn(262, 7, SpriteSize::Small),
            near,
            near,
            near,
            far,
            near,
            near,
            far,
            far,
            near,
            near,
            near,
            near,
            near,
            near
        ]
    );
}

#[test]
fn reset_requires_an_ordinary_write() {
    let mut t = table();
    let plan = run(t.rules(), 15, request(Placing::Lone, 2, 20, 18));
    for index in [1, 2] {
        assert_eq!(
            t.append(
                &plan,
                SpritePublication {
                    initial: SpriteSettings::Fresh,
                    reset_before_write: &[index],
                    replacements: &[LONE]
                }
            ),
            Err(SpriteTableError::Outside)
        );
        assert_eq!(t, table());
    }
}

#[test]
fn beyond_uses_the_selected_budget_group() {
    let rules = Rules {
        slots: TableSize::new(32).unwrap(),
    };
    let mut t = SpriteTable::restore(rules, std::iter::repeat_n(OLD, 32).collect()).unwrap();
    let plan = run(rules, 33, request(Placing::Lone, 1, 300, 26));
    t.append(&plan, publication(&[[NEAR; 16]])).unwrap();
    let near = SpriteEntry {
        column: 9,
        look: SpriteLook {
            size: SpriteSize::Small,
            ..OLD.look
        },
        ..OLD
    };
    let (first, second) = t.entries().split_at_checked(16).unwrap();
    assert_eq!(first, [OLD; 16]);
    assert_eq!(second, [near; 16]);
}
