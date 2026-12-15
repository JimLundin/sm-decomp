use super::data_failure;
use crate::replay::weapons::word;
use crate::replay::{compare::Observation, result::Outcome};
use game::{
    exact::oam::HIDDEN_Y,
    production::{
        intro_missile_scope::{Output, State},
        played::intro_missiles::{ITEM, slot_id},
    },
    state::video::Oam,
};
use hud::Selection;
use projectiles as w1;
use types::supplies::Stock;

pub(crate) const STOCK: &str = "weapons.intro-stock";
pub(crate) const CLOCK: &str = "weapons.intro-spacing";
pub(crate) const SLOTS: &str = "weapons.intro-slots";
pub(crate) const EXHAUST: &str = "weapons.intro-exhaust";
const DEBIT: &str = "weapons.intro-release";
pub(crate) const IMPACT: &str = "weapons.intro-impact";
const PUFFS: &str = "weapons.intro-puffs";
const CANDIDATES: &str = "weapons.intro-candidates";
const WORLD: &str = "weapons.intro-point-reads";
pub(crate) const OAM: &str = "weapons.intro-oam";
const SOUND: &str = "weapons.intro-sound";

pub(crate) fn field(name: &str, values: impl IntoIterator<Item = u16>) -> Observation {
    Observation {
        field: name.to_owned(),
        bytes: values.into_iter().flat_map(u16::to_le_bytes).collect(),
    }
}

fn id(picture: Option<&w1::PictureId>) -> u16 {
    picture
        .and_then(|picture| picture.0.parse::<u16>().ok())
        .unwrap_or(u16::MAX)
}

pub(crate) fn actual_state(state: &State) -> Vec<Observation> {
    weapon_state(
        &state.weapons,
        (state.stock, state.selection, state.protection),
    )
}

pub(crate) fn weapon_state(
    weapons: &w1::State,
    (stock, selection, protection): (Stock, Selection, u16),
) -> Vec<Observation> {
    let mut fields = Vec::from([field(
        STOCK,
        [
            stock.count,
            u16::from(selection.item() == Some(ITEM)),
            u16::from(matches!(selection, Selection::OneShot(_))),
            protection,
        ],
    )]);
    fields.extend(shots(weapons));
    fields
}

pub(crate) fn shots(weapons: &w1::State) -> [Observation; 3] {
    let w1::State {
        count,
        cooldown,
        slots,
        exhaust,
    } = weapons;
    let slots = slots.values().flat_map(parts);
    let exhaust = exhaust.iter().flat_map(|exhaust| match exhaust {
        w1::ExhaustSlot::Free => Vec::from([0]),
        w1::ExhaustSlot::Puff(puff) => Vec::from([
            1,
            puff.position.x,
            puff.position.y,
            index(puff.next_frame.index()),
            puff.remaining_hold.0,
            id(puff.picture.as_ref()),
        ]),
    });
    [
        field(CLOCK, [cooldown.0, count.0]),
        field(SLOTS, slots),
        field(EXHAUST, exhaust),
    ]
}

fn index(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

fn parts(shot: &w1::ShotState) -> Vec<u16> {
    use w1::ShotState::{Flying, Free, Impact};

    let (body, phase, consumed) = match shot {
        Free {
            trail,
            retained_fraction,
        } => return Vec::from([0, trail.0, retained_fraction.x.0, retained_fraction.y.0]),
        Flying { body, consumed } => (body, 1, u16::from(bool::from(*consumed))),
        Impact { body } => (body, 2, 0),
    };
    let axes = body.heading.axes();
    let kind = match body.kind {
        w1::ShotKind::Beam => 0,
        w1::ShotKind::Missile(w1::MissileLaunch::Pending) => 1,
        w1::ShotKind::Missile(w1::MissileLaunch::Launched) => 2,
    };
    Vec::from([
        phase,
        body.trail.0,
        body.position.x.fraction().0,
        body.position.y.fraction().0,
        body.position.x.integer(),
        body.position.y.integer(),
        body.speed.x.0.cast_unsigned(),
        body.speed.y.0.cast_unsigned(),
        axes.x.cast_unsigned(),
        axes.y.cast_unsigned(),
        u16::from(body.radius.x.0),
        u16::from(body.radius.y.0),
        body.damage.value(),
        body.remaining_hold.0,
        index(body.next_frame.index()),
        id(body.picture.as_ref()),
        kind,
        consumed,
        u16::from(body.trail_appearance.is_some()),
    ])
}

pub(crate) fn actual_output(output: Option<&Output>) -> Vec<Observation> {
    let turn = output.and_then(|out| out.turn.as_ref());
    let events = turn.into_iter().flat_map(|turn| &turn.events);
    let debit = u16::try_from(
        events
            .clone()
            .filter(|event| **event == w1::Event::MissileDebit)
            .count(),
    )
    .unwrap_or(u16::MAX);
    let sound = u16::try_from(
        events
            .clone()
            .filter(|event| matches!(event, w1::Event::FireSound(_) | w1::Event::ImpactSound(_)))
            .count(),
    )
    .unwrap_or(u16::MAX);
    let puffs = events
        .filter_map(|event| match event {
            w1::Event::PuffRequest { slot, centre, .. } => {
                Some([u16::from(slot_id(*slot)), centre.x, centre.y])
            }
            w1::Event::MissileDebit
            | w1::Event::ClearSelection
            | w1::Event::Protection(_)
            | w1::Event::PendingAimConsumed
            | w1::Event::Trail { .. }
            | w1::Event::FireSound(_)
            | w1::Event::ImpactSound(_) => None,
        })
        .flatten();
    let contacts = output.map(|out| out.point_contacts).unwrap_or_default();
    Vec::from([
        field(DEBIT, [debit]),
        field(
            IMPACT,
            output
                .and_then(|out| out.impact)
                .map(|slot| u16::from(slot_id(slot))),
        ),
        field(PUFFS, puffs),
        field(
            CANDIDATES,
            turn.into_iter()
                .flat_map(|turn| turn.candidates.iter())
                .flat_map(|shot| [u16::from(slot_id(shot.slot)), shot.whole_x]),
        ),
        field(WORLD, [index(contacts)]),
        field(SOUND, [sound]),
        field(
            OAM,
            output
                .and_then(|out| out.sprites.as_ref())
                .into_iter()
                .flat_map(actual_oam)
                .flatten(),
        ),
    ])
}

pub(crate) fn pieces(low: impl IntoIterator<Item = [u8; 4]>, high: &[u8]) -> Vec<[u16; 4]> {
    low.into_iter()
        .enumerate()
        .filter_map(|(i, [x, y, tile, attrs])| {
            if y == HIDDEN_Y {
                return None;
            }
            let bits = high.get(i / 4)? >> ((i % 4).saturating_mul(2));
            Some([
                (u16::from(bits & 1) << 8) | u16::from(x),
                u16::from(y),
                u16::from_le_bytes([tile, attrs]),
                u16::from((bits >> 1) & 1),
            ])
        })
        .collect()
}

pub(crate) fn actual_oam(oam: &Oam) -> Vec<[u16; 4]> {
    pieces(
        oam.low
            .iter()
            .map(|piece| [piece.x, piece.y, piece.tile, piece.attributes]),
        &oam.high,
    )
}

pub(crate) fn expected_events(
    prior: Option<&[u8]>,
    current: &[u8],
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let mut events = ExpectedEvents::default();
    let debit = if let Some(prior) = prior {
        let debit = word(prior, 0x09c6)?
            .checked_sub(word(current, 0x09c6)?)
            .ok_or_else(|| data_failure(Some(cut), "missile stock transition"))?;
        for id in (0..5_u16).rev() {
            observe_slot(prior, current, id, &mut events)?;
        }
        debit
    } else {
        0
    };
    let ExpectedEvents {
        impact,
        puffs,
        candidates,
    } = events;
    Ok(Vec::from([
        field(DEBIT, [debit]),
        field(IMPACT, impact),
        field(PUFFS, puffs),
        field(CANDIDATES, candidates),
        field(WORLD, [0]),
        field(SOUND, [0]),
    ]))
}

#[derive(Default)]
struct ExpectedEvents {
    impact: Vec<u16>,
    puffs: Vec<u16>,
    candidates: Vec<u16>,
}

fn observe_slot(
    prior: &[u8],
    current: &[u8],
    id: u16,
    events: &mut ExpectedEvents,
) -> Result<(), Outcome> {
    let offset = usize::from(id).saturating_mul(2);
    let before = |base: usize| word(prior, base.saturating_add(offset));
    let after = |base: usize| word(current, base.saturating_add(offset));
    let hit = before(0x0c18)? != 0x8800 && after(0x0c18)? == 0x8800;
    if hit {
        events.impact.push(id);
    }
    let flew = hit
        || (after(0x0c18)? == 0x8100
            && (before(0x0c18)? != 0x8100 || before(0x0c90)? != after(0x0c90)?));
    if flew && before(0x0c18)? == 0x8100 && before(0x0c90)? == 1 {
        events.puffs.extend([id, before(0x0b64)?, before(0x0b78)?]);
    }
    if flew {
        events.candidates.extend([id, after(0x0b64)?]);
    }
    Ok(())
}

#[test]
fn recorded_flight_and_stock_changes_report_events_even_with_stationary_scene_clocks() {
    let mut before = Vec::from_iter(std::iter::repeat_n(0, 0x2000));
    let slot = 2;
    let set = |ram: &mut [u8], address: usize, value: u16| {
        ram[address..address + 2].copy_from_slice(&value.to_le_bytes());
    };
    set(&mut before, 0x09c6, 4);
    set(&mut before, 0x0c18 + slot, 0x8100);
    set(&mut before, 0x0c90 + slot, 1);
    set(&mut before, 0x0b64 + slot, 50);
    set(&mut before, 0x0b78 + slot, 30);
    let mut after = before.clone();
    set(&mut after, 0x09c6, 3);
    set(&mut after, 0x0c90 + slot, 4);
    set(&mut after, 0x0b64 + slot, 48);
    let moving = expected_events(Some(&before), &after, 1).unwrap();
    assert!(moving.contains(&field(PUFFS, [1, 50, 30])));
    assert!(moving.contains(&field(CANDIDATES, [1, 48])));
    assert!(moving.contains(&field(DEBIT, [1])));
    let held = expected_events(Some(&after), &after, 2).unwrap();
    assert!(held.contains(&field(PUFFS, [])));
    assert!(held.contains(&field(CANDIDATES, [])));
    assert!(held.contains(&field(DEBIT, [0])));
}
