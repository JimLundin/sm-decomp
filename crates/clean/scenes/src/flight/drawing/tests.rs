use super::DRAW_ORDER;

#[test]
fn the_order_names_each_kind_once() {
    for (index, kind) in DRAW_ORDER.iter().enumerate() {
        assert!(!DRAW_ORDER[..index].contains(kind), "{kind:?} twice");
    }
}
