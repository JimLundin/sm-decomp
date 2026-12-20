#[cfg(test)]
pub(in crate::replay::played) mod paired;

use super::{overlay_picture, word};
use crate::replay::played::room_video::{Lane, Picture};
use crate::replay::{
    blackout::{observe::oam_bytes, standing::packed_oam},
    compare::Observation,
    data_failure,
    index::{Case, Start},
    played::{PictureScope, Run, rows::Turn},
    readers::ExpectedCut,
    result::Outcome,
    runner,
};
use game::production::played::{room_video::RoomVideo, station};

fn c1_field(field: &Observation) -> bool {
    field.field.starts_with("shaft-effects.slot-")
        || field.field.starts_with("shaft-actors.clock.")
        || matches!(
            field.field.as_str(),
            overlay_picture::CURSOR | overlay_picture::HOLD | overlay_picture::FIGURE
        )
}

macro_rules! held {
    ($cut:expr, $field:expr, $matches:expr $(,)?) => {
        if $matches {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut: $cut,
                field: $field.into(),
            })
        }
    };
}

fn packed(
    place: (u64, &str),
    native: &[u8],
    oam: OamTransition<'_>,
    slots: core::ops::Range<usize>,
) -> Result<(Observation, Observation), Outcome> {
    let (cut, field) = place;
    let bad = || data_failure(Some(cut), "shaft picture OAM span");
    let expected = packed_oam(native, slots.clone()).ok_or_else(bad)?;
    let actual = packed_oam(&oam_bytes(oam.produced), slots.clone()).ok_or_else(bad)?;
    let prior = packed_oam(&oam_bytes(oam.previous), slots).ok_or_else(bad)?;
    held!(cut, field, expected == actual)?;
    Ok((
        Observation {
            field: field.into(),
            bytes: expected,
        },
        Observation {
            field: field.into(),
            bytes: prior,
        },
    ))
}

#[derive(Clone, Copy)]
struct OamTransition<'a> {
    produced: &'a game::state::video::Oam,
    previous: &'a game::state::video::Oam,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ElevatorCut {
    Ordinary,
    Locked,
    Suspended,
    LockedAndSuspended,
}

struct Selection<'a> {
    writer: Option<&'a Picture>,
    prepared_prefix: u8,
    overlay_pieces: u8,
    locked_prefix: usize,
    elevator: ElevatorCut,
}

impl<'a> Selection<'a> {
    fn at(
        witnesses: &'a crate::replay::played::witnesses::Witnesses,
        turn: &Turn<'_>,
    ) -> Result<Self, Outcome> {
        let Turn {
            place,
            previous,
            current,
            cut,
            ..
        } = *turn;
        let shaft = witnesses.shaft()?;
        if !shaft.actors(place) {
            return Err(data_failure(Some(cut), "shaft picture actor trace"));
        }
        let writers = witnesses.room_video()?;
        let locked = shaft.elevator.contains(place)
            && matches!(word(previous, 0x0998)?, 32 | 33)
            && matches!(word(current, 0x0998)?, 32 | 33);
        let suspended = crate::replay::blackout::final_room_overrun(previous, current);
        let elevator = match (locked, suspended) {
            (false, false) => ElevatorCut::Ordinary,
            (true, false) => ElevatorCut::Locked,
            (false, true) => ElevatorCut::Suspended,
            (true, true) => ElevatorCut::LockedAndSuspended,
        };
        Ok(Self {
            writer: writers.picture(place),
            prepared_prefix: shaft.prepared_prefix,
            overlay_pieces: writers.overlay_pieces,
            locked_prefix: usize::from(shaft.locked_prefix),
            elevator,
        })
    }
}

fn picture(
    (room, prior): (&RoomVideo, &RoomVideo),
    turn: &Turn<'_>,
    selected: &Selection<'_>,
    retained: usize,
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    let Turn { current, cut, .. } = *turn;
    let video = &room.video;
    let shadow = || {
        current
            .wram
            .get(super::super::super::ridley_warning_native::SHADOW_OAM)
            .ok_or_else(|| data_failure(Some(cut), "shaft shadow OAM"))
    };
    let pending = |name: &str, slots: Span| {
        packed(
            (cut, name),
            shadow()?,
            OamTransition {
                produced: &video.batch.oam,
                previous: &prior.video.batch.oam,
            },
            slots,
        )
    };
    let published = |name: &str, slots: Span| {
        packed(
            (cut, name),
            &current.oam,
            OamTransition {
                produced: &video.memory.oam,
                previous: &prior.video.memory.oam,
            },
            slots,
        )
    };
    let prefix = usize::from(selected.prepared_prefix);
    Ok(match selected.writer {
        Some(Picture::Prepare) => {
            held!(
                cut,
                "shaft-picture.pending-cursor",
                word(current, 0x0590)? == video.batch.sprites.0.saturating_mul(4)
                    && video.batch.sprites.0 == u16::from(selected.prepared_prefix),
            )?;
            Vec::from([pending("shaft-picture.prepared-prefix", 0..prefix)?])
        }
        Some(Picture::Publish) => {
            held!(
                cut,
                "shaft-picture.consumed-cursor",
                video.batch.sprites.0 == 0,
            )?;
            Vec::from([published("shaft-picture.published-prefix", 0..prefix)?])
        }
        Some(Picture::FirstEffect { lane, slot }) => {
            let first = usize::from(*slot);
            let span = first..first.saturating_add(1);
            Vec::from([match lane {
                Lane::Prepared => pending("shaft-picture.pending-first-effect", span)?,
                Lane::Published => published("shaft-picture.published-first-effect", span)?,
            }])
        }
        Some(Picture::Overlay { slot }) => {
            let first = usize::from(*slot);
            Vec::from([pending(
                "shaft-picture.overlay-after-effects",
                first..first.saturating_add(usize::from(selected.overlay_pieces)),
            )?])
        }
        None if matches!(
            selected.elevator,
            ElevatorCut::Locked | ElevatorCut::LockedAndSuspended
        ) =>
        {
            let observations =
                locked_picture(selected.locked_prefix, retained, pending, published)?;
            if selected.elevator == ElevatorCut::LockedAndSuspended {
                held!(
                    cut,
                    "shaft-picture.suspended-cursor",
                    word(current, 0x0590)? == video.batch.sprites.0.saturating_mul(4),
                )?;
            }
            observations
        }
        _ => Vec::new(),
    }
    .into_iter()
    .unzip())
}

type OamPair = (Observation, Observation);
type Span = core::ops::Range<usize>;

fn locked_picture(
    prefix: usize,
    retained: usize,
    pending: impl Fn(&str, Span) -> Result<OamPair, Outcome>,
    published: impl Fn(&str, Span) -> Result<OamPair, Outcome>,
) -> Result<Vec<OamPair>, Outcome> {
    let mut observations = Vec::from([
        pending("shaft-picture.pending-locked-prefix", 0..prefix)?,
        published("shaft-picture.published-locked-prefix", 0..prefix)?,
    ]);
    if retained > prefix {
        observations.extend([
            pending("mounted-vent.pending-oam", prefix..retained)?,
            published("mounted-vent.published-oam", prefix..retained)?,
        ]);
    }
    Ok(observations)
}

pub(crate) fn restore<'a>(run: &Run<'a>, cut: u64) -> Result<Run<'a>, Outcome> {
    run.restore_room(cut)
}

pub(in crate::replay::played) fn check_vent_offers(
    turn: &Turn<'_>,
    report: &station::Report,
) -> Result<(), Outcome> {
    use crate::source::{ENEMY_DATA, ENEMY_FRAME_COUNTER};
    use actors::vent::MountedVentParticipation::Ran;

    let Some(pass) = &report.actor_pass else {
        return Ok(());
    };
    let mut offered = pass.turns.iter().filter_map(|actor| {
        let result = actor.vent?.mounted()?;
        Some((u16::from(actor.at.ordinal()), matches!(result, Ran { .. })))
    });
    for slot in super::super::steam::slots(&turn.current.wram)? {
        let count = |record: &oracle_record::FrameRecord| {
            ENEMY_DATA
                .word(ENEMY_FRAME_COUNTER, slot)
                .and_then(|field| field.read(&record.wram))
                .map_err(|_| data_failure(Some(turn.cut), "mounted vent clock"))
        };
        let ran = count(turn.previous)? != count(turn.current)?;
        held!(
            turn.cut,
            "ceres.station.mounted-vent-offers",
            offered.next() == Some((slot, ran)),
        )?;
    }
    held!(
        turn.cut,
        "ceres.station.mounted-vent-offers",
        offered.next().is_none()
    )
}

fn check_hall_publication(
    (before, previous_station): (&RoomVideo, &station::State),
    after: &Run<'_>,
    cut: u64,
    writer: Option<&Picture>,
) -> Result<(), Outcome> {
    let previous = &before.video;
    let published = &after.view()?.video.video.memory;
    if matches!(writer, Some(Picture::Prepare)) {
        held!(
            cut,
            "shaft-picture.physical-hold",
            &previous.memory == published,
        )?;
    }
    if matches!(writer, Some(Picture::Publish)) {
        held!(
            cut,
            "shaft-picture.pending-publication",
            before.pending_platform().is_some(),
        )?;
        let mut batch = previous.batch.clone();
        batch
            .finalise_oam()
            .map_err(crate::replay::sprite_refusal(Some(cut)))?;
        held!(
            cut,
            "shaft-picture.publish-held-batch",
            batch.oam == published.oam,
        )?;
        let current_station = &after.view()?.state.station;
        let (Some(prior), Some(continued)) = (
            &previous_station.escape_shaft,
            &current_station.escape_shaft,
        ) else {
            return Err(data_failure(Some(cut), "shaft publication owners"));
        };
        held!(
            cut,
            "shaft-picture.hold-actor-clocks",
            super::clocks(&previous_station.actors).eq(super::clocks(&current_station.actors)),
        )?;
        held!(
            cut,
            "shaft-picture.hold-effect-slots",
            prior.effects == continued.effects,
        )?;
    }
    Ok(())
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
            Some(restore(run, prior)?)
        } else {
            None
        };
        let direct = turn.advance(run)?;
        let Some(restored) = &mut checkpoint else {
            return Ok(());
        };
        if restored.view()?.state.station.escape_shaft.is_some() {
            check_vent_offers(&turn, &direct.1.station)?;
        }
        let selected = Selection::at(run.witnesses, &turn)?;
        check_hall_publication(
            (restored.view()?.video, &restored.view()?.state.station),
            run,
            cut,
            selected.writer,
        )?;
        if matches!(
            selected.elevator,
            ElevatorCut::Locked | ElevatorCut::LockedAndSuspended
        ) {
            let art = &run.played.vent_content.figures;
            retained = retained.max(super::super::steam::mounted_picture::live_end(
                previous, current, art,
            )?);
        }
        let mut frozen = super::actual(restored.view()?.state, None)?;
        frozen.extend(overlay_picture::actual(
            restored.view()?.state.station.actors.overlay(),
            &restored.played.overlay_program,
            None,
        )?);
        let (mut outputs, held_picture) = picture(
            (run.view()?.video, restored.view()?.video),
            &turn,
            &selected,
            retained,
        )?;
        frozen.extend(held_picture);
        turn.check_continuation(restored, run, &direct)?;
        outputs.extend(
            direct
                .0
                .iter()
                .filter(|field| field.field == overlay_picture::SHAFT_TURN)
                .cloned(),
        );
        let semantics: Vec<_> = direct.0.into_iter().filter(c1_field).collect();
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
        return Err(data_failure(
            Some(case.end.cut_inclusive),
            "shaft picture publication witness",
        ));
    }
    Ok(())
}
