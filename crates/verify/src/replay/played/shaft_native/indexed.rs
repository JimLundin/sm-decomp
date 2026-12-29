#[cfg(test)]
pub(in crate::replay::played) mod paired;

use super::{overlay_picture, word};
use crate::replay::played::room_video::{Lane, Picture};
use crate::replay::{
    compare::Observation,
    data_failure,
    index::{Case, Start},
    played::{PictureScope, Run, rows::Turn},
    readers::ExpectedCut,
    result::Outcome,
    runner,
    sprites::{SpritePicture, SpriteTile, oam_bytes},
};
use core::ops::Range;
use game::production::played::{room_video::RoomVideo, station};
use game::state::video::{CgramWord, OAM_SPRITES, Oam, Registers, Video};
use oracle_record::FrameRecord;

fn is_c1_field(field: &Observation) -> bool {
    field.field.starts_with("shaft-effects.slot-")
        || field.field.starts_with("shaft-actors.clock.")
        || matches!(
            field.field.as_str(),
            overlay_picture::CURSOR | overlay_picture::HOLD | overlay_picture::FIGURE
        )
}

fn difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: field.into(),
    }
}

#[derive(Clone, Copy)]
struct PictureVideos<'a> {
    produced: &'a RoomVideo,
    held: &'a RoomVideo,
}

struct DrawComparison {
    native: SpritePicture,
    produced: SpritePicture,
    held: SpritePicture,
}

impl DrawComparison {
    fn at(
        PictureVideos {
            produced: room,
            held: prior,
        }: PictureVideos<'_>,
        turn: &Turn<'_>,
        lane: Lane,
    ) -> Result<Self, Outcome> {
        let record = turn.current;
        let display = crate::ppu::registers(&record.ppu);
        Ok(match lane {
            Lane::Published => Self {
                native: SpritePicture::published(&record.oam, &display)?,
                produced: physical_sprites(&room.video, &display)?,
                held: physical_sprites(&prior.video, &display)?,
            },
            Lane::Prepared => Self {
                native: SpritePicture::prepared(
                    recorded_shadow(record, turn.cut)?,
                    usize::from(word(record, 0x0590)?) / 4,
                    &display,
                )?,
                produced: prepared_video(&room.video, &display)?,
                held: prepared_video(&prior.video, &display)?,
            },
        })
    }

    fn compare(
        &self,
        cut: u64,
        field: &str,
        slots: Range<usize>,
    ) -> Result<PictureRead<Observation>, Outcome> {
        let expected = selected_draws(&self.native, slots.clone())?;
        let actual = selected_draws(&self.produced, slots.clone())?;
        (if expected == actual {
            Ok(())
        } else {
            Err(difference(cut, field))
        })?;
        Ok(PictureRead {
            native: Observation {
                field: field.into(),
                bytes: expected,
            },
            held: Observation {
                field: field.into(),
                bytes: selected_draws(&self.held, slots)?,
            },
        })
    }
}

fn recorded_shadow(record: &FrameRecord, cut: u64) -> Result<&[u8], Outcome> {
    record
        .wram
        .get(crate::replay::ridley_warning_native::SHADOW_OAM)
        .ok_or_else(|| data_failure(Some(cut), "shaft prepared sprites"))
}

fn selected_draws(picture: &SpritePicture, slots: Range<usize>) -> Result<Vec<u8>, Outcome> {
    let placements = picture.placements(slots.clone());
    let length = u16::try_from(placements.len())
        .map_err(|_| data_failure(None, "shaft object drawing length"))?;
    let tiles = picture
        .tiles(slots)
        .iter()
        .map(tile_bytes)
        .collect::<Result<Vec<[u8; 8]>, Outcome>>()?;
    Ok([
        length.to_le_bytes().as_slice(),
        &placements,
        tiles.as_flattened(),
    ]
    .concat())
}

fn tile_bytes(tile: &SpriteTile) -> Result<[u8; 8], Outcome> {
    let [x, y, columns, rows] = tile.coverage();
    let [address_low, address_high, palette_low, palette_high] = tile.selection()?;
    Ok([
        x,
        y,
        columns,
        rows,
        address_low,
        address_high,
        palette_low,
        palette_high,
    ])
}

fn prepared_video(video: &Video, display: &Registers) -> Result<SpritePicture, Outcome> {
    SpritePicture::prepared(
        &oam_bytes(&video.batch.oam),
        usize::from(video.batch.sprites.count()),
        display,
    )
}

fn physical_sprites(video: &Video, display: &Registers) -> Result<SpritePicture, Outcome> {
    SpritePicture::published(&oam_bytes(&video.memory.oam), display)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ElevatorCut {
    Ordinary,
    Locked,
    Suspended,
}

struct Selection {
    writer: Option<Picture>,
    prepared_prefix: u8,
    overlay_pieces: u8,
    locked_prefix: usize,
    elevator: ElevatorCut,
}

impl Selection {
    fn at(
        witnesses: &crate::replay::played::witnesses::Witnesses,
        turn: &Turn<'_>,
    ) -> Result<Self, Outcome> {
        let &Turn {
            place,
            previous,
            current,
            cut,
            ..
        } = turn;
        let shaft = witnesses.shaft()?;
        (if shaft.actors(place) {
            Ok(())
        } else {
            Err(data_failure(Some(cut), "shaft picture actor trace"))
        })?;
        let writers = witnesses.room_video()?;
        let elevator = if shaft.elevator.contains(place)
            && matches!(word(previous, 0x0998)?, 32 | 33)
            && matches!(word(current, 0x0998)?, 32 | 33)
        {
            held_elevator(previous, current)
        } else {
            ElevatorCut::Ordinary
        };
        Ok(Self {
            writer: writers.picture(place).copied(),
            prepared_prefix: shaft.prepared_prefix,
            overlay_pieces: writers.overlay_pieces,
            locked_prefix: usize::from(shaft.locked_prefix),
            elevator,
        })
    }
}

fn held_elevator(previous: &FrameRecord, current: &FrameRecord) -> ElevatorCut {
    if crate::replay::blackout::final_room_overrun(previous, current) {
        ElevatorCut::Suspended
    } else {
        ElevatorCut::Locked
    }
}

fn picture(
    videos: PictureVideos<'_>,
    turn: &Turn<'_>,
    selected: &Selection,
    retained: usize,
) -> Result<PictureRead<Vec<Observation>>, Outcome> {
    let &Turn { current, cut, .. } = turn;
    let video = &videos.produced.video;
    let prefix = usize::from(selected.prepared_prefix);
    let observations = match (selected.writer, selected.elevator) {
        (Some(Picture::Prepare), _) => {
            (if word(current, 0x0590)? == video.batch.sprites.count().saturating_mul(4)
                && video.batch.sprites.count() == u16::from(selected.prepared_prefix)
            {
                Ok(())
            } else {
                Err(difference(cut, "shaft-picture.pending-cursor"))
            })?;
            Vec::from([DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
                turn.cut,
                "shaft-picture.prepared-prefix",
                0..prefix,
            )?])
        }
        (Some(Picture::Publish), _) => {
            (if video.batch.sprites.count() == 0 {
                Ok(())
            } else {
                Err(difference(cut, "shaft-picture.consumed-cursor"))
            })?;
            Vec::from([DrawComparison::at(videos, turn, Lane::Published)?.compare(
                turn.cut,
                "shaft-picture.published-prefix",
                0..prefix,
            )?])
        }
        (Some(Picture::FirstEffect { lane, slot }), _) => {
            let first = usize::from(slot);
            let span = first..first.saturating_add(1);
            Vec::from([match lane {
                Lane::Prepared => DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
                    turn.cut,
                    "shaft-picture.pending-first-effect",
                    span,
                )?,
                Lane::Published => DrawComparison::at(videos, turn, Lane::Published)?.compare(
                    turn.cut,
                    "shaft-picture.published-first-effect",
                    span,
                )?,
            }])
        }
        (Some(Picture::Overlay { slot }), _) => {
            let first = usize::from(slot);
            Vec::from([DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
                turn.cut,
                "shaft-picture.overlay-after-effects",
                first..first.saturating_add(usize::from(selected.overlay_pieces)),
            )?])
        }
        (None, ElevatorCut::Locked | ElevatorCut::Suspended) => {
            let observations = locked_picture(selected.locked_prefix, retained, videos, turn)?;
            (if selected.elevator != ElevatorCut::Suspended
                || word(current, 0x0590)? == video.batch.sprites.count().saturating_mul(4)
            {
                Ok(())
            } else {
                Err(difference(cut, "shaft-picture.suspended-cursor"))
            })?;
            observations
        }
        (None, ElevatorCut::Ordinary) => Vec::new(),
    };
    let (native, held) = observations
        .into_iter()
        .map(|read| (read.native, read.held))
        .unzip();
    Ok(PictureRead { native, held })
}

struct PictureRead<T> {
    native: T,
    held: T,
}

fn locked_picture(
    prefix: usize,
    retained: usize,
    videos: PictureVideos<'_>,
    turn: &Turn<'_>,
) -> Result<Vec<PictureRead<Observation>>, Outcome> {
    let locked = [
        DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
            turn.cut,
            "shaft-picture.pending-locked-prefix",
            0..prefix,
        )?,
        DrawComparison::at(videos, turn, Lane::Published)?.compare(
            turn.cut,
            "shaft-picture.published-locked-prefix",
            0..prefix,
        )?,
    ];
    let mounted = if retained > prefix {
        Some([
            DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
                turn.cut,
                "mounted-vent.pending-oam",
                prefix..retained,
            )?,
            DrawComparison::at(videos, turn, Lane::Published)?.compare(
                turn.cut,
                "mounted-vent.published-oam",
                prefix..retained,
            )?,
        ])
    } else {
        None
    };
    Ok(locked
        .into_iter()
        .chain(mounted.into_iter().flatten())
        .collect())
}

pub(in crate::replay::played) fn check_vent_offers(
    turn: &Turn<'_>,
    report: &station::Report,
) -> Result<(), Outcome> {
    use crate::source::{ENEMY_DATA, ENEMY_FRAME_COUNTER};
    use actors::clock::Participation;

    let Some(pass) = &report.actor_pass else {
        return Ok(());
    };
    let mut offered = pass.turns.iter().filter_map(|actor| {
        let result = actor.vent()?.mounted()?;
        Some((u16::from(actor.at.ordinal()), result.participation()))
    });
    for slot in super::super::steam::slots(&turn.current.wram)? {
        let count = |record: &oracle_record::FrameRecord| {
            ENEMY_DATA
                .word(ENEMY_FRAME_COUNTER, slot)
                .and_then(|field| field.read(&record.wram))
                .map_err(|_| data_failure(Some(turn.cut), "mounted vent clock"))
        };
        let participation = if count(turn.previous)? == count(turn.current)? {
            Participation::Skipped
        } else {
            Participation::Ran
        };
        (if offered.next() == Some((slot, participation)) {
            Ok(())
        } else {
            Err(difference(turn.cut, "ceres.station.mounted-vent-offers"))
        })?;
    }
    match offered.next() {
        None => Ok(()),
        Some(_) => Err(difference(turn.cut, "ceres.station.mounted-vent-offers")),
    }
}

struct HeldHall<'a> {
    video: &'a RoomVideo,
    station: &'a station::State,
}

fn check_hall_publication(
    HeldHall {
        video: before,
        station: previous_station,
    }: HeldHall<'_>,
    after: &Run<'_>,
    turn: &Turn<'_>,
    writer: Option<Picture>,
) -> Result<(), Outcome> {
    let &Turn {
        current: record,
        cut,
        ..
    } = turn;
    let previous = &before.video;
    let room = after.view()?.video;
    let video = &room.video;
    let display = crate::ppu::registers(&record.ppu);
    if matches!(writer, Some(Picture::Prepare)) {
        let prior = live_picture(previous, &previous.memory.oam, &display)?;
        let shown = live_picture(video, &video.memory.oam, &display)?;
        (if prior == shown {
            Ok(())
        } else {
            Err(difference(cut, "shaft-picture.physical-hold"))
        })?;
        let platform = room
            .pending_platform()
            .ok_or_else(|| data_failure(Some(cut), "shaft prepared platform"))?;
        (if platform_tiles(previous, platform.start)? == platform_tiles(video, platform.start)? {
            Ok(())
        } else {
            Err(difference(cut, "shaft-picture.platform-hold"))
        })?;
    }
    if matches!(writer, Some(Picture::Publish)) {
        let Some(platform) = before.pending_platform() else {
            return Err(Outcome::Difference {
                cut,
                field: "shaft-picture.pending-publication".into(),
            });
        };
        (if room.pending_platform().is_none()
            && platform_tiles(video, platform.start)? == platform.tiles
        {
            Ok(())
        } else {
            Err(difference(cut, "shaft-picture.pending-publication"))
        })?;
        let mut batch = previous.batch.clone();
        batch
            .finalise_oam()
            .map_err(crate::replay::sprite_refusal(Some(cut)))?;
        (if live_picture(video, &batch.oam, &display)?
            == live_picture(video, &video.memory.oam, &display)?
        {
            Ok(())
        } else {
            Err(difference(cut, "shaft-picture.publish-held-batch"))
        })?;
        let current_station = &after.view()?.state.station;
        let (Some(prior), Some(continued)) = (
            &previous_station.escape_shaft,
            &current_station.escape_shaft,
        ) else {
            return Err(data_failure(Some(cut), "shaft publication owners"));
        };
        (if super::clocks(&previous_station.actors).eq(super::clocks(&current_station.actors)) {
            Ok(())
        } else {
            Err(difference(cut, "shaft-picture.hold-actor-clocks"))
        })?;
        (if prior.effects == continued.effects {
            Ok(())
        } else {
            Err(difference(cut, "shaft-picture.hold-effect-slots"))
        })?;
    }
    Ok(())
}

fn platform_tiles(
    video: &Video,
    start: game::state::video::VramWord,
) -> Result<[data::assets::shaft::PlatformTile; 4], Outcome> {
    let cells = video
        .memory
        .vram
        .as_slice()
        .get(usize::from(start.address())..)
        .and_then(|cells| cells.first_chunk::<4>())
        .ok_or_else(|| data_failure(None, "shaft platform cells"))?;
    Ok(cells.map(|word| data::assets::shaft::PlatformTile(word.to_le_bytes()[0])))
}

#[derive(PartialEq, Eq)]
struct LivePicture {
    drawing: Vec<u8>,
    colours: Vec<u8>,
}

fn live_picture(video: &Video, oam: &Oam, display: &Registers) -> Result<LivePicture, Outcome> {
    let picture = SpritePicture::published(&oam_bytes(oam), display)?;
    let colours = video.memory.cgram.map(|CgramWord(word)| word);
    Ok(LivePicture {
        drawing: picture.drawing(0..OAM_SPRITES, video.memory.vram.as_slice())?,
        colours: picture.colours(0..OAM_SPRITES, video.memory.vram.as_slice(), &colours)?,
    })
}

pub(crate) fn run(
    mut room: crate::replay::played::indexed::AdmittedRoom<'_, '_>,
    case: &Case,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Start::PlayedContinuation { frame, .. } = case.start else {
        return Err(data_failure(None, "shaft picture continuation start"));
    };
    room.run.picture_scope = PictureScope::ShaftActors;
    let mut retained = usize::from(room.run.witnesses.shaft()?.locked_prefix);
    room.replay(case, |run, turn, _| {
        let cut = turn.cut;
        let current = turn.current;
        let previous = turn.previous;
        let prior = cut.saturating_sub(1);
        let mut checkpoint = if cut > frame {
            Some(run.restore_room(prior)?)
        } else {
            None
        };
        let direct = turn.advance(run)?;
        let Some(restored) = &mut checkpoint else {
            return Ok(());
        };
        if restored.view()?.state.station.escape_shaft.is_some() {
            check_vent_offers(&turn, &direct.outputs.station)?;
        }
        let selected = Selection::at(run.witnesses, &turn)?;
        check_hall_publication(
            HeldHall {
                video: restored.view()?.video,
                station: &restored.view()?.state.station,
            },
            run,
            &turn,
            selected.writer,
        )?;
        if matches!(
            selected.elevator,
            ElevatorCut::Locked | ElevatorCut::Suspended
        ) {
            let art = &run.played.content().vent_content.figures;
            retained = retained.max(super::super::steam::mounted_picture::live_end(
                previous, current, art,
            )?);
        }
        let mut frozen = super::actual(restored.view()?.state, None)?;
        frozen.extend(overlay_picture::actual(
            restored.view()?.state.station.actors.overlay(),
            &restored.played.content().overlay_program,
            None,
        )?);
        let PictureRead {
            native: mut outputs,
            held: held_picture,
        } = picture(
            PictureVideos {
                produced: run.view()?.video,
                held: restored.view()?.video,
            },
            &turn,
            &selected,
            retained,
        )?;
        frozen.extend(held_picture);
        turn.check_continuation(restored, run, &direct)?;
        outputs.extend(
            direct
                .fields
                .iter()
                .filter(|field| field.field == overlay_picture::SHAFT_TURN)
                .cloned(),
        );
        let semantics = Vec::from_iter(direct.fields.into_iter().filter(is_c1_field));
        let observed = ExpectedCut {
            semantic_count: semantics.len(),
            output_count: outputs.len(),
            fields: semantics.iter().cloned().chain(outputs).collect(),
            semantics,
            replies: 0,
        };
        result.restored(1)?;
        if matches!(selected.writer, Some(Picture::Publish)) {
            result.published()?;
            result.pending()?;
            result.resumed()?;
        }
        result.record(&observed, &frozen, cut)?;
        Ok(())
    })?;
    if result.counts.publications != 1 || result.counts.outputs == 0 {
        Err(data_failure(
            Some(case.end.cut_inclusive),
            "shaft picture publication witness",
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod controls;
