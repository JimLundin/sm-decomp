use super::index::{Borrowed, Case, FixtureFile, InputProvider};
use super::readers::CutTape;
use super::{compare::Observation, data_failure, result::Outcome, weapons};
use collision::{
    ActorUpdates, ContactConditions, ContactTime, DoorContact, Interactions, ProtectionFrames,
};
use game::{
    production::{
        ProjectileFrame,
        weapons::{
            ActorSlotIdentity, DoorOpportunity, DoorReceipt, FlyingDraw, Opportunity,
            ShotDrawingOutputs,
        },
    },
    state::video::NmiBatch,
};

use serde::{Deserialize, Serialize};
use std::num::Wrapping;
use std::ops::RangeInclusive;
use std::path::Path;

fn is_covered(
    inputs: InputProvider,
    cuts: &RangeInclusive<u64>,
    tape: RangeInclusive<u64>,
) -> bool {
    inputs == InputProvider::PrecedingWeaponsContact
        && tape.start() <= cuts.start()
        && tape.end() >= cuts.end()
        || inputs != InputProvider::PrecedingWeaponsContact && cuts == &tape
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Capture<T> {
    row: String,
    admission_cut: u64,
    cut: Vec<T>,
}

fn load<T: serde::de::DeserializeOwned>(
    case: &Case<Borrowed>,
    root: &Path,
    file: &FixtureFile,
    number: impl Fn(&T) -> u64,
) -> Result<CutTape<T>, Outcome> {
    let window = case.cache_window()?;
    let tape: Capture<T> = file.read(root)?;
    let first = tape
        .admission_cut
        .checked_add(1)
        .ok_or_else(|| data_failure(None, "scoped shot origin"))?;
    let end = tape
        .cut
        .last()
        .map(&number)
        .ok_or_else(|| data_failure(None, "empty scoped shot fixture"))?;
    if !is_covered(case.inputs, &window.cuts, first..=end)
        || tape.row != window.row
        || !tape.cut.iter().map(number).eq(first..=end)
    {
        Err(data_failure(None, "scoped shot fixture"))
    } else {
        Ok(CutTape::new(first, tape.cut))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InputCut {
    cut: u64,
    shoot: projectiles::ShootButton,
    new_press: projectiles::ShootPress,
    previous_new_press: projectiles::ShootPress,
    draw_camera: [u16; 2],
    draw_phase: projectiles::FlickerPhase,
    insertion_cursor_bytes: u16,
    actor: Vec<DoorActor>,
}

#[derive(Clone, Copy, Deserialize)]
enum BoxKind {
    Other,
    Normal,
}

#[derive(Clone, Copy, Deserialize)]
enum BoxState {
    Inactive,
    Live,
}

#[derive(Clone, Copy, Deserialize)]
enum Tangibility {
    Passable,
    Solid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorActor {
    kind: String,
    slot: u8,
    centre: [u16; 2],
    radius: [u16; 2],
    box_kind: BoxKind,
    box_state: BoxState,
    tangibility: Tangibility,
    protection_remaining: u16,
    actor_updates: ActorUpdates,
    interactions: Interactions,
    samus_time: ContactTime,
    enemies_time: ContactTime,
}

impl DoorActor {
    const fn door(&self) -> DoorContact {
        let [x, y] = self.centre;
        let [rx, ry] = self.radius;
        match (self.tangibility, self.box_state) {
            (Tangibility::Passable, _) => DoorContact::Passable,
            (Tangibility::Solid, BoxState::Inactive) => DoorContact::WithoutFigure,
            (Tangibility::Solid, BoxState::Live) => DoorContact::Box(types::Hitbox {
                centre: types::Pair {
                    x: Wrapping(x),
                    y: Wrapping(y),
                },
                radius: types::Pair {
                    x: Wrapping(rx),
                    y: Wrapping(ry),
                },
            }),
        }
    }

    fn is_expected_contact(&self, actual: &game::production::weapons::DoorOpportunity) -> bool {
        let door = self.door();
        self.kind == "CeresDoor"
            && matches!(self.box_kind, BoxKind::Normal)
            && actual.actor == ActorSlotIdentity(self.slot)
            && actual.door == door
            && actual.conditions
                == ContactConditions {
                    actor_updates: self.actor_updates,
                    interactions: self.interactions,
                    samus_time: self.samus_time,
                    enemies_time: self.enemies_time,
                    processing_membership: collision::ProcessingMembership::Present,
                    protection_remaining: ProtectionFrames(self.protection_remaining),
                }
    }
}

pub(crate) fn has_valid_slots(slots: &[u8]) -> bool {
    matches!(slots.last(), Some(&slot) if slot < 32) && slots.iter().is_sorted_by(PartialOrd::lt)
}

impl InputCut {
    pub(crate) fn load(
        case: &Case<Borrowed>,
        root: &Path,
        file: &FixtureFile,
        slots: &[u8],
    ) -> Result<CutTape<Self>, Outcome> {
        let tape = load::<Self>(case, root, file, |input| input.cut)?;
        for cut in case.cache_window()?.cuts {
            tape.at(cut)?.require_slots(slots)?;
        }
        Ok(tape)
    }

    fn require_slots(&self, slots: &[u8]) -> Result<(), Outcome> {
        if self
            .actor
            .iter()
            .map(|actor| actor.slot)
            .eq(slots.iter().copied())
        {
            Ok(())
        } else {
            Err(data_failure(
                Some(self.cut),
                "incomplete watched door roster",
            ))
        }
    }

    pub(crate) fn ordinary(
        &self,
        wram: &[u8],
        content: &weapons::Content,
    ) -> Result<weapons::Input, Outcome> {
        let input = weapons::ordinary_input(
            wram,
            content,
            &self
                .actor
                .iter()
                .map(|actor| actor.slot)
                .collect::<Vec<u8>>(),
        )?;
        if input.update.cannon.shoot != self.shoot
            || input.update.cannon.new_press != self.new_press
            || input.update.cannon.previous_new_press != self.previous_new_press
            || !input
                .opportunities
                .iter()
                .zip(&self.actor)
                .all(|(actual, seen)| seen.is_expected_contact(actual))
        {
            Err(data_failure(Some(self.cut), "scoped shot input alignment"))
        } else {
            Ok(input)
        }
    }

    pub(crate) fn advance(
        &self,
        wram: &[u8],
        content: &weapons::Content,
        production: &mut game::production::Production,
    ) -> Result<game::production::Bus, Outcome> {
        let input = self.ordinary(wram, content)?;
        let cut = self.cut;
        let [x, y] = self.draw_camera;
        let batch = NmiBatch {
            sprites: insertion_cursor(cut, self.insertion_cursor_bytes)?,
            ..NmiBatch::default()
        };
        production
            .advance(
                ProjectileFrame::Ordinary {
                    shot: Opportunity {
                        input: &input.update,
                        world: &input.world,
                        contacts: &input.opportunities,
                    },
                    drawing: Some(FlyingDraw {
                        phase: self.draw_phase,
                        view: &projectiles::DrawView::Normal(projectiles::ScreenOrigin(
                            types::Pair { x, y },
                        )),
                        batch: &batch,
                    }),
                }
                .into(),
            )
            .map_err(|fault| super::production_failure(cut, fault))
    }
}

fn insertion_cursor(cut: u64, bytes: u16) -> Result<render::budget::Cursor, Outcome> {
    let refused = data_failure(Some(cut), "scoped shot insertion cursor");
    if !bytes.is_multiple_of(4) {
        return Err(refused);
    }
    render::budget::Cursor::restore(render::budget::Rules::REFERENCE, bytes / 4)
        .map_err(|_| refused)
}

#[test]
fn shot_insertion_requires_alignment_and_a_reachable_slot() {
    let end = render::budget::Rules::REFERENCE.slots.reach();
    let bytes = end.strict_mul(4);
    let cursor = insertion_cursor(1, bytes).unwrap();
    assert_eq!(cursor.used().count(), end);
    for invalid in [bytes.strict_sub(1), bytes.strict_add(4)] {
        assert_eq!(
            insertion_cursor(1, invalid),
            Err(data_failure(Some(1), "scoped shot insertion cursor"))
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExpectedCut {
    pub(crate) number: u64,
    events: Vec<Event>,
    actor_shot_hits: Vec<[u8; 2]>,
    sprite: Option<Sprite>,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Event {
    PowerBeamSpawn,
    Trail,
    Consume,
    Remove,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sprite {
    shot_slot: u8,
    picture: u16,
    screen_centre: [u16; 2],
    oam_index: u16,
    low: [u8; 4],
    high_pair: u8,
}

#[derive(Serialize)]
enum Update {
    FireSound,
    Trail,
    ImpactSound,
    MissileDebit,
    ClearSelection,
    PuffRequest,
}

fn updates(events: &[Update]) -> Result<Observation, Outcome> {
    Observation::encoded("weapons.update-events", events)
}

fn field(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: name.to_owned(),
        bytes,
    }
}

fn picture(
    slot: u8,
    id: projectiles::PictureId,
    projectiles::ScreenCentre(types::Pair { x, y }): projectiles::ScreenCentre,
) -> Vec<u8> {
    core::iter::once(slot)
        .chain(x.to_le_bytes())
        .chain(y.to_le_bytes())
        .chain(game::exact::projectiles::archived_picture_name(id).bytes())
        .chain([0])
        .collect()
}

fn entry(index: u16, low: [u8; 4], high_pair: u8) -> Vec<u8> {
    index
        .to_le_bytes()
        .into_iter()
        .chain(low)
        .chain([high_pair])
        .collect()
}

impl Sprite {
    fn picture_bytes(&self, content: &weapons::Content) -> Result<Vec<u8>, Outcome> {
        let [x, y] = self.screen_centre;
        Ok(picture(
            self.shot_slot,
            content.picture(self.picture)?,
            projectiles::ScreenCentre(types::Pair { x, y }),
        ))
    }

    fn entry_bytes(&self) -> Vec<u8> {
        entry(self.oam_index, self.low, self.high_pair)
    }
}

impl ExpectedCut {
    pub(crate) fn load(
        case: &Case<Borrowed>,
        root: &Path,
        file: &FixtureFile,
    ) -> Result<CutTape<Self>, Outcome> {
        load::<Self>(case, root, file, |record| record.number)
    }

    pub(crate) fn read(
        tape: &CutTape<Self>,
        wram: &[u8],
        content: &weapons::Content,
        cut: u64,
    ) -> Result<Vec<Observation>, Outcome> {
        let mut fields = weapons::expected(wram, content)?;
        fields.extend(tape.at(cut)?.outputs(content)?);
        Ok(fields)
    }

    pub(crate) fn outputs(&self, content: &weapons::Content) -> Result<Vec<Observation>, Outcome> {
        let intent = self
            .sprite
            .as_ref()
            .map(|sprite| sprite.picture_bytes(content))
            .transpose()?
            .unwrap_or_default();
        let sprite = self
            .sprite
            .as_ref()
            .map(Sprite::entry_bytes)
            .unwrap_or_default();
        Ok(Vec::from([
            updates(
                &self
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        Event::PowerBeamSpawn => Some(Update::FireSound),
                        Event::Trail => Some(Update::Trail),
                        Event::Consume | Event::Remove => None,
                    })
                    .collect::<Vec<Update>>(),
            )?,
            field(
                "contact.receivers",
                self.actor_shot_hits.iter().flatten().copied().collect(),
            ),
            field("weapons.flying-pictures", intent),
            field("weapons.oam-insertion", sprite),
        ]))
    }
}

const fn slot(slot: projectiles::ShotSlot) -> u8 {
    match slot {
        projectiles::ShotSlot::Slot0 => 0,
        projectiles::ShotSlot::Slot1 => 1,
        projectiles::ShotSlot::Slot2 => 2,
        projectiles::ShotSlot::Slot3 => 3,
        projectiles::ShotSlot::Slot4 => 4,
    }
}

pub(crate) fn held(state: &projectiles::State) -> Result<Vec<Observation>, Outcome> {
    let mut observations = weapons::initial(state)?;
    observations.push(updates(&[])?);
    observations.extend(
        [
            "contact.receivers",
            "weapons.flying-pictures",
            "weapons.oam-insertion",
        ]
        .map(|name| field(name, Vec::new())),
    );
    Ok(observations)
}

pub(crate) fn actual(
    state: &projectiles::State,
    output: &ShotDrawingOutputs,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let mut fields = weapons::actual(state, &output.weapons)?;
    let sprites = inserted_sprites(output, cut)?;
    fields.extend([
        updates(&update_events(&output.weapons.events))?,
        field(
            "contact.receivers",
            output
                .weapons
                .contacts
                .iter()
                .filter_map(
                    |&DoorReceipt {
                         opportunity:
                             DoorOpportunity {
                                 actor: ActorSlotIdentity(actor),
                                 ..
                             },
                         consumed,
                     }| Some([actor, slot(consumed?)]),
                )
                .flatten()
                .collect(),
        ),
        field(
            "weapons.flying-pictures",
            output
                .pictures
                .iter()
                .flat_map(|intent| picture(slot(intent.slot), intent.picture, intent.screen))
                .collect(),
        ),
        field("weapons.oam-insertion", sprites),
    ]);
    Ok(fields)
}

fn update_events(events: &[projectiles::Event]) -> Vec<Update> {
    events.iter().filter_map(event_update).collect()
}

const fn event_update(event: &projectiles::Event) -> Option<Update> {
    match event {
        projectiles::Event::FireSound { .. } => Some(Update::FireSound),
        projectiles::Event::Trail { .. } => Some(Update::Trail),
        projectiles::Event::ImpactSound { .. } => Some(Update::ImpactSound),
        projectiles::Event::MissileDebit => Some(Update::MissileDebit),
        projectiles::Event::ClearSelection => Some(Update::ClearSelection),
        projectiles::Event::PuffRequest { .. } => Some(Update::PuffRequest),
        projectiles::Event::Protection(_) | projectiles::Event::PendingAimConsumed => None,
    }
}

fn inserted_sprites(output: &ShotDrawingOutputs, cut: u64) -> Result<Vec<u8>, Outcome> {
    let first = usize::from(output.first_sprite);
    let slots_used = output.batch.sprites.used().count();
    let end = usize::from(slots_used);
    if end < first {
        Err(data_failure(Some(cut), "scoped sprite insertion wraps"))
    } else {
        let entries = (first..end)
            .map(|index| inserted_entry(output, index, cut))
            .collect::<Result<Vec<Vec<u8>>, Outcome>>()?;
        Ok(entries.concat())
    }
}

fn inserted_entry(output: &ShotDrawingOutputs, index: usize, cut: u64) -> Result<Vec<u8>, Outcome> {
    let outside = || data_failure(Some(cut), "scoped sprite insertion outside OAM");
    let parts = output.batch.oam.low.get(index).ok_or_else(outside)?;
    let high = output.batch.oam.high.get(index / 4).ok_or_else(outside)?;
    let high_pair = (high >> (index % 4).wrapping_mul(2)) & 3;
    Ok(entry(
        u16::try_from(index).map_err(|_| data_failure(Some(cut), "sprite index"))?,
        [parts.x, parts.y, parts.tile, parts.attributes],
        high_pair,
    ))
}

#[cfg(test)]
mod tests;
