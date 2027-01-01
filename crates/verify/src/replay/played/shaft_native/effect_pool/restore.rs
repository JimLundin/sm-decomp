#![cfg(test)]

use crate::replay::played::Run;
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
            reloaded.batch.sprites.used().count(),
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
    check_foreign_art(run, &snapshot);
    snapshot.room.station.actors.leave();
    assert_eq!(
        run.played.admit(snapshot).err(),
        Some(game::production::AdmissionFault::Played(Fault::Actor(
            ActorFault::STATION_STATE
        )))
    );
    bytes
}

fn check_foreign_art(run: &Run, snapshot: &game::production::RoomSnapshot) {
    use data::assets::room_effects::{Picture, ShaftBurst};
    use game::production::{AdmissionFault, RoomAdmission, played::shaft::BurstArt};

    fn blank(_: usize) -> Picture {
        Picture {
            hold: core::num::NonZeroU16::MIN,
            sprites: data::spritemap::Spritemap::default(),
        }
    }
    let content = game::production::played::Content {
        shaft_burst_art: Some(
            BurstArt::new(ShaftBurst {
                smoke: core::array::from_fn(blank),
                small_explosion: core::array::from_fn(blank),
            })
            .unwrap(),
        ),
        ..run.played.content().clone()
    };
    let foreign = RoomAdmission::new(content, run.played.rules().clone()).unwrap();
    let saved = run.played.save(snapshot).unwrap();
    assert_eq!(
        foreign.restore(&saved).err(),
        Some(AdmissionFault::ContentChanged)
    );
}

fn check_missing_art(
    restored: &mut game::production::played::shaft::EscapeShaft,
    bytes: &canonical::CheckpointBytes,
) {
    use game::production::played::Fault;

    restored.clear_effects();
    assert_eq!(
        restored.restore_effects(bytes, None),
        Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))
    );
    let slots = restored.effects.slots();
    assert_eq!(slots.places().iter().position(Option::is_some), None);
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
    check_missing_art(restored, bytes);
    restored.restore_effects(bytes, *art).unwrap();
    assert!(restored.effects == shaft.effects, "restored pool at {cut}");
    let reloaded = reloaded_video(&room.video, *cut);
    room.restore_video(reloaded);
}
