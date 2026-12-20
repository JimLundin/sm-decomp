use super::{carry, departure_content};
use crate::replay::{blackout, compared, data_failure, explosion, result::Outcome};
use data::assets::countdown::IndirectHdmaStart;
use game::exact::save_files::Format;
use game::production::SceneContent;
use game::production::played::landing_site;
use game::production::{
    Production, blackout as owner,
    escape_departure::{Content, Shaft, State},
};

use game::state::video::{DMA_CHANNELS, DmaChannel, Scroll};
use import::rom::{Lorom, RomAddress};
use oracle_record::{Cut, FrameRecord, NmiKind};
use std::path::Path;

pub(crate) fn starts(record: &FrameRecord) -> Result<bool, Outcome> {
    let flow = explosion::word(record, 0x998)?;
    let locked = matches!(flow, 32 | 33)
        && matches!(record.cut, Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested);
    Ok(explosion::word(record, 0x93f)? & 0x8000 != 0 && (locked || interrupted(record)?))
}

pub(crate) fn interrupted(record: &FrameRecord) -> Result<bool, Outcome> {
    Ok(explosion::word(record, 0x998)? == 33
        && matches!(record.cut,
            Cut::NmiReturn(nmi) if nmi.kind == NmiKind::Overrun
                && nmi.interrupted_pc == 0x0080_82ce))
}

pub(crate) fn seed(path: &Path, record: &FrameRecord) -> Result<(game::State, Content), Outcome> {
    let image = crate::replay::cartridge::open(path)?;
    let (assets, places) = crate::replay::cartridge::with_places(&image)?;
    let rom = image.lorom();
    let format = Format(assets.save.clone());
    let figures = assets.looks.clock.clone();
    let entry = blackout::Entry::from(interrupted(record)?);
    let (mut blackout, mut video, cartridge, clock) =
        blackout::seed::read(record, rom, &format, entry)?;
    let hud = blackout::hud::admit(record, &assets.screens, &mut blackout)?;
    blackout::standing::prepare_art(
        record,
        &mut video,
        rom,
        entry,
        &places.samus_standing_sources,
    )?;
    let standing = game::content::StandingArt {
        art: assets.standing_samus.clone(),
        observed_source: places.samus_standing_sources,
    };
    video = Box::new(game::exact::encode::dma::with_snapshot(
        *video,
        record.ppu.dma.map(crate::replay::landing_site::channel),
    ));
    video.batch.fixed_colour =
        crate::replay::landing_site::queued_colour(record)?.map(game::state::video::ColourWrite);
    setup_scroll(&mut video.batch.registers.scroll, record)?;
    let raster_opening = raster_opening(record, video.dma(), rom)?;
    let (placement, entry_door, area, maps, shadow) = carry::room(record)?;
    let shaft = Shaft {
        blackout,
        room: placement,
        entry_door,
        landing: landing_site::State::new(area, maps, shadow),
    };
    let assets = Content {
        shaft: owner::Content {
            figures,
            format,
            graphics: data::dma::Graphics::default(),
            standing: Some(standing),
            hud: Some(hud),
            ordinary: Some(blackout::seed::ordinary(record)?),
            scoped_supplies: None,
        },
        raster_opening,
        departure: departure_content(&assets),
    };
    Ok((
        world(
            shaft,
            (video, cartridge, clock),
            crate::replay::progress::decode(&record.wram)?,
        ),
        assets,
    ))
}

pub(crate) fn world(
    shaft: Shaft,
    (video, cartridge, clock): (
        Box<game::state::video::Video>,
        Box<game::production::played::front_end::Cartridge>,
        game::production::played::frame::State,
    ),
    progress: session::progress::Progress,
) -> game::State {
    game::State {
        mode: Some(game::ModeState::Escape(Box::new(State::Shaft(Box::new(
            shaft,
        ))))),
        video: Some(video.into()),
        cartridge: Some(cartridge),
        progress: Some(progress),
        frame_clock: Some(clock),
        ..game::State::default()
    }
}

pub(crate) fn admit_owned(
    world: game::State,
    assets: Content,
    cut: u64,
) -> Result<Production, Outcome> {
    Production::admit_scene_state(
        world,
        SceneContent::Escape(Box::new(assets)),
        game::production::Rules::default(),
    )
    .map_err(|why| {
        data_failure(
            Some(cut),
            &format!("shaft intake {}", crate::replay::failure_text(&why)),
        )
    })
}

fn setup_scroll(scroll: &mut [Scroll; 4], record: &FrameRecord) -> Result<(), Outcome> {
    const MIRRORS: [[usize; 2]; 4] = [[0xb1, 0xb3], [0xb5, 0xb7], [0xb9, 0xbb], [0xbd, 0xbf]];
    for (layer, [x, y]) in scroll.iter_mut().zip(MIRRORS) {
        layer.x = explosion::word(record, x)?;
        layer.y = explosion::word(record, y)?;
    }
    Ok(())
}

fn raster_opening(
    record: &FrameRecord,
    dma: &[DmaChannel; DMA_CHANNELS],
    rom: Lorom<'_>,
) -> Result<[Option<IndirectHdmaStart>; DMA_CHANNELS], Outcome> {
    const HDMA_ENABLE_MIRROR: usize = 0x85;
    let mask = explosion::byte(record, HDMA_ENABLE_MIRROR)?;
    let mut opening = [None; DMA_CHANNELS];
    for (i, (slot, channel)) in opening.iter_mut().zip(dma).enumerate() {
        if mask & (1 << i) != 0 {
            let source = RomAddress::new(channel.source_bank, channel.source);
            *slot = Some(
                import::countdown::indirect_hdma_start(rom, source)
                    .map_err(|_| data_failure(Some(record.index), "shaft HDMA table"))?,
            );
        }
    }
    Ok(opening)
}

pub(crate) fn check(
    production: &Production,
    output: &owner::Output,
    observed: crate::replay::departure::ReceivingCut<'_>,
) -> Result<(), Outcome> {
    let crate::replay::departure::ReceivingCut {
        previous,
        current,
        cut,
    } = observed;
    let video = production
        .video()
        .ok_or_else(|| data_failure(Some(cut), "shaft publication"))?;
    if explosion::pending(current)? || explosion::pending(previous)? {
        super::super::room_video::compare_shaft_bg2_scroll(video, current, cut)?;
    }
    let disable_interrupts = output
        .requests
        .contains(&owner::Request::DisableShaftInterrupts);
    if disable_interrupts {
        let actual = video.memory.vram.as_slice();
        let native = current.vram.as_ref();
        let mut words = (0x6060..0x6080).chain(0x60e0..0x6100).chain(0x6140..0x6180);
        if let Some(word) = words.find(|&word| actual.get(word) != native.get(word)) {
            return Err(Outcome::Difference {
                cut,
                field: format!("room-video.samus-strips[{word:04x}]"),
            });
        }
    }
    let mut expected =
        blackout::observe::expected(previous, current, blackout::Entry::Suspended)?.fields;
    let mut actual = blackout::actual(production, output, blackout::Entry::Suspended)?;
    blackout::observe::sprite_firsts_unseen(&mut expected);
    blackout::observe::sprite_firsts_unseen(&mut actual);
    compared(cut, &expected, &actual)?;
    compared(
        cut,
        &blackout::hud::expected(previous, current)?,
        &blackout::hud::actual(production, &output.regular_publication)?,
    )?;
    if disable_interrupts
        && let Some(i) = video
            .dma()
            .iter()
            .zip(current.ppu.dma.map(crate::replay::landing_site::channel))
            .position(|(actual, expected)| *actual != expected)
    {
        return Err(Outcome::Difference {
            cut,
            field: format!("blackout.dma[{i}]"),
        });
    }
    Ok(())
}

pub(crate) fn check_cartridge(
    production: &Production,
    current: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let Some(state) = production.escape() else {
        return Ok(());
    };
    if !matches!(state, State::Shaft(_) | State::Cinematics(_)) {
        return Ok(());
    }
    let image = production
        .battery()
        .ok_or_else(|| data_failure(Some(cut), "departure cartridge"))?;
    if image.as_slice() != current.sram.as_ref() {
        return Err(Outcome::Difference {
            cut,
            field: "departure.cartridge".into(),
        });
    }
    Ok(())
}
