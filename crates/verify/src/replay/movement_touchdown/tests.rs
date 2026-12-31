use super::super::index::Index;
use super::{
    AdmittedCase, Input, InputReader, Inputs, MovementInputs, OfferCurrent, OfferPermission,
    Outputs, Production, Sources, Sprite, admit, outputs,
};
use game::production::{
    MovementFrame, ProductionFault, Unsupported, movement_touchdown::Publication,
    world::MovementWorld,
};
use player::appearance::TouchdownGraphics;
use sound::CueId;

fn admitted_windows() -> [AdmittedCase; 2] {
    let cases = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let sources = Sources {
        cache: std::env::var_os("SM_CACHE").unwrap().into(),
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        lock: std::env::var_os("SM_LOCK").unwrap().into(),
        ..Sources::default()
    };

    [57, 124].map(|cut| admitted_window(&cases, &sources, cut))
}

fn admitted_window(cases: &Index, sources: &Sources, cut: u32) -> AdmittedCase {
    let id = format!("movement/soft-touchdown-{cut}");
    let case = cases
        .cases
        .iter()
        .find(|case| case.id.as_str() == id)
        .unwrap();
    admit(case, sources).unwrap()
}

fn touchdown_inputs(reader: InputReader) -> Option<Box<Inputs>> {
    match reader {
        InputReader::MovementTouchdown(inputs) => Some(inputs),
        InputReader::Blackout(_)
        | InputReader::Intro(_)
        | InputReader::IntroRooms(_)
        | InputReader::Flashback(_)
        | InputReader::Playback(_)
        | InputReader::IntroMissiles(_)
        | InputReader::Power(_)
        | InputReader::Discovery(_)
        | InputReader::LandingSite(_)
        | InputReader::SenderOffer(_)
        | InputReader::NativeSearch(_)
        | InputReader::Recorded(_)
        | InputReader::Audio(_)
        | InputReader::Movement { .. } => None,
    }
}

fn opportunity(inputs: &Inputs) -> Input<'_> {
    Input {
        movement: MovementFrame {
            inputs: inputs.movement,
            world: &inputs.world,
        },
        suppression: inputs.suppression,
        audio: crate::replay::sender_offer::offers_only(),
        graphics_area: inputs.air,
    }
}

fn refuses_incoherent_figure(production: &mut Production, inputs: &Inputs) {
    let before = production.save().unwrap();
    let base = opportunity(inputs);
    let movement = base.movement;
    let movement_inputs = movement.inputs;
    let wrong_figure = Input {
        movement: MovementFrame {
            inputs: MovementInputs {
                sprite_before_movement: Sprite::ScrewAttack,
                ..movement_inputs
            },
            ..movement
        },
        ..base
    };
    assert_eq!(
        production.advance(wrong_figure.into()).err(),
        Some(ProductionFault::Unsupported(
            Unsupported::MovementTouchdownCurrent
        ))
    );
    assert_eq!(
        production.save().unwrap(),
        before,
        "incoherent figure rolled back"
    );
}

#[test]
#[ignore = "pinned native Movement and Contact inputs"]
fn incoherent_figure_refuses_and_restored_owner_plays_on() {
    for mut admitted in admitted_windows() {
        let inputs = touchdown_inputs(admitted.inputs).expect("touchdown inputs");
        refuses_incoherent_figure(&mut admitted.production, &inputs);
        let _ = inputs
            .advance(&mut admitted.production, inputs.cut)
            .unwrap();
        let saved = admitted.production.save().unwrap();
        let mut restored = admitted.production.restore_from(&saved).unwrap();
        assert_eq!(
            restored, admitted.production,
            "complete post-opportunity restore"
        );
        let direct = admitted.production.advance(opportunity(&inputs).into());
        let resumed = restored.advance(opportunity(&inputs).into());
        assert_eq!(direct, resumed, "restored and direct next frames agree");
        assert_eq!(
            restored, admitted.production,
            "restored and direct owners agree"
        );
    }
}

#[test]
#[ignore = "pinned native Movement and Contact inputs"]
fn graphics_refusal_rolls_back_the_contact_visit() {
    for admitted in admitted_windows() {
        let inputs = touchdown_inputs(admitted.inputs).expect("touchdown inputs");
        let accepted = opportunity(&inputs);
        let unsupported = Input {
            graphics_area: player::appearance::Air::Other,
            ..accepted
        };
        let mut candidate = admitted.production.clone();
        let before = candidate.save().unwrap();
        assert_eq!(
            candidate.advance(unsupported.into()).err(),
            Some(ProductionFault::Unsupported(
                Unsupported::MovementTouchdownAir
            ))
        );
        assert_eq!(candidate.save().unwrap(), before);

        let mut direct = admitted.production;
        let retried = candidate.advance(accepted.into()).unwrap();
        let expected = direct.advance(accepted.into()).unwrap();
        assert_eq!(retried, expected);
        assert_eq!(candidate.save().unwrap(), direct.save().unwrap());
    }
}

fn advance_without_enqueue(owner: &mut Production, input: Input<'_>) -> Outputs {
    let before = owner.transport().unwrap();
    let contact = &before.sender.senders[sound::SoundGroup::Contact];
    let queue = contact.queue.clone();
    let progress = contact.progress.clone();
    let bus = owner.advance(input.into()).unwrap();
    let state = owner.transport().unwrap();
    let contact_sender = &state.sender.senders[sound::SoundGroup::Contact];
    assert_eq!(contact_sender.queue, queue);
    assert_eq!(contact_sender.progress, progress);
    outputs(bus, 0).unwrap()
}

fn floorless_holds_graphics(mut owner: Production, inputs: &Inputs, open: &MovementWorld) {
    let base = opportunity(inputs);
    let movement = base.movement;
    let no_floor = Input {
        movement: MovementFrame {
            world: open,
            ..movement
        },
        ..base
    };
    let no_contact = advance_without_enqueue(&mut owner, no_floor);
    assert_eq!(no_contact.movement.floor_response, None);
    assert_eq!(
        no_contact.movement.touchdown_graphics,
        TouchdownGraphics::Held
    );
    assert_eq!(no_contact.publications.ordered.len(), 0);
}

fn cinematic_publishes_graphics(mut production: Production, inputs: &Inputs) -> Outputs {
    let base = opportunity(inputs);
    let movement = base.movement;
    let movement_inputs = movement.inputs;
    let cinematic = Input {
        movement: MovementFrame {
            inputs: MovementInputs {
                cinematic: player::movement::MovementCinematic::Active,
                ..movement_inputs
            },
            ..movement
        },
        ..base
    };
    advance_without_enqueue(&mut production, cinematic)
}

fn assert_silent(silent: &Outputs) {
    assert_ne!(
        silent.movement.floor_response, None,
        "silent.movement.floor_response must not be None"
    );
    assert_eq!(silent.movement.touchdown_requests.len(), 0);
    assert_eq!(
        silent.movement.touchdown_graphics,
        TouchdownGraphics::Published
    );
    assert_eq!(published(silent), [Published::Graphics]);
}

#[derive(Debug, PartialEq, Eq)]
struct Offered {
    cue: CueId,
    allowance: sound::CueAllowance,
    queue: sound::SoundGroup,
    permission: OfferPermission,
    result: sound::EffectDisposition,
}

#[derive(Debug, PartialEq, Eq)]
enum Published {
    Effect(Offered),
    Graphics,
}

fn published(outputs: &Outputs) -> Vec<Published> {
    Vec::from_iter(outputs.publications.ordered.iter().copied().map(shape))
}

const fn shape(publication: Publication) -> Published {
    match publication {
        Publication::Effect(offer) => Published::Effect(Offered {
            cue: offer.cue,
            allowance: offer.allowance,
            queue: offer.queue,
            permission: offer.permission,
            result: offer.result,
        }),
        Publication::Graphics(player::appearance::LandingAtmosphereCleared(_)) => {
            Published::Graphics
        }
    }
}

fn demo_offer(mut restored: Production, inputs: &Inputs) -> Outputs {
    let suppression = inputs.suppression;
    let demo = Input {
        suppression: OfferCurrent {
            demo: sound::DemoPlayback::Active,
            ..suppression
        },
        ..opportunity(inputs)
    };
    advance_without_enqueue(&mut restored, demo)
}

#[test]
#[ignore = "pinned native Movement and Contact inputs"]
fn graphics_and_contact_obey_separate_permissions() {
    let air = data::level::cell::room_cell(data::level::Block::default(), None).unwrap();
    let open = MovementWorld::new(
        tilemap::RoomCells::new(128, Vec::from_iter(std::iter::repeat_n(air, 12_800))).unwrap(),
        tilemap::RoomContent::default(),
        Vec::new(),
    )
    .unwrap();
    for admitted in admitted_windows() {
        let inputs = touchdown_inputs(admitted.inputs).expect("touchdown inputs");
        floorless_holds_graphics(admitted.production.clone(), &inputs, &open);
        let silent = cinematic_publishes_graphics(admitted.production.clone(), &inputs);
        assert_silent(&silent);
        let suppressed = demo_offer(admitted.production, &inputs);
        assert_eq!(
            published(&suppressed),
            [
                Published::Effect(Offered {
                    cue: CueId::Land,
                    allowance: sound::CueAllowance::Six,
                    queue: sound::SoundGroup::Contact,
                    permission: OfferPermission::Demo,
                    result: sound::EffectDisposition::Demo,
                }),
                Published::Graphics,
            ]
        );
    }
}
