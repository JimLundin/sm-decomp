use super::*;
use crate::replay::{appearance, camera, compared, played};
use game::production::blackout::StandingFrame;
use game::state::video::Mode7;
use types::Parts as _;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_locked_turn_reads_the_carried_look() -> Result<(), Outcome> {
    let sources = played::tests::sources();
    let mut cache = crate::replay::row_cache(&sources, "chain-any-0011-DF45", 165).unwrap();
    let prior = record(&mut cache, 164)?;
    let current = record(&mut cache, 165)?;
    let image = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let rom = image.lorom();
    let samus = played::samus::seed(&prior.wram, &appearance::Content::load(&sources.rom)?)?;
    let (state, content) = first_owners(&prior, &image, samus.movement.position)?;
    let mut production = Production::admit_scene_state(
        state,
        game::production::SceneContent::Blackout(Box::new(content)),
        game::production::Rules::default(),
    )
    .unwrap();
    let camera = camera::seed(&prior.wram, &camera::Content)?;
    let view = Mode7 {
        centre: [
            word(&prior.wram, 0x80)?.cast_signed(),
            word(&prior.wram, 0x82)?.cast_signed(),
        ],
        matrix: [
            word(&prior.wram, 0x78)?.cast_signed(),
            word(&prior.wram, 0x7a)?.cast_signed(),
            0,
            0,
        ],
        ..Mode7::default()
    };
    let standing = StandingFrame::from_locked(&samus, camera.position(), view);
    let (_, places) = crate::replay::cartridge::with_places(&image)?;
    assert_eq!(
        standing,
        standing::LockedLook::read(&prior, &places.samus_clips)?.drawing(&prior)?
    );
    let cut = blackout::Cut {
        standing: Some(standing),
        ..work(&prior, &current, super::Elevator::Continuing)?
    };
    let output = production
        .advance(game::production::SceneFrame::Blackout(cut).into())
        .map_err(|fault| crate::replay::production_failure(165, fault))?;
    let Some(game::production::SceneOutputs::Blackout(output)) = output.scene else {
        return Err(data_failure(Some(165), "locked body output"));
    };
    compared(
        165,
        &standing::expected(&current, rom)?.fields,
        &standing::actual(&production, &output, &places.samus_standing_sources)?,
    )?;
    compared(
        165,
        &hud::expected(&prior, &current)?,
        &hud::actual(&production, &output.regular_publication)?,
    )
}

fn first_owners(
    prior: &oracle_record::FrameRecord,
    image: &Rom,
    position: types::Position,
) -> Result<(game::State, blackout::Content), Outcome> {
    let (assets, places) = crate::replay::cartridge::with_places(image)?;
    let format = game::exact::save_files::Format(assets.save.clone());
    let rom = image.lorom();
    let (mut state, video, cartridge, clock) =
        seed::read(prior, rom, &format, super::Entry::Ordinary)?;
    let hud = carried_hud(prior, &assets.screens, &mut state)?;
    let standing = game::content::StandingArt {
        art: assets.standing_samus.clone(),
        observed_source: places.samus_standing_sources,
    };
    Ok((
        game::State {
            mode: Some(game::ModeState::Blackout(Box::new(state))),
            video: Some(video.into()),
            cartridge: Some(cartridge),
            frame_clock: Some(clock),
            ..game::State::default()
        },
        blackout::Content {
            figures: assets.looks.clock.clone(),
            graphics: data::dma::Graphics::default(),
            format,
            standing: Some(standing),
            hud: Some(hud),
            ordinary: Some(scenes::blackout::OrdinaryHudInputs {
                position: types::Pair {
                    x: position.x.pixel(),
                    y: position.y.pixel(),
                },
                ..seed::ordinary(prior)?
            }),
            scoped_supplies: Some(seed::supplies(prior)?),
        },
    ))
}

fn carried_hud(
    prior: &oracle_record::FrameRecord,
    screens: &data::assets::Screens,
    state: &mut blackout::State,
) -> Result<blackout::HudContent, Outcome> {
    let wram = &prior.wram;
    let assets = crate::replay::hud::Content::from_screens(screens)?;
    let map = assets.map(wram)?.clone();
    let map_room = crate::replay::hud::room_from_words(
        [word(wram, 0x07a1)?, word(wram, 0x07a3)?],
        [word(wram, 0x07a5)?, word(wram, 0x07a7)?],
    );
    let ordinary = played::hud::frame(
        &played::hud::held(wram)?,
        played::platform::Controller::seeded(wram)?,
    );
    let (model, assets) = blackout::LockedHud::from_ordinary(
        &crate::replay::hud::decode_state(wram)?,
        (assets.pictures, map, map_room),
        ::hud::Rules::reference(),
        &ordinary,
    );
    state.hud = Some(model);
    state.owners.countdown = ::hud::Countdown::Dormant;
    Ok(assets)
}
