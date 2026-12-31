#![cfg(test)]

use crate::replay::played::Run;
use core::num::NonZeroU16;
use game::production::played::station::ActorFault;

impl Run<'_> {
    pub(super) fn with_restored_effects(&self, cut: u64) -> Self {
        let shaft = self
            .view()
            .unwrap()
            .state
            .station
            .escape_shaft
            .as_ref()
            .unwrap();
        let restore = PoolRestore {
            bytes: checkpoint_bytes(self, shaft, cut),
            shaft,
            art: self.played.content().shaft_burst_art.as_ref(),
            cut,
        };
        let mut continuation = self.restore_room(cut).unwrap();
        continuation.edit_room(|snapshot| restore_pool(snapshot, &restore));
        continuation
    }
}

fn reloaded_video(video: &game::state::video::Video, cut: u64) -> Box<game::state::video::Video> {
    let reloaded: Box<game::state::video::Video> =
        canonical::from_bytes(&canonical::try_to_bytes(video).unwrap()).unwrap();
    if cut == 241 {
        assert_ne!(
            reloaded.batch.sprites.used.count(),
            0,
            "effect picture still waiting for publication"
        );
    }
    reloaded
}

fn checkpoint_bytes(
    run: &Run,
    shaft: &game::production::played::shaft::EscapeShaft,
    cut: u64,
) -> canonical::CheckpointBytes {
    use game::production::played::Fault;

    assert_ne!(
        shaft
            .effects
            .slots()
            .places()
            .iter()
            .position(Option::is_some),
        None,
        "occupied checkpoint at {cut}"
    );
    let bytes = canonical::try_to_bytes(&shaft.effects).unwrap();
    let mut snapshot = game::production::RoomAdmission::into_room(run.production.clone()).unwrap();
    snapshot.room.station.actors.leave();
    assert_eq!(
        run.played.admit(snapshot).err(),
        Some(game::production::AdmissionFault::Played(Fault::Actor(
            ActorFault::STATION_STATE
        )))
    );
    bytes
}

fn check_rejected_restores(
    restored: &mut game::production::played::shaft::EscapeShaft,
    bytes: &canonical::CheckpointBytes,
) {
    use data::{
        assets::room_effects::{Picture, ShaftBurst},
        spritemap::Spritemap,
    };
    use game::production::played::{Fault, shaft::BurstArt};

    fn vacant_effect_slot(_: usize) -> Picture {
        Picture {
            hold: NonZeroU16::MIN,
            sprites: Spritemap::default(),
        }
    }
    restored.clear_effects();
    let foreign = BurstArt::new(ShaftBurst {
        smoke: core::array::from_fn(vacant_effect_slot),
        small_explosion: core::array::from_fn(vacant_effect_slot),
    })
    .unwrap();
    for rejected in [None, Some(&foreign)] {
        assert_eq!(
            restored.restore_effects(bytes, rejected),
            Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))
        );
        let slots = restored.effects.slots();
        assert_eq!(slots.places().iter().position(Option::is_some), None);
    }
}

struct PoolRestore<'shaft> {
    bytes: canonical::CheckpointBytes,
    shaft: &'shaft game::production::played::shaft::EscapeShaft,
    art: Option<&'shaft game::production::played::shaft::BurstArt>,
    cut: u64,
}

fn restore_pool(
    game::production::RoomSnapshot {
        room: state,
        video: room,
        ..
    }: &mut game::production::RoomSnapshot,
    PoolRestore {
        bytes,
        shaft,
        art,
        cut,
    }: &PoolRestore<'_>,
) {
    let restored = state.station.escape_shaft.as_mut().unwrap();
    check_rejected_restores(restored, bytes);
    restored.restore_effects(bytes, *art).unwrap();
    assert!(restored.effects == shaft.effects, "restored pool at {cut}");
    let reloaded = reloaded_video(&room.video, *cut);
    room.restore_video(reloaded);
}
