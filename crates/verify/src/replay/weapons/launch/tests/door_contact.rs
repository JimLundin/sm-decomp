use super::{
    Index, LAUNCH, ORIGIN, Observation, Outcome, Production, REPLAY_INDEX_TEXT, ShotCooldown,
    ShotCount, ShotSlot, admit, compared, recipe, record, shots, sources,
};
use crate::replay::played::tests::seed_world;
use crate::replay::{
    Sources, ceres,
    readers::{AdmittedCase, CutTape},
    row_cache, shot_drawing, weapons,
};
use crate::source;
use game::production::{
    Bus, ProjectileOutputs, Rules,
    weapons::{ActorOccurrence, ActorSlotIdentity, DoorOpportunity, DoorReceipt, Opportunity},
};

const BEFORE_HIT: u64 = 159;
const HIT: u64 = 160;
const REMOVED: u64 = 161;
const LAST: u64 = 166;

pub(crate) struct Watched {
    visits: CutTape<shot_drawing::InputCut>,
    expected: CutTape<shot_drawing::ExpectedCut>,
}

impl Watched {
    pub(crate) fn load(sources: &Sources) -> Self {
        let drawing = Index::parse(REPLAY_INDEX_TEXT)
            .unwrap()
            .cases
            .into_iter()
            .find(|case| case.id.as_str() == "weapons-contact/M0-power-shot-drawing")
            .unwrap();
        assert_eq!(drawing.row, recipe().row);
        let files = drawing.fixture_pair().unwrap();
        Self {
            visits: shot_drawing::InputCut::load(
                &drawing,
                &sources.native,
                &files.inputs,
                files.door_slots().unwrap(),
            )
            .unwrap(),
            expected: shot_drawing::ExpectedCut::load(&drawing, &sources.native, &files.expected)
                .unwrap(),
        }
    }

    pub(crate) fn check_room(
        &self,
        frame: &crate::replay::played::rows::Turn,
        content: &weapons::Content,
        receipts: &[DoorReceipt],
    ) {
        let turn = Turn::borrowed(frame.cut, &frame.previous.wram, content);
        let observed: Vec<_> = receipts.iter().map(|hit| hit.opportunity).collect();
        assert_eq!(observed, turn.input.opportunities);
        self.check(&turn, receipts);
    }
    fn check(&self, turn: &Turn, receipts: &[DoorReceipt]) {
        let observed = self
            .visits
            .at(turn.cut)
            .unwrap()
            .ordinary(turn.entering, turn.content)
            .unwrap();
        assert_eq!(observed.opportunities, turn.input.opportunities);
        let outputs = self
            .expected
            .at(turn.cut)
            .unwrap()
            .outputs(turn.content)
            .unwrap();
        let receivers = outputs
            .iter()
            .find(|field| field.field == "contact.receivers")
            .unwrap();
        let hits = receipts
            .iter()
            .filter_map(receiver)
            .flatten()
            .collect::<Vec<u8>>();
        assert_eq!(hits, receivers.bytes, "watched hit at {}", turn.cut);
    }
}

fn receiver(receipt: &DoorReceipt) -> Option<[u8; 2]> {
    let ActorSlotIdentity(actor) = receipt.opportunity.actor;
    let shot = receipt.consumed?;
    Some([
        actor,
        u8::try_from(enum_map::Enum::into_usize(shot)).unwrap(),
    ])
}

fn always_processed_door(entering: &[u8], slot: ceres::Slot) -> u8 {
    let flags = ceres::word(entering, slot, source::ENEMY_PROPERTIES).unwrap();
    assert_eq!(flags & 0x0A00, 0x0800, "process off screen, no deletion");
    u8::try_from(slot.index()).unwrap()
}

struct Turn<'a> {
    cut: u64,
    entering: &'a [u8],
    content: &'a weapons::Content,
    input: weapons::Input,
}

impl<'a> Turn<'a> {
    fn borrowed(cut: u64, entering: &'a [u8], content: &'a weapons::Content) -> Self {
        let slots = ceres::doors(entering)
            .unwrap()
            .into_iter()
            .map(|slot| always_processed_door(entering, slot))
            .collect::<Vec<u8>>();
        let input = weapons::ordinary_input(entering, content, &slots).unwrap();
        if cut > LAUNCH {
            assert_eq!(input.update.cannon.shoot, projectiles::ShootButton::Up);
            assert_eq!(input.update.cannon.new_press, projectiles::ShootPress::None);
        }
        if cut == LAUNCH + 1 {
            assert_eq!(
                input.update.cannon.previous_new_press,
                projectiles::ShootPress::New
            );
        }
        Self {
            cut,
            entering,
            content,
            input,
        }
    }

    fn advance(&self, game: &mut Production, contacts: &[DoorOpportunity]) -> Bus {
        game.advance(
            Opportunity {
                input: &self.input.update,
                world: &self.input.world,
                contacts,
            }
            .into(),
        )
        .unwrap()
    }

    fn separate_launch_visits(&self, visit: &mut AdmittedCase) -> Bus {
        let before = visit.production.save().unwrap();
        let mut separate = visit.production.restore_from(&before).unwrap();
        let launch = visit.inputs.advance(&mut visit.production, LAUNCH).unwrap();
        let actual = super::actual(&visit.production, &launch, LAUNCH).unwrap();
        let expected = super::comparator(&mut visit.expected)
            .unwrap()
            .read(LAUNCH)
            .unwrap();
        assert_eq!(compared(LAUNCH, &expected, &actual), Ok(()));
        let mut pool = shots(&visit.production).clone();
        for door in &self.input.opportunities {
            assert_eq!(pool.contact_door(door.conditions, door.door), None);
        }
        assert_eq!(&pool, shots(&visit.production));
        let bus = self.advance(&mut separate, &self.input.opportunities);
        assert_eq!(separate.save().unwrap(), visit.production.save().unwrap());
        bus
    }

    fn advance_with_restores(&self, game: &mut Production, restored: &mut [Production]) -> Bus {
        let contacts = &self.input.opportunities;
        let bus = self.advance(game, contacts);
        for copy in restored {
            assert_eq!(self.advance(copy, contacts), bus);
            assert_eq!(seed_world(copy), seed_world(game));
            assert_eq!(copy.save().unwrap(), game.save().unwrap());
        }
        bus
    }

    fn check_receipts(&self, bus: &Bus, watched: &Watched) {
        let contacts = match &bus.projectiles {
            Some(ProjectileOutputs::Contact(output)) => Some(&output.contacts),
            _ => None,
        }
        .expect("ordinary scoped door visits");
        let [first, second]: &[DoorReceipt; 2] = contacts.as_slice().try_into().unwrap();
        assert_eq!(
            [first.opportunity, second.opportunity],
            self.input.opportunities.as_slice()
        );
        assert_eq!(first.opportunity.occurrence, ActorOccurrence(0));
        assert_eq!(first.opportunity.actor, ActorSlotIdentity(0));
        assert_eq!(first.consumed, None);
        assert_eq!(second.opportunity.occurrence, ActorOccurrence(1));
        assert_eq!(second.opportunity.actor, ActorSlotIdentity(1));
        let expected = if self.cut == HIT {
            Some(ShotSlot::Slot0)
        } else {
            None
        };
        assert_eq!(second.consumed, expected, "second door at {}", self.cut);
        if self.cut <= REMOVED {
            watched.check(self, contacts);
        }
    }
}

fn check_protection(turn: &Turn, before: &Production, expected: &[Observation]) {
    let [first, second]: &[DoorOpportunity; 2] =
        turn.input.opportunities.as_slice().try_into().unwrap();
    assert_eq!(
        second.conditions.protection_remaining,
        collision::ProtectionFrames(0)
    );
    let protected = DoorOpportunity {
        conditions: collision::ContactConditions {
            protection_remaining: collision::ProtectionFrames(1),
            ..second.conditions
        },
        ..*second
    };
    let mut trial = before.restore_from(&before.save().unwrap()).unwrap();
    let _ = turn.advance(&mut trial, &[*first, protected]);
    check_unspent(&trial, expected, HIT);
}

fn resumed(game: &Production) -> [Production; 2] {
    let saved = game.save().unwrap();
    let same = game.restore_from(&saved).unwrap();
    let fresh = Production::restore(&saved, game.checkpoint_content(), Rules::default()).unwrap();
    assert_eq!(same.save().unwrap(), saved);
    assert_eq!(fresh.save().unwrap(), saved);
    [same, fresh]
}

fn check_unspent(game: &Production, expected: &[Observation], cut: u64) {
    let actual = weapons::initial(shots(game)).unwrap();
    let field = if cut == HIT {
        "contact.consumed-markers"
    } else {
        "weapons.state"
    };
    assert_eq!(
        compared(cut, expected, &actual),
        Err(Outcome::Difference {
            cut,
            field: field.to_owned()
        })
    );
}

#[derive(Default)]
struct Continuations {
    restored: Vec<Production>,
    omitted: Option<Production>,
}

impl Continuations {
    fn compare(&mut self, turn: &Turn, main: &Production, fields: &[Observation]) {
        if turn.cut == HIT {
            check_protection(turn, self.omitted.as_ref().unwrap(), fields);
        }
        if turn.cut >= HIT {
            let game = self.omitted.as_mut().unwrap();
            let _ = turn.advance(game, &[]);
            check_unspent(game, fields, turn.cut);
        }
        if turn.cut == BEFORE_HIT {
            self.omitted = Some(main.restore_from(&main.save().unwrap()).unwrap());
        }
        if matches!(turn.cut, BEFORE_HIT | HIT) {
            self.restored.extend(resumed(main));
        }
    }
}

#[test]
#[ignore = "recorded cannon and room inputs with separate launch-frame door visits"]
fn the_scoped_launch_carries_through_door_contact_and_removal() {
    let sources = sources();
    let case = recipe();
    let mut visit = admit(&case, &sources).unwrap();
    let mut entering = row_cache(&sources, &case.row, ORIGIN).unwrap();
    let mut expected = row_cache(&sources, &case.row, ORIGIN).unwrap();
    let content = weapons::Content::load(&sources.rom).unwrap();
    let watched = Watched::load(&sources);
    let mut continuations = Continuations::default();
    for cut in LAUNCH..=LAST {
        let prior = record(&mut entering, cut.checked_sub(1).unwrap()).unwrap();
        let turn = Turn::borrowed(cut, &prior.wram, &content);
        let bus = if cut == LAUNCH {
            turn.separate_launch_visits(&mut visit)
        } else {
            turn.advance_with_restores(&mut visit.production, &mut continuations.restored)
        };
        turn.check_receipts(&bus, &watched);
        let after = record(&mut expected, cut).unwrap();
        let fields = weapons::expected(&after.wram, &content).unwrap();
        let actual = weapons::initial(shots(&visit.production)).unwrap();
        assert_eq!(compared(cut, &fields, &actual), Ok(()));
        continuations.compare(&turn, &visit.production, &fields);
    }
    assert_eq!(continuations.restored.len(), 4);
    assert_eq!(shots(&visit.production).count, ShotCount(0));
    assert_eq!(shots(&visit.production).cooldown, ShotCooldown(6));
}
