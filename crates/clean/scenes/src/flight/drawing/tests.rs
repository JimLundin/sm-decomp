use super::DRAW_ORDER;

#[test]
fn the_order_names_each_kind_once_and_ranks_them_front_first() {
    for (index, (kind, rank)) in DRAW_ORDER.iter().enumerate() {
        assert!(
            !DRAW_ORDER[..index]
                .iter()
                .any(|(earlier, _)| earlier == kind),
            "{kind:?} twice"
        );
        assert_eq!(usize::from(rank.get()), index, "{kind:?}");
    }
}
