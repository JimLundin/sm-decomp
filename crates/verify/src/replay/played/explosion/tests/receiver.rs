use super::super::{Input, Outcome, departure_input, shaft};
use crate::replay::departure::ReceivingCut;
use crate::replay::played::{open_rows, read_lock, tests::sources};
use game::production::escape_departure::Output;
use game::production::played::{departure::Scene, explosion::Cut};
use game::production::{Bus, Production, Rules, SceneFrame};
use save_files::{PendingAction, RetainedCheck, SaveFilesState};
use scenes::blackout::{FlightRoute, Request};
use scenes::explosion::state::ExplosionStage;
use sound::{CueId, EffectOccasion, EffectOffer, MusicRequest, MusicWaiting};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn escape_restores_a_pending_write_then_consumes_recorded_music() -> Result<(), Outcome> {
    let sources = sources();
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, "any-power-on")?;
    let mut previous = rows.record(13_311)?;
    let mut seed = shaft::seed(&sources.rom, &previous)?;
    let files = seed.world.cartridge.as_deref_mut().unwrap();
    *files = game::production::played::front_end::Cartridge::from_saved_state(files.state.clone());
    let mut control = shaft::admit_owned(seed.world, seed.content, 13_311)?;
    let mut receiver = control.clone();
    let extra = rows.extra_finished()?;
    for cut in 13_312..=13_600 {
        let current = rows.successor(cut, &previous)?;
        let observed = ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let input = departure_input(&control, observed, &extra)?;
        let (next, consumed) = check_turn(&mut control, receiver, &input, cut);
        receiver = next;
        if consumed {
            return Ok(());
        }
        previous = current;
    }
    panic!("station never consumed a ready music answer")
}

fn advance(production: &mut Production, input: &Input) -> Bus {
    production
        .advance(SceneFrame::Departure(input).into())
        .unwrap()
}

fn restart(sender: Production) -> Production {
    let saved = sender.save().unwrap();
    let content = sender.content().clone();
    drop(sender);
    Production::restore(&saved, content, Rules::default()).unwrap()
}

fn check_turn(
    control: &mut Production,
    mut receiver: Production,
    input: &Input,
    cut: u64,
) -> (Production, bool) {
    let expected = advance(control, input);
    let waiting = stage(&receiver) == Some(ExplosionStage::WaitingForMusic);
    if waiting {
        receiver = restart(receiver);
    }
    let mut alternate = if waiting {
        Some(receiver.clone())
    } else {
        None
    };
    let pending = if cut == 13_313 {
        Some(restart(receiver.clone()))
    } else {
        None
    };
    let actual = advance(&mut receiver, input);
    if cut == 13_312 {
        receiver = restart(receiver);
        assert!(
            matches!(storage(&receiver).pending, PendingAction::Write { .. }),
            "13312 pending save"
        );
    }
    if let Some(mut duplicate) = pending {
        let before = storage(&duplicate).clone();
        let duplicate_before = duplicate.clone();
        let repeated = advance(&mut duplicate, input);
        let dropped = skip_completion(duplicate_before, input);
        completion_controls(&actual, &repeated, &dropped);
        completion(&actual);
        assert!(receiver.battery().is_none(), "13313 native storage");
        completed_storage(before, storage(&receiver));
    }
    assert!(expected == actual, "escape output at {cut}");
    assert!(*control == receiver, "escape continuation at {cut}");
    if let (Some(other), Input::Scene(Cut::Finished { music, frames })) = (&mut alternate, input) {
        let mut changed = music.clone();
        let ready = music.waiting == MusicWaiting::Ready;
        changed.waiting = if ready {
            MusicWaiting::Pending
        } else {
            MusicWaiting::Ready
        };
        let opposite = changed.waiting;
        let _ = advance(
            other,
            &Input::Scene(Cut::Finished {
                music: changed,
                frames: *frames,
            }),
        );
        assert_eq!(
            stage(&receiver),
            Some(after_reply(music.waiting)),
            "recorded music at {cut}"
        );
        assert_eq!(
            stage(other),
            Some(after_reply(opposite)),
            "changed music at {cut}"
        );
        return (receiver, ready);
    }
    (receiver, false)
}

fn stage(run: &Production) -> Option<ExplosionStage> {
    match &run.departure()?.scene {
        Scene::Station(station) => Some(station.model.scene.stage),
        Scene::Flight(_) => None,
    }
}

const fn after_reply(answer: MusicWaiting) -> ExplosionStage {
    match answer {
        MusicWaiting::Ready => ExplosionStage::Revealing,
        MusicWaiting::Pending => ExplosionStage::WaitingForMusic,
    }
}

fn storage(run: &Production) -> &SaveFilesState {
    &run.cartridge().unwrap().state
}

fn requests(output: &Bus) -> &[Request] {
    let Some(Output::Blackout(report)) = output.escape() else {
        panic!("13313 blackout output")
    };
    &report.requests
}

fn completion_count(turns: &[&Bus]) -> usize {
    turns
        .iter()
        .flat_map(|turn| requests(turn))
        .filter(|request| matches!(request, Request::FinishSaveWrite))
        .count()
}

fn skip_completion(mut run: Production, input: &Input) -> Bus {
    use game::production::blackout::{PassagePublication, Work};
    let mut skipped = input.clone();
    let Input::Shaft { work, .. } = &mut skipped else {
        panic!("13313 shaft input")
    };
    assert_eq!(work.work, Work::SaveCompleted);
    work.work = Work::Interrupted;
    work.publication = PassagePublication::Held;
    let output = advance(&mut run, &skipped);
    assert!(
        matches!(storage(&run).pending, PendingAction::Write { .. }),
        "dropped completion must still be pending"
    );
    output
}

fn completion_controls(actual: &Bus, repeated: &Bus, dropped: &Bus) {
    assert_eq!(
        completion_count(&[actual]),
        1,
        "13313 save completion count"
    );
    assert_eq!(
        completion_count(&[actual, repeated]),
        2,
        "13313 replayed pending checkpoint completes twice"
    );
    assert_eq!(
        completion_count(&[dropped]),
        0,
        "13313 dropped turn has no completion"
    );
}

fn completion(output: &Bus) {
    assert_eq!(
        requests(output),
        [
            Request::FinishSaveWrite,
            Request::Music(MusicRequest::stop()),
            Request::Effect(EffectOffer::usual(CueId::SamusSilence)),
            Request::Effect(EffectOffer::usual(CueId::BackgroundSilence)),
            Request::Effect(EffectOffer::new(
                CueId::ContactSilence,
                EffectOccasion::Blackout
            )),
            Request::PrepareStationExplosion(FlightRoute::ZebesFlight),
        ],
        "13313 outgoing request order"
    );
}

fn completed_storage(mut expected: SaveFilesState, actual: &SaveFilesState) {
    let PendingAction::Write { slot, check } = expected.pending else {
        panic!("13312 suspended payload")
    };
    assert_eq!(expected.active, Some(slot), "13312 save slot");
    let record = &mut expected.cartridge.slots[slot];
    assert_eq!(record.payload.check, check, "13312 payload check");
    record.primary = RetainedCheck::Complete(check);
    record.mirror = RetainedCheck::Complete(check);
    expected.pending = PendingAction::Idle;
    assert!(
        actual == &expected,
        "13313 pending write committed to both copies"
    );
}
