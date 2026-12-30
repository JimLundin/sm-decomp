#[cfg(test)]
use super::SHAFT;
use super::{EFFECT_SLOTS, EffectHeader, Frame, Overlay, overlay, word};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use actors::shaft::lights::Lights;
use actors::shaft::look::AlternatingLook;
use actors::shaft::overlay::{OverlayTurn, RumbleBurst, RumbleParticle};
use core::num::Wrapping;
use oracle_record::FrameRecord;
use types::program::StepIndex;
use types::{Pair, Px};

const SOUND_LIMIT: sound::CueAllowance = sound::CueAllowance::Six;

struct ParticleSpawn {
    kind: RumbleParticle,
    centre: Pair<Px>,
}

fn fresh_particle(frame: &Frame<'_>) -> Result<Option<ParticleSpawn>, Outcome> {
    (0..EFFECT_SLOTS.count).try_fold(None, |found, slot| next_particle(frame, found, slot))
}

fn next_particle(
    frame: &Frame<'_>,
    found: Option<ParticleSpawn>,
    slot: usize,
) -> Result<Option<ParticleSpawn>, Outcome> {
    if EFFECT_SLOTS.header(frame.current, slot)? == EffectHeader::Burst
        && EFFECT_SLOTS.header(frame.previous, slot)? != EffectHeader::Burst
    {
        only_particle(found.as_ref(), spawned_particle(frame, slot)?, frame.cut)
    } else {
        Ok(found)
    }
}

fn only_particle(
    found: Option<&ParticleSpawn>,
    spawn: ParticleSpawn,
    cut: u64,
) -> Result<Option<ParticleSpawn>, Outcome> {
    match found {
        None => Ok(Some(spawn)),
        Some(_) => Err(data_failure(Some(cut), "shaft burst multiplicity")),
    }
}

fn spawned_particle(frame: &Frame<'_>, slot: usize) -> Result<ParticleSpawn, Outcome> {
    let kind = match EFFECT_SLOTS.read(frame.current, slot, EFFECT_SLOTS.cursor)? {
        0xe1ea | 0xe1ee => Ok(RumbleParticle::Smoke),
        0xe138 | 0xe13c => Ok(RumbleParticle::SmallExplosion),
        _ => Err(data_failure(Some(frame.cut), "shaft burst clip")),
    }?;
    let centre = Pair {
        x: Wrapping(EFFECT_SLOTS.read(frame.current, slot, EFFECT_SLOTS.x)?),
        y: Wrapping(EFFECT_SLOTS.read(frame.current, slot, EFFECT_SLOTS.y)?),
    };
    Ok(ParticleSpawn { kind, centre })
}

fn culled_particle(frame: &Frame<'_>) -> Result<ParticleSpawn, Outcome> {
    let x = word(frame.current, 0x0f7a)?.wrapping_sub(2);
    let y = word(frame.current, 0x0f7e)?.wrapping_add(22);
    let left = word(frame.previous, 0x0911)?;
    let top = word(frame.previous, 0x0915)?;
    if x.wrapping_sub(left) < 256 && y.wrapping_sub(top) < 256 {
        Err(data_failure(
            Some(frame.cut),
            "missing shaft burst inside view",
        ))
    } else {
        let kind = if word(frame.current, 0x05e5)? < 16_384 {
            RumbleParticle::Smoke
        } else {
            RumbleParticle::SmallExplosion
        };
        Ok(ParticleSpawn {
            kind,
            centre: Pair {
                x: Wrapping(x),
                y: Wrapping(y),
            },
        })
    }
}

fn burst(
    frame: &Frame<'_>,
    before: Option<Overlay>,
    after: Overlay,
) -> Result<Option<RumbleBurst>, Outcome> {
    let visit = super::Visit::observed(before, after);

    let spawn = match (visit, fresh_particle(frame)?, before) {
        (super::Visit::Burst | super::Visit::FinalBurst, Some(spawn), _) => Ok(Some(spawn)),
        (
            super::Visit::FinalBurst,
            None,
            Some(Overlay::Rumble {
                next: actors::shaft::overlay::BurstPoint::Second,
                ..
            }),
        ) => culled_particle(frame).map(Some),
        (super::Visit::None, None, _) => Ok(None),
        _ => Err(data_failure(Some(frame.cut), "shaft burst spawn cut")),
    }?;
    Ok(spawn.map(|particle| RumbleBurst {
        particle: particle.kind,
        centre: particle.centre,
        sound: sound::EffectOffer::usual(sound::CueId::ShaftExplosion),
    }))
}

#[derive(Clone, Copy, serde::Serialize)]
struct LightsSeen {
    beacon: Option<u16>,
    platform: Option<AlternatingLook>,
}

fn lights_seen(lights: Lights) -> Result<LightsSeen, Outcome> {
    let beacon = lights
        .beacon
        .map(|StepIndex(step)| u16::try_from(step))
        .transpose()
        .map_err(|_| data_failure(None, "beacon sample"))?;
    Ok(LightsSeen {
        beacon,
        platform: lights.platform,
    })
}

fn lights(before: &FrameRecord) -> Result<LightsSeen, Outcome> {
    let count = word(before, 0x05b6)?;
    let beacon = if word(before, 0xc400)? == 0 {
        Some((count / 8) % 8)
    } else {
        None
    };
    let platform = if (count / 2).is_multiple_of(2) {
        AlternatingLook::First
    } else {
        AlternatingLook::Second
    };
    Ok(LightsSeen {
        beacon,
        platform: Some(platform),
    })
}

#[derive(serde::Serialize)]
struct BurstSeen {
    particle: RumbleParticle,
    centre: Pair<Px>,
}

const fn burst_value(burst: RumbleBurst) -> BurstSeen {
    BurstSeen {
        particle: burst.particle,
        centre: burst.centre,
    }
}

fn observations(
    burst: Option<RumbleBurst>,
    limit: Option<sound::CueAllowance>,
    lights: Option<LightsSeen>,
) -> Result<[Observation; 3], Outcome> {
    Ok([
        Observation::encoded("shaft-actors.burst-particle", &burst.map(burst_value))?,
        Observation::encoded("shaft-actors.burst-sound-limit", &limit)?,
        Observation::encoded("shaft-actors.lights", &lights)?,
    ])
}

pub(crate) fn expected(
    frame: &Frame<'_>,
    placed: super::Placement,
    after: Overlay,
) -> Result<[Observation; 3], Outcome> {
    let before = if placed == super::Placement::New {
        None
    } else {
        Some(overlay(frame.previous)?)
    };
    let lights = due_lights(frame, before, after)?;
    let burst = burst(frame, before, after)?;
    observations(burst, burst.map(|_| SOUND_LIMIT), lights)
}

fn due_lights(
    frame: &Frame<'_>,
    before: Option<Overlay>,
    after: Overlay,
) -> Result<Option<LightsSeen>, Outcome> {
    if matches!(
        (before, after),
        (Some(Overlay::Opening), Overlay::Rumble { .. })
    ) || before == Some(Overlay::Hidden)
        && super::super::is_finished(frame.previous)
        && word(frame.previous, 0x099c)? == 0xe737
    {
        Ok(Some(lights(frame.previous)?))
    } else {
        Ok(None)
    }
}

pub(crate) fn actual(
    turn: Option<OverlayTurn>,
    receipts: &[sound::EffectOfferResult],
) -> Result<[Observation; 3], Outcome> {
    let burst = turn.and_then(|t| t.burst);
    let limit = receipts
        .iter()
        .find(|&&offer| is_ambient_explosion(offer))
        .map(|offer| offer.allowance);
    let shown = turn.and_then(|t| t.lights).map(lights_seen).transpose()?;
    observations(burst, limit, shown)
}

fn is_ambient_explosion(offer: sound::EffectOfferResult) -> bool {
    offer.cue == sound::CueId::ShaftExplosion && offer.queue == sound::SoundGroup::Ambient
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn native_shaft_lights_reach_the_palette_and_platform_on_their_own_cuts() {
    use super::super::{open_rows, read_lock, tests::sources};
    use super::HALL;
    use data::assets::shaft::PlatformTile;
    use import::rom::Rom;

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let assets = crate::replay::cartridge::from_rom(&rom).unwrap();
    let art = &assets.ceres.graphics.shaft;
    let platform_rom = [0xf918, 0xf91c].map(|address| platform_row(&rom, address));
    let decoded = platform_rom.map(|row| row.map(PlatformTile));
    assert!(art.platform == decoded, "both platform looks match ROM");
    let beacon = &assets.rooms.actors.beacon;

    let mut hall = open_rows(&sources, &lock, HALL).unwrap();
    let previous = hall.record(238).unwrap();
    let actor = hall.record(239).unwrap();
    let published = hall.record(240).unwrap();
    let request = lights(&previous).unwrap();
    show_beacon(beacon, &actor, request);
    assert!(
        platform_words(&previous) == platform_words(&actor),
        "interrupted platform tiles"
    );
    show_platform(platform_rom, &actor, &published, request);

    let mut shaft = open_rows(&sources, &lock, SHAFT).unwrap();
    let hidden = shaft.record(34).unwrap();
    let first = shaft.record(35).unwrap();
    let hidden_request = lights(&hidden).unwrap();
    show_beacon(beacon, &first, hidden_request);
    show_platform(platform_rom, &hidden, &first, hidden_request);
}

#[cfg(test)]
fn platform_words(record: &FrameRecord) -> [u16; 4] {
    record
        .vram
        .get(0x060e..=0x0611)
        .expect("the platform words")
        .try_into()
        .unwrap()
}

#[cfg(test)]
fn show_beacon(
    beacon: &data::assets::actors::BeaconColours,
    cut: &FrameRecord,
    request: LightsSeen,
) {
    let step = usize::from(request.beacon.unwrap());
    let set = beacon.sets.get(step).expect("a beacon colour set");
    let shown: Vec<Option<u16>> = (0..set.len())
        .map(|index| beacon_word(cut, index))
        .collect();
    let expected: Vec<Option<u16>> = set.iter().map(|colour| Some(colour.bits())).collect();
    assert!(shown == expected, "beacon palette at {}", cut.index);
}

#[cfg(test)]
fn beacon_word(cut: &FrameRecord, index: usize) -> Option<u16> {
    let observed = 0xc000 + 2 * data::assets::actors::BeaconColours::FIRST;
    word(cut, observed.strict_add(index.strict_mul(2))).ok()
}

#[cfg(test)]
fn show_platform(
    platform_rom: [[u8; 4]; 2],
    before: &FrameRecord,
    after: &FrameRecord,
    request: LightsSeen,
) {
    let [first_tiles, second_tiles] = platform_rom;
    let expected_tiles = match request.platform.unwrap() {
        AlternatingLook::First => first_tiles,
        AlternatingLook::Second => second_tiles,
    };
    let words = platform_words(after);
    let tiles = words.map(|word| word.to_le_bytes()[0]);
    assert!(tiles == expected_tiles, "platform tiles at {}", after.index);
    let high = words.map(|word| word.to_le_bytes()[1]);
    let before_high = platform_words(before).map(|word| word.to_le_bytes()[1]);
    assert!(
        high == before_high,
        "platform high bytes at {}",
        after.index
    );
}

#[cfg(test)]
fn platform_row(rom: &import::rom::Rom, address: u16) -> [u8; 4] {
    rom.lorom()
        .read(import::rom::RomAddress::new(0xa6, address), 4)
        .unwrap()
        .try_into()
        .unwrap()
}
