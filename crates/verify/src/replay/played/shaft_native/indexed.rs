use super::word;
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
use game::production::played::{room_video::RoomVideo, shaft::ShaftEffects};

fn c1_field(field: &Observation) -> bool {
    field.field.starts_with("shaft-effects.slot-") || field.field.starts_with("shaft-actors.clock.")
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
    let mut candidate = run.clone();
    let failed = || Outcome::CheckpointFailure { cut };
    candidate
        .state
        .room_video
        .restore_picture(&run.state.room_video.picture_checkpoint())
        .map_err(|_| failed())?;
    if let Some(shaft) = &run.state.station.escape_shaft {
        let retained = candidate
            .state
            .station
            .escape_shaft
            .as_mut()
            .ok_or_else(failed)?;
        retained.actor_clocks = canonical::from_bytes(&canonical::to_bytes(&shaft.actor_clocks))
            .map_err(|_| failed())?;
        retained.effects = ShaftEffects::default();
        retained
            .restore_effects(
                &canonical::to_bytes(&shaft.effects),
                run.played.shaft_burst_art.as_ref(),
            )
            .map_err(|_| failed())?;
    }
    if candidate.state.room_video != run.state.room_video
        || candidate.state.station.escape_shaft != run.state.station.escape_shaft
    {
        return Err(failed());
    }
    Ok(candidate)
}

fn check_hall_publication(
    before: &Run<'_>,
    after: &Run<'_>,
    cut: u64,
    writer: Option<&Picture>,
) -> Result<(), Outcome> {
    let previous = &before.state.room_video.video;
    let published = &after.state.room_video.video.memory;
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
            before.state.room_video.pending_platform().is_some(),
        )?;
        let mut batch = previous.batch.clone();
        batch.finalise_oam();
        held!(
            cut,
            "shaft-picture.publish-held-batch",
            batch.oam == published.oam,
        )?;
        let prior = before
            .state
            .station
            .escape_shaft
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "shaft publication owners"))?;
        let continued = after
            .state
            .station
            .escape_shaft
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "shaft publication owners"))?;
        held!(
            cut,
            "shaft-picture.hold-actor-clocks",
            prior.actor_clocks == continued.actor_clocks,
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
        let matched = turn.fields(run)?;
        let Some(restored) = &mut checkpoint else {
            return Ok(());
        };
        let selected = Selection::at(run.witnesses, &turn)?;
        check_hall_publication(restored, run, cut, selected.writer)?;
        if matches!(
            selected.elevator,
            ElevatorCut::Locked | ElevatorCut::LockedAndSuspended
        ) {
            let art = run
                .played
                .shaft_vent_art
                .as_ref()
                .ok_or_else(|| data_failure(Some(cut), "mounted vent art"))?;
            retained = retained.max(super::super::steam::mounted_picture::live_end(
                previous, current, art,
            )?);
        }
        let mut frozen = super::actual(&restored.state, None);
        let (outputs, held_picture) = picture(
            (&run.state.room_video, &restored.state.room_video),
            &turn,
            &selected,
            retained,
        )?;
        frozen.extend(held_picture);
        let replayed = turn.fields(restored);
        if replayed.as_ref() != Ok(&matched)
            || restored.state.room_video != run.state.room_video
            || restored.state.station.escape_shaft != run.state.station.escape_shaft
        {
            return Err(Outcome::CheckpointFailure { cut: prior });
        }
        let semantics: Vec<_> = matched.into_iter().filter(c1_field).collect();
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
