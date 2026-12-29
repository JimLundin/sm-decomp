use super::{compare::Observation, data_failure, read_le_word, result::Outcome};
use data::pose::PoseId;
use game::production::AppearanceContent;
use import::samus::clips::{Clips, Imported};
use import::samus::rom_tables::records::animation::AnimationFrame;
use import::samus::rom_tables::records::{MovementType, Poses};
use player::appearance::{
    Activity, Animation, Appearance, AppearanceFrame, BoostStage, CannonDelay, Charge,
    ChargeGlowPosition, ClipProgress, ColourSequences, Dash, FramePart, Frames, GrappleActivity,
    HurtCount, Inputs, Laps, LapsLeft, Liquid, MoveEvent, PaletteOpportunity, PulseObservations,
    Reading, VisorDelay, VisorStep,
};
use player::pose::Action;
use types::suit::Suit;
use types::{Item, Set, WholeEnergy};

pub(crate) struct Content {
    pub model: AppearanceContent,
    pub(crate) clips: Clips,
    poses: Poses,
}

impl Content {
    fn drawn(&self, wram: &[u8]) -> Result<&Imported, Outcome> {
        self.clips
            .of(PoseId(word(wram, 0x0a1c)?))
            .ok_or_else(|| data_failure(None, "figure content"))
    }

    pub(crate) fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        let super::cartridge::ContentWithPlaces { assets, places } =
            super::cartridge::with_places(&rom)?;
        Ok(Self::from_import(
            &assets,
            places.samus_clips,
            places.samus_poses,
        ))
    }

    pub(super) fn from_import(assets: &data::assets::Content, clips: Clips, poses: Poses) -> Self {
        Self {
            model: AppearanceContent::from_cartridge(assets),
            clips,
            poses,
        }
    }

    fn standing_figure(&self, wram: &[u8]) -> Result<&Imported, Outcome> {
        let id = word(wram, 0x0a1c)?;
        if matches!(id, 1 | 2 | 0x27 | 0x28) {
            Ok(())
        } else {
            Err(unsupported("appearance standing figure interval"))
        }?;
        let imported = self
            .clips
            .of(PoseId(id))
            .ok_or_else(|| data_failure(None, "appearance figure content"))?;
        let clip = self
            .model
            .get(imported.figure)
            .ok_or_else(|| data_failure(None, "standing clip content"))?;
        if clip.marks != player::appearance::ClipMarks::default()
            || clip
                .program()
                .steps()
                .iter()
                .any(|row| !is_standing_row(row))
        {
            Err(unsupported("appearance standing clip movement marks"))
        } else {
            Ok(imported)
        }
    }
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    read_le_word(wram, at).ok_or_else(|| data_failure(None, "appearance record word"))
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

pub(crate) fn validate_step(prior: &[u8], current: &[u8]) -> Result<(), Outcome> {
    for record in [prior, current] {
        if word(record, 0x0998)? != 8
            || word(record, 0x0a78)? != 0
            || !matches!(word(record, 0x0a44)?, 0xe725 | 0xe8aa)
            || !matches!(word(record, 0x0a1c)?, 1 | 2 | 0x27 | 0x28)
            || word(record, 0x0b3c)? != 0
            || word(record, 0x0a9c)? != 0
        {
            Err(unsupported("appearance ordinary dry standing schedule"))
        } else {
            Ok(())
        }?;
    }
    if word(current, 0x05b6)?.wrapping_sub(word(prior, 0x05b6)?) == 1 {
        Ok(())
    } else {
        Err(unsupported("appearance exactly one gameplay tick"))
    }?;
    for at in [0x0a1c, 0x0a44, 0x0a58, 0x0a60, 0x09a2, 0x0a9c] {
        if word(prior, at)? == word(current, at)? {
            Ok(())
        } else {
            Err(unsupported("appearance unchanged borrowed producers"))
        }?;
    }
    Ok(())
}

fn animation(wram: &[u8], imported: &Imported) -> Result<Animation, Outcome> {
    let step = imported
        .step_of(AnimationFrame(word(wram, 0x0a96)?))
        .ok_or_else(|| data_failure(None, "observed playhead"))?;
    let timer =
        u8::try_from(word(wram, 0x0a94)?).map_err(|_| data_failure(None, "observed timer"))?;
    let [laps, stage] = word(wram, 0x0b3e)?.to_le_bytes();
    let selected_stage = BoostStage::ALL
        .get(usize::from(stage))
        .copied()
        .ok_or_else(|| data_failure(None, "observed boost"))?;
    Ok(Animation {
        progress: ClipProgress::new(step, Frames(timer)),
        stage: selected_stage,
        laps_left: booster_laps(laps),
    })
}

fn gather_kept(
    actions: Vec<Action>,
    entry: &data::assets::samus::map::Entry,
    content: &Content,
    kept: MovementType,
) -> Result<Vec<Action>, Outcome> {
    let movement = kept_movement(content, entry.id)?;
    Ok(
        if movement == kept && !actions.contains(&entry.key.action) {
            actions.into_iter().chain([entry.key.action]).collect()
        } else {
            actions
        },
    )
}

const fn booster_laps(laps: u8) -> LapsLeft {
    let Some(count) = Laps::new(laps) else {
        return LapsLeft::WithoutBooster;
    };
    LapsLeft::WithBooster(count)
}

fn kept_action(wram: &[u8], content: &Content, current: Action) -> Result<Action, Outcome> {
    let kept = crate::source::SAMUS_PREV_MOVEMENT_TYPE
        .read(wram)
        .ok()
        .and_then(|kept| MovementType::try_from(kept).ok())
        .ok_or_else(|| data_failure(None, "kept movement type"))?;
    if kept_movement(content, PoseId(word(wram, 0x0a1c)?))? == kept {
        Ok(current)
    } else {
        single_kept_action(content, kept)
    }
}

fn kept_movement(content: &Content, pose: PoseId) -> Result<MovementType, Outcome> {
    content
        .poses
        .get(pose)
        .map(|definition| definition.movement)
        .ok_or_else(|| data_failure(None, "kept movement type pose"))
}

fn single_kept_action(content: &Content, kept: MovementType) -> Result<Action, Outcome> {
    let actions = data::assets::samus::map::MAP
        .iter()
        .try_fold(Vec::new(), |acts, at| gather_kept(acts, at, content, kept))?;
    match actions.as_slice() {
        &[action] => Ok(action),
        _ => Err(unsupported(
            "appearance kept movement type of no single action",
        )),
    }
}

struct RememberedAppearance {
    cannon: CannonDelay,
    colours: ColourSequences,
}

fn remembered(wram: &[u8]) -> Result<RememberedAppearance, Outcome> {
    let cannon = 2u16
        .checked_sub(word(wram, 0x0aaa)?)
        .and_then(|left| u8::try_from(left).ok())
        .and_then(CannonDelay::new)
        .ok_or_else(|| data_failure(None, "observed cannon readiness"))?;
    let [visor_delay, visor_entry] = word(wram, 0x0a72)?.to_le_bytes();
    let glow = word(wram, 0x0b62)?;
    if visor_entry % 2 != 0 || glow % 2 != 0 {
        Err(data_failure(None, "observed colour sequences"))
    } else {
        let glow_picture = u8::try_from(glow / 2)
            .map_err(|_| data_failure(None, "observed charge-glow picture"))?;
        Ok(RememberedAppearance {
            cannon,
            colours: ColourSequences {
                visor_delay: VisorDelay::new(visor_delay),
                visor_step: VisorStep::new(visor_entry / 2),
                charge_glow_position: ChargeGlowPosition::new(glow_picture),
            },
        })
    }
}

fn whole(wram: &[u8], content: &Content, imported: &Imported) -> Result<Appearance, Outcome> {
    let RememberedAppearance { cannon, colours } = remembered(wram)?;
    Ok(Appearance {
        animation: animation(wram, imported)?,
        kept_action: kept_action(wram, content, imported.figure.pose.action)?,
        cannon,
        colours,
        hurt_count: hurt_count(wram)?,
        drawn_energy: drawn_energy(wram)?,
        dust: None,
    })
}

pub(crate) fn hurt_count(wram: &[u8]) -> Result<HurtCount, Outcome> {
    u8::try_from(word(wram, 0x0a48)?)
        .ok()
        .and_then(HurtCount::new)
        .ok_or_else(|| data_failure(None, "observed hurt count"))
}

pub(crate) fn energy(wram: &[u8]) -> Result<WholeEnergy, Outcome> {
    WholeEnergy::new(word(wram, 0x09c2)?).ok_or_else(|| data_failure(None, "observed energy"))
}

pub(crate) fn drawn_energy(wram: &[u8]) -> Result<WholeEnergy, Outcome> {
    WholeEnergy::new(word(wram, 0x0a12)?)
        .ok_or_else(|| data_failure(None, "observed energy her drawing keeps"))
}

pub(crate) fn drawn_energy_observation(energy: WholeEnergy) -> Observation {
    Observation::quantity("appearance.drawn-energy", i64::from(energy.get()))
}

pub(crate) fn hurt_observation(count: HurtCount) -> Observation {
    Observation::quantity("appearance.hurt-count", i64::from(count.frames()))
}

pub(crate) fn seed(wram: &[u8], content: &Content) -> Result<Appearance, Outcome> {
    whole(wram, content, content.standing_figure(wram)?)
}

pub(crate) struct DrawnAnimation {
    pub(crate) animation: Animation,
    pub(crate) figure: player::appearance::Figure,
}

pub(crate) fn running_animation(wram: &[u8], content: &Content) -> Result<DrawnAnimation, Outcome> {
    let imported = content.drawn(wram)?;
    running(imported.figure)?;
    Ok(DrawnAnimation {
        animation: animation(wram, imported)?,
        figure: imported.figure,
    })
}

fn running(figure: player::appearance::Figure) -> Result<(), Outcome> {
    if figure.pose.action != player::pose::Action::Running
        || figure.sprite != player::pose::Sprite::Plain
        || !matches!(
            figure.pose.facing,
            types::Facing::Left | types::Facing::Right
        )
    {
        Err(unsupported("running side-facing figure"))
    } else {
        Ok(())
    }
}

const fn is_standing_row(
    row: &types::program::Step<player::appearance::AppearanceProgram>,
) -> bool {
    matches!(
        row,
        types::program::Step::Show { .. }
            | types::program::Step::Family(
                player::appearance::Control::Breathe | player::appearance::Control::Again(_)
            )
    )
}

pub(crate) struct OwnedAppearance {
    pub(crate) appearance: Appearance,
    pub(crate) figure: player::appearance::Figure,
}

pub(crate) fn owner(wram: &[u8], content: &Content) -> Result<OwnedAppearance, Outcome> {
    let imported = content.drawn(wram)?;
    Ok(OwnedAppearance {
        appearance: whole(wram, content, imported)?,
        figure: imported.figure,
    })
}

pub(crate) fn animation_owner(wram: &[u8], content: &Content) -> Result<DrawnAnimation, Outcome> {
    let imported = content.drawn(wram)?;
    Ok(DrawnAnimation {
        animation: animation(wram, imported)?,
        figure: imported.figure,
    })
}

struct EquipmentBit {
    mask: u16,
    item: Item,
}

const APPEARANCE_EQUIPMENT: [EquipmentBit; 3] = [
    EquipmentBit {
        mask: 0x0008,
        item: Item::ScrewAttack,
    },
    EquipmentBit {
        mask: 0x0200,
        item: Item::SpaceJump,
    },
    EquipmentBit {
        mask: 0x2000,
        item: Item::SpeedBooster,
    },
];

struct ActivityWord {
    address: usize,
    activity: Activity,
}

const APPEARANCE_ACTIVITIES: [ActivityWord; 3] = [
    ActivityWord {
        address: 0x1f51,
        activity: Activity::Cinematic,
    },
    ActivityWord {
        address: 0x179c,
        activity: Activity::Boss,
    },
    ActivityWord {
        address: 0x0a68,
        activity: Activity::SpecialColourTime,
    },
];

pub(crate) fn input(prior: &[u8], content: &Content) -> Result<AppearanceFrame, Outcome> {
    let imported = content.standing_figure(prior)?;
    let held = word(prior, 0x008b)?;
    let shoot_held = player::appearance::ButtonHold::of(
        types::Buttons(held),
        types::Buttons(word(prior, 0x09b2)?),
    );
    let moves = restart_moves(prior, shoot_held)?;
    let items = equipped_items(prior)?;
    let inputs = Inputs {
        figure: imported.figure,
        figure_after: imported.figure,
        moves,
        dash: Dash::Off,
        run_held: player::appearance::ButtonHold::of(
            types::Buttons(held),
            types::Buttons(word(prior, 0x09b6)?),
        ),
        heading_down: player::appearance::DrawVerticalHeading::UpOrStill,
        vertical_speed: types::ZERO,
        energy: energy(prior)?,
        items: items.into(),
        liquid: Liquid::NONE,
        activities: activities(prior)?,
        shoot_held,
        charge: charge(prior)?,
    };
    Ok(AppearanceFrame {
        inputs,
        parts: types::set_of([
            FramePart::Preparation,
            FramePart::Movement,
            FramePart::Drawing,
        ]),
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        palette: PaletteOpportunity::Absent,
    })
}

fn restart_moves(
    prior: &[u8],
    shoot_held: player::appearance::ButtonHold,
) -> Result<Set<MoveEvent>, Outcome> {
    Ok(
        if matches!(word(prior, 0x0a1c)?, 1 | 2)
            && shoot_held == player::appearance::ButtonHold::Held
        {
            types::set_of([MoveEvent::StandingRestart])
        } else {
            Set::default()
        },
    )
}

fn equipped_items(prior: &[u8]) -> Result<Set<Item>, Outcome> {
    let equipped = word(prior, 0x09a2)?;
    Ok(APPEARANCE_EQUIPMENT
        .into_iter()
        .filter(|bit| equipped & bit.mask != 0)
        .map(|bit| bit.item)
        .collect())
}

pub(crate) fn activities(wram: &[u8]) -> Result<Set<Activity>, Outcome> {
    APPEARANCE_ACTIVITIES
        .into_iter()
        .filter_map(|row| match word(wram, row.address) {
            Ok(0) => None,
            Ok(_) => Some(Ok(row.activity)),
            Err(failure) => Some(Err(failure)),
        })
        .collect()
}

pub(super) struct PoseInputs {
    pub(super) suit: Suit,
    pub(super) grapple: GrappleActivity,
}

pub(super) fn suit_and_grapple(wram: &[u8]) -> Result<PoseInputs, Outcome> {
    if word(wram, 0x0a74)? == 0 {
        Ok(())
    } else {
        Err(data_failure(None, "observed suit selection"))
    }?;
    if word(wram, 0x0d32)? == 0xc4f0 {
        Ok(PoseInputs {
            suit: Suit::Power,
            grapple: GrappleActivity::Dormant,
        })
    } else {
        Err(data_failure(None, "observed grapple activity"))
    }
}

pub(crate) fn hurt(wram: &[u8]) -> Result<PulseObservations, Outcome> {
    let PoseInputs { suit, grapple } = suit_and_grapple(wram)?;
    Ok(PulseObservations {
        suit: Reading::Read(suit),
        grapple: Reading::Read(grapple),
    })
}

pub(crate) fn air(wram: &[u8]) -> Result<player::appearance::Air, Outcome> {
    const NO_SURFACE: u16 = 0x8000;
    Ok(
        if word(wram, 0x195e)? & NO_SURFACE != 0 && word(wram, 0x1962)? & NO_SURFACE != 0 {
            player::appearance::Air::Dry
        } else {
            player::appearance::Air::Other
        },
    )
}

pub(crate) fn charge(wram: &[u8]) -> Result<Charge, Outcome> {
    Charge::new(word(wram, 0x0cd0)?).ok_or_else(|| data_failure(None, "observed charge"))
}

pub(crate) fn expected(wram: &[u8], content: &Content) -> Result<Vec<Observation>, Outcome> {
    initial(animation(wram, content.standing_figure(wram)?)?, content)
}

pub(crate) fn actual(state: &Appearance, content: &Content) -> Result<Vec<Observation>, Outcome> {
    initial(state.animation, content)
}

pub(crate) fn initial(state: Animation, _content: &Content) -> Result<Vec<Observation>, Outcome> {
    let laps = match state.laps_left {
        LapsLeft::WithoutBooster => 0,
        LapsLeft::WithBooster(laps) => laps.count(),
    };
    Ok(Vec::from([
        Observation::quantity("appearance.step", i64::from(state.progress.step().number())),
        Observation::quantity(
            "appearance.time-left",
            i64::from(state.progress.time_left().count()),
        ),
        Observation::encoded("appearance.boost-stage", &state.stage)?,
        Observation::quantity("appearance.laps-left", i64::from(laps)),
    ]))
}

pub(crate) fn sounds_waiting(prior: &[u8]) -> Result<sound::SoundsWaiting, Outcome> {
    let waiting = crate::source::SOUND_3_QUEUE_END
        .read(prior)
        .map_err(|_| data_failure(None, "appearance sound queue write index"))?
        .wrapping_sub(
            crate::source::SOUND_3_QUEUE_START
                .read(prior)
                .map_err(|_| data_failure(None, "appearance sound queue read index"))?,
        )
        & 0x0f;
    sound::SoundsWaiting::new(waiting)
        .ok_or_else(|| data_failure(None, "appearance sound queue count"))
}

#[cfg(test)]
mod tests;
