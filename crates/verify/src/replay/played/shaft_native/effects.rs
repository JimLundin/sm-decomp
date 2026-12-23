#[cfg(test)]
use super::SHAFT;
use super::{Frame, Overlay, overlay, word};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use actors::shaft::lights::{BeaconStep, Lights};
use actors::shaft::look::AlternatingLook;
use actors::shaft::overlay::{OverlayTurn, RumbleBurst, RumbleParticle};
use core::num::Wrapping;
use oracle_record::FrameRecord;
use types::{Pair, Px};

const PROJECTILE_HEADER: usize = 0x1997;
const PROJECTILE_X: usize = 0x1a4b;
const PROJECTILE_Y: usize = 0x1a93;
const PROJECTILE_CLIP: usize = 0x1b47;
const DUST_OR_EXPLOSION: u16 = 0xe509;
const SOUND_LIMIT: sound::CueAllowance = sound::CueAllowance::Six;

struct ParticleSpawn {
    kind: RumbleParticle,
    centre: Pair<Px>,
}

fn fresh_particle(frame: &Frame<'_>) -> Result<Option<ParticleSpawn>, Outcome> {
    let mut particle = None;
    for slot in (0..36).step_by(2) {
        let header = PROJECTILE_HEADER.saturating_add(slot);
        if word(frame.current, header)? != DUST_OR_EXPLOSION
            || word(frame.previous, header)? == DUST_OR_EXPLOSION
        {
            continue;
        }
        let kind = match word(frame.current, PROJECTILE_CLIP.saturating_add(slot))? {
            0xe1ea | 0xe1ee => Ok(RumbleParticle::Smoke),
            0xe138 | 0xe13c => Ok(RumbleParticle::SmallExplosion),
            _ => Err(data_failure(Some(frame.cut), "shaft burst clip")),
        }?;
        let centre = Pair {
            x: Wrapping(word(frame.current, PROJECTILE_X.saturating_add(slot))?),
            y: Wrapping(word(frame.current, PROJECTILE_Y.saturating_add(slot))?),
        };
        if particle.replace(ParticleSpawn { kind, centre }).is_some() {
            return Err(data_failure(Some(frame.cut), "shaft burst multiplicity"));
        }
    }
    Ok(particle)
}

fn culled_particle(frame: &Frame<'_>) -> Result<ParticleSpawn, Outcome> {
    let x = word(frame.current, 0x0f7a)?.wrapping_sub(2);
    let y = word(frame.current, 0x0f7e)?.wrapping_add(22);
    let left = word(frame.previous, 0x0911)?;
    let top = word(frame.previous, 0x0915)?;
    if x.wrapping_sub(left) < 256 && y.wrapping_sub(top) < 256 {
        return Err(data_failure(
            Some(frame.cut),
            "missing shaft burst inside view",
        ));
    }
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

fn burst(
    frame: &Frame<'_>,
    before: Option<Overlay>,
    after: Overlay,
) -> Result<Option<RumbleBurst>, Outcome> {
    let visit = super::Visit::observed(before, after);

    let spawn = match (visit, fresh_particle(frame)?) {
        (super::Visit::Burst | super::Visit::FinalBurst, Some(spawn)) => Ok(Some(spawn)),
        (super::Visit::FinalBurst, None)
            if matches!(
                before,
                Some(Overlay::Rumble {
                    next: actors::shaft::overlay::BurstPoint::Second,
                    ..
                })
            ) =>
        {
            culled_particle(frame).map(Some)
        }
        (super::Visit::None, None) => Ok(None),
        _ => Err(data_failure(Some(frame.cut), "shaft burst spawn cut")),
    }?;
    Ok(spawn.map(|particle| RumbleBurst {
        particle: particle.kind,
        centre: particle.centre,
        sound: sound::EffectOffer::usual(sound::CueId::ShaftExplosion),
    }))
}

fn lights(before: &FrameRecord) -> Result<Lights, Outcome> {
    let count = word(before, 0x05b6)?;
    let beacon = if word(before, 0xc400)? == 0 {
        BeaconStep::new((count / 8) % 8)
    } else {
        None
    };
    let platform = if (count / 2).is_multiple_of(2) {
        AlternatingLook::First
    } else {
        AlternatingLook::Second
    };
    Ok(Lights {
        beacon,
        platform: Some(platform),
    })
}

fn observations(
    burst: Option<RumbleBurst>,
    limit: Option<sound::CueAllowance>,
    lights: Option<Lights>,
) -> Result<[Observation; 3], Outcome> {
    Ok([
        Observation::encoded(
            "shaft-actors.burst-particle",
            &burst.map(|b| (b.particle, b.centre)),
        )?,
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
    let lights_due = matches!(
        (before, after),
        (Some(Overlay::Opening), Overlay::Rumble { .. })
    ) || before == Some(Overlay::Hidden)
        && super::super::finished(frame.previous)
        && word(frame.previous, 0x099c)? == 0xe737;
    let lights = if lights_due {
        Some(lights(frame.previous)?)
    } else {
        None
    };
    let burst = burst(frame, before, after)?;
    observations(burst, burst.map(|_| SOUND_LIMIT), lights)
}

pub(crate) fn actual(
    turn: Option<OverlayTurn>,
    receipts: &[sound::EffectOfferResult],
) -> Result<[Observation; 3], Outcome> {
    let burst = turn.and_then(|t| t.burst);
    let limit = receipts
        .iter()
        .find(|offer| {
            offer.cue == sound::CueId::ShaftExplosion && offer.queue == sound::SoundGroup::Ambient
        })
        .map(|offer| offer.allowance);
    observations(burst, limit, turn.and_then(|t| t.lights))
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn native_shaft_lights_reach_the_palette_and_platform_on_their_own_cuts() {
    use super::super::{open_rows, read_lock, tests::sources};
    use super::HALL;
    use data::assets::{actors::BeaconColours, shaft::PlatformTile};
    use import::rom::{Rom, RomAddress};

    let platform =
        |record: &FrameRecord| -> [u16; 4] { record.vram[0x060e..=0x0611].try_into().unwrap() };
    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let assets = crate::replay::cartridge::from_rom(&rom).unwrap();
    let art = &assets.ceres.graphics.shaft;
    let platform_rom = [0xf918, 0xf91c].map(|address| {
        <[u8; 4]>::try_from(rom.lorom().read(RomAddress::new(0xa6, address), 4).unwrap()).unwrap()
    });
    let decoded = platform_rom.map(|row| row.map(PlatformTile));
    assert!(art.platform == decoded, "both platform looks match ROM");
    let beacon = &assets.rooms.actors.beacon;
    let show_beacon = |cut: &FrameRecord, request: Lights| {
        let step = request.beacon.unwrap();
        let observed = 0xc000 + 2 * BeaconColours::FIRST;
        let matches = beacon.sets[usize::from(step.place())]
            .iter()
            .enumerate()
            .all(|(index, colour)| word(cut, observed + 2 * index).ok() == Some(colour.bits()));
        assert!(matches, "beacon palette at {}", cut.index);
    };
    let show_platform = |before: &FrameRecord, after: &FrameRecord, request: Lights| {
        let asset_index = match request.platform.unwrap() {
            AlternatingLook::First => 0,
            AlternatingLook::Second => 1,
        };
        let words = platform(after);
        let matches = words.map(|word| word.to_le_bytes()[0]) == platform_rom[asset_index];
        assert!(matches, "platform tiles at {}", after.index);
        let preserved = words.map(|word| word.to_le_bytes()[1])
            == platform(before).map(|word| word.to_le_bytes()[1]);
        assert!(preserved, "platform high bytes at {}", after.index);
    };

    let mut hall = open_rows(&sources, &lock, HALL).unwrap();
    let previous = hall.record(238).unwrap();
    let actor = hall.record(239).unwrap();
    let published = hall.record(240).unwrap();
    let request = lights(&previous).unwrap();
    show_beacon(&actor, request);
    let retained = platform(&previous) == platform(&actor);
    assert!(retained, "interrupted platform tiles");
    show_platform(&actor, &published, request);

    let mut shaft = open_rows(&sources, &lock, SHAFT).unwrap();
    let hidden = shaft.record(34).unwrap();
    let first = shaft.record(35).unwrap();
    let hidden_request = lights(&hidden).unwrap();
    show_beacon(&first, hidden_request);
    show_platform(&hidden, &first, hidden_request);
}
