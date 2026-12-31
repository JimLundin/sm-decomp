#![cfg(test)]
use flow::modes::OpeningMusicState;

use super::{
    Outcome, Production, Rom, blackout, data_failure, hud, record, seed, standing, word, work,
};
use crate::replay::{appearance, camera, compared, played};
use core::num::Wrapping;
use game::production::blackout::StandingFrame;
use types::Parts;
use types::ceres_shaft::ShaftView;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_locked_turn_reads_the_carried_look() -> Result<(), Outcome> {
    let sources = played::tests::sources();
    let mut cache = crate::replay::row_cache(&sources, "chain-any-0011-DF45", 165).unwrap();
    let prior = record(&mut cache, 164)?;
    let current = record(&mut cache, 165)?;
    let image = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let samus = played::samus::seed(&prior.wram, &appearance::Content::load(&sources.rom)?)?;
    let StandingOwners { state, content } = first_owners(&prior, &image, samus.movement.position)?;
    let mut production = Production::admit_scene_state(
        state,
        game::production::SceneContent::Blackout(Box::new(content)),
        game::production::Rules::default(),
    )
    .unwrap();
    let camera = camera::seed(&prior.wram)?;
    let view = locked_view(&prior.wram)?;
    let standing = StandingFrame::from_locked(&samus, camera.position(), view);
    let places = crate::replay::cartridge::with_places(&image)?.places;
    assert!(
        standing == standing::LockedLook::read(&prior, &places.samus_clips)?.drawing(&prior)?,
        "the locked look draws the carried body"
    );
    let continuing = work(&prior, &current, super::Elevator::Continuing)?;
    let cut = blackout::Cut {
        standing: Some(standing),
        ..continuing
    };
    let output = production
        .advance(game::production::SceneFrame::Blackout(cut).into())
        .map_err(|fault| crate::replay::production_failure(165, fault))?;
    let Some(game::production::SceneOutputs::Blackout(blackout)) = output.scene else {
        return Err(data_failure(Some(165), "locked body output"));
    };
    compared(
        165,
        &standing::expected(&current, image.lorom())?.fields,
        &standing::actual(&production, &blackout)?,
    )?;
    compared(165, &hud::expected(&current)?, &hud::actual(&production)?)
}

fn locked_view(wram: &[u8]) -> Result<ShaftView, Outcome> {
    Ok(ShaftView {
        pivot: types::Pair {
            x: Wrapping(word(wram, 0x80)?),
            y: Wrapping(word(wram, 0x82)?),
        },
        matrix: [
            word(wram, 0x78)?.cast_signed(),
            word(wram, 0x7a)?.cast_signed(),
            0,
            0,
        ],
    })
}

fn toggled_vram(
    record: &oracle_record::FrameRecord,
    at: usize,
    mask: u16,
) -> oracle_record::FrameRecord {
    oracle_record::FrameRecord {
        vram: record
            .vram
            .iter()
            .enumerate()
            .map(|(index, &cell)| if index == at { cell ^ mask } else { cell })
            .collect(),
        ..record.clone()
    }
}

struct StandingOwners {
    state: game::State<OpeningMusicState>,
    content: blackout::Content,
}

fn first_owners(
    prior: &oracle_record::FrameRecord,
    image: &Rom,
    position: types::Position,
) -> Result<StandingOwners, Outcome> {
    let assets = crate::replay::cartridge::from_rom(image)?;
    let format = game::exact::save_files::Format(assets.save.clone());
    let seed::StartOwners {
        state: started,
        video,
        cartridge,
        clock,
    } = seed::read(prior, image.lorom(), &format, super::Entry::Ordinary)?;
    let CarriedHud { state, assets: hud } = carried_hud(prior, &assets.screens, started)?;
    let standing = assets.standing_samus.clone();
    let ordinary = seed::ordinary(prior)?;
    Ok(StandingOwners {
        state: game::State {
            mode: Some(game::ModeState::Blackout(Box::new(state))),
            video: Some(video.into()),
            cartridge: Some(cartridge),
            frame_clock: Some(clock),
            ..game::State::default()
        },
        content: blackout::Content {
            figures: assets.looks.clock,
            format,
            standing: Some(standing),
            hud: Some(hud),
            ordinary: Some(scenes::blackout::OrdinaryHudInputs {
                position: types::Pair {
                    x: position.x.pixel(),
                    y: position.y.pixel(),
                },
                ..ordinary
            }),
            scoped_supplies: Some(seed::supplies(prior)?),
        },
    })
}

struct CarriedHud {
    state: blackout::State,
    assets: blackout::HudContent,
}

fn carried_hud(
    prior: &oracle_record::FrameRecord,
    screens: &data::assets::Screens,
    state: blackout::State,
) -> Result<CarriedHud, Outcome> {
    let wram = &prior.wram;
    let map = crate::replay::hud::map(screens, wram)?;
    let map_room = crate::replay::hud::room_from_words(
        [word(wram, 0x07a1)?, word(wram, 0x07a3)?],
        [word(wram, 0x07a5)?, word(wram, 0x07a7)?],
    );
    let model = blackout::LockedHud {
        model: crate::replay::hud::decode_state(wram)?,
    };
    let stock = crate::replay::hud::stock_at_start(wram)?;
    let assets = blackout::HudContent {
        rules: ::hud::Rules::reference(),
        pictures: game::content::hud_pictures(screens.hud),
        map,
        room: map_room,
        map_collected: crate::replay::hud::map_collection(wram)?,
        stock,
    };
    Ok(CarriedHud {
        state: super::hud::locked(state, model),
        assets,
    })
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn suspended_body_ignores_strip_tails_and_keeps_visible_art() -> Result<(), Outcome> {
    let sources = played::tests::sources();
    let mut cache = crate::replay::row_cache(&sources, "chain-any-0011-DF45", 241)?;
    let published = record(&mut cache, 241)?;
    let image = crate::replay::cartridge::open(&sources.rom)?;
    let rom = image.lorom();
    let before = standing::expected(&published, rom)?.fields;

    let harmless = toggled_vram(&published, 0x607f, 0x0100);
    compared(241, &before, &standing::expected(&harmless, rom)?.fields)?;

    let changed = toggled_vram(&published, 0x6000, 0x0080);
    assert_eq!(
        compared(241, &before, &standing::expected(&changed, rom)?.fields),
        Err(Outcome::Difference {
            cut: 241,
            field: "standing-body.upper-first".into(),
        })
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn standing_lower_second_fault_changes_a_sampled_pixel() -> Result<(), Outcome> {
    let sources = played::tests::sources();
    let mut cache = crate::replay::row_cache(&sources, "chain-any-0011-DF45", 241)?;
    let seed = record(&mut cache, 164)?;
    let image = crate::replay::cartridge::open(&sources.rom)?;
    let rom = image.lorom();
    let lower_second = 0x6180..0x6200;
    let current = record(&mut cache, 165)?;
    let before = standing::expected(&current, rom)?.fields;
    let mut held = current;
    held.vram
        .get_mut(lower_second.clone())
        .expect("the lower strip is in VRAM")
        .copy_from_slice(seed.vram.get(lower_second).expect("the seeded lower strip"));
    assert_eq!(
        compared(165, &before, &standing::expected(&held, rom)?.fields),
        Err(Outcome::Difference {
            cut: 165,
            field: "standing-body.lower-second".into(),
        })
    );
    Ok(())
}
