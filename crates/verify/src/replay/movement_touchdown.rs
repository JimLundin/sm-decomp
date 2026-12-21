use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
};

use game::production::{
    Bus, Content, MovementInputs, Production, ProductionOutputs, Rules, System,
    movement_touchdown::{Input, Publications},
    world::MovementWorld,
};
use player::appearance::Figure;
use player::pose::{Action, Sprite};
use serde::Deserialize;
use sound::{CueId, EffectBank, OfferCurrent, OfferPermission, SenderProgress};
use std::num::Wrapping;
use types::{Buttons, Facing, Hitbox, Pair, button};

use super::{
    Sources,
    audio::fixture_cue,
    data_failure,
    index::{Case, FixtureFile, Start},
    movement, production_failure,
    readers::{ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, record},
    result::Outcome,
    sender_offer::{self, RecordedProgress},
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
        return Err(Outcome::Difference {
            cut,
            field: "sender.service".to_owned(),
        });
    }
    Ok(Outputs {
        movement: bus.movement.ok_or_else(missing)?,
        publications,
    })
}

#[derive(Deserialize)]
struct Fixture<T> {
    schema: u8,
    row: String,
    window: Vec<T>,
}

#[derive(Clone, Copy)]
struct Selection<'a> {
    row: &'a str,
    cut: u64,
}

impl<T: serde::de::DeserializeOwned> Fixture<T> {
    fn window(
        path: &Path,
        file: &FixtureFile,
        selected: Selection<'_>,
        at: impl Fn(&T) -> u64,
    ) -> Result<T, Outcome> {
        let Selection { row, cut } = selected;
        let fixture: Self = file.read(path)?;
        if fixture.schema != 1 || fixture.row != row {
            return Err(data_failure(None, "touchdown fixture origin"));
        }
        let mut windows = fixture
            .window
            .into_iter()
            .filter(|window| at(window) == cut);
        match (windows.next(), windows.next()) {
            (Some(window), None) => Ok(window),
            _ => Err(data_failure(Some(cut), "touchdown fixture window")),
        }
    }
}

#[derive(Deserialize)]
struct Borrowed {
    cut: u64,
    movement_seed_cut: u64,
    room_terrain_source_cut: u64,
    held: Vec<Control>,
    pressed: Vec<Control>,
    facing: Facing,
    current_action: ObservedAction,
    previous_action: ObservedAction,
    prior_selected_sprite: Sprite,
    movement_entry_x_fp16: u32,
    movement_entry_y_fp16: u32,
    movement_entry_downward_speed_fp16: u32,
    cinematic_active: movement::Cinematic,
    contact_offer_permission: OfferPermission,
    #[serde(deserialize_with = "fixture_cue::queue")]
    contact_seed_queue: VecDeque<CueId>,
    #[serde(with = "RecordedProgress")]
    contact_seed_progress: SenderProgress,
    contact_seed_master_ticks: u64,
    current_solid_actors: [SolidActor; 2],
}

impl Borrowed {
    fn read(path: &Path, file: &FixtureFile, selected: Selection<'_>) -> Result<Self, Outcome> {
        Fixture::window(path, file, selected, |window: &Self| window.cut)
    }
}

#[derive(Deserialize)]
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

fn controls(controls: Vec<Control>) -> Buttons {
    controls
        .into_iter()
        .fold(Buttons::default(), |held, control| {
            let button = match control {
                Control::Run => button::RUN,
                Control::Jump => button::JUMP,
                Control::Shoot => button::SHOOT,
                Control::Left => button::LEFT,
                Control::Right => button::RIGHT,
                Control::Up => button::UP,
                Control::Down => button::DOWN,
                Control::AimUp => button::AIM_UP,
                Control::AimDown => button::AIM_DOWN,
            };
            Buttons(held.0 | button.0)
        })
}

#[derive(Deserialize)]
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
    pub(crate) fn advance(
        &self,
        owner: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        if cut != self.cut {
            return Err(data_failure(Some(cut), "touchdown opportunity schedule"));
        }
        owner
            .advance(
                Input {
                    movement: self.movement,
                    world: &self.world,
                    suppression: self.suppression,
                    audio: sender_offer::offers_only(),
                    graphics_area: self.air,
                }
                .into(),
            )
            .map_err(|fault| production_failure(cut, fault))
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
        if cut != self.cut {
            return Err(data_failure(Some(cut), "touchdown comparison schedule"));
        }
        let captured = Fixture::<observations::Captured>::window(
            &self.path,
            &self.observations,
            Selection {
                row: &self.sender.row,
                cut,
            },
            |window| window.cut,
        )?;
        let fifo = sender_offer::contact_fifo(&self.path, &self.sender, self.source_id, cut)?;
        captured.compare_with(&fifo)
    }
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame: start } = case.start else {
        return Err(data_failure(None, "touchdown seed cut"));
    };
    let cut = case.end.cut_inclusive;
    let before = record(
        &mut super::row_cache(sources, &case.row, case.end.cut_inclusive)?,
        start,
    )?;
    let wram = &before.wram;
    let files = case.fixture_pair()?;
    let sender = case.sender_packet()?;
    if sender.row != case.row {
        return Err(data_failure(Some(cut), "touchdown sender origin"));
    }
    let selection = Selection {
        row: &case.row,
        cut,
    };
    let observed = Borrowed::read(&sources.native, &files.inputs, selection)?;
    let content = super::ordinary::Content::load(&sources.rom)?;
    let samus = movement::seed(wram)?;
    let preceding = movement::input(wram, samus.pose, &content)?;
    let prior_pose = source::SAMUS_PREV_POSE
        .read(wram)
        .ok()
        .and_then(|id| data::assets::samus::map::key_of(data::pose::PoseId(id)));
    let owned_contact = sender_offer::contact_ingress(
        &sources.native,
        sender,
        cut,
        observed.contact_seed_master_ticks,
    )?;
    let [first, second] = observed.current_solid_actors;
    if observed.movement_seed_cut != start
        || observed.room_terrain_source_cut != start
        || samus.position.x.0 != observed.movement_entry_x_fp16
        || samus.position.y.0 != observed.movement_entry_y_fp16
        || samus.vertical.speed.0 != observed.movement_entry_downward_speed_fp16
        || samus.pose.action != observed.current_action.action()
        || !matches!(prior_pose, Some(pose) if pose.action == observed.previous_action.action())
        || samus.pose.facing != observed.facing
        || preceding.sprite != observed.prior_selected_sprite
        || preceding.cinematic != observed.cinematic_active
        || preceding.pad != controls(observed.held)
        || preceding.pressed != controls(observed.pressed)
        || first.roster_slot >= 32
        || second.roster_slot >= 32
        || first.roster_slot == second.roster_slot
        || owned_contact.seed.queue.cues() != &observed.contact_seed_queue
        || owned_contact.seed.progress != observed.contact_seed_progress
        || observed.contact_offer_permission != OfferPermission::Enabled
        || owned_contact.current.permission() != observed.contact_offer_permission
    {
        return Err(data_failure(Some(cut), "touchdown live starting premises"));
    }
    let enemies = Vec::from([first.geometry(), second.geometry()]);
    let world = movement::level_world(wram, &content, enemies)?;
    let inputs = Inputs {
        cut,
        movement: preceding.stimuli(),
        world,
        suppression: owned_contact.current,
        air: super::appearance::air(wram)?,
    };
    let state = game::State {
        movement: Some(samus),
        figure: Some(Figure {
            pose: samus.pose,
            sprite: preceding.sprite,
        }),
        audio: Some(Box::new(sender_offer::silent_transport(
            sound::SoundGroup::Contact,
            owned_contact.seed,
        ))),
        ..game::State::default()
    };
    let production = admit_world(
        state,
        content.movement,
        content.assets.sound.content.effect_bank,
    )
    .map_err(|_| data_failure(Some(start), "touchdown production admission"))?;
    Ok(AdmittedCase {
        production,
        inputs: InputReader::MovementTouchdown(Box::new(inputs)),
        expected: ExpectedReader::MovementTouchdown(Expected {
            path: sources.native.clone(),
            observations: files.expected.clone(),
            sender: sender.clone(),
            cut,
            source_id: owned_contact.source_id,
        }),
        actual: ActualReader::MovementTouchdown(None),
        schedule: Vec::from([cut]),
    })
}

fn admit_world(
    state: game::State,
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
        game::production::Selection::from_fn(|system| {
            matches!(system, System::Movement | System::Audio)
        }),
        content,
        Rules::default(),
    )
}
