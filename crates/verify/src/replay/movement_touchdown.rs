use flow::modes::OpeningMusicState;
use std::path::PathBuf;

use game::production::{
    Bus, Content, MovementFrame, MovementInputs, Production, Rules, System,
    movement_touchdown::{Input, Publications},
    world::MovementWorld,
};
use player::appearance::Figure;
use player::movement::Samus;
use player::pose::{Action, Pose, Sprite};
use serde::Deserialize;
use sound::{EffectBank, OfferCurrent, OfferPermission, SenderProgress, SenderState};
use std::num::Wrapping;
use types::{Buttons, Facing, Hitbox, Pair, button};

use super::{
    Sources,
    audio::fixture_cue,
    data_failure,
    index::{Case, FixtureFile, FixturePair, Start},
    movement, production_failure,
    readers::{ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, record},
    result::Outcome,
    sender_offer,
};
use crate::source;

mod observations;
#[cfg(test)]
mod tests;
pub(crate) use observations::{actual, initial};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Outputs {
    pub movement: player::movement::Outcome,
    pub publications: Publications,
}

pub(crate) fn outputs(bus: Bus, cut: u64) -> Result<Outputs, Outcome> {
    let missing = || data_failure(Some(cut), "touchdown outputs");
    let publications = bus.touchdown.ok_or_else(missing)?;
    if publications.service.values().any(Option::is_some) {
        Err(Outcome::Difference {
            cut,
            field: "sender.service".to_owned(),
        })
    } else {
        Ok(Outputs {
            movement: bus.movement.ok_or_else(missing)?,
            publications,
        })
    }
}

#[derive(Deserialize)]
struct Fixture<T> {
    schema: u8,
    row: String,
    window: Vec<T>,
}

impl<T> Fixture<T> {
    fn window(self, row: &str, cut: u64, at: impl Fn(&T) -> u64) -> Result<T, Outcome> {
        if self.schema != 1 || self.row != row {
            Err(data_failure(None, "touchdown fixture origin"))
        } else {
            let mut windows = self.window.into_iter().filter(|window| at(window) == cut);
            match (windows.next(), windows.next()) {
                (Some(window), None) => Ok(window),
                _ => Err(data_failure(Some(cut), "touchdown fixture window")),
            }
        }
    }
}

const fn borrowed_cut(window: &Borrowed) -> u64 {
    window.cut
}

const fn captured_cut(window: &observations::Captured) -> u64 {
    window.cut
}

#[derive(Deserialize)]
struct Borrowed {
    cut: u64,
    movement_seed_cut: u64,
    #[serde(rename = "room_terrain_source_cut")]
    terrain_cut: u64,
    held: Vec<Control>,
    pressed: Vec<Control>,
    facing: Facing,
    current_action: ObservedAction,
    previous_action: ObservedAction,
    prior_selected_sprite: Sprite,
    #[serde(rename = "movement_entry_x_fp16")]
    entry_x_fp16: u32,
    #[serde(rename = "movement_entry_y_fp16")]
    entry_y_fp16: u32,
    #[serde(rename = "movement_entry_downward_speed_fp16")]
    entry_speed_fp16: u32,
    cinematic_active: movement::MovementCinematic,
    contact_offer_permission: OfferPermission,
    contact_seed_queue: fixture_cue::Queue,
    contact_seed_progress: fixture_cue::Progress,
    #[serde(rename = "contact_seed_master_ticks")]
    seed_master_ticks: u64,
    current_solid_actors: [SolidActor; 2],
}

impl Borrowed {
    fn is_seeded(&self, start: u64, samus: &Samus, prior_pose: Option<Pose>) -> bool {
        self.movement_seed_cut == start
            && self.terrain_cut == start
            && samus.position.x == Wrapping(self.entry_x_fp16)
            && samus.position.y == Wrapping(self.entry_y_fp16)
            && samus.vertical.speed == Wrapping(self.entry_speed_fp16)
            && samus.pose.action == self.current_action.action()
            && matches!(prior_pose, Some(pose) if pose.action == self.previous_action.action())
            && samus.pose.facing == self.facing
    }

    fn is_held(&self, preceding: &movement::Input) -> bool {
        preceding.sprite == self.prior_selected_sprite
            && preceding.cinematic == self.cinematic_active
            && preceding.pad == controls(&self.held)
            && preceding.pressed == controls(&self.pressed)
    }

    const fn has_distinct_actors(&self) -> bool {
        let [first, second] = &self.current_solid_actors;
        first.roster_slot < 32 && second.roster_slot < 32 && first.roster_slot != second.roster_slot
    }

    fn is_contact(&self, contact: &sender_offer::ContactIngress) -> bool {
        contact.seed.queue.cues() == self.contact_seed_queue.cues()
            && contact.seed.progress == SenderProgress::from(self.contact_seed_progress)
            && self.contact_offer_permission == OfferPermission::Enabled
            && contact.current.permission() == self.contact_offer_permission
    }
}

#[derive(Clone, Copy, Deserialize)]
enum Control {
    Run,
    Jump,
    Shoot,
    Left,
    Right,
    Up,
    Down,
    AimUp,
    AimDown,
}

fn controls(controls: &[Control]) -> Buttons {
    controls
        .iter()
        .copied()
        .map(Control::button)
        .fold(Buttons::default(), Buttons::union)
}

impl Control {
    const fn button(self) -> Buttons {
        match self {
            Self::Run => button::RUN,
            Self::Jump => button::JUMP,
            Self::Shoot => button::SHOOT,
            Self::Left => button::LEFT,
            Self::Right => button::RIGHT,
            Self::Up => button::UP,
            Self::Down => button::DOWN,
            Self::AimUp => button::AIM_UP,
            Self::AimDown => button::AIM_DOWN,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum ObservedAction {
    NormalJumping,
}

impl ObservedAction {
    const fn action(self) -> Action {
        match self {
            Self::NormalJumping => Action::Jumping,
        }
    }
}

#[derive(Deserialize)]
struct SolidActor {
    roster_slot: u16,
    centre_px: [u16; 2],
    radius_px: [u16; 2],
}

impl SolidActor {
    const fn geometry(self) -> Hitbox {
        let [x, y] = self.centre_px;
        let [rx, ry] = self.radius_px;
        Hitbox {
            centre: Pair {
                x: Wrapping(x),
                y: Wrapping(y),
            },
            radius: Pair {
                x: Wrapping(rx),
                y: Wrapping(ry),
            },
        }
    }
}

pub(crate) struct Inputs {
    cut: u64,
    movement: MovementInputs,
    world: MovementWorld,
    suppression: OfferCurrent,
    air: player::appearance::Air,
}

impl Inputs {
    pub(crate) fn advance(&self, owner: &mut Production, cut: u64) -> Result<Bus, Outcome> {
        if cut == self.cut {
            owner
                .advance(
                    Input {
                        movement: MovementFrame {
                            inputs: self.movement,
                            world: &self.world,
                        },
                        suppression: self.suppression,
                        audio: sender_offer::offers_only(),
                        graphics_area: self.air,
                    }
                    .into(),
                )
                .map_err(|fault| production_failure(cut, fault))
        } else {
            Err(data_failure(Some(cut), "touchdown opportunity schedule"))
        }
    }
}

pub(crate) struct Expected {
    path: PathBuf,
    observations: FixtureFile,
    sender: sender_offer::SenderPacket,
    cut: u64,
    source_id: usize,
}

impl Expected {
    pub(crate) fn read(&self, cut: u64) -> Result<ExpectedCut, Outcome> {
        if cut == self.cut {
            let fixture: Fixture<observations::Captured> = self.observations.read(&self.path)?;
            let captured = fixture.window(&self.sender.row, cut, captured_cut)?;
            let fifo = sender_offer::contact_fifo(&self.path, &self.sender, self.source_id, cut)?;
            captured.compare_with(&fifo)
        } else {
            Err(data_failure(Some(cut), "touchdown comparison schedule"))
        }
    }
}

fn sender_origin(sender_row: &str, case_row: &str, cut: u64) -> Result<(), Outcome> {
    if sender_row == case_row {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "touchdown sender origin"))
    }
}

pub(crate) fn admit(
    case: &Case<super::index::Borrowed>,
    sources: &Sources,
) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame: start } = case.start else {
        return Err(data_failure(None, "touchdown seed cut"));
    };
    let cut = case.end.cut_inclusive;
    let before = record(
        &mut super::row_cache(sources, &case.row, case.end.cut_inclusive)?,
        start,
    )?;
    let files = case.fixture_pair()?;
    let sender = case.sender_packet()?;
    sender_origin(&sender.row, &case.row, cut)?;
    let fixture: Fixture<Borrowed> = files.inputs.read(&sources.native)?;
    let seeded = Seeded {
        start,
        cut,
        files,
        sender,
        observed: fixture.window(&case.row, cut, borrowed_cut)?,
    };
    let live = seeded.live(&before.wram, sources)?;
    seeded.admitted(live, &before.wram, sources)
}

struct Seeded<'case> {
    start: u64,
    cut: u64,
    files: &'case FixturePair,
    sender: &'case sender_offer::SenderPacket,
    observed: Borrowed,
}

struct Live {
    content: super::ordinary::Content,
    samus: Samus,
    preceding: movement::Input,
    contact: sender_offer::ContactIngress,
}

impl Seeded<'_> {
    fn live(&self, wram: &[u8], sources: &Sources) -> Result<Live, Outcome> {
        let Self {
            start,
            cut,
            sender,
            observed,
            ..
        } = self;
        let content = super::ordinary::Content::load(&sources.rom)?;
        let samus = movement::seed(wram)?;
        let preceding = movement::input(wram, samus.pose, &content)?;
        let prior_pose = source::SAMUS_PREV_POSE
            .read(wram)
            .ok()
            .and_then(|id| data::assets::samus::map::key_of(data::pose::PoseId(id)));
        let contact = sender_offer::contact_ingress(
            &sources.native,
            sender,
            *cut,
            observed.seed_master_ticks,
        )?;
        if observed.is_seeded(*start, &samus, prior_pose)
            && observed.is_held(&preceding)
            && observed.has_distinct_actors()
            && observed.is_contact(&contact)
        {
            Ok(Live {
                content,
                samus,
                preceding,
                contact,
            })
        } else {
            Err(data_failure(Some(*cut), "touchdown live starting premises"))
        }
    }

    fn admitted(self, live: Live, wram: &[u8], sources: &Sources) -> Result<AdmittedCase, Outcome> {
        let Live {
            content,
            samus,
            preceding,
            contact,
        } = live;
        let [first, second] = self.observed.current_solid_actors;
        let enemies = Vec::from([first.geometry(), second.geometry()]);
        let world = movement::level_world(wram, &content, enemies)?;
        let inputs = Inputs {
            cut: self.cut,
            movement: preceding.stimuli(),
            world,
            suppression: contact.current,
            air: super::appearance::air(wram)?,
        };
        let production = admit_world(
            seeded_state(samus, preceding.sprite, contact.seed),
            content.movement,
            content.assets.sound.content.effect_bank,
        )
        .map_err(|_| data_failure(Some(self.start), "touchdown production admission"))?;
        Ok(AdmittedCase {
            production,
            inputs: InputReader::MovementTouchdown(Box::new(inputs)),
            expected: ExpectedReader::MovementTouchdown(Expected {
                path: sources.native.clone(),
                observations: self.files.expected.clone(),
                sender: self.sender.clone(),
                cut: self.cut,
                source_id: contact.source_id,
            }),
            actual: ActualReader::MovementTouchdown(None),
            schedule: Vec::from([self.cut]),
        })
    }
}

fn seeded_state(samus: Samus, sprite: Sprite, seed: SenderState) -> game::State<OpeningMusicState> {
    game::State {
        movement: Some(samus),
        figure: Some(Figure {
            pose: samus.pose,
            sprite,
        }),
        audio: Some(Box::new(sender_offer::silent_transport(
            sound::SoundGroup::Contact,
            seed,
        ))),
        ..game::State::default()
    }
}

fn admit_world(
    state: game::State<OpeningMusicState>,
    movement: game::production::MovementContent,
    bank: EffectBank,
) -> Result<Production, game::production::AdmissionFault> {
    let content = Content {
        movement: Some(Box::new(movement)),
        audio: Some(Box::new(game::production::audio::Content::silent(bank))),
        ..Content::default()
    };
    Production::admit_world(
        state,
        types::set_of([System::Movement, System::Audio]),
        content,
        Rules::default(),
    )
}
