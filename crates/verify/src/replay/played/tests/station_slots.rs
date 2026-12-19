use super::sources;
use crate::replay::played::{Run, appearance, movement, open_rows, ordinary, read_lock, rows};
use crate::replay::{ceres, result::Outcome, ridley_warning_native};
use actors::population::roster::{HeadActor, RoomActor, StationActor, StationActors};
use actors::slots::Slot;
use game::production::played::Outputs;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn walls_and_warning_keep_their_slots_across_live_station_turns() {
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        carry(row, 1157..=1271, |run, outputs, turn| match turn.cut {
            1157 | 1158 => wall_slots(&run.view().unwrap().state.station.actors, turn),
            1270 | 1271 => warning_changes_head(run, outputs, turn),
            _ => Ok(()),
        });
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_load_replaces_the_carried_ceres_population_in_order() {
    for (row, change) in [("chain-any-0005-E06B", 184), ("chain-any-0009-DFD7", 247)] {
        carry(row, 1..=change, |run, _, turn| {
            room_population(&run.view().unwrap().state.station.actors, turn, change)
        });
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_transfer_does_not_offer_the_cleared_ceres_population() {
    carry("chain-any-0006-E0B5", 1..=1690, |_, outputs, turn| {
        if turn.cut != 1690 {
            return Ok(());
        }
        let wram = &turn.current.wram;
        let native_empty = ceres::doors(wram)?.is_empty()
            && crate::replay::played::steam::slots(wram)?.is_empty()
            && crate::replay::ridley::seed(wram)?.is_none()
            && !ceres::shaft_overlay(wram)?;
        if native_empty && outputs.station.actor_pass.is_none() {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut: turn.cut,
                field: "ceres.station.transfer-hold".into(),
            })
        }
    });
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn mounted_vent_offers_distinguish_skipped_from_held() {
    carry(
        "chain-any-0010-DF8D",
        1..=240,
        |_, outputs, turn| match turn.cut {
            239 => mounted_vent_offers(outputs, turn),
            240 if outputs.station.actor_pass.is_some() => Err(Outcome::Difference {
                cut: turn.cut,
                field: "ceres.station.held-vent-offers".into(),
            }),
            _ => Ok(()),
        },
    );
}

fn mounted_vent_offers(outputs: &Outputs, turn: rows::Turn<'_>) -> Result<(), Outcome> {
    use crate::source::{ENEMY_DATA, ENEMY_FRAME_COUNTER};
    use actors::vent::MountedVentParticipation::Ran;

    let actual = outputs
        .station
        .actor_pass
        .iter()
        .flat_map(|pass| &pass.turns)
        .filter_map(|turn| {
            let participation = turn.vent?.mounted()?;
            Some((turn.at.index(), matches!(participation, Ran { .. })))
        });
    let expected = crate::replay::played::steam::slots(&turn.current.wram)?
        .into_iter()
        .map(|slot| {
            let clock = ENEMY_DATA.word(ENEMY_FRAME_COUNTER, slot).map_err(|_| {
                crate::replay::data_failure(Some(turn.cut), "mounted vent clock slot")
            })?;
            let read = |record: &oracle_record::FrameRecord| {
                clock
                    .read(&record.wram)
                    .map_err(|_| crate::replay::data_failure(Some(turn.cut), "mounted vent clock"))
            };
            Ok((
                usize::from(slot),
                read(turn.previous)? != read(turn.current)?,
            ))
        })
        .collect::<Result<Vec<_>, Outcome>>()?;
    if actual.eq(expected) {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut: turn.cut,
            field: "ceres.station.mounted-vent-offers".into(),
        })
    }
}

fn carry(
    row: &str,
    cuts: std::ops::RangeInclusive<u64>,
    mut observe: impl FnMut(&Run<'_>, &Outputs, rows::Turn<'_>) -> Result<(), Outcome>,
) {
    at_station(row, cuts, |mut run, mut records, playback| {
        records
            .replay(playback, (), |(), turn, _| {
                let outputs = roster_turn(&mut run, turn)?;
                observe(&run, &outputs, turn)
            })
            .expect("carried Ceres station comparisons");
    });
}

fn roster_turn(run: &mut Run<'_>, turn: rows::Turn<'_>) -> Result<Outputs, Outcome> {
    let restored = restore_roster(run, turn.cut);
    let direct = turn.advance(run)?;
    if let Some(mut restored) = restored {
        turn.check_continuation(&mut restored, run, &direct)?;
    }
    Ok(direct.1)
}

fn at_station(
    row: &str,
    cuts: std::ops::RangeInclusive<u64>,
    check: impl FnOnce(Run<'_>, rows::Rows<'_>, rows::Playback),
) {
    let inputs = sources();
    let lock = read_lock(&inputs).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&inputs.rom).unwrap(),
        appearance: appearance::Content::load(&inputs.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut records = open_rows(&inputs, &lock, row).unwrap();
    let origin = records.record(cuts.start().saturating_sub(1)).unwrap();
    let controller = crate::replay::played::seed_controller(&origin).unwrap();
    let run =
        Run::from_record(&origin, &content, &witnesses).expect("Ceres station fixture origin");
    check(run, records, rows::Playback::new(origin, controller, cuts));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_added_shutter_opens_once_during_ordinary_replay() {
    at_station(
        "chain-any-0005-E06B",
        1..=340,
        |mut run, mut records, playback| {
            use data::assets::world::rooms::CERES_RIDLEY_ROOM;
            use game::production::RoomAdmission;
            use std::num::Wrapping;
            let mut content = (*run.played).clone();
            let mut plans = content.loader.into_plans();
            let room = plans.rooms.get_mut(&CERES_RIDLEY_ROOM).unwrap();
            room.usual.population.push(actors::PopulationEntry {
                family: actors::ActorFamily::Shutter,
                place: types::Pair {
                    x: Wrapping(8),
                    y: Wrapping(8),
                },
            });
            content.loader = plans.prepare();
            run.played = RoomAdmission::new(content, run.played.rules().clone()).unwrap();
            let initial = RoomAdmission::into_room(run.production).unwrap();
            run.production = run.played.admit(initial).unwrap();
            records
                .replay(playback, (), |(), turn, _| shutter_turn(&mut run, turn))
                .expect("a single door offer on the first ordinary turn");
        },
    );
}

fn shutter_turn(run: &mut Run<'_>, turn: rows::Turn<'_>) -> Result<(), Outcome> {
    let resumed = match turn.cut {
        147 | 185 | 321 | 322 => Some(run.restore_room(turn.cut.saturating_sub(1))?),
        _ => None,
    };
    let direct = turn.advance(run)?;
    if let Some(mut resumed) = resumed {
        turn.check_continuation(&mut resumed, run, &direct)?;
        *run = resumed;
    }
    room_population(&run.view().unwrap().state.station.actors, turn, 184)?;
    check_shutter(run, &direct.1, turn.cut)
}

fn check_shutter(run: &Run<'_>, output: &Outputs, cut: u64) -> Result<(), Outcome> {
    let click = sound::Offer {
        cue: sound::CueId::Door,
        allowance: sound::CueAllowance::One,
        permission: sound::OfferPermission::Enabled,
    };
    let expected = if cut == 321 { Some(click) } else { None };
    if output.station.population_sounds != expected.as_slice() {
        return Err(Outcome::Difference {
            cut,
            field: "ceres.shutter.door-offer".into(),
        });
    }
    let added = &run.view().unwrap().state.station.supplementary;
    if added.occupants().count() != usize::from(cut >= 146)
        || added.blocking().len() != usize::from((146..=320).contains(&cut))
    {
        return Err(Outcome::Difference {
            cut,
            field: "ceres.shutter.blocking".into(),
        });
    }
    Ok(())
}

fn restore_roster<'c>(run: &Run<'c>, cut: u64) -> Option<Run<'c>> {
    if !matches!(cut, 1158 | 1271) {
        return None;
    }
    let actors = &run.view().unwrap().state.station.actors;
    let head = match actors.get(Slot::FIRST) {
        Some(StationActor::Head(head)) => Some(*head),
        Some(StationActor::Room(_)) | None => None,
    };
    let rest = actors
        .occupied()
        .filter_map(|(_, actor)| match actor {
            StationActor::Room(room_actor) => Some(*room_actor),
            StationActor::Head(_) => None,
        })
        .collect();
    let bytes = canonical::try_to_bytes(&LegacyRoster { head, rest }).unwrap();
    let mut restored = run.clone();
    restored.edit_room(|(state, ..)| state.station.actors = canonical::from_bytes(&bytes).unwrap());
    Some(restored)
}

fn room_population(
    actors: &StationActors,
    turn: rows::Turn<'_>,
    change: u64,
) -> Result<(), Outcome> {
    if turn.cut != change {
        return Ok(());
    }
    let wram = &turn.current.wram;
    let mut expected = ceres::doors(wram)?
        .into_iter()
        .map(|slot| Ok((slot.index(), RoomActor::Door(ceres::seed(wram, slot)?))))
        .collect::<Result<Vec<_>, Outcome>>()?;
    expected.extend(
        crate::replay::played::steam::slots(wram)?
            .into_iter()
            .map(|slot| (slot, RoomActor::Vent)),
    );
    expected.sort_by_key(|(slot, _)| *slot);
    let head = if crate::replay::ridley::seed(wram)?.is_some() {
        Some(HeadActor::Ridley)
    } else if ceres::shaft_overlay(wram)? {
        Some(HeadActor::Overlay)
    } else {
        None
    };
    let expected = head.into_iter().map(StationActor::Head).chain(
        expected
            .into_iter()
            .map(|(_, occupant)| StationActor::Room(occupant)),
    );
    if !actors
        .occupied()
        .map(|(slot, actor)| (slot.index(), *actor))
        .eq(expected.enumerate())
    {
        return Err(Outcome::Difference {
            cut: turn.cut,
            field: "ceres.station.room-population".into(),
        });
    }
    Ok(())
}

fn wall_slots(actors: &StationActors, turn: rows::Turn<'_>) -> Result<(), Outcome> {
    for slot in [2, 3] {
        let expected = ceres::seed(&turn.current.wram, ceres::Slot(slot))?;
        let actual = u8::try_from(slot)
            .ok()
            .and_then(StationActors::slot)
            .and_then(|slot| actors.get(slot));
        if actual != Some(&StationActor::Room(RoomActor::Door(expected))) {
            return Err(Outcome::Difference {
                cut: turn.cut,
                field: format!("ceres.station.slot-{slot}"),
            });
        }
    }
    Ok(())
}

fn warning_changes_head(
    run: &Run<'_>,
    outputs: &Outputs,
    turn: rows::Turn<'_>,
) -> Result<(), Outcome> {
    let native = ridley_warning_native::state(turn.current)?;
    let station = &run.view().unwrap().state.station;
    let first = station.actors.get(Slot::FIRST);
    let agrees = match native.phase {
        ridley_warning_native::Phase::Ready => {
            first == Some(&StationActor::Head(HeadActor::Ridley))
                && station.ridley_warning_ready()
                && outputs.station.warning.is_none()
        }
        ridley_warning_native::Phase::Art(_) => {
            first == Some(&StationActor::Head(HeadActor::Warning))
                && outputs.station.warning.is_some()
        }
        ridley_warning_native::Phase::Heading(_)
        | ridley_warning_native::Phase::Typing { .. }
        | ridley_warning_native::Phase::EscapeReady
        | ridley_warning_native::Phase::Escape => false,
    };
    if agrees {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut: turn.cut,
            field: "ceres.station.warning-handoff".into(),
        })
    }
}

#[derive(serde::Serialize)]
struct LegacyRoster {
    head: Option<HeadActor>,
    rest: Vec<RoomActor>,
}

#[test]
fn dense_station_rosters_keep_the_legacy_checkpoint_bytes() {
    for (head, ordinary) in [
        (None, 0),
        (None, 32),
        (Some(HeadActor::Overlay), 31),
        (Some(HeadActor::Ridley), 2),
        (Some(HeadActor::Warning), 2),
    ] {
        let roster = LegacyRoster {
            head,
            rest: vec![RoomActor::Vent; ordinary],
        };
        let bytes = canonical::try_to_bytes(&roster).unwrap();
        let restored: StationActors = canonical::from_bytes(&bytes).unwrap();
        let expected = head
            .map(StationActor::Head)
            .into_iter()
            .chain(roster.rest.into_iter().map(StationActor::Room));
        assert!(
            restored
                .occupied()
                .map(|(slot, actor)| (slot.index(), *actor))
                .eq(expected.enumerate())
        );
        assert_eq!(canonical::try_to_bytes(&restored).unwrap(), bytes);
    }
}

#[test]
fn invalid_legacy_station_checkpoints_are_refused() {
    for (head, ordinary) in [(None, 33), (Some(HeadActor::Overlay), 32)] {
        let oversized = canonical::try_to_bytes(&LegacyRoster {
            head,
            rest: vec![RoomActor::Vent; ordinary],
        })
        .unwrap();
        assert!(canonical::from_bytes::<StationActors>(&oversized).is_err());
    }

    let mut malformed = canonical::try_to_bytes(&LegacyRoster {
        head: Some(HeadActor::Ridley),
        rest: Vec::new(),
    })
    .unwrap();
    malformed[1] = u8::MAX;
    assert!(matches!(
        canonical::from_bytes::<StationActors>(&malformed),
        Err(canonical::DecodeError::UnknownVariant { .. })
    ));
}
