use super::carry;
use crate::replay::{blackout, compared, data_failure, explosion, result::Outcome};
use flow::modes::OpeningMusicState;
use game::exact::save_files::Format;
use game::production::SceneContent;
use game::production::played::landing_site;
use game::production::{
    self, Production,
    escape_departure::{Content, Shaft, State},
};

use game::state::video::Scroll;
use oracle_record::{Cut, FrameRecord, NmiKind};
use std::path::Path;

pub(crate) fn starts(record: &FrameRecord) -> Result<Option<blackout::Entry>, Outcome> {
    let flow = explosion::word(record, 0x998)?;
    if explosion::word(record, 0x93f)? & 0x8000 == 0 {
        Ok(None)
    } else {
        Ok(entry_at(flow, record.cut))
    }
}

fn entry_at(flow: u16, cut: Cut) -> Option<blackout::Entry> {
    match (flow, cut) {
        (32 | 33, Cut::NmiReturn(nmi)) if nmi.kind == NmiKind::Requested => {
            Some(blackout::Entry::Ordinary)
        }
        (33, Cut::NmiReturn(nmi))
            if nmi.kind == NmiKind::Overrun && nmi.interrupted_pc == 0x0080_82ce =>
        {
            Some(blackout::Entry::Suspended)
        }
        _ => None,
    }
}

pub(crate) struct ShaftSeed {
    pub(crate) world: game::State<OpeningMusicState>,
    pub(crate) content: Content,
}

pub(crate) fn seed(path: &Path, record: &FrameRecord) -> Result<ShaftSeed, Outcome> {
    let image = crate::replay::cartridge::open(path)?;
    let crate::replay::cartridge::ContentWithPlaces { assets, places } =
        crate::replay::cartridge::with_places(&image)?;
    let rom = image.lorom();
    let format = Format(assets.save.clone());
    let entry =
        entry_at(explosion::word(record, 0x998)?, record.cut).unwrap_or(blackout::Entry::Ordinary);
    let blackout::seed::StartOwners {
        state: started,
        mut video,
        cartridge,
        clock,
    } = blackout::seed::read(record, rom, &format, entry)?;
    let blackout::hud::AdmittedHud {
        state: blackout,
        content: hud,
    } = blackout::hud::admit(record, &assets.screens, started)?;
    let sources = &places.samus_standing_sources;
    if entry == blackout::Entry::Suspended {
        blackout::standing::prepare_suspended_art(record, &mut video, rom, sources)?;
    }
    record_batch(record, &mut video.batch)?;
    let shaft = seeded_shaft(blackout, record)?;
    let content = seed_content(&assets, record, hud, format)?;
    Ok(ShaftSeed {
        world: world(
            shaft,
            WorldOwners {
                video,
                cartridge,
                clock,
            },
            crate::replay::progress::decode(&record.wram)?,
        ),
        content,
    })
}

fn record_batch(
    record: &FrameRecord,
    batch: &mut game::state::video::NmiBatch,
) -> Result<(), Outcome> {
    batch.queue_fixed_colour(
        crate::replay::landing_site::queued_colour(record)?.map(game::state::video::ColourWrite),
    );
    batch.replace_registers(game::state::video::Registers {
        scroll: scroll_mirrors(record)?,
        ..batch.registers
    });
    Ok(())
}

fn seeded_shaft(
    blackout: game::production::blackout::State,
    record: &FrameRecord,
) -> Result<Shaft, Outcome> {
    let carry::RecordedRoom { placement, shadow } = carry::room(record)?;
    Ok(Shaft {
        blackout,
        room: placement.room,
        entry_door: placement.door,
        landing: landing_site::State::new(placement.area, placement.maps, shadow),
    })
}

fn seed_content(
    assets: &data::assets::Content,
    record: &FrameRecord,
    hud: production::blackout::HudContent,
    format: Format,
) -> Result<Content, Outcome> {
    Ok(Content {
        shaft: production::blackout::Content {
            figures: assets.looks.clock.clone(),
            format,
            standing: Some(assets.standing_samus.clone()),
            hud: Some(hud),
            ordinary: Some(blackout::seed::ordinary(record)?),
            scoped_supplies: None,
        },
        departure: game::production::played::departure::Content::from_cartridge(assets),
    })
}

struct WorldOwners {
    video: Box<game::state::video::Video>,
    cartridge: Box<game::production::played::front_end::Cartridge>,
    clock: game::production::played::frame::State,
}

fn world(
    shaft: Shaft,
    WorldOwners {
        video,
        cartridge,
        clock,
    }: WorldOwners,
    progress: session::progress::Progress,
) -> game::State<OpeningMusicState> {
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
    world: game::State<OpeningMusicState>,
    assets: Content,
    cut: u64,
) -> Result<Production, Outcome> {
    Production::admit_scene_state(
        world,
        SceneContent::Escape(Box::new(assets)),
        game::production::Rules::default(),
    )
    .map_err(|why| super::intake_failure("shaft", cut, &why))
}

fn scroll_mirrors(record: &FrameRecord) -> Result<[Scroll; 4], Outcome> {
    const MIRRORS: [[usize; 2]; 4] = [[0xb1, 0xb3], [0xb5, 0xb7], [0xb9, 0xbb], [0xbd, 0xbf]];
    fn read(record: &FrameRecord, [x, y]: [usize; 2]) -> Result<Scroll, Outcome> {
        Ok(Scroll {
            x: explosion::word(record, x)?,
            y: explosion::word(record, y)?,
        })
    }
    let [bg1, bg2, bg3, bg4] = MIRRORS;
    Ok([
        read(record, bg1)?,
        read(record, bg2)?,
        read(record, bg3)?,
        read(record, bg4)?,
    ])
}

pub(crate) fn check(
    production: &Production,
    output: &production::blackout::Output,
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
    if explosion::opening(current)? == explosion::Opening::Pending
        || explosion::opening(previous)? == explosion::Opening::Pending
    {
        super::super::room_video::compare_shaft_scroll(video, current, cut)?;
    }
    let expected =
        blackout::observe::expected(previous, current, blackout::Entry::Suspended)?.fields;
    let actual = blackout::actual(production, output, blackout::Entry::Suspended)?;
    compared(cut, &expected, &actual)?;
    compared(
        cut,
        &blackout::hud::expected(current)?,
        &blackout::hud::actual(production)?,
    )?;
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
    if matches!(state, State::Shaft(_) | State::Cinematics(_)) {
        let image = production
            .battery()
            .ok_or_else(|| data_failure(Some(cut), "departure cartridge"))?;
        if image.as_slice() == current.sram.as_slice() {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "departure.cartridge".into(),
            })
        }
    } else {
        Ok(())
    }
}
