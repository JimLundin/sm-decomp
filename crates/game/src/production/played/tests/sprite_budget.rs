use super::{
    Fault, Frame, Progress, RoomVideo, Rules, content, falling, held_passage, hud_frame, inputs,
    passing, quiet_snapshot, rules,
};
use crate::production::{AdmissionFault, Production, RoomAdmission, RoomSnapshot, SceneFrame};
use render::budget::{self, Cursor, SlotsUsed, TableSize};

pub(in crate::production::played) fn admission(slots: u16) -> RoomAdmission {
    let selected = Rules {
        sprites: budget::Rules {
            slots: TableSize::new(slots).unwrap(),
        },
        ..rules()
    };
    RoomAdmission::new(content(), selected).unwrap()
}

fn snapshot(entry: &RoomAdmission) -> RoomSnapshot {
    room_snapshot(entry, &falling())
}

pub(in crate::production::played) fn room_snapshot(
    entry: &RoomAdmission,
    room: &super::State,
) -> RoomSnapshot {
    let mut video = RoomVideo::default();
    video.video.batch.begin_sprite_table(entry.rules().sprites);
    quiet_snapshot(room, &video, &Progress::default())
}

#[test]
fn sprite_budget_identity_and_saved_cursor_must_both_agree() {
    let small = admission(16);
    let ordinary = RoomAdmission::new(content(), rules()).unwrap();
    assert_eq!(ordinary.rules().sprites.slots.slots(), 128);
    let start = snapshot(&small);
    let saved = small.save(&start).unwrap();
    assert_eq!(small.restore(&saved).unwrap(), start);
    assert_eq!(ordinary.restore(&saved), Err(AdmissionFault::RulesChanged));
    let mismatched = ordinary.save(&start).unwrap();
    let invalid = || AdmissionFault::Played(Fault::VideoMemory);
    assert_eq!(ordinary.restore(&mismatched).err(), Some(invalid()));
    assert_eq!(ordinary.admit(start).err(), Some(invalid()));
    let mut pending = snapshot(&small);
    let before = pending.clone();
    let foreign = SlotsUsed::restore(render::budget::Rules::REFERENCE, 18).unwrap();
    assert_eq!(
        pending.video.video.batch.reserve_sprites(foreign),
        Err(crate::production::sprite_budget::Refusal::InvalidCursor)
    );
    assert_eq!(pending, before);
    assert_eq!(
        small.restore(&small.save(&pending).unwrap()).unwrap(),
        pending
    );
}

fn begin(entry: &RoomAdmission) -> Production {
    entry.admit(snapshot(entry)).unwrap()
}

pub(in crate::production::played) fn same_gameplay(normal: &Production, short: &Production) {
    assert_eq!(normal.played(), short.played());
    assert_eq!(normal.frame_clock(), short.frame_clock());
    assert_eq!(normal.progress(), short.progress());
}

#[test]
fn changing_only_the_sprite_budget_keeps_the_ordinary_turn_and_held_resume() {
    let ordinary = admission(128);
    let small = admission(16);
    let mut normal = begin(&ordinary);
    let mut short = begin(&small);
    let inputs = inputs(types::Buttons::default());
    let held = held_passage();
    let shown = passing();
    let before = short.video().unwrap().memory.oam;
    for turn in [&held, &shown, &shown] {
        let frame = Frame {
            inputs: &inputs,
            passing: turn,
            hud: hud_frame(),
        };
        let original = normal
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        let changed = short
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        assert_eq!(original, changed);
        same_gameplay(&normal, &short);
        assert_eq!(
            short.video().unwrap().batch.sprites.rules(),
            small.rules().sprites
        );
        if !turn.timing.is_publishing() {
            assert_eq!(short.video().unwrap().memory.oam, before);
            let saved = short.save().unwrap();
            let restored = short.restore_from(&saved).unwrap();
            assert_eq!(restored, short);
            short = restored;
        }
    }
    assert_eq!(
        short.video().unwrap().batch.sprites,
        Cursor::start(small.rules().sprites)
    );
}

pub(in crate::production::played) fn with_station_start() -> crate::production::played::Content {
    use crate::production::played;
    use rooms::loader::{NamedPlace, StartPlace, StartPlacePlan};
    use types::Pair;
    let content = super::supplementary_fixture(None).content;
    let mut plans = content.loader.into_plans();
    let room = data::assets::world::rooms::CERES_ELEVATOR_ROOM;
    let point = |Pair { x, y }| Pair {
        x: types::fixed(x, 0),
        y: types::fixed(y, 0),
    };
    plans
        .rooms
        .get_mut(&room)
        .unwrap()
        .start_places
        .push(StartPlacePlan {
            doorway: None,
            samus: point(content.start.place),
            view: ::camera::ViewPosition(point(content.start.view)),
        });
    let named_starts = enum_map::EnumMap::from_fn(|name| {
        if name == types::NamedStart::StationStart {
            Some(NamedPlace {
                room,
                place: StartPlace(0),
            })
        } else {
            None
        }
    });
    played::Content {
        loader: rooms::loader::LoaderPlans {
            named_starts,
            ..plans
        }
        .prepare(),
        ..content
    }
}

pub(in crate::production::played) fn publish_arrival(journey: &mut Production) {
    let frame = Frame {
        inputs: &inputs(types::Buttons::default()),
        passing: &passing(),
        hud: hud_frame(),
    };
    let _ = journey
        .advance(SceneFrame::Played(frame.into()).into())
        .unwrap();
}

#[derive(serde::Serialize)]
struct PriorCursor {
    rules: budget::Rules,
    used: u16,
}

#[test]
fn production_preserves_the_cursor_encoding_at_each_table_reach() {
    for (slots, used) in [(16, 17), (128, 136), (1024, 200), (1024, 1088)] {
        let entry = admission(slots);
        let mut world = snapshot(&entry);
        let rules = entry.rules().sprites;
        let count = SlotsUsed::restore(rules, used).unwrap();
        world.video.video.batch.reserve_sprites(count).unwrap();
        let cursor = world.video.video.batch.sprites;
        let prior = canonical::try_to_bytes(&PriorCursor { rules, used }).unwrap();
        assert_eq!(canonical::try_to_bytes(&cursor).unwrap(), prior);
        assert_eq!(canonical::from_bytes::<Cursor>(&prior).unwrap(), cursor);
        let saved = entry.save(&world).unwrap();
        assert_eq!(entry.restore(&saved).unwrap(), world);
        let production = entry.admit(world).unwrap();
        assert_eq!(
            production
                .restore_from(&production.save().unwrap())
                .unwrap(),
            production
        );
    }
}

#[test]
fn production_restore_refuses_a_count_beyond_the_selected_reach() {
    for slots in [16, 128, 1024] {
        let entry = admission(slots);
        let rules = entry.rules().sprites;
        let mut world = snapshot(&entry);
        let used = rules.slots.reach();
        let count = SlotsUsed::restore(rules, used).unwrap();
        let initial = entry.save(&world).unwrap();
        world.video.video.batch.reserve_sprites(count).unwrap();
        let saved = entry.save(&world).unwrap();
        let original = initial.state.as_slice();
        let mut bytes = saved.state.into_vec();
        assert_eq!(original.len(), bytes.len());
        let offset = bytes
            .iter()
            .enumerate()
            .find(|(index, byte)| original.get(*index) != Some(*byte))
            .map(|(index, _)| index)
            .unwrap();
        let next = used.strict_add(1);
        let encoded = bytes.get_mut(offset..offset.strict_add(2)).unwrap();
        assert_eq!(encoded, used.to_le_bytes());
        encoded.copy_from_slice(&next.to_le_bytes());
        let refused = crate::production::SavedProduction {
            state: canonical::CheckpointBytes::from_raw(bytes),
            ..saved
        };
        assert_eq!(entry.restore(&refused).ok(), None);
        assert_eq!(Cursor::restore(rules, next).unwrap_err().raw, next);
    }
}
