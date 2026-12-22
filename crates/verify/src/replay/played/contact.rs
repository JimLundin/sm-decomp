use crate::{
    replay::{compare::Observation, result::Outcome},
    source,
};
use serde::Serialize;
use types::{Hit, Side};

#[derive(Serialize)]
enum Impact {
    Absent,
    Hit { side: Side, push: u32 },
    UnrecognizedDirection { word: u16, push: u32 },
}

pub(crate) fn expected(
    field: &str,
    previous: &[u8],
    current: &[u8],
) -> Result<Observation, Outcome> {
    let protection = source::SAMUS_HIT_PROTECTION;
    let before = super::word(previous, protection)?;
    let after = super::word(current, protection)?;
    let receipt = if before == 0 && after == 95 {
        let direction = super::word(current, source::SAMUS_KNOCKBACK_X_DIRECTION)?;
        let push =
            u32::from(super::word(current, source::SAMUS_KNOCKBACK_TIMER)?).saturating_add(1);
        match direction {
            0 => Impact::Hit {
                side: Side::Left,
                push,
            },
            1 => Impact::Hit {
                side: Side::Right,
                push,
            },
            word => Impact::UnrecognizedDirection { word, push },
        }
    } else {
        Impact::Absent
    };
    Observation::encoded(field, &receipt)
}

pub(crate) fn actual(field: &str, hit: Option<Hit>) -> Result<Observation, Outcome> {
    let Some(contact) = hit else {
        return Observation::encoded(field, &Impact::Absent);
    };
    Observation::encoded(
        field,
        &Impact::Hit {
            side: contact.side,
            push: u32::from(contact.push.get()),
        },
    )
}
