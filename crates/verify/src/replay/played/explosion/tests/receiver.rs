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
    let mut suspended = Suspended::from_run(&control);
    let extra = rows.extra_finished()?;
    for cut in 13_312..=13_600 {
        let current = rows.successor(cut, &previous)?;
        let observed = ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let input = departure_input(&control, observed, &extra)?;
        let waiting = stage(&receiver) == Some(ExplosionStage::WaitingForMusic);
        receiver = check_turn((&mut control, &mut suspended), receiver, &input, cut)?;
        if waiting && stage(&receiver) == Some(ExplosionStage::Revealing) {
            return Ok(());
        }
        previous = current;
    }
    Err(crate::replay::data_failure(
        None,
        "station never consumed a ready music answer",
    ))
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
    (control, suspended): (&mut Production, &mut Suspended),
    sender: Production,
    input: &Input,
    cut: u64,
) -> Result<Production, Outcome> {
    let expected = advance(control, input);
    if matches!(cut, 13_312 | 13_313) {
        suspended.check(control, input, &expected)?;
        if cut == 13_312 {
            suspended.restore();
        }
    }
    let waiting = stage(&sender) == Some(ExplosionStage::WaitingForMusic);
    let mut run = if waiting { restart(sender) } else { sender };
    let alternate = if waiting || cut == 13_313 {
        Some(run.clone())
    } else {
        None
    };
    let actual = advance(&mut run, input);
    let receiver = if cut == 13_312 { restart(run) } else { run };
    if cut == 13_312 {
        let _ = pending_write(storage(&receiver))?;
    }
    if let Some(other) = alternate {
        if cut == 13_313 {
            check_completion(other, &receiver, input, &actual)?;
        } else {
            check_reply(other, &receiver, input, cut);
        }
    }
    assert!(expected == actual, "escape output at {cut}");
    assert!(receiver.eq(control), "escape continuation at {cut}");
    Ok(receiver)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Suspended {
    state: game::production::blackout::State,
    cartridge: game::production::played::front_end::Cartridge,
    clock: game::production::played::frame::State,
}
impl Suspended {
    fn from_run(run: &Production) -> Self {
        Self {
            state: run.blackout().unwrap().clone(),
            cartridge: run.cartridge().unwrap().clone(),
            clock: run.frame_clock().unwrap(),
        }
    }
    fn restore(&mut self) {
        let saved = canonical::try_to_bytes(self).unwrap();
        *self = canonical::from_bytes(&saved).unwrap();
    }
    fn check(
        &mut self,
        control: &Production,
        input: &Input,
        expected: &Bus,
    ) -> Result<(), Outcome> {
        let (Input::Shaft { work, .. }, Some(game::production::SceneContent::Escape(content))) =
            (input, control.content().scene.as_ref())
        else {
            return Err(crate::replay::data_failure(None, "suspended shaft"));
        };
        let report = self
            .state
            .resume_suspended(
                (&mut self.cartridge, &mut self.clock),
                *work,
                &content.shaft,
            )
            .unwrap();
        assert_eq!(report, requests(expected));
        assert!(Some(&self.state) == control.blackout(), "suspended owners");
        assert!(
            Some(&self.cartridge) == control.cartridge(),
            "suspended save"
        );
        assert_eq!(Some(self.clock), control.frame_clock());
        Ok(())
    }
}

fn check_completion(
    other: Production,
    receiver: &Production,
    input: &Input,
    actual: &Bus,
) -> Result<(), Outcome> {
    let mut duplicate = restart(other);
    let before = storage(&duplicate).clone();
    let dropped = skip_completion(duplicate.clone(), input)?;
    let repeated = advance(&mut duplicate, input);
    completion_controls(actual, &repeated, &dropped);
    completion(actual);
    assert_eq!(receiver.battery(), None, "13313 native storage");
    completed_storage(before, storage(receiver))
}

fn check_reply(mut other: Production, receiver: &Production, input: &Input, cut: u64) {
    if let Input::Scene(Cut::Finished { music, frames }) = input {
        let opposite = match music.waiting {
            MusicWaiting::Ready => MusicWaiting::Pending,
            MusicWaiting::Pending => MusicWaiting::Ready,
        };
        let changed = sound::MusicReply {
            waiting: opposite,
            ..music.clone()
        };
        let _ = advance(
            &mut other,
            &Input::Scene(Cut::Finished {
                music: changed,
                frames: *frames,
            }),
        );
        assert_eq!(
            stage(receiver),
            Some(after_reply(music.waiting)),
            "recorded music at {cut}"
        );
        assert_eq!(
            stage(&other),
            Some(after_reply(opposite)),
            "changed music at {cut}"
        );
    }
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
    match output.escape() {
        Some(Output::Blackout(report)) => &report.requests,
        _ => &[],
    }
}

fn completion_count(turns: &[&Bus]) -> usize {
    turns
        .iter()
        .flat_map(|turn| requests(turn))
        .filter(|request| matches!(request, Request::FinishSaveWrite))
        .count()
}

fn skip_completion(mut run: Production, input: &Input) -> Result<Bus, Outcome> {
    use game::production::blackout::{PassagePublication, Work};
    let Input::Shaft { work, station } = input else {
        return Err(crate::replay::data_failure(Some(13_313), "shaft input"));
    };
    assert_eq!(work.work, Work::SaveCompleted);
    let skipped = Input::Shaft {
        work: game::production::blackout::Cut {
            work: Work::Interrupted,
            publication: PassagePublication::Held,
            ..*work
        },
        station: station.clone(),
    };
    let output = advance(&mut run, &skipped);
    let _ = pending_write(storage(&run))?;
    Ok(output)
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

fn pending_write(files: &SaveFilesState) -> Result<types::file_select::Slot, Outcome> {
    let PendingAction::Write { slot, check } = files.pending else {
        return Err(crate::replay::data_failure(Some(13_312), "suspended save"));
    };
    assert_eq!(files.active, Some(slot), "13312 save slot");
    assert_eq!(
        files.cartridge.slots[slot].payload.check, check,
        "13312 payload check"
    );
    Ok(slot)
}

fn completed_storage(before: SaveFilesState, actual: &SaveFilesState) -> Result<(), Outcome> {
    let slot = pending_write(&before)?;
    let cartridge = before.cartridge;
    let slots = cartridge.slots.map(|key, record| {
        if key == slot {
            let complete = RetainedCheck::Complete(record.payload.check);
            save_files::SlotRecord {
                primary: complete,
                mirror: complete,
                ..record
            }
        } else {
            record
        }
    });
    let expected = SaveFilesState {
        cartridge: save_files::Cartridge { slots, ..cartridge },
        pending: PendingAction::Idle,
        ..before
    };
    assert!(
        actual.eq(&expected),
        "13313 pending write committed to both copies"
    );
    Ok(())
}
