use crate::replay::played::rows::{Playback, Replay};

use super::room_video::shaft_back_offset;
use super::{Run, Stop, contact, fight_picture, open_rows, read_lock, ridley, seed_controller};
use crate::replay::{
    Sources,
    compare::{Observation, compare},
    data_failure,
    index::{Borrowed, Case, Checkpoints, ExpectedProvider, InputProvider, Start},
    music_request, ordinary,
    readers::{ExpectedCut, FieldRole},
    result::Outcome,
    runner,
};
use core::num::Wrapping;

fn flyby_selection(field: &str) -> Option<FieldRole> {
    if field.starts_with("ceres.") || field.starts_with("quake.") || field == "finished-frames" {
        Some(FieldRole::Output)
    } else {
        field.strip_prefix("ridley.flyby.").map(flyby_suffix_role)
    }
}

fn flyby_suffix_role(suffix: &str) -> FieldRole {
    if matches!(
        suffix,
        "phase" | "shown" | "position" | "turn" | "baby" | "wings"
    ) {
        FieldRole::Semantic
    } else {
        FieldRole::Output
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TailCoverage {
    Retreat,
    TailOnly,
}

fn selection(field: &str, retreat: TailCoverage) -> Option<FieldRole> {
    if retreat == TailCoverage::Retreat
        && (field == "ridley.retreat.bound" || field.starts_with("ridley.backdrop."))
        || matches!(field, "ridley.tail.hit" | "ridley.tail.swish-request")
        || field.starts_with("ridley.tail.place.")
    {
        Some(FieldRole::Output)
    } else {
        tail_selection(field, retreat)
    }
}

fn tail_selection(field: &str, retreat: TailCoverage) -> Option<FieldRole> {
    if field.starts_with("ridley.tail.")
        || field.starts_with("health.")
        || field == "movement.pose"
        || field == "movement.knockback"
        || (retreat == TailCoverage::Retreat
            && field.starts_with("ridley.")
            && !field.ends_with("-request")
            && !field.starts_with("ridley.ribs."))
    {
        Some(FieldRole::Semantic)
    } else {
        None
    }
}

pub(crate) struct AdmittedRoom<'a> {
    pub(crate) run: Run<'a>,
    pub(crate) rows: super::rows::Rows<'a>,
    pub(crate) seed: oracle_record::FrameRecord,
    controller: super::Controller,
    origin: u64,
}

pub(crate) struct RoomPlayback<'a> {
    pub(crate) run: Run<'a>,
    pub(crate) rows: super::rows::Rows<'a>,
    pub(crate) playback: Playback,
}

impl RoomPlayback<'_> {
    pub(crate) fn new(room: AdmittedRoom<'_>, last_cut: u64) -> RoomPlayback<'_> {
        RoomPlayback {
            run: room.run,
            rows: room.rows,
            playback: Playback::new(
                room.seed,
                room.controller,
                room.origin.saturating_add(1)..=last_cut,
            ),
        }
    }
}

#[derive(Clone, Copy)]
enum RoomAdapter {
    FightPicture,
    Warning,
    Flyby,
    Tail,
    ShaftSound,
    RoomOutputs,
    ShaftPictures,
}

impl RoomAdapter {
    fn run(
        self,
        room: AdmittedRoom,
        case: &Case<Borrowed>,
        result: &mut runner::Receipt,
    ) -> Result<(), Outcome> {
        match self {
            Self::FightPicture => fight_picture::run(room, case, result),
            Self::Warning => warning(room, case, result),
            Self::Flyby => flyby(room, case, result),
            Self::Tail => tail(room, case, result),
            Self::ShaftSound => super::shaft_sound::run(room, case, result),
            Self::RoomOutputs => room_outputs(room, case, result),
            Self::ShaftPictures => super::shaft_native::indexed::run(room, case, result),
        }
    }
}

struct AdapterRow {
    inputs: InputProvider,
    adapter: RoomAdapter,
}

const ADAPTERS: &[AdapterRow] = &[
    AdapterRow {
        inputs: InputProvider::ScopedFightPicture,
        adapter: RoomAdapter::FightPicture,
    },
    AdapterRow {
        inputs: InputProvider::ScopedCeresWarning,
        adapter: RoomAdapter::Warning,
    },
    AdapterRow {
        inputs: InputProvider::ScopedCeresFlyby,
        adapter: RoomAdapter::Flyby,
    },
    AdapterRow {
        inputs: InputProvider::PlayedCeresInputs,
        adapter: RoomAdapter::Tail,
    },
    AdapterRow {
        inputs: InputProvider::PlayedShaftSound,
        adapter: RoomAdapter::ShaftSound,
    },
    AdapterRow {
        inputs: InputProvider::PlayedRoomOutputs,
        adapter: RoomAdapter::RoomOutputs,
    },
    AdapterRow {
        inputs: InputProvider::PlayedShaftScroll,
        adapter: RoomAdapter::RoomOutputs,
    },
    AdapterRow {
        inputs: InputProvider::ShaftPictures,
        adapter: RoomAdapter::ShaftPictures,
    },
];

pub(crate) fn run_selected(
    case: &Case<Borrowed>,
    sources: &Sources,
    result: &mut runner::Receipt,
) -> Option<Result<(), Outcome>> {
    let row = ADAPTERS.iter().find(|row| row.inputs == case.inputs)?;
    Some(run(row.adapter, case, sources, result))
}

fn run(
    adapter: RoomAdapter,
    case: &Case<Borrowed>,
    sources: &Sources,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let (Start::CacheCut { frame: start } | Start::PlayedContinuation { seed: start, .. }) =
        case.start
    else {
        return Err(data_failure(None, "played room origin"));
    };
    let lock = read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, &case.row)?;
    let seed = rows.record(start)?;
    let controller = seed_controller(&seed)?;
    let content = ordinary::Content::load(&sources.rom)?;
    let run = Run::for_case(&seed, &content, case)?;
    adapter.run(
        AdmittedRoom {
            run,
            rows,
            seed,
            controller,
            origin: start,
        },
        case,
        result,
    )
}

enum RoomOutputKind {
    PassageMusic,
    ShaftBg2Prepared,
    ShaftBg2Scroll,
}

struct RoomOutput {
    field: &'static str,
    kind: RoomOutputKind,
}

fn room_output(field: &String) -> Result<&RoomOutput, Outcome> {
    ROOM_OUTPUTS
        .iter()
        .find(|reader| reader.field == field)
        .ok_or_else(|| data_failure(None, &format!("unknown played-room output {field}")))
}

const ROOM_OUTPUTS: &[RoomOutput] = &[
    RoomOutput {
        field: "passage.music",
        kind: RoomOutputKind::PassageMusic,
    },
    RoomOutput {
        field: "room-video.shaft-bg2-prepared",
        kind: RoomOutputKind::ShaftBg2Prepared,
    },
    RoomOutput {
        field: "room-video.shaft-bg2-scroll",
        kind: RoomOutputKind::ShaftBg2Scroll,
    },
];

impl RoomOutput {
    fn recorded(&self, turn: &super::rows::Turn) -> Result<Observation, Outcome> {
        match self.kind {
            RoomOutputKind::PassageMusic => {
                let requests =
                    music_request::QueueEntry::appended(&turn.previous.wram, &turn.current.wram)?;
                Observation::encoded(self.field, &requests)
            }
            RoomOutputKind::ShaftBg2Prepared => prepared_scroll(self.field, &turn.current),
            RoomOutputKind::ShaftBg2Scroll => latched_scroll(self.field, &turn.current),
        }
    }

    fn actual(
        &self,
        run: &Run,
        outputs: &game::production::played::Outputs,
    ) -> Result<Observation, Outcome> {
        match self.kind {
            RoomOutputKind::PassageMusic => Observation::encoded(
                self.field,
                &outputs
                    .doors
                    .music
                    .iter()
                    .map(music_request::QueueEntry::for_room)
                    .collect::<Result<Vec<music_request::QueueEntry>, Outcome>>()?,
            ),
            RoomOutputKind::ShaftBg2Prepared => {
                let types::Pair {
                    x: Wrapping(x),
                    y: Wrapping(y),
                } = run.view()?.video.picture.prepared;
                Observation::encoded(self.field, &shaft_back_offset([x, y]))
            }
            RoomOutputKind::ShaftBg2Scroll => {
                let scroll = run.view()?.video.video.committed.scroll[1];
                Observation::encoded(self.field, &shaft_back_offset([scroll.x, scroll.y]))
            }
        }
    }

    fn quiet(&self, record: &oracle_record::FrameRecord) -> Result<Observation, Outcome> {
        match self.kind {
            RoomOutputKind::PassageMusic => {
                Observation::encoded(self.field, &Vec::<music_request::QueueEntry>::new())
            }
            RoomOutputKind::ShaftBg2Prepared => prepared_scroll(self.field, record),
            RoomOutputKind::ShaftBg2Scroll => latched_scroll(self.field, record),
        }
    }
}

fn prepared_scroll(
    field: &str,
    record: &oracle_record::FrameRecord,
) -> Result<Observation, Outcome> {
    super::room_video::prepared_back_scroll(record)
        .and_then(|scroll| Observation::encoded(field, &shaft_back_offset(scroll)))
}

fn latched_scroll(
    field: &str,
    record: &oracle_record::FrameRecord,
) -> Result<Observation, Outcome> {
    Observation::encoded(field, &shaft_back_offset(record.ppu.bg_scroll[1]))
}

fn room_outputs(
    room: AdmittedRoom,
    case: &Case<Borrowed>,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let first = output_first_cut(case)?;
    let readers = output_readers(case)?;
    let quiet = quiet_outputs(&readers, &room.seed)?;
    let mut continuation = None;
    let RoomPlayback {
        run: mut live,
        mut rows,
        playback,
    } = RoomPlayback::new(room, case.end.cut_inclusive);
    let mut replay = Replay::new(playback);
    replay.advance_before(&mut rows, &mut live, first)?;
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        let checkpoint = live.checkpoint_if(case.checkpoints, cut)?;
        let step = turn.advance(&mut live)?;
        if let Some(mut restored) = checkpoint {
            turn.check_continuation(&mut restored, &live, &step)?;
            result.restored(1)?;
        }
        if let Some(restored) = &mut continuation {
            turn.check_continuation(restored, &live, &step)?;
        }
        let recorded = compared_outputs(&readers, turn, &live, &step.outputs)?;
        let expected = ExpectedCut::select(recorded, |_| Some(FieldRole::Output));
        result.record(&expected, &quiet, cut)?;
        if case.checkpoints == Checkpoints::Required && cut == first {
            continuation = Some(live.restore_passage(cut)?);
            result.pending()?;
        }
        if cut == case.end.cut_inclusive && cut > first && continuation.is_some() {
            result.resumed()?;
        }
    }
    Ok(())
}

fn output_first_cut(case: &Case<Borrowed>) -> Result<u64, Outcome> {
    let first = case
        .first_cut()
        .ok_or_else(|| data_failure(None, "room output first comparison"))?;
    if case.expectations.provider != ExpectedProvider::PinnedRecordCache
        || !case.expectations.fields.is_empty()
        || case.expectations.output_cut.is_some()
        || (case.checkpoints == Checkpoints::Required && first == case.end.cut_inclusive)
        || case.expectations.outputs.is_empty()
    {
        Err(data_failure(None, "played-room output declaration"))
    } else {
        Ok(first)
    }
}

fn output_readers(case: &Case<Borrowed>) -> Result<Vec<&RoomOutput>, Outcome> {
    case.expectations
        .outputs
        .iter()
        .map(room_output)
        .collect::<Result<Vec<&RoomOutput>, Outcome>>()
}

fn quiet_outputs(
    readers: &[&RoomOutput],
    seed: &oracle_record::FrameRecord,
) -> Result<Vec<Observation>, Outcome> {
    readers
        .iter()
        .map(|reader| reader.quiet(seed))
        .collect::<Result<Vec<Observation>, Outcome>>()
}

fn compared_outputs(
    readers: &[&RoomOutput],
    turn: &super::rows::Turn,
    live: &Run<'_>,
    outputs: &game::production::played::Outputs,
) -> Result<Vec<Observation>, Outcome> {
    let recorded = readers
        .iter()
        .map(|reader| reader.recorded(turn))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    let actual = readers
        .iter()
        .map(|reader| reader.actual(live, outputs))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    compare(&recorded, &actual).map_err(|fault| super::comparison_failure(turn.cut, fault))?;
    Ok(recorded)
}

impl Run<'_> {
    fn checkpoint_if(&self, checkpoints: Checkpoints, cut: u64) -> Result<Option<Self>, Outcome> {
        if checkpoints == Checkpoints::Required {
            self.restore_room(cut).map(Some)
        } else {
            Ok(None)
        }
    }

    fn restore_passage(&self, cut: u64) -> Result<Self, Outcome> {
        match self.view()?.state.passage.held() {
            None => Err(Outcome::CheckpointFailure { cut }),
            Some(_) => self.restore_room(cut),
        }
    }
}

pub(crate) const RETREAT_BODY: &str = "ridley.retreat.body";
pub(crate) const TAIL_NAMES: [&str; 10] = [
    "ridley.tail.state",
    "movement.tail-reaction",
    "health.tail-reaction",
    "ridley.tail.places",
    "ridley.tail.hit",
    "ridley.tail.swish-request",
    RETREAT_BODY,
    "ridley.retreat.bound",
    "ridley.backdrop.walls",
    "ridley.backdrop.colours",
];

fn tail(
    mut room: AdmittedRoom,
    case: &Case<Borrowed>,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let start = room.origin;
    let retreat = tail_coverage(case)?;
    let witness = TailWitness {
        retreat,
        held: tail_held(&room.run, retreat)?,
        result,
    };
    let played = room.run.witness_through(
        &mut room.rows,
        super::Witness {
            playback: Playback::new(
                room.seed,
                room.controller,
                start.saturating_add(1)..=case.end.cut_inclusive,
            ),
            value: witness,
        },
        TailWitness::matched,
    );

    match played?.replay.stop {
        Stop::End => Ok(()),
        Stop::At(outcome) => Err(outcome),
    }
}

struct TailWitness<'receipt> {
    retreat: TailCoverage,
    held: Vec<Observation>,
    result: &'receipt mut runner::Receipt,
}

impl TailWitness<'_> {
    fn matched(
        self,
        run: &Run,
        super::WitnessedCut { cut, fields }: super::WitnessedCut,
    ) -> Result<Self, Outcome> {
        paced(&fields, cut)?;
        let retreat = self.retreat;
        let observed = ExpectedCut::select(fields, |field| selection(field, retreat));
        self.result.record(&observed, &self.held, cut)?;
        let held = tail_held(run, retreat)?;
        self.result.restored(1)?;
        Ok(Self { held, ..self })
    }
}

fn tail_coverage(case: &Case<Borrowed>) -> Result<TailCoverage, Outcome> {
    if case
        .checked_expectations(&TAIL_NAMES)?
        .has_field(RETREAT_BODY)
    {
        Ok(TailCoverage::Retreat)
    } else {
        Ok(TailCoverage::TailOnly)
    }
}

fn paced(fields: &[Observation], cut: u64) -> Result<(), Outcome> {
    if fields.iter().any(|field| field.field == "ridley.tail.pace") {
        Ok(())
    } else {
        Err(data_failure(
            Some(cut),
            "flight tail comparison opportunity",
        ))
    }
}

fn tail_held(run: &Run, retreat: TailCoverage) -> Result<Vec<Observation>, Outcome> {
    let samus = super::samus::actual(&run.view()?.state.samus, &run.content.appearance)?;
    let health = super::health::parts(&run.view()?.state.health)?;
    let station = ridley::actual(&run.view()?.state.station, &run.played.content().ridley)?;
    let hit = contact::actual("ridley.tail.hit", None)?;
    let sounds = ridley::sounds(None)?;
    let tail = run
        .view()?
        .state
        .station
        .actors
        .last_ridley()
        .and_then(|ridley| ridley.flight_tail)
        .map(|tail| tail.places());
    let retreating = if retreat == TailCoverage::Retreat {
        ridley::retreat::actual(run.view()?.state, None)?
    } else {
        Vec::new()
    };
    Ok(samus
        .into_iter()
        .chain(health)
        .chain(station)
        .chain([hit])
        .chain(sounds)
        .chain(tail.iter().flat_map(ridley::places))
        .chain(retreating)
        .collect())
}

fn flyby(
    mut room: AdmittedRoom,
    case: &Case<Borrowed>,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Some(crate::replay::index::PlayedWindow::Flyby {
        first,
        output_fields,
    }) = case.expectations.played
    else {
        return Err(data_failure(None, "flyby comparison window"));
    };
    room.run.flyby_scope(
        &mut room.rows,
        super::rows::SeededCuts {
            seed: room.seed,
            cuts: first..=case.end.cut_inclusive,
        },
        |cut, fields, held| record_flyby(result, cut, fields, &held),
    )?;

    if result.counts.outputs == output_fields {
        Ok(())
    } else {
        Err(data_failure(
            Some(case.end.cut_inclusive),
            "flyby output witnesses",
        ))
    }
}

fn record_flyby(
    result: &mut runner::Receipt,
    cut: u64,
    fields: Vec<Observation>,
    held: &[Observation],
) -> Result<(), Outcome> {
    let observed = ExpectedCut::select(fields, flyby_selection);
    result.record(&observed, held, cut)?;
    result.restored(1)
}

fn is_semantic_warning(field: &str) -> bool {
    matches!(
        field,
        "ridley.warning.phase" | "ridley.warning.glow" | "ridley.warning.stage"
    )
}

fn is_warning_observation(field: &str) -> bool {
    ["ridley.warning.", "hud.countdown.", "ceres.", "quake."]
        .into_iter()
        .any(|prefix| field.starts_with(prefix))
        || field == "finished-frames"
}

fn warning(
    room: AdmittedRoom,
    case: &Case<Borrowed>,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    check_warning_origin(&room.seed)?;
    let RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = RoomPlayback::new(room, case.end.cut_inclusive);
    let mut replay = Replay::new(playback);
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        let held = run
            .warning_picture
            .held(&run.played.content().door_program, &run.view()?)?;
        let mut restored = run.restore_room(cut)?;
        let fields = turn.fields(&mut run)?;
        let replayed = turn.fields(&mut restored);
        if replayed.as_ref() != Ok(&fields) || !super::rows::Turn::is_same_room(&restored, &run) {
            Err(Outcome::CheckpointFailure { cut })
        } else {
            Ok(())
        }?;
        result.restored(1)?;
        if fields
            .iter()
            .any(|field| field.field == "ridley.warning.phase")
        {
            Ok(())
        } else {
            Err(data_failure(Some(cut), "warning comparison opportunity"))
        }?;
        let observed = ExpectedCut::select(fields, warning_role);
        result.record(&observed, &held, cut)?;
    }
    Ok(())
}

fn check_warning_origin(seed: &oracle_record::FrameRecord) -> Result<(), Outcome> {
    use crate::replay::ridley_warning_native;
    if matches!(
        ridley_warning_native::state(seed)?.phase,
        ridley_warning_native::Phase::Ready
    ) {
        Ok(())
    } else {
        Err(data_failure(Some(seed.index), "warning-ready origin"))
    }
}

fn warning_role(field: &str) -> Option<FieldRole> {
    if is_semantic_warning(field) {
        Some(FieldRole::Semantic)
    } else {
        warning_output(field)
    }
}

fn warning_output(field: &str) -> Option<FieldRole> {
    if is_warning_observation(field) {
        Some(FieldRole::Output)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
