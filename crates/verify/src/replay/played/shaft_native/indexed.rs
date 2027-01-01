#[cfg(test)]
pub(in crate::replay::played) mod paired;

use super::{overlay_picture, word};
use crate::replay::played::room_video::{Lane, Picture};
use crate::replay::{
    compare::Observation,
    data_failure,
    index::{Borrowed, Case, Start},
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

struct PictureVideos {
    produced: Video,
    held: Video,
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
        }: &PictureVideos,
        turn: &Turn,
        lane: Lane,
    ) -> Result<Self, Outcome> {
        let record = &turn.current;
        let display = crate::ppu::registers(&record.ppu);
        Ok(match lane {
            Lane::Published => Self {
                native: SpritePicture::published(&record.oam, &display)?,
                produced: physical_sprites(room, &display)?,
                held: physical_sprites(prior, &display)?,
            },
            Lane::Prepared => Self {
                native: SpritePicture::prepared(
                    recorded_shadow(record, turn.cut)?,
                    usize::from(word(record, 0x0590)?) / 4,
                    &display,
                )?,
                produced: prepared_video(room, &display)?,
                held: prepared_video(prior, &display)?,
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
        usize::from(video.batch.sprites.used().count()),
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
        turn: &Turn,
    ) -> Result<Self, Outcome> {
        let previous = &turn.previous;
        let current = &turn.current;
        let cut = turn.cut;
        let place = turn.place.borrowed();
        let shaft = witnesses.shaft()?;
        (if shaft.has_actors(place) {
            Ok(())
        } else {
            Err(data_failure(Some(cut), "shaft picture actor trace"))
        })?;
        let writers = witnesses.room_video()?;
        let elevator = if shaft.elevator.has(place)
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
    if crate::replay::blackout::is_final_overrun(previous, current) {
        ElevatorCut::Suspended
    } else {
        ElevatorCut::Locked
    }
}

fn picture(
    videos: &PictureVideos,
    turn: &Turn,
    selected: &Selection,
    retained: usize,
) -> Result<PictureRead<Vec<Observation>>, Outcome> {
    let current = &turn.current;
    let cut = turn.cut;
    let video = &videos.produced;
    let observations = match (selected.writer, selected.elevator) {
        (Some(writer), _) => Vec::from([writer_picture(videos, turn, selected, writer)?]),
        (None, ElevatorCut::Locked | ElevatorCut::Suspended) => {
            let observations = locked_picture(selected.locked_prefix, retained, videos, turn)?;
            (if selected.elevator != ElevatorCut::Suspended
                || word(current, 0x0590)? == video.batch.sprites.used().count().saturating_mul(4)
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

fn writer_picture(
    videos: &PictureVideos,
    turn: &Turn,
    selected: &Selection,
    writer: Picture,
) -> Result<PictureRead<Observation>, Outcome> {
    match writer {
        Picture::Prepare => prepared_prefix(videos, turn, selected.prepared_prefix),
        Picture::Publish => published_prefix(videos, turn, selected.prepared_prefix),
        Picture::FirstEffect { lane, slot } => {
            let first = usize::from(slot);
            let span = first..first.saturating_add(1);
            match lane {
                Lane::Prepared => DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
                    turn.cut,
                    "shaft-picture.pending-first-effect",
                    span,
                ),
                Lane::Published => DrawComparison::at(videos, turn, Lane::Published)?.compare(
                    turn.cut,
                    "shaft-picture.published-first-effect",
                    span,
                ),
            }
        }
        Picture::Overlay { slot } => {
            let first = usize::from(slot);
            DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
                turn.cut,
                "shaft-picture.overlay-after-effects",
                first..first.saturating_add(usize::from(selected.overlay_pieces)),
            )
        }
    }
}

fn prepared_prefix(
    videos: &PictureVideos,
    turn: &Turn,
    prefix: u8,
) -> Result<PictureRead<Observation>, Outcome> {
    let current = &turn.current;
    let cut = turn.cut;
    let video = &videos.produced;
    (if word(current, 0x0590)? == video.batch.sprites.used().count().saturating_mul(4)
        && video.batch.sprites.used().count() == u16::from(prefix)
    {
        Ok(())
    } else {
        Err(difference(cut, "shaft-picture.pending-cursor"))
    })?;
    DrawComparison::at(videos, turn, Lane::Prepared)?.compare(
        turn.cut,
        "shaft-picture.prepared-prefix",
        0..usize::from(prefix),
    )
}

fn published_prefix(
    videos: &PictureVideos,
    turn: &Turn,
    prefix: u8,
) -> Result<PictureRead<Observation>, Outcome> {
    (if videos.produced.batch.sprites.used().count() == 0 {
        Ok(())
    } else {
        Err(difference(turn.cut, "shaft-picture.consumed-cursor"))
    })?;
    DrawComparison::at(videos, turn, Lane::Published)?.compare(
        turn.cut,
        "shaft-picture.published-prefix",
        0..usize::from(prefix),
    )
}

struct PictureRead<T> {
    native: T,
    held: T,
}

fn locked_picture(
    prefix: usize,
    retained: usize,
    videos: &PictureVideos,
    turn: &Turn,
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

#[derive(PartialEq, Eq)]
struct VentOffer {
    slot: u16,
    participation: actors::clock::Participation,
}

impl VentOffer {
    fn mounted(actor: &actors::population::roster::ActorTurn) -> Option<Self> {
        let result = actor.vent()?.mounted()?;
        Some(Self {
            slot: u16::from(actor.at.ordinal()),
            participation: result.participation(),
        })
    }
}

pub(in crate::replay::played) fn check_vent_offers(
    turn: &Turn,
    report: &station::Report,
) -> Result<(), Outcome> {
    let Some(pass) = &report.actor_pass else {
        return Ok(());
    };
    let mut offered = pass.turns.iter().filter_map(VentOffer::mounted);
    for slot in super::super::steam::slots(&turn.current.wram)? {
        let native = native_vent_offer(turn, slot)?;
        (if offered.next() == Some(native) {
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

fn native_vent_offer(turn: &Turn, slot: u16) -> Result<VentOffer, Outcome> {
    use crate::source::{ENEMY_DATA, ENEMY_FRAME_COUNTER};
    use actors::clock::Participation;

    let count = |record: &oracle_record::FrameRecord| {
        ENEMY_DATA
            .word(ENEMY_FRAME_COUNTER, slot)
            .and_then(|field| field.read(&record.wram))
            .map_err(|_| data_failure(Some(turn.cut), "mounted vent clock"))
    };
    let participation = if count(&turn.previous)? == count(&turn.current)? {
        Participation::Skipped
    } else {
        Participation::Ran
    };
    Ok(VentOffer {
        slot,
        participation,
    })
}

struct HeldHall {
    video: Box<RoomVideo>,
    station: station::State,
}

fn check_hall_publication(
    HeldHall {
        video: before,
        station: previous_station,
    }: &HeldHall,
    after: &Run,
    turn: &Turn,
    writer: Option<Picture>,
) -> Result<(), Outcome> {
    let record = &turn.current;
    let cut = turn.cut;
    let room = after.view()?.video;
    let display = crate::ppu::registers(&record.ppu);
    if matches!(writer, Some(Picture::Prepare)) {
        check_prepared_hold(&before.video, room, &display, cut)?;
    }
    if matches!(writer, Some(Picture::Publish)) {
        check_published_hold(before, room, &display, cut)?;
        check_held_owners(previous_station, &after.view()?.state.station, cut)?;
    }
    Ok(())
}

fn check_prepared_hold(
    previous: &Video,
    room: &RoomVideo,
    display: &Registers,
    cut: u64,
) -> Result<(), Outcome> {
    let video = &room.video;
    let prior = live_picture(previous, &previous.memory.oam, display)?;
    let shown = live_picture(video, &video.memory.oam, display)?;
    (if prior == shown {
        Ok(())
    } else {
        Err(difference(cut, "shaft-picture.physical-hold"))
    })?;
    let platform = room
        .pending_platform()
        .ok_or_else(|| data_failure(Some(cut), "shaft prepared platform"))?;
    if platform_tiles(previous, platform.start)? == platform_tiles(video, platform.start)? {
        Ok(())
    } else {
        Err(difference(cut, "shaft-picture.platform-hold"))
    }
}

fn check_published_hold(
    before: &RoomVideo,
    room: &RoomVideo,
    display: &Registers,
    cut: u64,
) -> Result<(), Outcome> {
    let previous = &before.video;
    let video = &room.video;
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
        .map_err(|refusal| crate::replay::sprite_refusal(Some(cut), refusal))?;
    if live_picture(video, &batch.oam, display)? == live_picture(video, &video.memory.oam, display)?
    {
        Ok(())
    } else {
        Err(difference(cut, "shaft-picture.publish-held-batch"))
    }
}

fn check_held_owners(
    previous_station: &station::State,
    current_station: &station::State,
    cut: u64,
) -> Result<(), Outcome> {
    let Some(prior) = &previous_station.escape_shaft else {
        return Err(data_failure(Some(cut), "shaft publication owners"));
    };
    let Some(continued) = &current_station.escape_shaft else {
        return Err(data_failure(Some(cut), "shaft publication owners"));
    };
    (if super::clocks(&previous_station.actors) == super::clocks(&current_station.actors) {
        Ok(())
    } else {
        Err(difference(cut, "shaft-picture.hold-actor-clocks"))
    })?;
    if prior.effects == continued.effects {
        Ok(())
    } else {
        Err(difference(cut, "shaft-picture.hold-effect-slots"))
    }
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
    mut room: crate::replay::played::indexed::AdmittedRoom,
    case: &Case<Borrowed>,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Start::PlayedContinuation { frame, .. } = case.start else {
        return Err(data_failure(None, "shaft picture continuation start"));
    };
    room.run.scope_pictures(PictureScope::ShaftActors);
    let mut hall = HallReplay {
        frame,
        retained: usize::from(room.run.witnesses.shaft()?.locked_prefix),
    };
    let crate::replay::played::indexed::RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = crate::replay::played::indexed::RoomPlayback::new(room, case.end.cut_inclusive);
    let mut replay = crate::replay::played::rows::Replay::new(playback);
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        hall.turn(&mut run, turn, result)?;
    }
    if result.counts.publications != 1 || result.counts.outputs == 0 {
        Err(data_failure(
            Some(case.end.cut_inclusive),
            "shaft picture publication witness",
        ))
    } else {
        Ok(())
    }
}

struct HallReplay {
    frame: u64,
    retained: usize,
}

impl HallReplay {
    fn turn(
        &mut self,
        run: &mut Run,
        turn: &Turn,
        result: &mut runner::Receipt,
    ) -> Result<(), Outcome> {
        let mut checkpoint = if turn.cut > self.frame {
            Some(run.restore_room(turn.cut.saturating_sub(1))?)
        } else {
            None
        };
        let direct = turn.advance(run)?;
        let Some(restored) = &mut checkpoint else {
            return Ok(());
        };
        if restored.view()?.state.station.escape_shaft.is_some() {
            check_vent_offers(turn, &direct.outputs.station)?;
        }
        let selected = self.held_selection(run, restored, turn)?;
        let mut frozen = held_fields(restored)?;
        let PictureRead {
            native: outputs,
            held: held_picture,
        } = picture(
            &PictureVideos {
                produced: Video::clone(&run.view()?.video.video),
                held: Video::clone(&restored.view()?.video.video),
            },
            turn,
            &selected,
            self.retained,
        )?;
        frozen.extend(held_picture);
        turn.check_continuation(restored, run, &direct)?;
        let observed = expected_cut(direct.fields, outputs);
        count_turn(result, selected.writer)?;
        result.record(&observed, &frozen, turn.cut)
    }

    fn held_selection(
        &mut self,
        run: &Run,
        restored: &Run,
        turn: &Turn,
    ) -> Result<Selection, Outcome> {
        let selected = Selection::at(run.witnesses, turn)?;
        check_hall_publication(
            &HeldHall {
                video: Box::new(restored.view()?.video.clone()),
                station: restored.view()?.state.station.clone(),
            },
            run,
            turn,
            selected.writer,
        )?;
        if matches!(
            selected.elevator,
            ElevatorCut::Locked | ElevatorCut::Suspended
        ) {
            let art = &run.played.content().vent_content.figures;
            self.retained = self
                .retained
                .max(super::super::steam::mounted_picture::live_end(
                    &turn.previous,
                    &turn.current,
                    art,
                )?);
        }
        Ok(selected)
    }
}

fn count_turn(result: &mut runner::Receipt, writer: Option<Picture>) -> Result<(), Outcome> {
    result.restored(1)?;
    if matches!(writer, Some(Picture::Publish)) {
        result.published()?;
        result.pending()?;
        result.resumed()?;
    }
    Ok(())
}

fn held_fields(restored: &Run) -> Result<Vec<Observation>, Outcome> {
    let mut frozen = super::actual(restored.view()?.state, None)?;
    frozen.extend(overlay_picture::actual(
        restored.view()?.state.station.actors.overlay(),
        &restored.played.content().overlay_program,
        None,
    )?);
    Ok(frozen)
}

fn expected_cut(fields: Vec<Observation>, mut outputs: Vec<Observation>) -> ExpectedCut {
    outputs.extend(
        fields
            .iter()
            .filter(|field| field.field == overlay_picture::SHAFT_TURN)
            .cloned(),
    );
    let semantics = Vec::from_iter(fields.into_iter().filter(is_c1_field));
    ExpectedCut {
        semantic_count: semantics.len(),
        output_count: outputs.len(),
        fields: semantics.iter().cloned().chain(outputs).collect(),
        semantics,
        replies: 0,
    }
}

#[cfg(test)]
mod controls;
