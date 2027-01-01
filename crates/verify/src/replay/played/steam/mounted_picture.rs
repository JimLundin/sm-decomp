#[cfg(test)]
use super::super::{open_rows, read_lock, tests::sources};
use super::{Place, read_vent, slots};
use crate::replay::blackout::word;
use crate::replay::{Outcome, data_failure};
#[cfg(test)]
use crate::replay::{
    blackout::seed,
    sprites::{oam_bytes, packed_oam},
};
use crate::source::{ENEMY_DATA, ENEMY_FRAME_COUNTER, ENEMY_SHAKE_TIMER, SlotField};
use actors::vent::puff::{PuffFigure, VentFacing};
#[cfg(test)]
use game::state::video::Video;
#[cfg(test)]
use import::rom::Rom;
use oracle_record::FrameRecord;
#[cfg(test)]
use oracle_record::{Cut, NmiKind};
#[cfg(test)]
use render::budget::SlotsUsed;
use types::Pair;

#[cfg(test)]
const ROW: &str = "chain-any-0011-DF45";
#[cfg(test)]
const OAM: std::ops::Range<usize> = 0x0370..0x0590;
const PREFIX_SLOTS: u16 = 24;
#[cfg(test)]
const VENT_SLOTS: std::ops::Range<usize> = 24..128;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn mounted_vents_preserve_the_hidden_sprite_suffix() -> Result<(), Outcome> {
    let sources = sources();
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, ROW)?;
    let image = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let rom = image.lorom();
    let assets = crate::replay::cartridge::from_rom(&image)?;
    let art = &assets.looks.shaft_vents.figures;
    let format = game::exact::save_files::Format(assets.save.clone());
    let mut previous = rows.record(164)?;
    let seed::StartOwners { mut video, .. } = seed::read(
        &previous,
        rom,
        &format,
        crate::replay::blackout::Entry::Ordinary,
    )?;
    for cut in 165..=241 {
        let current = rows.record(cut)?;
        if cut <= 239 {
            prepare_mounted_vents(&previous, &current, &mut video, art)?;
        }
        if matches!(current.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested) {
            video.batch.finalise_oam().unwrap();
            video.upload_oam();
            video.upload_cgram();
        }
        compare_suffix(&current, &video)?;
        previous = current;
    }
    super::super::tests::diagnostic("MOUNTED_VENT_OAM shaft=165..241 cuts=77 slots=24..127");
    Ok(())
}

#[cfg(test)]
fn prepare_mounted_vents(
    previous: &FrameRecord,
    current: &FrameRecord,
    video: &mut Video,
    art: &actors::vent::figures::VentFigures,
) -> Result<(), Outcome> {
    let invalid = || crate::replay::data_failure(Some(current.index), "mounted vents prefix");
    let used =
        SlotsUsed::restore(video.batch.sprites.rules(), PREFIX_SLOTS).map_err(|_| invalid())?;
    video.batch.reserve_sprites(used).map_err(|_| invalid())?;
    video.batch.clear_high_oam();
    for ObservedPuff {
        facing,
        figure,
        origin,
    } in observed_draws(previous, current)?
    {
        use render::sprite::{
            SpriteActorDepth, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteLayer,
        };
        let request = SpriteDrawRequest {
            clip: SpriteClip::Sinks,
            colours: SpriteColours::JoinedOwner(render::ColourOwner::Common),
            ..SpriteDrawRequest::unclipped(
                SpriteLayer::Actors(SpriteActorDepth::new(5).unwrap()),
                art.puff(facing, figure).clone(),
                origin,
                render::budget::Placing::Wrapping,
            )
        };
        video
            .batch
            .append_sprite_request(&data::assets::actors::BASE_COLOURS, &request)
            .unwrap();
    }
    Ok(())
}

struct ObservedPuff {
    facing: VentFacing,
    figure: PuffFigure,
    origin: Pair<i16>,
}

impl ObservedPuff {
    fn is_in_view(&self) -> bool {
        let Pair { x, y } = self.origin;
        (-128..384).contains(&x) && (-128..384).contains(&y)
    }
}

fn observed_draws(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Vec<ObservedPuff>, Outcome> {
    let camera = Pair {
        x: word(&current.wram, 0x911)?,
        y: word(&current.wram, 0x915)?,
    };
    let puffs = slots(&current.wram)?
        .into_iter()
        .map(|slot| observed_puff(previous, current, camera, slot))
        .collect::<Result<Vec<Option<ObservedPuff>>, Outcome>>()?;
    Ok(puffs
        .into_iter()
        .flatten()
        .filter(ObservedPuff::is_in_view)
        .collect())
}

fn observed_puff(
    previous: &FrameRecord,
    current: &FrameRecord,
    camera: Pair<u16>,
    slot: u16,
) -> Result<Option<ObservedPuff>, Outcome> {
    let vent = read_vent(&current.wram, slot, Place::TurningShaft)?;
    let Some(figure) = vent.puff() else {
        return Ok(None);
    };
    let offset = 0x7010_usize.wrapping_add(usize::from(slot).wrapping_mul(64));
    let shaken = shake(previous, current, slot)?;
    let types::Pair {
        x: core::num::Wrapping(vent_x),
        y: core::num::Wrapping(vent_y),
    } = vent.position;
    let x = vent_x
        .wrapping_sub(camera.x)
        .wrapping_add(word(&current.wram, offset)?)
        .wrapping_add_signed(shaken)
        .cast_signed();
    let y = vent_y
        .wrapping_sub(camera.y)
        .wrapping_add(word(&current.wram, offset.wrapping_add(2))?)
        .cast_signed();
    Ok(Some(ObservedPuff {
        facing: vent.facing,
        figure,
        origin: Pair { x, y },
    }))
}

fn draw_input(frame: &FrameRecord, slot: u16, field: SlotField, cut: u64) -> Result<u16, Outcome> {
    ENEMY_DATA
        .word(field, slot)
        .and_then(|descriptor| descriptor.read(&frame.wram))
        .map_err(|_| data_failure(Some(cut), "mounted vent draw inputs"))
}

fn shake(previous: &FrameRecord, current: &FrameRecord, slot: u16) -> Result<i16, Outcome> {
    match draw_input(previous, slot, ENEMY_SHAKE_TIMER, current.index)? {
        0 => Ok(0),
        _ => draw_input(current, slot, ENEMY_FRAME_COUNTER, current.index).map(shake_offset),
    }
}

const fn shake_offset(counter: u16) -> i16 {
    if counter & 2 == 0 { 1 } else { -1 }
}

#[cfg(test)]
fn compare_suffix(record: &FrameRecord, video: &Video) -> Result<(), Outcome> {
    compare_range(record, video, VENT_SLOTS)
}

#[cfg(test)]
fn compare_range(
    record: &FrameRecord,
    video: &Video,
    slots: std::ops::Range<usize>,
) -> Result<(), Outcome> {
    let bad = || data_failure(Some(record.index), "mounted vent OAM buffer");
    for (field, expected, actual) in [
        (
            "mounted-vent.pending-oam",
            record.wram.get(OAM).ok_or_else(bad)?,
            &video.batch.oam,
        ),
        (
            "mounted-vent.published-oam",
            record.oam.as_ref(),
            &video.memory.oam,
        ),
    ] {
        (if packed_oam(expected, slots.clone()).ok_or_else(bad)?
            == packed_oam(&oam_bytes(actual), slots.clone()).ok_or_else(bad)?
        {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut: record.index,
                field: field.into(),
            })
        })?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn compare_live_written(
    current: &FrameRecord,
    video: &Video,
    retained: usize,
) -> Result<(), Outcome> {
    compare_range(current, video, usize::from(PREFIX_SLOTS)..retained)
}

fn puff_pieces(
    art: &actors::vent::figures::VentFigures,
    &ObservedPuff { facing, figure, .. }: &ObservedPuff,
) -> usize {
    art.puff(facing, figure).pieces().len()
}

pub(crate) fn live_end(
    previous: &FrameRecord,
    current: &FrameRecord,
    art: &actors::vent::figures::VentFigures,
) -> Result<usize, Outcome> {
    let observed = observed_draws(previous, current)?;
    let written = observed
        .iter()
        .map(|puff| puff_pieces(art, puff))
        .fold(usize::from(PREFIX_SLOTS), usize::saturating_add);
    Ok(written)
}
