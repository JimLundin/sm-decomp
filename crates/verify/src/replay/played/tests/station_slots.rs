use super::at_station;
use crate::replay::played::{Run, rows};
use crate::replay::{ceres, result::Outcome, ridley_warning_native};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::population::roster::{HeadActor, RoomActor, StationActor, StationActors};
use game::production::played::Outputs;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn walls_and_warning_keep_their_slots_across_live_station_turns() {
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        carry(row, 1157..=1271, |run, outputs, turn| match turn.cut {
            1157 | 1158 => wall_slots(run, turn),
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
            room_population(run, turn, change)
        });
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_transfer_does_not_offer_the_cleared_ceres_population() {
    carry(
        "chain-any-0006-E0B5",
        1..=1690,
        |_, outputs, turn| match turn.cut {
            1690 => cleared_population(outputs, &turn),
            _ => Ok(()),
        },
    );
}

fn cleared_population(outputs: &Outputs, turn: &rows::Turn<'_>) -> Result<(), Outcome> {
    let wram = &turn.current.wram;
    let native_empty = ceres::doors(wram)?.is_empty()
        && crate::replay::played::steam::slots(wram)?.is_empty()
        && crate::replay::ridley::slot(wram)?.is_none()
        && ceres::shaft_overlay_slot(wram)?.is_none();
    if native_empty && outputs.station.actor_pass.is_none() {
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
    carry(
        "chain-any-0010-DF8D",
        1..=241,
        |run, outputs, turn| match turn.cut {
            239 | 241 => {
                assert_ne!(run.view()?.state.station.escape_shaft, None);
                assert_ne!(
                    outputs.station.actor_pass, None,
                    "outputs.station.actor_pass must not be None"
                );
                crate::replay::played::shaft_native::indexed::check_vent_offers(
                    &turn,
                    &outputs.station,
                )
            }
            240 if outputs.station.actor_pass.is_some() => Err(Outcome::Difference {
                cut: turn.cut,
                field: "ceres.station.held-vent-offers".into(),
            }),
            _ => Ok(()),
        },
    );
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
    let restored = match turn.cut {
        184 | 239..=241 | 247 | 1157 | 1158 | 1270 | 1271 => {
            Some(run.restore_room(turn.cut.saturating_sub(1))?)
        }
        _ => None,
    };
    let direct = turn.advance(run)?;
    if let Some(mut restored_state) = restored {
        turn.check_continuation(&mut restored_state, run, &direct)?;
    }
    Ok(direct.outputs)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_added_shutter_opens_once_during_ordinary_replay() {
    at_station(
        "chain-any-0005-E06B",
        1..=340,
        |seeded, mut records, playback| {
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
    if let Some(mut resumed_state) = resumed {
        turn.check_continuation(&mut resumed_state, run, &direct)?;
        *run = resumed_state;
    }
    room_population(run, turn, 184)?;
    check_shutter(run, &direct.outputs, turn.cut)
}

fn check_shutter(run: &Run<'_>, output: &Outputs, cut: u64) -> Result<(), Outcome> {
    let click = sound::EffectOffer::new(sound::CueId::Door, sound::EffectOccasion::ShutterOpening);
    let expected = if cut == 321 { Some(click) } else { None };
    if !output
        .effects
        .iter()
        .filter(|offer| offer.occasion == sound::EffectOccasion::ShutterOpening)
        .map(|offer| sound::EffectOffer::new(offer.cue, offer.occasion))
        .eq(expected)
    {
        return Err(Outcome::Difference {
            cut,
            field: "ceres.shutter.door-offer".into(),
        });
    }
    let added = &run.view().unwrap().state.station.supplementary;
    if added.occupants().count() != usize::from(cut >= 146)
        || added.blocking().len() != usize::from((146..=320).contains(&cut))
    {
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

fn room_population(run: &Run<'_>, turn: rows::Turn<'_>, change: u64) -> Result<(), Outcome> {
    if turn.cut == change {
        check_room_population(run, &turn)
    } else {
        Ok(())
    }
}

fn expected_occupants(run: &Run<'_>, wram: &[u8]) -> Result<Vec<ObservedOccupant>, Outcome> {
    let mut expected = ceres::doors(wram)?
        .into_iter()
        .map(|slot| {
            Ok(ObservedOccupant {
                slot: slot.index(),
                actor: RoomActor::Door(ceres::seed(
                    wram,
                    slot,
                    &run.played.content().door_program,
                )?),
            })
        })
        .collect::<Result<Vec<ObservedOccupant>, Outcome>>()?;
    expected.extend(
        crate::replay::played::steam::slots(wram)?
            .into_iter()
            .zip(crate::replay::played::steam::decode(
                wram,
                &run.played.content().vent_content.programs,
            )?)
            .map(|(slot, vent)| ObservedOccupant {
                slot,
                actor: RoomActor::Vent(vent),
            }),
    );
    expected.sort_by_key(|entry| entry.slot);
    Ok(expected)
}

fn check_room_population(run: &Run<'_>, turn: &rows::Turn<'_>) -> Result<(), Outcome> {
    let actors = &run.view()?.state.station.actors;
    let wram = &turn.current.wram;
    let expected = expected_occupants(run, wram)?;
    let head = match crate::replay::ridley::seed(wram, &run.played.content().ridley)? {
        Some(ridley) => Some(HeadActor::Ridley(ridley)),
        None => ceres::shaft_overlay_slot(wram)?.map(|_| HeadActor::Lights),
    };
    let expected_actor = head
        .into_iter()
        .map(|actor| (0, StationActor::Head(Box::new(actor))))
        .chain(
            expected
                .into_iter()
                .map(|entry| (usize::from(entry.slot), StationActor::Room(entry.actor))),
        );
    if actors
        .occupied()
        .map(|(slot, actor)| (slot.index(), actor.clone()))
        .eq(expected_actor)
    {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut: turn.cut,
            field: "ceres.station.room-population".into(),
        })
    }
}

fn wall_slots(run: &Run<'_>, turn: rows::Turn<'_>) -> Result<(), Outcome> {
    let actors = &run.view()?.state.station.actors;
    for slot in [2, 3] {
        let expected = ceres::seed(
            &turn.current.wram,
            ceres::Slot(slot),
            &run.played.content().door_program,
        )?;
        let actual = u8::try_from(slot)
            .ok()
            .and_then(StationActors::slot)
            .and_then(|index| actors.get(index));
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
    let first = station.actors.head();
    let agrees = match native.phase {
        ridley_warning_native::Phase::Ready => {
            matches!(first, Some(HeadActor::Ridley(ridley)) if ridley.phase.is_warning_ready())
                && outputs.station.warning.is_none()
        }
        ridley_warning_native::Phase::Art(_) => {
            matches!(first, Some(HeadActor::Warning { last, .. }) if last.phase.is_warning_ready())
                && station.actors.ridley().is_none()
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
    for RosterCase {
        head,
        ordinary_count: ordinary,
    } in [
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
                .map(|(slot, _)| slot.index())
                .collect::<Vec<usize>>(),
            (0..expected.len()).collect::<Vec<usize>>()
        );
        assert_eq!(
            restored
                .occupied()
                .map(|(_, actor)| actor.clone())
                .collect::<Vec<StationActor>>(),
            expected
        );
        assert_eq!(canonical::try_to_bytes(&restored).unwrap(), bytes);
    }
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
    let mut malformed = canonical::try_to_bytes(&SavedRoster {
        head: Some(HeadActor::Lights),
        rest: Vec::new(),
    })
    .unwrap()
    .into_vec();
    malformed[1] = u8::MAX;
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
    use actors::warning::state::WarningTypingProgress::{EarlyEnd, Running};
    use actors::warning::text::WarningTerminalRest;
    use game::production::{AdmissionFault, RoomAdmission};
    use types::program::{At, Cursor, Frames, StepIndex};
    at_station(
        "samus-ceres-push",
        1271..=1413,
        |mut run, mut records, playback| {
            records
                .replay(playback, (), |(), turn, _| {
                    let _ = turn.advance(&mut run)?;
                    Ok(())
                })
                .unwrap();
            let saved = run.production.save().unwrap();
            let restored = run.production.restore_from(&saved).unwrap();
            assert!(restored == run.production, "restored production");
            let snapshot = RoomAdmission::into_room(restored).unwrap();
            let running = |at| {
                Running(Cursor {
                    at,
                    hold: Frames::of::<2>(),
                    counter: None,
                })
            };
            for progress in [
                running(At::Before(StepIndex(1))),
                running(At::On(StepIndex(58))),
                running(At::On(StepIndex(0))),
                EarlyEnd(WarningTerminalRest::new(2).unwrap()),
            ] {
                let mut changed = snapshot.clone();
                set_warning_typing(&mut changed.room.station.actors, progress);
                assert!(matches!(
                    run.played.admit(changed),
                    Err(AdmissionFault::Played(_))
                ));
            }
        },
    );
}

fn set_warning_typing(
    actors: &mut StationActors,
    progress: actors::warning::state::WarningTypingProgress,
) {
    use actors::warning::state::WarningPhase;

    let mut occupied: Vec<StationActor> =
        actors.occupied().map(|(_, actor)| actor.clone()).collect();
    let StationActor::Head(head) = &mut occupied[0] else {
        panic!("missing warning head")
    };
    let HeadActor::Warning { state, .. } = head.as_mut() else {
        panic!("missing warning")
    };
    assert!(matches!(state.phase, WarningPhase::Typing(_)));
    state.phase = WarningPhase::Typing(progress);
    actors.replace(occupied).unwrap();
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
