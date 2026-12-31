use super::index::{
    Borrowed, Case, ContentProvider, ExpectedProvider, InputProvider, Responsibility, Start,
};
use super::readers::{ActualReader, AdmittedCase, ExpectedReader, InputReader, record};
use super::result::Outcome;
use super::{Sources, audio, data_failure, movement};
use game::production::{AdmissionFault, Content, MovementContent, Production, System};

pub(crate) fn admit(
    case: &Case<Borrowed>,
    operations: &super::index::Operations,
    sources: &Sources,
) -> Result<AdmittedCase, Outcome> {
    match case.inputs {
        InputProvider::OrdinaryPowerLaunch => super::weapons::launch::admit(case, sources),
        InputProvider::Blackout => super::blackout::admit(case, operations, sources),
        InputProvider::ScopedIntroInputs => super::played::intro::indexed::admit(case, sources),
        InputProvider::IntroRoomJoin => super::intro_rooms::admit(case, sources),
        InputProvider::FlashbackSegments => super::flashback::admit(case, sources),
        InputProvider::IntroMissileInputs => super::intro_missiles::admit(case, sources),
        InputProvider::DiscoverySegments => super::discovery::admit(case, sources),
        InputProvider::LandingSiteTiming => super::landing_site::admit(case, sources),
        InputProvider::NativeTouchdownInputs => super::movement_touchdown::admit(case, sources),
        InputProvider::Unavailable => unavailable(case),
        InputProvider::PlayedCeresInputs
        | InputProvider::ScopedCeresFlyby
        | InputProvider::ScopedCeresWarning
        | InputProvider::PlayedShaftSound
        | InputProvider::PlayedRoomOutputs
        | InputProvider::PlayedShaftScroll
        | InputProvider::ScopedFightPicture
        | InputProvider::ShaftPictures
        | InputProvider::ScopedGetawayInputs
        | InputProvider::CinematicActorSegments
        | InputProvider::ScopedIntroDelivery
        | InputProvider::FlightFinishedFrames
        | InputProvider::StationFinishedFrames
        | InputProvider::DepartureCuts
        | InputProvider::NativeSearchInputs
        | InputProvider::PrecedingCutMovement
        | InputProvider::PrecedingCutCamera
        | InputProvider::PrecedingWeaponsContact
        | InputProvider::ScopedShotDrawing
        | InputProvider::PrecedingCutAppearance
        | InputProvider::ObservedProgressEvents
        | InputProvider::SenderOffers
        | InputProvider::NativeFrameInputs => by_responsibility(case, sources),
    }
}

fn unavailable(case: &Case<Borrowed>) -> Result<AdmittedCase, Outcome> {
    let dependency = match case.responsibilities.as_slice() {
        [Responsibility::Blocks] => {
            Ok("independent complete block seed and ordered reaction requests")
        }
        [Responsibility::AudioSender] => {
            Ok("independent CPU sender seed and ordered queue/service inputs")
        }
        [Responsibility::Appearance] => {
            Ok("actual palette opportunities past the admitted opening returns")
        }
        _ => Err(data_failure(None, "unavailable provider scope")),
    }?;
    Err(Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    })
}

fn by_responsibility(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    match case.responsibilities.as_slice() {
        [Responsibility::Audio] => audio(case, sources),
        [Responsibility::Playback] => super::playback::admit(case, sources),
        [Responsibility::AudioSender] => super::sender_offer::admit(case, sources),
        [Responsibility::Movement] => movement(case, sources),
        [
            Responsibility::Ceres
            | Responsibility::Camera
            | Responsibility::Hud
            | Responsibility::Appearance
            | Responsibility::Progress
            | Responsibility::ColourEffects
            | Responsibility::Explosion
            | Responsibility::Departure,
        ]
        | [Responsibility::Weapons, Responsibility::Contact]
        | [
            Responsibility::Movement,
            Responsibility::Appearance,
            Responsibility::Camera,
        ] => super::recorded::admit(case, sources),
        _ => Err(Outcome::Unsupported {
            cut: None,
            dependency: "complete integrated production dependency closure".to_owned(),
        }),
    }
}

fn audio(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    if case.inputs != InputProvider::NativeFrameInputs
        || case.expectations.provider != ExpectedProvider::NativeDecodedCuts
        || case.content != ContentProvider::OpeningCeresAudio
    {
        Err(data_failure(None, "audio provider contract"))
    } else {
        Ok(())
    }?;
    let Start::NativeSeed { path, sha256 } = &case.start else {
        return Err(data_failure(None, "audio start contract"));
    };
    let absolute = if path.is_absolute() {
        path.clone()
    } else {
        sources.native.join(path)
    };
    let contract = case.audio_declaration()?;
    let origin = audio::room_load::Origin::load(sources, &contract.packet, contract.arm, sha256)?;
    let audio::ReplayTapes {
        inputs: input_tape,
        expected: expected_tape,
    } = audio::load(&absolute, sha256, case.end.cut_inclusive, contract).map_err(audio_fault)?;
    let audio::room_load::Admitted {
        state: seed,
        content,
        aliases,
    } = audio::room_load::admit(sources, origin, &input_tape)?;
    let production =
        admit_audio(seed, content).map_err(|_| data_failure(None, "production audio admission"))?;
    let schedule = input_tape.frames.iter().map(|frame| frame.number).collect();
    Ok(AdmittedCase {
        production,
        actual: ActualReader::Audio(aliases),
        schedule,
        inputs: InputReader::Audio(Box::new(input_tape)),
        expected: ExpectedReader::Audio(Box::new(expected_tape)),
    })
}

fn audio_fault(fault: audio::ProviderFault) -> Outcome {
    match fault {
        audio::ProviderFault::Admission(source) => data_failure(None, &source.to_string()),
        audio::ProviderFault::Observation(observation) => observation,
        audio::ProviderFault::Pin => data_failure(None, "native fixture pin"),
        audio::ProviderFault::Missing => data_failure(None, "native fixture file"),
    }
}

pub(crate) fn admit_audio(
    state: sound::State,
    audio: game::production::audio::Content,
) -> Result<Production, AdmissionFault> {
    Production::admit_world(
        game::State {
            audio: Some(Box::new(state)),
            ..game::State::default()
        },
        types::set_of([System::Audio]),
        Content {
            audio: Some(Box::new(audio)),
            ..Content::default()
        },
        game::production::Rules::default(),
    )
}

pub(crate) fn admit_movement(
    state: player::movement::Samus,
    movement: MovementContent,
) -> Result<Production, AdmissionFault> {
    let content = Content {
        movement: Some(Box::new(movement)),
        ..Content::default()
    };
    let rules = game::production::Rules::default();
    Production::admit(
        Box::new(game::State {
            movement: Some(state),
            ..game::State::default()
        }),
        types::set_of([System::Movement]),
        content,
        rules,
    )
}

fn movement(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    if case.inputs == InputProvider::NativeSearchInputs {
        native_search_movement(case, sources)
    } else {
        recorded_movement(case, sources)
    }
}

fn native_search_movement(
    case: &Case<Borrowed>,
    sources: &Sources,
) -> Result<AdmittedCase, Outcome> {
    let super::native_search::Admission {
        input: inputs,
        expected,
    } = super::native_search::load(case, sources)?;
    let production = admit_movement(inputs.seed, inputs.content.movement.clone())
        .map_err(|_| data_failure(None, "native search production admission"))?;
    Ok(AdmittedCase {
        production,
        actual: ActualReader::NativeSearch(None),
        schedule: Vec::from([case.end.cut_inclusive]),
        inputs: InputReader::NativeSearch(Box::new(inputs)),
        expected: ExpectedReader::NativeSearch(expected),
    })
}

fn movement_contract(case: &Case<Borrowed>) -> Result<(), Outcome> {
    if case.content != ContentProvider::PlayerRomImport
        || case.inputs != InputProvider::PrecedingCutMovement
        || !matches!(
            case.expectations.provider,
            ExpectedProvider::PinnedRecordCache | ExpectedProvider::WitnessedRecordCache
        )
    {
        Err(data_failure(None, "movement provider contract"))
    } else {
        Ok(())
    }
}

fn recorded_movement(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    movement_contract(case)?;
    let Start::CacheCut { frame: start } = case.start else {
        return Err(data_failure(None, "movement start contract"));
    };
    let mut input_cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    let mut expected_cache = super::row_cache(sources, &case.row, case.end.cut_inclusive)?;
    if let Some(witness) = case.ordinary_witness() {
        witness.qualify_origin(&mut expected_cache)?;
    }
    let content = super::ordinary::Content::load(&sources.rom)?;
    let seed = movement::seed(&record(&mut input_cache, start)?.wram)?;
    let production = admit_movement(seed, content.movement.clone())
        .map_err(|_| data_failure(Some(start), "movement production admission"))?;
    Ok(AdmittedCase {
        production,
        actual: ActualReader::Movement,
        schedule: (start
            .checked_add(1)
            .ok_or_else(|| data_failure(Some(start), "movement start range"))?
            ..=case.end.cut_inclusive)
            .collect(),
        inputs: InputReader::Movement {
            cache: Box::new(input_cache),
            content: Box::new(content),
        },
        expected: ExpectedReader::Movement(Box::new(movement::Expected {
            cache: expected_cache,
            selection: case.expectations.clone(),
            witness: case.ordinary_witness().cloned(),
        })),
    })
}
