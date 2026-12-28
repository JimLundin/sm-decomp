use super::super::index::Index;
use super::{
    AdmittedCase, CueId, Input, InputReader, Inputs, MovementInputs, OfferCurrent, OfferPermission,
    Outputs, Production, Sources, Sprite, admit, outputs,
};
use game::production::{
    ProductionFault, Unsupported, movement_touchdown::Publication, world::MovementWorld,
};
use player::appearance::TouchdownGraphics;

fn admitted_windows() -> [AdmittedCase; 2] {
    let cases = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let sources = Sources {
        cache: std::env::var_os("SM_CACHE").unwrap().into(),
        native: std::env::var_os("SM_AUDIO_NATIVE").unwrap().into(),
        rom: std::env::var_os("SM_ROM").unwrap().into(),
        lock: std::env::var_os("SM_LOCK").unwrap().into(),
        ..Sources::default()
    };

    [57, 124].map(|cut| {
        let id = format!("movement/soft-touchdown-{cut}");
        let case = cases
            .cases
            .iter()
            .find(|case| case.id.as_str() == id)
            .unwrap();
        admit(case, &sources).unwrap()
    })
}

fn opportunity<'a>(inputs: &'a Inputs, world: &'a MovementWorld) -> Input<'a> {
    Input {
        movement: inputs.movement,
        world,
        suppression: inputs.suppression,
        audio: crate::replay::sender_offer::offers_only(),
        graphics_area: inputs.air,
    }
}

#[test]
#[ignore = "pinned native Movement and Contact inputs"]
fn incoherent_figure_refuses_and_restored_owner_plays_on() {
    for mut admitted in admitted_windows() {
        let InputReader::MovementTouchdown(inputs) = admitted.inputs else {
            panic!("touchdown inputs");
        };
        let asking = &inputs.world;
        let before = admitted.production.save().unwrap();
        let movement = inputs.movement;
        let wrong_figure = Input {
            movement: MovementInputs {
                sprite_before_movement: Sprite::ScrewAttack,
                ..movement
            },
            ..opportunity(&inputs, asking)
        };
        assert_eq!(
            admitted.production.advance(wrong_figure.into()).err(),
            Some(ProductionFault::Unsupported(
                Unsupported::MovementTouchdownCurrent
            ))
        );
        assert_eq!(
            admitted.production.save().unwrap(),
            before,
            "incoherent figure rolled back"
        );
        let _ = inputs
            .advance(&mut admitted.production, inputs.cut)
            .unwrap();
        let saved = admitted.production.save().unwrap();
        let mut restored = admitted.production.restore_from(&saved).unwrap();
        assert_eq!(
            restored, admitted.production,
            "complete post-opportunity restore"
        );
        let direct = admitted
            .production
            .advance(opportunity(&inputs, asking).into());
        let resumed = restored.advance(opportunity(&inputs, asking).into());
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
        let InputReader::MovementTouchdown(inputs) = admitted.inputs else {
            panic!("touchdown inputs");
        };
        let accepted = opportunity(&inputs, &inputs.world);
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
        let InputReader::MovementTouchdown(inputs) = admitted.inputs else {
            panic!("touchdown inputs");
        };
        let asking = &inputs.world;
        let mut owner = admitted.production.clone();
        let no_floor = opportunity(&inputs, &open);
        let no_contact = advance_without_enqueue(&mut owner, no_floor);
        assert_eq!(no_contact.movement.floor_response, None);
        assert_eq!(
            no_contact.movement.touchdown_graphics,
            TouchdownGraphics::Held
        );
        assert_eq!(no_contact.publications.ordered.len(), 0);

        let mut production = admitted.production.clone();
        let movement = inputs.movement;
        let cinematic = Input {
            movement: MovementInputs {
                cinematic: player::movement::MovementCinematic::Active,
                ..movement
            },
            ..opportunity(&inputs, asking)
        };
        let silent = advance_without_enqueue(&mut production, cinematic);
        assert_ne!(
            silent.movement.floor_response, None,
            "silent.movement.floor_response must not be None"
        );
        assert_eq!(silent.movement.touchdown_requests.len(), 0);
        assert_eq!(
            silent.movement.touchdown_graphics,
            TouchdownGraphics::Published
        );
        assert!(matches!(
            silent.publications.ordered.as_slice(),
            [Publication::Graphics(
                player::appearance::LandingAtmosphereCleared(_)
            )]
        ));

        let mut restored = admitted.production;
        let suppression = inputs.suppression;
        let demo = Input {
            suppression: OfferCurrent {
                demo: sound::DemoPlayback::Active,
                ..suppression
            },
            ..opportunity(&inputs, asking)
        };
        let suppressed = advance_without_enqueue(&mut restored, demo);
        assert!(matches!(
            suppressed.publications.ordered.as_slice(),
            [
                Publication::Effect(sound::EffectOfferResult {
                    cue: CueId::Land,
                    allowance: sound::CueAllowance::Six,
                    queue: sound::SoundGroup::Contact,
                    permission: OfferPermission::Demo,
                    result: sound::EffectDisposition::Demo,
                    ..
                }),
                Publication::Graphics(player::appearance::LandingAtmosphereCleared(_)),
            ]
        ));
    }
}
