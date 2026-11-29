use super::{Damage, Hold};

#[test]
fn damage_and_holds_accept_zero_and_the_signed_nonnegative_limit() {
    assert!(
        Damage::try_from(0).unwrap().points() == 0,
        "invented field equality"
    );
    assert!(
        Damage::try_from(32767).unwrap().points() == 32767,
        "invented field equality"
    );
    assert!(Damage::try_from(32768).is_err());
    assert!(
        Hold::try_from(0).unwrap().updates() == 0,
        "invented field equality"
    );
    assert!(
        Hold::try_from(32767).unwrap().updates() == 32767,
        "invented field equality"
    );
    assert!(Hold::try_from(32768).is_err());
}
