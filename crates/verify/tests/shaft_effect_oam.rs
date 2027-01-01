#![cfg(test)]

use game::exact::sprites::requests::on_screen;
use game::production::played::shaft::burst_picture;
use game::state::video::NmiBatch;
use import::rom::Rom;
use std::path::PathBuf;
use types::Pair;
use verify::cache::Cache;
use verify::lock::{Frame, Lock, RowId};

fn word(wram: &[u8], offset: usize) -> Option<u16> {
    wram.get(offset..)
        .and_then(|tail| tail.first_chunk::<2>())
        .copied()
        .map(u16::from_le_bytes)
}

fn smoke_origin(wram: &[u8]) -> Option<Pair<i32>> {
    let first = (0_usize..36)
        .step_by(2)
        .find(|&slot| word(wram, slot.strict_add(0x1997)) == Some(0xe509))?;
    Some(Pair {
        x: on_screen(word(wram, first.strict_add(0x1a4b))?, word(wram, 0x0911)?).saturating_sub(1),
        y: on_screen(word(wram, first.strict_add(0x1a93))?, word(wram, 0x0915)?).saturating_sub(1),
    })
}

const fn first_settings(high: u8) -> u8 {
    high & 3
}

fn first_smoke(rom_path: &std::path::Path, origin: Pair<i32>) -> NmiBatch {
    let rom = Rom::new(std::fs::read(rom_path).unwrap()).unwrap();
    let content = import::content(&rom).unwrap().content;
    let art = content.ceres.shaft_burst;
    let mut batch = NmiBatch::default();
    let picture = burst_picture(&art.smoke.first().expect("a smoke picture").sprites, origin);
    batch
        .append_sprite_request(&data::assets::actors::BASE_COLOURS, &picture.unwrap())
        .unwrap();
    batch
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_smoke_picture_matches_the_prepared_and_published_oam_prefix() {
    let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
    let lock = Lock::parse(&std::fs::read_to_string(path("SM_LOCK")).unwrap()).unwrap();
    let row = lock.row(&RowId("chain-any-0010-DF8D".into())).unwrap();
    let mut cache = Cache::open(&path("SM_CACHE"), row).unwrap();
    let actor = cache.record(Frame(241)).unwrap();
    let published = cache.record(Frame(243)).unwrap();
    let origin = smoke_origin(&actor.wram).unwrap();

    let batch = first_smoke(&path("SM_ROM"), origin);
    let first_sprite = batch.oam.low[0];
    let prefix = [
        first_sprite.x,
        first_sprite.y,
        first_sprite.tile,
        first_sprite.attributes,
    ];
    assert_eq!(batch.sprites.used().count(), 1);
    assert_eq!(
        Some(prefix.as_slice()),
        actor.wram.get(0x0370..0x0374),
        "prepared OAM"
    );
    assert_ne!(
        actor.oam.first_chunk(),
        Some(&prefix),
        "publication is still waiting"
    );
    assert_eq!(Some(&prefix), published.oam.first_chunk(), "published OAM");
    let high = Some(first_settings(batch.oam.high[0]));
    let prepared = actor.wram.get(0x0570).copied();
    assert_eq!(high, prepared.map(first_settings), "prepared high OAM");
    let shown = published.oam.get(0x0200).copied();
    assert_eq!(high, shown.map(first_settings), "published high OAM");
}
