use actors::slots::{Family, Placement, Slots, TurnOrder};

const PLACEMENTS: [Placement; 2] = [Placement::LowestFree, Placement::HighestFree];

const fn family(placement: Placement) -> Family {
    Family {
        placement,
        turns: TurnOrder::Ascending,
    }
}

#[test]
fn a_full_pool_places_no_arrival() {
    for placement in PLACEMENTS {
        let mut pool = Slots::restored(family(placement), [Some("old"), Some("older")]);
        pool.place(Vec::from(["lost", "also lost"]));
        assert_eq!(
            pool.places(),
            &[Some("old"), Some("older")],
            "{placement:?}"
        );
    }
}

#[test]
fn filling_the_last_free_slot_drops_the_rest() {
    for (placement, after) in [
        (
            Placement::LowestFree,
            [Some("first"), Some("old"), Some("second")],
        ),
        (
            Placement::HighestFree,
            [Some("second"), Some("old"), Some("first")],
        ),
    ] {
        let mut pool = Slots::restored(family(placement), [None, Some("old"), None]);
        pool.place(Vec::from(["first", "second", "lost"]));
        assert_eq!(pool.places(), &after, "{placement:?}");
    }
}

#[test]
fn arrivals_that_run_out_leave_the_rest_free() {
    for (placement, after) in [
        (Placement::LowestFree, [Some("first"), None, None]),
        (Placement::HighestFree, [None, None, Some("first")]),
    ] {
        let mut pool = Slots::new(family(placement));
        pool.place(Vec::from(["first"]));
        assert_eq!(pool.places(), &after, "{placement:?}");
    }
}

#[test]
fn an_arrival_in_a_later_empty_slot_waits_for_the_next_pass() {
    use actors::slots::Turned;
    let mut pool = Slots::restored(family(Placement::LowestFree), [Some(1_u8), None, Some(3)]);
    pool.take_turns(|_, age| Turned {
        stays: Some(age.strict_add(1)),
        arrivals: if age == 1 { Vec::from([0]) } else { Vec::new() },
    });
    assert_eq!(pool.places(), &[Some(2), Some(0), Some(4)]);
    pool.take_turns(|_, age| Turned::alone(Some(age.strict_add(1))));
    assert_eq!(pool.places(), &[Some(3), Some(1), Some(5)]);
}
