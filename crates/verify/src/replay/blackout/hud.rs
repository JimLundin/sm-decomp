use super::{Outcome, data_failure, word};
use crate::replay::{compare::Observation, hud};
use crate::source::{HUD_TILEMAP, VRAM_QUEUE_TAIL};
use ::hud::Countdown;
use game::production::Production;
use game::production::blackout::{HudContent, LockedHud, Owners, State};
use game::state::video::{VramStep, VramTransfer};
use oracle_record::FrameRecord;

pub(crate) struct AdmittedHud {
    pub(crate) state: State,
    pub(crate) content: HudContent,
}

pub(crate) fn admit(
    record: &FrameRecord,
    screens: &data::assets::Screens,
    state: State,
) -> Result<AdmittedHud, Outcome> {
    let ram = &record.wram;
    let map = hud::map(screens, ram)?;
    let model = hud::decode_state(ram)?;
    Ok(AdmittedHud {
        state: locked(state, LockedHud { model }),
        content: HudContent {
            rules: ::hud::Rules::reference(),
            pictures: game::content::hud_pictures(screens.hud),
            map,
            room: hud::room_from_words(
                [word(ram, 0x07a1)?, word(ram, 0x07a3)?],
                [word(ram, 0x07a5)?, word(ram, 0x07a7)?],
            ),
            map_collected: hud::map_collection(ram)?,
            stock: hud::stock_at_start(ram)?,
        },
    })
}

pub(crate) fn locked(state: State, hud: LockedHud) -> State {
    let State {
        owners:
            Owners {
                scene,
                run,
                live_map,
                location,
                health,
                ..
            },
        platform,
        colours,
        sprites,
        cursor,
        ..
    } = state;
    State {
        owners: Owners {
            scene,
            countdown: Countdown::Dormant,
            run,
            live_map,
            location,
            health,
        },
        platform,
        colours,
        sprites,
        cursor,
        hud: Some(hud),
    }
}

fn fields(
    mut observed: Vec<Observation>,
    count: ::hud::FrameCount,
    pending: Vec<u8>,
    vram: &[u16],
) -> Result<Vec<Observation>, Outcome> {
    let published = vram
        .get(0x5820..0x5880)
        .ok_or_else(|| data_failure(None, "published HUD grid"))?;
    observed.extend([
        Observation::quantity("hud.frame-count", i64::from(count.count())),
        Observation {
            field: "hud.pending-grid".into(),
            bytes: pending,
        },
        Observation {
            field: "hud.published-grid".into(),
            bytes: published
                .iter()
                .flat_map(|word| word.to_le_bytes())
                .collect(),
        },
    ]);
    Ok(observed)
}

fn pending_fault(record: &FrameRecord) -> Outcome {
    data_failure(Some(record.index), "pending shaft HUD")
}

pub(crate) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    let pending = match VRAM_QUEUE_TAIL
        .read(&record.wram)
        .map_err(|_| pending_fault(record))?
    {
        0 => Ok(Vec::new()),
        7 => Ok(HUD_TILEMAP
            .read(&record.wram)
            .map_err(|_| pending_fault(record))?
            .to_vec()),
        _ => Err(pending_fault(record)),
    }?;
    fields(
        hud::native_fields(&record.wram)?,
        hud::frame_count(&record.wram)?,
        pending,
        &record.vram,
    )
}

pub(crate) fn actual(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let bad = || data_failure(None, "production locked HUD");
    let state = production.blackout().ok_or_else(bad)?;
    let hud = state.hud.as_ref().ok_or_else(bad)?;
    let video = production.video().ok_or_else(bad)?;
    let clock = production.frame_clock().ok_or_else(bad)?;
    let pending = match video.batch.vram.as_slice() {
        [] => Ok(Vec::new()),
        [
            VramTransfer {
                to: game::state::video::VramWord(0x5820),
                step: VramStep::Row,
                words,
            },
        ] => Ok(words.iter().flat_map(|word| word.to_le_bytes()).collect()),
        _ => Err(bad()),
    }?;
    fields(
        hud::state_fields(&hud.model)?,
        clock.count,
        pending,
        video.memory.vram.as_slice(),
    )
}
