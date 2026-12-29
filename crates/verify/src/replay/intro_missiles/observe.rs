use super::data_failure;
use crate::replay::weapons::word;
use crate::replay::{compare::Observation, result::Outcome};
use data::spritemap::SpriteSize;
use game::{
    exact::sprites::HIDDEN_Y,
    production::{
        intro_missile_scope::Output,
        played::intro_missiles::{ITEM, slot_id},
    },
    state::video::Oam,
};
use hud::Selection;
use types::{Pair, supplies::Stock};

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

pub(crate) fn field(name: &str, values: &[u16]) -> Observation {
    Observation {
        field: name.to_owned(),
        bytes: values.iter().copied().flat_map(u16::to_le_bytes).collect(),
    }
}

#[test]
fn picture_absence_and_the_largest_identifier_are_distinct() {
    let puffs = [
        Exhaust::Puff {
            position: Pair { x: 0, y: 0 },
            next_frame: 0,
            remaining_hold: 0,
            picture: None,
        },
        Exhaust::Puff {
            position: Pair { x: 0, y: 0 },
            next_frame: 0,
            remaining_hold: 0,
            picture: Some(u16::MAX),
        },
    ];
    assert_ne!(
        Observation::encoded(EXHAUST, &puffs[0]).unwrap(),
        Observation::encoded(EXHAUST, &puffs[1]).unwrap()
    );
    assert_eq!(
        index(usize::from(u16::MAX) + 1).err(),
        Some(crate::replay::result::Outcome::DataFailure {
            cut: None,
            source: "intro missile index or count".into(),
        })
    );
}

#[derive(serde::Serialize)]
pub(super) enum Arming {
    NoMissile,
    Missile,
    OneShotMissile,
    OneShotOther,
}

#[derive(serde::Serialize)]
struct StockReading {
    count: u16,
    arming: Arming,
    protection: u16,
}

pub(super) fn stock(count: u16, arming: Arming, protection: u16) -> Result<Observation, Outcome> {
    Observation::encoded(
        STOCK,
        &StockReading {
            count,
            arming,
            protection,
        },
    )
}

#[derive(Clone, Copy)]
pub(crate) struct WeaponState<'a> {
    pub shots: &'a projectiles::State,
    pub stock: Stock,
    pub selection: Selection,
    pub protection: u16,
}

pub(crate) fn weapon_state(
    WeaponState {
        shots: weapons,
        stock: ammo,
        selection,
        protection,
    }: WeaponState<'_>,
) -> Result<Vec<Observation>, Outcome> {
    let arming = match selection {
        Selection::Item(ITEM) => Arming::Missile,
        Selection::OneShot(ITEM) => Arming::OneShotMissile,
        Selection::OneShot(_) => Arming::OneShotOther,
        Selection::None | Selection::Item(_) => Arming::NoMissile,
    };
    let stock = stock(ammo.count, arming, protection)?;
    Ok(core::iter::once(stock).chain(shots(weapons)?).collect())
}

#[derive(serde::Serialize)]
pub(super) enum Shot {
    Free {
        trail_timer: u16,
        position_fraction: Pair<u16>,
    },
    Flying {
        body: Body,
        consumed: projectiles::ShotConsumption,
    },
    Impact(Body),
}

#[derive(serde::Serialize)]
pub(super) struct Body {
    pub trail_timer: u16,
    pub position_fraction: Pair<u16>,
    pub position_integer: Pair<u16>,
    pub speed: Pair<u16>,
    pub heading: Pair<u16>,
    pub radius: Pair<u16>,
    pub damage: u16,
    pub remaining_hold: u16,
    pub next_frame: u16,
    pub picture: Option<u16>,
    pub kind: projectiles::ShotKind,
    pub exhaust_picture: ExhaustPicture,
}

#[derive(serde::Serialize)]
pub(super) enum ExhaustPicture {
    Unassigned,
    Assigned,
}

#[derive(serde::Serialize)]
pub(super) enum Exhaust {
    Free,
    Puff {
        position: Pair<u16>,
        next_frame: u16,
        remaining_hold: u16,
        picture: Option<u16>,
    },
}

pub(crate) fn shots(weapons: &projectiles::State) -> Result<[Observation; 3], Outcome> {
    let projectiles::State { slots, exhaust, .. } = weapons;
    let projectiles::ShotCount(count) = weapons.count;
    let projectiles::ShotCooldown(cooldown) = weapons.cooldown;
    let shots = slots
        .values()
        .map(shot)
        .collect::<Result<Vec<Shot>, Outcome>>()?;
    let active_exhaust = exhaust
        .iter()
        .map(|current| match current {
            projectiles::ExhaustSlot::Free => Ok(Exhaust::Free),
            projectiles::ExhaustSlot::Puff(puff) => Ok(Exhaust::Puff {
                position: puff.position,
                next_frame: index(puff.next_frame.index())?,
                remaining_hold: puff.remaining_hold.counter_word(),
                picture: puff.picture.map(|projectiles::PictureId(picture)| picture),
            }),
        })
        .collect::<Result<Vec<Exhaust>, Outcome>>()?;
    Ok([
        field(CLOCK, &[cooldown, count]),
        Observation::encoded(SLOTS, &shots)?,
        Observation::encoded(EXHAUST, &active_exhaust)?,
    ])
}

fn index(value: usize) -> Result<u16, Outcome> {
    u16::try_from(value).map_err(|_| data_failure(None, "intro missile index or count"))
}

const fn is_sound(event: &projectiles::Event) -> bool {
    matches!(
        event,
        projectiles::Event::FireSound { .. } | projectiles::Event::ImpactSound { .. }
    )
}

fn shot(shot: &projectiles::ShotState) -> Result<Shot, Outcome> {
    Ok(match shot {
        &projectiles::ShotState::Free {
            trail,
            retained_fraction,
        } => Shot::Free {
            trail_timer: trail.counter_word(),
            position_fraction: fraction_words(retained_fraction),
        },
        projectiles::ShotState::Flying { body, consumed } => Shot::Flying {
            body: observe_body(body)?,
            consumed: *consumed,
        },
        projectiles::ShotState::Impact { body } => Shot::Impact(observe_body(body)?),
    })
}

const fn fraction_words(fraction: Pair<projectiles::PixelFraction>) -> Pair<u16> {
    let Pair {
        x: projectiles::PixelFraction(x),
        y: projectiles::PixelFraction(y),
    } = fraction;
    Pair { x, y }
}

const fn speed_words(speed: Pair<projectiles::BeamSpeed>) -> Pair<u16> {
    let Pair {
        x: projectiles::BeamSpeed(x),
        y: projectiles::BeamSpeed(y),
    } = speed;
    Pair {
        x: x.cast_unsigned(),
        y: y.cast_unsigned(),
    }
}

fn radius_words(radius: Pair<projectiles::Radius>) -> Pair<u16> {
    let Pair {
        x: projectiles::Radius(x),
        y: projectiles::Radius(y),
    } = radius;
    Pair {
        x: u16::from(x),
        y: u16::from(y),
    }
}

fn observe_body(body: &projectiles::ShotBody) -> Result<Body, Outcome> {
    let axes = body.heading.axes();
    Ok(Body {
        trail_timer: body.trail.counter_word(),
        position_fraction: fraction_words(Pair {
            x: body.position.x.fraction(),
            y: body.position.y.fraction(),
        }),
        position_integer: Pair {
            x: body.position.x.integer(),
            y: body.position.y.integer(),
        },
        speed: speed_words(body.speed),
        heading: Pair {
            x: axes.x.cast_unsigned(),
            y: axes.y.cast_unsigned(),
        },
        radius: radius_words(body.radius),
        damage: body.damage.get(),
        remaining_hold: body.remaining_hold.counter_word(),
        next_frame: index(body.next_frame.index())?,
        picture: body.picture.map(|projectiles::PictureId(picture)| picture),
        kind: body.kind,
        exhaust_picture: if body.trail_appearance.is_some() {
            ExhaustPicture::Assigned
        } else {
            ExhaustPicture::Unassigned
        },
    })
}

fn puff_words(event: &projectiles::Event) -> Option<[u16; 3]> {
    match event {
        &projectiles::Event::PuffRequest { slot, centre, .. } => {
            Some([u16::from(slot_id(slot)), centre.x, centre.y])
        }
        projectiles::Event::MissileDebit
        | projectiles::Event::ClearSelection
        | projectiles::Event::Protection(_)
        | projectiles::Event::PendingAimConsumed
        | projectiles::Event::Trail { .. }
        | projectiles::Event::FireSound { .. }
        | projectiles::Event::ImpactSound { .. } => None,
    }
}

fn candidate_words(turn: Option<&projectiles::IntroFightUpdate>) -> Vec<u16> {
    turn.into_iter()
        .flat_map(|step| step.candidates.iter())
        .flat_map(|shot| [u16::from(slot_id(shot.slot)), shot.whole_x])
        .collect()
}

pub(crate) fn actual_output(output: Option<&Output>) -> Result<Vec<Observation>, Outcome> {
    let turn = output.and_then(|out| out.turn.as_ref());
    let events = turn.into_iter().flat_map(|step| &step.events);
    let debit = index(
        events
            .clone()
            .filter(|&event| event == &projectiles::Event::MissileDebit)
            .count(),
    )?;
    let sound = index(events.clone().filter(|event| is_sound(event)).count())?;
    let puffs = events
        .filter_map(puff_words)
        .flatten()
        .collect::<Vec<u16>>();
    let contacts = output.map(|out| out.point_contacts).unwrap_or_default();
    let sprites = output
        .and_then(|out| out.sprites.as_ref())
        .into_iter()
        .flat_map(actual_oam)
        .collect::<Vec<OamPiece>>();
    Ok(Vec::from([
        field(DEBIT, &[debit]),
        field(
            IMPACT,
            output
                .and_then(|out| out.impact)
                .map(|slot| u16::from(slot_id(slot)))
                .as_slice(),
        ),
        field(PUFFS, &puffs),
        field(CANDIDATES, &candidate_words(turn)),
        field(WORLD, &[index(contacts)?]),
        field(SOUND, &[sound]),
        Observation::encoded(OAM, &sprites)?,
    ]))
}

#[derive(PartialEq, Eq, serde::Serialize)]
pub(super) struct OamPiece {
    pub x: u16,
    pub y: u16,
    pub attributes: u16,
    pub size: SpriteSize,
}

pub(super) fn pieces(low: &[[u8; 4]], high: &[u8]) -> Vec<OamPiece> {
    low.iter()
        .copied()
        .enumerate()
        .filter(|&(_, [_, y, _, _])| y != HIDDEN_Y)
        .filter_map(|(index, entry)| oam_piece(index, entry, high))
        .collect()
}

fn oam_piece(index: usize, [x, y, tile, attrs]: [u8; 4], high: &[u8]) -> Option<OamPiece> {
    let bits = high.get(index / 4)? >> ((index % 4).saturating_mul(2));
    Some(OamPiece {
        x: (u16::from(bits & 1) << 8) | u16::from(x),
        y: u16::from(y),
        attributes: u16::from_le_bytes([tile, attrs]),
        size: if bits & 2 == 0 {
            SpriteSize::Small
        } else {
            SpriteSize::Large
        },
    })
}

pub(super) fn actual_oam(oam: &Oam) -> Vec<OamPiece> {
    pieces(
        &oam.low
            .iter()
            .map(|piece| [piece.x, piece.y, piece.tile, piece.attributes])
            .collect::<Vec<[u8; 4]>>(),
        &oam.high,
    )
}

pub(crate) fn expected_events(
    prior: Option<&[u8]>,
    current: &[u8],
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let mut events = ExpectedEvents::default();
    let debit = match prior {
        Some(previous) => {
            let debit = word(previous, 0x09c6)?
                .checked_sub(word(current, 0x09c6)?)
                .ok_or_else(|| data_failure(Some(cut), "missile stock transition"))?;
            for id in (0..5_u16).rev() {
                observe_slot(previous, current, id, &mut events)?;
            }
            debit
        }
        None => 0,
    };
    let ExpectedEvents {
        impact,
        puffs,
        candidates,
    } = events;
    Ok(Vec::from([
        field(DEBIT, &[debit]),
        field(IMPACT, &impact),
        field(PUFFS, &puffs),
        field(CANDIDATES, &candidates),
        field(WORLD, &[0]),
        field(SOUND, &[0]),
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
    let slot = 2;
    let before = crate::replay::tests::FixtureWram::from_bytes(Vec::from_iter(
        std::iter::repeat_n(0, 0x2000),
    ))
    .word(0x09c6, 4)
    .word(0x0c18 + slot, 0x8100)
    .word(0x0c90 + slot, 1)
    .word(0x0b64 + slot, 50)
    .word(0x0b78 + slot, 30)
    .bytes();
    let after = crate::replay::tests::FixtureWram::from_bytes(before.clone())
        .word(0x09c6, 3)
        .word(0x0c90 + slot, 4)
        .word(0x0b64 + slot, 48)
        .bytes();
    let moving = expected_events(Some(&before), &after, 1).unwrap();
    let held = expected_events(Some(&after), &after, 2).unwrap();
    for (events, wanted) in [
        (&moving, field(PUFFS, &[1, 50, 30])),
        (&moving, field(CANDIDATES, &[1, 48])),
        (&moving, field(DEBIT, &[1])),
        (&held, field(PUFFS, &[])),
        (&held, field(CANDIDATES, &[])),
        (&held, field(DEBIT, &[0])),
    ] {
        assert_ne!(
            events.iter().position(|event| event == &wanted),
            None,
            "the events must contain {wanted:?}"
        );
    }
}
