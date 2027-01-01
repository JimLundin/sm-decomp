use super::at_station;
use crate::replay::played::indexed::RoomPlayback;
use crate::replay::played::{Run, rows};
use crate::replay::{ceres, result::Outcome, ridley_warning_native};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::population::roster::{HeadActor, RoomActor, StationActor, StationActors};
use game::production::played::{Fault, Outputs};

const CARRIED: &str = "carried Ceres station comparisons";
const SINGLE_OFFER: &str = "a single door offer on the first ordinary turn";

#[test]
#[ignore = "pinned record cache and player ROM"]
fn walls_and_warning_keep_their_slots_across_live_station_turns() {
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        carry(row, 1157..=1272, live_station_turn);
        delayed_flyby(row);
    }
}

fn delayed_flyby(row: &str) {
    let fixture = super::RoomFixture::load().unwrap();
    let RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = at_station(&fixture, row, 1157..=1272);
    let mut replay = rows::Replay::new(playback);
    replay.advance_before(&mut rows, &mut run, 1270).unwrap();
    let mut delayed = waiting_run(run.restore_room(1269).unwrap());
    let last = replay.turn_at(&mut rows, 1270).unwrap();
    assert_eq!(
        last.advance_checked(&mut run).unwrap(),
        last.advance_checked(&mut delayed).unwrap()
    );
    compare_warning(&mut run, &mut delayed, &mut replay, &mut rows);
}

fn waiting_run(delayed: Run<'_>) -> Run<'_> {
    use actors::population::encounter::{WarningCandidate, WarningTimingChoice};
    use game::content::encounter::Encounter;
    let snapshot = delayed.room_snapshot();
    let here = &snapshot.room.passage.room;
    let candidate = WarningCandidate {
        replacement_timing: Some(WarningTimingChoice::NextEligibleTurn),
        ..WarningCandidate::default()
    };
    let encounter = Encounter {
        candidate,
        definition: None,
    };
    let played = delayed
        .played
        .with_encounter(
            rooms::loader::RoomVersion {
                room: here.id,
                version: here.version,
            },
            encounter,
            &data::assets::music::bank().unwrap(),
        )
        .unwrap();
    let production = played.begin_encounter(snapshot).unwrap();
    Run {
        production,
        played,
        ..delayed
    }
}

fn compare_warning(
    run: &mut Run,
    delayed: &mut Run,
    replay: &mut rows::Replay,
    rows: &mut rows::Rows,
) {
    use actors::population::encounter::WarningWait;
    let returned = delayed.room_snapshot();
    assert_eq!(returned.room.station.warning_wait, WarningWait::new(0));
    assert_eq!(
        returned.room.station.actors,
        run.room_snapshot().room.station.actors
    );

    let first = replay.turn_at(rows, 1271).unwrap();
    let expected = first.advance_checked(run).unwrap().station.warning.unwrap();
    let extra = delayed_turn(delayed, first);
    assert_eq!(extra.station.warning, None);
    let waited = delayed.room_snapshot();
    assert_eq!(waited.room.station.warning_wait, WarningWait::new(1));
    assert_eq!(
        returned.room.station.actors.head(),
        waited.room.station.actors.head()
    );
    assert_eq!(returned.room.station.stage, waited.room.station.stage);
    assert_eq!(returned.progress, waited.progress);
    assert_eq!(
        returned.room.passage.room.entry,
        waited.room.passage.room.entry
    );
    let reference = run.room_snapshot();
    let next = replay.turn_at(rows, 1272).unwrap();
    let shown = delayed_turn(delayed, next);
    assert_eq!(shown.station.warning.unwrap().art, expected.art);
    let visible = delayed.room_snapshot();
    assert_eq!(visible.room.station.warning_wait, None);
    compare_upload(&expected.art, &reference, [&returned, &waited, &visible]);
}

fn compare_upload(
    art: &[data::assets::ridley_warning::SheetPatch],
    reference: &game::production::RoomSnapshot,
    [returned, waited, visible]: [&game::production::RoomSnapshot; 3],
) {
    let span = game::exact::encode::tiles::warning_sheet_span(art.first().unwrap()).unwrap();
    let patch = |picture: &game::production::RoomSnapshot| {
        picture
            .video
            .video
            .memory
            .vram
            .as_slice()
            .get(span.clone())
            .unwrap()
            .to_vec()
    };
    assert_eq!(patch(returned), patch(waited));
    assert_ne!(patch(reference), patch(waited));
    assert_eq!(patch(reference), patch(visible));
}

fn delayed_turn(run: &mut Run, turn: &rows::Turn) -> Outputs {
    let mut restored = run.restore_room(turn.cut.saturating_sub(1)).unwrap();
    let doors = run.view().unwrap().state.passage.doors.clone();
    let play = |candidate: &mut Run| {
        let passing = candidate.room_work(turn).unwrap();
        candidate.room_output(turn, &doors, &passing).unwrap()
    };
    let direct = play(run);
    assert_eq!(direct, play(&mut restored));
    assert_eq!(
        run.production.save().unwrap(),
        restored.production.save().unwrap()
    );
    direct.room
}

fn live_station_turn(run: &Run, outputs: &Outputs, turn: &rows::Turn) -> Result<(), Outcome> {
    match turn.cut {
        1157 | 1158 => wall_slots(run, turn),
        1270..=1272 => warning_changes_head(run, outputs, turn),
        _ => Ok(()),
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_load_replaces_the_carried_ceres_population_in_order() {
    for (row, change) in [("chain-any-0005-E06B", 184), ("chain-any-0009-DFD7", 247)] {
        let fixture = super::RoomFixture::load().unwrap();
        let RoomPlayback {
            mut run,
            mut rows,
            playback,
        } = at_station(&fixture, row, 1..=change);
        let mut replay = crate::replay::played::rows::Replay::new(playback);
        for cut in replay.cuts() {
            let turn = replay.turn_at(&mut rows, cut).expect(CARRIED);
            let _ = roster_turn(&mut run, turn).expect(CARRIED);
            room_population(&run, turn, change).expect(CARRIED);
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_transfer_does_not_offer_the_cleared_ceres_population() {
    carry("chain-any-0006-E0B5", 1..=1690, transfer_turn);
}

fn transfer_turn(_: &Run, outputs: &Outputs, turn: &rows::Turn) -> Result<(), Outcome> {
    match turn.cut {
        1690 => cleared_population(outputs, turn),
        _ => Ok(()),
    }
}

fn cleared_population(outputs: &Outputs, turn: &rows::Turn) -> Result<(), Outcome> {
    let wram = &turn.current.wram;
    if ceres::doors(wram)?.is_empty()
        && crate::replay::played::steam::slots(wram)?.is_empty()
        && crate::replay::ridley::slot(wram)?.is_none()
        && ceres::shaft_overlay_slot(wram)?.is_none()
        && outputs.station.actor_pass.is_none()
    {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut: turn.cut,
            field: "ceres.station.transfer-hold".into(),
        })
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn mounted_vent_offers_distinguish_skipped_from_held() {
    let mut held = None;
    carry("chain-any-0010-DF8D", 1..=241, |run, outputs, turn| {
        let station = &run.view()?.state.station;
        match turn.cut {
            239 => {
                assert_ne!(station.escape_shaft, None, "the shaft is active");
                held = Some(station.actors.clone());
                vent_turn(&station.actors, outputs, turn)
            }
            240 => {
                assert_ne!(station.escape_shaft, None, "the shaft remains active");
                assert_eq!(outputs.station.actor_pass, None, "held turn");
                assert_eq!(Some(&station.actors), held.as_ref(), "held occupants");
                Ok(())
            }
            241 => {
                assert_ne!(station.escape_shaft, None, "shaft resumed");
                vent_turn(held.as_ref().unwrap(), outputs, turn)
            }
            _ => Ok(()),
        }
    });
}

fn vent_turn(actors: &StationActors, outputs: &Outputs, turn: &rows::Turn) -> Result<(), Outcome> {
    let pass = outputs.station.actor_pass.as_ref().expect("eligible turn");
    let slots = actors
        .occupied()
        .map(|entry| entry.slot)
        .collect::<Vec<_>>();
    assert!(slots.len() > 1, "multiple occupants");
    assert_eq!(
        pass.turns.iter().map(|visit| visit.at).collect::<Vec<_>>(),
        slots,
        "exactly one visit per occupied slot at {}",
        turn.cut
    );
    if turn.cut == 241 {
        let draws = pass
            .turns
            .iter()
            .filter_map(actors::population::roster::ActorTurn::drew)
            .collect::<Vec<_>>();
        assert_eq!(draws, [pass.random], "one committed draw");
        let burst = sound::EffectOffer::usual(sound::CueId::ShaftExplosion);
        assert_eq!(pass.sounds().collect::<Vec<_>>(), [burst], "one burst");
    }
    crate::replay::played::shaft_native::indexed::check_vent_offers(turn, &outputs.station)
}

fn carry(
    row: &str,
    cuts: std::ops::RangeInclusive<u64>,
    mut observe: impl FnMut(&Run, &Outputs, &rows::Turn) -> Result<(), Outcome>,
) {
    let fixture = super::RoomFixture::load().unwrap();
    let RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = at_station(&fixture, row, cuts);
    let mut replay = crate::replay::played::rows::Replay::new(playback);
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut).expect(CARRIED);
        let outputs = roster_turn(&mut run, turn).expect(CARRIED);
        observe(&run, &outputs, turn).expect(CARRIED);
    }
}

fn roster_turn(run: &mut Run, turn: &rows::Turn) -> Result<Outputs, Outcome> {
    let restored = match turn.cut {
        184 | 239..=241 | 247 | 1157 | 1158 | 1270..=1272 => {
            Some(run.restore_room(turn.cut.saturating_sub(1))?)
        }
        _ => None,
    };
    let station = &run.view()?.state.station;
    let bad = sound::EffectRefusal::WrongQueue;
    match turn.cut {
        1271 if station.actors.ridley().is_some() => refuse_sound(run, turn, Fault::Sound(bad))?,
        241 if station.escape_shaft.is_some() => {
            refuse_sound(run, turn, Fault::RoomSound(bad.into()))?;
        }
        _ => {}
    }
    let direct = turn.advance(run)?;
    if let Some(mut restored_state) = restored {
        turn.check_continuation(&mut restored_state, run, &direct)?;
        assert_eq!(
            run.view()?.clock.random,
            restored_state.view()?.clock.random,
            "random after continuation"
        );
        assert_eq!(
            run.production.save().unwrap(),
            restored_state.production.save().unwrap(),
            "production continuation"
        );
    }
    Ok(direct.outputs)
}

fn refuse_sound(run: &mut Run, turn: &rows::Turn, refused: Fault) -> Result<(), Outcome> {
    use game::production::{ProductionFault, RoomCut, SceneFrame, Unsupported, played};
    let initial = run.production.save().unwrap();
    let mut witness = run.restore_room(turn.cut.saturating_sub(1))?;
    let passing = wrong_reply(witness.room_work(turn)?);
    let frame = played::Frame {
        inputs: &run.room_inputs(turn, &run.view()?.state.passage.doors)?,
        passing: &passing,
        hud: crate::replay::played::hud::frame(&run.room.as_ref().unwrap().hud, turn.controller),
    };
    let cut = RoomCut {
        frame,
        pictures: played::PictureSinks::ENCODE,
        language: Some(run.language),
    };
    let rejected = run.production.advance(SceneFrame::Played(cut).into());
    assert_eq!(
        rejected.err(),
        Some(ProductionFault::Unsupported(Unsupported::Played(refused))),
        "refuse at the sound service after the actor pass at {}",
        turn.cut
    );
    assert_eq!(
        run.production.save().unwrap(),
        initial,
        "no partial candidate"
    );
    Ok(())
}

fn wrong_reply(
    passing: game::production::played::passage::Passing,
) -> game::production::played::passage::Passing {
    use game::production::played::passage::{Admitted, PassageAudio, Passing, RoomSoundService};
    use sound::{CueId, EffectService, Request};
    let wrong = enum_map::EnumMap::from_array([
        Request::Absent,
        Request::Cue(CueId::Door),
        Request::Absent,
    ]);
    let Passing { timing, admitted } = passing;
    Passing {
        timing,
        admitted: Admitted {
            audio: PassageAudio {
                service: RoomSoundService::All(EffectService::Ordinary(wrong)),
                ..admitted.audio
            },
            ..admitted
        },
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_added_shutter_opens_once_during_ordinary_replay() {
    let fixture = super::RoomFixture::load().unwrap();
    shutter_replay(at_station(&fixture, "chain-any-0005-E06B", 1..=340));
}

fn shutter_replay(
    RoomPlayback {
        run: seeded,
        mut rows,
        playback,
    }: RoomPlayback,
) {
    use data::assets::world::rooms::CERES_RIDLEY_ROOM;
    use game::production::RoomAdmission;
    const FIXTURE_SHUTTER_TEXT: &str =
        include_str!("../../../../../../scenarios/replay/fixture_shutter.toml");
    let base = seeded.played.content().clone();
    let mut plans = base.loader.into_plans();
    let room = plans.rooms.get_mut(&CERES_RIDLEY_ROOM).unwrap();
    let shutter = toml::from_str(FIXTURE_SHUTTER_TEXT).unwrap();
    room.usual.population.push(shutter);
    let content = game::production::played::Content {
        loader: plans.prepare(),
        ..base
    };
    let played = RoomAdmission::new(content, seeded.played.rules().clone()).unwrap();
    let initial = RoomAdmission::into_room(seeded.production).unwrap();
    let production = played.admit(initial).unwrap();
    let mut run = Run {
        production,
        played,
        ..seeded
    };
    let mut replay = crate::replay::played::rows::Replay::new(playback);
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut).expect(SINGLE_OFFER);
        run = run.shutter_turn(turn).expect(SINGLE_OFFER);
    }
}

impl Run<'_> {
    fn shutter_turn(mut self, turn: &rows::Turn) -> Result<Self, Outcome> {
        let resumed = match turn.cut {
            147 | 185 | 321 | 322 => Some(self.restore_room(turn.cut.saturating_sub(1))?),
            _ => None,
        };
        let direct = turn.advance(&mut self)?;
        let current = match resumed {
            Some(mut resumed_state) => {
                turn.check_continuation(&mut resumed_state, &self, &direct)?;
                resumed_state
            }
            None => self,
        };
        room_population(&current, turn, 184)?;
        check_shutter(&current, &direct.outputs, turn.cut)?;
        Ok(current)
    }
}

fn check_shutter(run: &Run, output: &Outputs, cut: u64) -> Result<(), Outcome> {
    let click = sound::EffectOffer::new(sound::CueId::Door, sound::EffectOccasion::ShutterOpening);
    let expected = if cut == 321 { Some(click) } else { None };
    let offered: Vec<sound::EffectOffer> = output
        .effects
        .iter()
        .filter(|offer| offer.occasion == sound::EffectOccasion::ShutterOpening)
        .map(|offer| sound::EffectOffer::new(offer.cue, offer.occasion))
        .collect();
    if offered.as_slice() == expected.as_slice() {
        check_blocking(run, cut)
    } else {
        Err(Outcome::Difference {
            cut,
            field: "ceres.shutter.door-offer".into(),
        })
    }
}

fn check_blocking(run: &Run, cut: u64) -> Result<(), Outcome> {
    let added = &run.view().unwrap().state.station.supplementary;
    let occupants = match cut {
        146.. => 1,
        _ => 0,
    };
    let blocking = match cut {
        146..=320 => 1,
        _ => 0,
    };
    if added.occupants().count() != occupants || added.blocking().len() != blocking {
        Err(Outcome::Difference {
            cut,
            field: "ceres.shutter.blocking".into(),
        })
    } else {
        Ok(())
    }
}

struct ObservedOccupant {
    slot: u16,
    actor: RoomActor,
}

impl ObservedOccupant {
    const fn slot(&self) -> u16 {
        self.slot
    }
}

fn room_population(run: &Run, turn: &rows::Turn, change: u64) -> Result<(), Outcome> {
    if turn.cut == change {
        check_room_population(run, turn)
    } else {
        Ok(())
    }
}

fn expected_occupants(run: &Run, wram: &[u8]) -> Result<Vec<ObservedOccupant>, Outcome> {
    let mut expected = ceres::doors(wram)?
        .into_iter()
        .map(|slot| door_occupant(run, wram, slot))
        .collect::<Result<Vec<ObservedOccupant>, Outcome>>()?;
    expected.extend(
        crate::replay::played::steam::decode_station(
            wram,
            &run.played.content().vent_content.programs,
        )?
        .into_iter()
        .map(|entry| ObservedOccupant {
            slot: entry.slot,
            actor: RoomActor::Vent(entry.vent),
        }),
    );
    expected.sort_by_key(ObservedOccupant::slot);
    Ok(expected)
}

fn door_occupant(run: &Run, wram: &[u8], slot: ceres::Slot) -> Result<ObservedOccupant, Outcome> {
    Ok(ObservedOccupant {
        slot: slot.index(),
        actor: RoomActor::Door(ceres::seed(wram, slot, &run.played.content().door_program)?),
    })
}

#[derive(PartialEq)]
struct SlotActor {
    slot: usize,
    actor: StationActor,
}

fn check_room_population(run: &Run, turn: &rows::Turn) -> Result<(), Outcome> {
    let actors = &run.view()?.state.station.actors;
    let wram = &turn.current.wram;
    let expected = expected_occupants(run, wram)?;
    let head = match crate::replay::ridley::seed(wram, &run.played.content().ridley)? {
        Some(ridley) => Some(HeadActor::Ridley(ridley)),
        None => ceres::shaft_overlay_slot(wram)?.map(|_| HeadActor::Lights),
    };
    let expected_actor: Vec<SlotActor> = head
        .into_iter()
        .map(|actor| SlotActor {
            slot: 0,
            actor: StationActor::Head(Box::new(actor)),
        })
        .chain(expected.into_iter().map(|entry| SlotActor {
            slot: usize::from(entry.slot),
            actor: StationActor::Room(entry.actor),
        }))
        .collect();
    let actual: Vec<SlotActor> = actors
        .occupied()
        .map(|occupied| SlotActor {
            slot: occupied.slot.index(),
            actor: occupied.occupant.clone(),
        })
        .collect();
    if actual == expected_actor {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut: turn.cut,
            field: "ceres.station.room-population".into(),
        })
    }
}

fn wall_slots(run: &Run, turn: &rows::Turn) -> Result<(), Outcome> {
    let actors = &run.view()?.state.station.actors;
    for slot in [2, 3] {
        wall_slot(run, actors, turn, slot)?;
    }
    Ok(())
}

fn wall_slot(
    run: &Run,
    actors: &StationActors,
    turn: &rows::Turn,
    slot: u16,
) -> Result<(), Outcome> {
    let expected = ceres::seed(
        &turn.current.wram,
        ceres::Slot(slot),
        &run.played.content().door_program,
    )?;
    let actual = u8::try_from(slot)
        .ok()
        .and_then(StationActors::slot)
        .and_then(|index| actors.get(index));
    if actual == Some(&StationActor::Room(RoomActor::Door(expected))) {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut: turn.cut,
            field: format!("ceres.station.slot-{slot}"),
        })
    }
}

fn warning_changes_head(run: &Run, outputs: &Outputs, turn: &rows::Turn) -> Result<(), Outcome> {
    let native = ridley_warning_native::state(&turn.current)?;
    let station = &run.view().unwrap().state.station;
    let first = station.actors.head();
    match native.phase {
        ridley_warning_native::Phase::Ready => {
            if matches!(first, Some(HeadActor::Ridley(ridley)) if ridley.phase.is_warning_ready())
                && outputs.station.warning.is_none()
            {
                Ok(())
            } else {
                Err(handoff_difference(turn.cut))
            }
        }
        ridley_warning_native::Phase::Art(_) => {
            if matches!(first, Some(HeadActor::Warning { last, .. }) if last.phase.is_warning_ready())
                && station.actors.ridley().is_none()
                && outputs.station.warning.is_some()
            {
                Ok(())
            } else {
                Err(handoff_difference(turn.cut))
            }
        }
        ridley_warning_native::Phase::Heading(_)
        | ridley_warning_native::Phase::Typing { .. }
        | ridley_warning_native::Phase::EscapeReady
        | ridley_warning_native::Phase::Escape => Err(handoff_difference(turn.cut)),
    }
}

fn handoff_difference(cut: u64) -> Outcome {
    Outcome::Difference {
        cut,
        field: "ceres.station.warning-handoff".into(),
    }
}

fn test_vent(number: u16) -> RoomActor {
    use actors::vent::{Vent, puff::VentFacing};
    use core::num::Wrapping;
    let position = types::Pair {
        x: Wrapping(number),
        y: Wrapping(0),
    };
    RoomActor::Vent(Vent::place(VentFacing::Down, position, number))
}

#[derive(serde::Serialize)]
struct SavedRoster {
    head: Option<HeadActor>,
    rest: Vec<RoomActor>,
}

struct RosterCase {
    head: Option<HeadActor>,
    ordinary_count: u16,
}

#[test]
fn dense_station_rosters_round_trip_with_the_occupants_in_slot_order() {
    let placed = CeresRidley::place(RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let ridley = CeresRidley {
        phase: actors::bosses::ridley::phase::RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::WarningReady,
        ),
        ..placed
    };
    for case in [
        RosterCase {
            head: None,
            ordinary_count: 0,
        },
        RosterCase {
            head: None,
            ordinary_count: 32,
        },
        RosterCase {
            head: Some(HeadActor::Lights),
            ordinary_count: 31,
        },
        RosterCase {
            head: Some(HeadActor::Ridley(ridley)),
            ordinary_count: 2,
        },
        RosterCase {
            head: Some(HeadActor::Warning {
                state: actors::warning::state::WarningState::ready(),
                last: ridley,
            }),
            ordinary_count: 2,
        },
    ] {
        check_roster(case);
    }
}

fn check_roster(
    RosterCase {
        head,
        ordinary_count: ordinary,
    }: RosterCase,
) {
    let roster = SavedRoster {
        head,
        rest: (0..ordinary).map(test_vent).collect(),
    };
    let bytes = canonical::try_to_bytes(&roster).unwrap();
    let restored: StationActors = canonical::from_bytes(&bytes).unwrap();
    let expected: Vec<StationActor> = head
        .map(|actor| StationActor::Head(Box::new(actor)))
        .into_iter()
        .chain(roster.rest.into_iter().map(StationActor::Room))
        .collect();
    assert_eq!(
        restored
            .occupied()
            .map(|occupied| occupied.slot.index())
            .collect::<Vec<usize>>(),
        (0..expected.len()).collect::<Vec<usize>>()
    );
    assert_eq!(
        restored
            .occupied()
            .map(|occupied| occupied.occupant.clone())
            .collect::<Vec<StationActor>>(),
        expected
    );
    assert_eq!(canonical::try_to_bytes(&restored).unwrap(), bytes);
}

#[test]
fn invalid_station_checkpoints_are_refused() {
    for RosterCase {
        head,
        ordinary_count: ordinary,
    } in [
        RosterCase {
            head: None,
            ordinary_count: 33,
        },
        RosterCase {
            head: Some(HeadActor::Lights),
            ordinary_count: 32,
        },
    ] {
        let oversized = canonical::try_to_bytes(&SavedRoster {
            head,
            rest: (0..ordinary).map(test_vent).collect(),
        })
        .unwrap();
        assert_eq!(
            canonical::from_bytes::<StationActors>(&oversized).ok(),
            None,
            "canonical::from_bytes::<StationActors>(&oversized) must be refused"
        );
    }
}

#[test]
fn unknown_station_head_tags_are_refused() {
    let malformed: Vec<u8> = canonical::try_to_bytes(&SavedRoster {
        head: Some(HeadActor::Lights),
        rest: Vec::new(),
    })
    .unwrap()
    .into_vec()
    .into_iter()
    .enumerate()
    .map(|(index, byte)| if index == 1 { u8::MAX } else { byte })
    .collect();
    assert_eq!(
        canonical::from_raw_bytes::<StationActors>(&malformed).err(),
        Some(canonical::DecodeError::UnknownVariant {
            type_name: "HeadActor",
            tag: u8::MAX,
        })
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_restores_only_a_live_english_position_in_the_admitted_program() {
    let fixture = super::RoomFixture::load().unwrap();
    refused_positions(at_station(&fixture, "samus-ceres-push", 1271..=1413));
}

fn refused_positions(
    RoomPlayback {
        mut run,
        mut rows,
        playback,
    }: RoomPlayback,
) {
    use game::production::{AdmissionFault, RoomAdmission};
    crate::replay::played::rows::Replay::new(playback)
        .advance(&mut rows, &mut run)
        .unwrap();
    let saved = run.production.save().unwrap();
    let restored = run.production.restore_from(&saved).unwrap();
    assert!(restored == run.production, "restored production");
    let snapshot = RoomAdmission::into_room(restored).unwrap();
    for progress in refused_progress() {
        let mut changed = snapshot.clone();
        set_warning_typing(&mut changed.room.station.actors, progress);
        assert_eq!(
            run.played.admit(changed).err(),
            Some(AdmissionFault::Played(Fault::ActorRestore(
                actors::population::ActorRestoreRefusal::WarningPhase
            )))
        );
    }
}

fn refused_progress() -> [actors::warning::state::WarningTypingProgress; 4] {
    use actors::warning::state::WarningTypingProgress::{EarlyEnd, Running};
    use actors::warning::text::WarningTerminalRest;
    use types::program::{At, Cursor, Frames, StepIndex};
    let running = |at| {
        Running(Cursor {
            at,
            hold: Frames::of::<2>(),
            counter: None,
        })
    };
    [
        running(At::Before(StepIndex(1))),
        running(At::On(StepIndex(58))),
        running(At::On(StepIndex(0))),
        EarlyEnd(WarningTerminalRest::new(2).unwrap()),
    ]
}

fn set_warning_typing(
    actors: &mut StationActors,
    progress: actors::warning::state::WarningTypingProgress,
) {
    let occupied: Vec<StationActor> = actors
        .occupied()
        .map(|occupied| occupied.occupant.clone())
        .collect();
    let (first, rest) = occupied.split_first().expect("missing warning head");
    let head = match first {
        StationActor::Head(head) => Some(head.as_ref()),
        StationActor::Room(_) => None,
    }
    .expect("missing warning head");
    let typed = typed_warning(head, progress).expect("missing warning");
    actors
        .replace(
            core::iter::once(StationActor::Head(Box::new(typed)))
                .chain(rest.iter().cloned())
                .collect(),
        )
        .unwrap();
}

fn typed_warning(
    head: &HeadActor,
    progress: actors::warning::state::WarningTypingProgress,
) -> Option<HeadActor> {
    use actors::warning::state::{WarningPhase, WarningState};

    match head {
        &HeadActor::Warning {
            state:
                WarningState {
                    phase: WarningPhase::Typing(_),
                    glow,
                },
            last,
        } => Some(HeadActor::Warning {
            state: WarningState {
                phase: WarningPhase::Typing(progress),
                glow,
            },
            last,
        }),
        HeadActor::Warning { .. }
        | HeadActor::Lights
        | HeadActor::Overlay(_)
        | HeadActor::Ridley(_) => None,
    }
}

#[test]
#[ignore = "player ROM"]
fn warning_content_needs_timed_english_cells_before_end() {
    use game::production::played::warning::Content;
    use types::options::Language;
    let art = crate::replay::ordinary::Content::load(&super::sources().rom)
        .unwrap()
        .assets
        .ceres
        .warning;
    assert_ne!(
        Content::new(art.clone(), Language::English),
        None,
        "Content::new(art.clone(), Language::English) must not be None"
    );
    let ended = data::assets::ridley_warning::Art {
        english: actors::warning::text::WarningEnglishProgram {
            cells: types::program::Program(Vec::from([types::program::Step::End])),
            ..art.english.clone()
        },
        ..art
    };
    assert_eq!(
        Content::new(ended, Language::English),
        None,
        "Content::new(art, Language::English) must be None"
    );
}
