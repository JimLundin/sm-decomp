use super::{compare::Observation, data_failure, result::Outcome};
use data::pose::PoseId;
use game::production::{AppearanceContent, FigureClip};
use import::rom::Rom;
use import::samus::clips::{Clips, Imported};
use import::samus::rom_tables::records::animation::AnimationFrame;
use import::samus::rom_tables::records::{MovementType, Poses};
use player::appearance::{
    Activity, Animation, AppearanceFrame, AppearanceState, BoostStage, CannonDelay, Charge,
    ChargeGlowPosition, ColourSequences, Dash, FramePart, Frames, GrappleActivity, HurtCount,
    Inputs, Laps, LapsLeft, Liquid, MoveEvent, PaletteOpportunity, Playhead, PulseObservations,
    Reading, Suit, VisorDelay, VisorStep,
};
use player::pose::Action;
use types::{Item, Set, WholeEnergy};

pub struct Content {
    pub appearance: AppearanceContent,
    pub(crate) clips: Clips,
    poses: Poses,
}

impl Content {
    pub fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        Self::from_rom(&rom)
    }

    pub(crate) fn from_rom(rom: &Rom) -> Result<Self, Outcome> {
        let (assets, places) = super::cartridge::with_places(rom)?;
        let palettes = &assets.rooms.samus;
        let poses = places.samus_poses.clone();
        let clips = places.samus_clips;
        Ok(Self {
            appearance: production_content(palettes, &clips)?,
            clips,
            poses,
        })
    }
}

pub(crate) fn production_content(
    palettes: &data::assets::samus::palettes::SamusPalettes,
    clips: &Clips,
) -> Result<AppearanceContent, Outcome> {
    let pulse = game::production::pulse_colours(palettes);
    let figures = clips
        .poses()
        .iter()
        .map(|entry| FigureClip {
            figure: entry.figure,
            clip: entry.clip.clone(),
        })
        .collect();
    AppearanceContent::new(figures, clips.paces().clone(), pulse)
        .map_err(|_| data_failure(None, "animation content relation"))
}

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    let bytes = wram
        .get(at..at.saturating_add(2))
        .ok_or_else(|| data_failure(None, "appearance record word"))?;
    Ok(u16::from_le_bytes(bytes.try_into().map_err(|_| {
        data_failure(None, "appearance record word")
    })?))
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

fn figure<'a>(wram: &[u8], content: &'a Content) -> Result<&'a Imported, Outcome> {
    let id = word(wram, 0x0a1c)?;
    if !matches!(id, 1 | 2 | 0x27 | 0x28) {
        return Err(unsupported("appearance standing figure interval"));
    }
    let imported = content
        .clips
        .of(PoseId(id))
        .ok_or_else(|| data_failure(None, "appearance figure content"))?;
    if imported.clip.kick.is_some()
        || imported.clip.fast_fall.is_some()
        || imported.clip.rising.is_some()
        || imported.clip.instructions.iter().any(|instruction| {
            !matches!(
                instruction,
                player::appearance::Instruction::Show(_)
                    | player::appearance::Instruction::Control(
                        player::appearance::Control::Breathe
                            | player::appearance::Control::Again(_)
                    )
            )
        })
    {
        return Err(unsupported("appearance standing clip movement marks"));
    }
    Ok(imported)
}

pub fn validate_step(prior: &[u8], current: &[u8]) -> Result<(), Outcome> {
    for record in [prior, current] {
        if word(record, 0x0998)? != 8
            || word(record, 0x0a78)? != 0
            || !matches!(word(record, 0x0a44)?, 0xe725 | 0xe8aa)
            || !matches!(word(record, 0x0a1c)?, 1 | 2 | 0x27 | 0x28)
            || word(record, 0x0b3c)? != 0
            || word(record, 0x0a9c)? != 0
        {
            return Err(unsupported("appearance ordinary dry standing schedule"));
        }
    }
    if word(current, 0x05b6)?.wrapping_sub(word(prior, 0x05b6)?) != 1 {
        return Err(unsupported("appearance exactly one gameplay tick"));
    }
    for at in [0x0a1c, 0x0a44, 0x0a58, 0x0a60, 0x09a2, 0x0a9c] {
        if word(prior, at)? != word(current, at)? {
            return Err(unsupported("appearance unchanged borrowed producers"));
        }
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
    let stage = BoostStage::ALL
        .get(usize::from(stage))
        .copied()
        .ok_or_else(|| data_failure(None, "observed boost"))?;
    Ok(Animation {
        playhead: Playhead {
            step,
            time_left: Frames(timer),
        },
        stage,
        laps_left: booster_laps(laps),
    })
}

const fn booster_laps(laps: u8) -> LapsLeft {
    let Some(laps) = Laps::new(laps) else {
        return LapsLeft::WithoutBooster;
    };
    LapsLeft::WithBooster(laps)
}

fn kept_action(wram: &[u8], content: &Content, current: Action) -> Result<Action, Outcome> {
    let kept = crate::source::SAMUS_PREV_MOVEMENT_TYPE
        .read(wram)
        .ok()
        .and_then(|kept| MovementType::try_from(kept).ok())
        .ok_or_else(|| data_failure(None, "kept movement type"))?;
    let movement = |pose| {
        content
            .poses
            .get(pose)
            .map(|definition| definition.movement)
            .ok_or_else(|| data_failure(None, "kept movement type pose"))
    };
    if movement(PoseId(word(wram, 0x0a1c)?))? == kept {
        return Ok(current);
    }
    let mut actions = Vec::new();
    for entry in &data::assets::samus::map::MAP {
        if movement(entry.id)? != kept {
            continue;
        }
        if !actions.contains(&entry.key.action) {
            actions.push(entry.key.action);
        }
    }
    match actions.as_slice() {
        [action] => Ok(*action),
        _ => Err(unsupported(
            "appearance kept movement type of no single action",
        )),
    }
}

fn remembered(wram: &[u8]) -> Result<(CannonDelay, ColourSequences), Outcome> {
    let cannon = 2u16
        .checked_sub(word(wram, 0x0aaa)?)
        .and_then(|left| u8::try_from(left).ok())
        .and_then(CannonDelay::new)
        .ok_or_else(|| data_failure(None, "observed cannon readiness"))?;
    let [visor_delay, visor_entry] = word(wram, 0x0a72)?.to_le_bytes();
    let glow = word(wram, 0x0b62)?;
    if visor_entry % 2 != 0 || glow % 2 != 0 {
        return Err(data_failure(None, "observed colour sequences"));
    }
    let glow_picture =
        u8::try_from(glow / 2).map_err(|_| data_failure(None, "observed charge-glow picture"))?;
    Ok((
        cannon,
        ColourSequences {
            visor_delay: VisorDelay::new(visor_delay),
            visor_step: VisorStep::new(visor_entry / 2),
            charge_glow_position: ChargeGlowPosition::new(glow_picture),
        },
    ))
}

fn whole(wram: &[u8], content: &Content, imported: &Imported) -> Result<AppearanceState, Outcome> {
    let (cannon, colours) = remembered(wram)?;
    Ok(AppearanceState {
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

pub fn seed(wram: &[u8], content: &Content) -> Result<AppearanceState, Outcome> {
    whole(wram, content, figure(wram, content)?)
}

pub(crate) fn running_owner(
    wram: &[u8],
    content: &Content,
) -> Result<(AppearanceState, player::appearance::Figure), Outcome> {
    let (state, figure) = owner(wram, content)?;
    running(figure)?;
    Ok((state, figure))
}

pub(crate) fn running_animation(
    wram: &[u8],
    content: &Content,
) -> Result<(Animation, player::appearance::Figure), Outcome> {
    let imported = drawn(wram, content)?;
    running(imported.figure)?;
    Ok((animation(wram, imported)?, imported.figure))
}

fn running(figure: player::appearance::Figure) -> Result<(), Outcome> {
    if figure.pose.action != player::pose::Action::Running
        || figure.sprite != player::pose::Sprite::Plain
        || !matches!(
            figure.pose.facing,
            types::Facing::Left | types::Facing::Right
        )
    {
        return Err(unsupported("running side-facing figure"));
    }
    Ok(())
}

fn drawn<'a>(wram: &[u8], content: &'a Content) -> Result<&'a Imported, Outcome> {
    content
        .clips
        .of(PoseId(word(wram, 0x0a1c)?))
        .ok_or_else(|| data_failure(None, "figure content"))
}

pub(crate) fn owner(
    wram: &[u8],
    content: &Content,
) -> Result<(AppearanceState, player::appearance::Figure), Outcome> {
    let imported = drawn(wram, content)?;
    Ok((whole(wram, content, imported)?, imported.figure))
}

pub(crate) fn animation_owner(
    wram: &[u8],
    content: &Content,
) -> Result<(Animation, player::appearance::Figure), Outcome> {
    let imported = drawn(wram, content)?;
    Ok((animation(wram, imported)?, imported.figure))
}

pub fn input(prior: &[u8], content: &Content) -> Result<AppearanceFrame, Outcome> {
    let imported = figure(prior, content)?;
    let held = word(prior, 0x008b)?;
    let shoot_held = (held & word(prior, 0x09b2)?) != 0;
    let mut moves = Set::default();
    moves[MoveEvent::StandingRestart] = matches!(word(prior, 0x0a1c)?, 1 | 2) && shoot_held;
    let mut items = Set::default();
    let equipped = word(prior, 0x09a2)?;
    for (mask, item) in [
        (0x0008, Item::ScrewAttack),
        (0x0200, Item::SpaceJump),
        (0x2000, Item::SpeedBooster),
    ] {
        items[item] = (equipped & mask) != 0;
    }
    let inputs = Inputs {
        figure: imported.figure,
        figure_after: imported.figure,
        moves,
        dash: Dash::Off,
        run_held: ((held & word(prior, 0x09b6)?) != 0).into(),
        heading_down: player::appearance::DrawVerticalHeading::UpOrStill,
        vertical_speed: types::ZERO,
        energy: energy(prior)?,
        items,
        liquid: Liquid::NONE,
        sounds_waiting: sounds_waiting(prior)?,
        activities: activities(prior)?,
        shoot_held: shoot_held.into(),
        charge: charge(prior)?,
    };
    let mut parts = Set::default();
    for part in [
        FramePart::Preparation,
        FramePart::Movement,
        FramePart::Drawing,
    ] {
        parts[part] = true;
    }
    Ok(AppearanceFrame {
        inputs,
        parts,
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        palette: PaletteOpportunity::Absent,
    })
}

pub(crate) fn activities(wram: &[u8]) -> Result<Set<Activity>, Outcome> {
    let mut activities = Set::default();
    for (at, activity) in [
        (0x1f51, Activity::Cinematic),
        (0x179c, Activity::Boss),
        (0x0a68, Activity::SpecialColourTime),
    ] {
        activities[activity] = word(wram, at)? != 0;
    }
    Ok(activities)
}

pub(crate) fn suit_and_grapple(wram: &[u8]) -> Result<(Suit, GrappleActivity), Outcome> {
    if word(wram, 0x0a74)? != 0 {
        return Err(data_failure(None, "observed suit selection"));
    }
    if word(wram, 0x0d32)? != 0xc4f0 {
        return Err(data_failure(None, "observed grapple activity"));
    }
    Ok((Suit::Power, GrappleActivity::Dormant))
}

pub(crate) fn hurt(wram: &[u8]) -> Result<PulseObservations, Outcome> {
    let (suit, grapple) = suit_and_grapple(wram)?;
    Ok(PulseObservations {
        suit: Reading::Read(suit),
        grapple: Reading::Read(grapple),
    })
}

pub(crate) fn air(wram: &[u8]) -> Result<player::appearance::Air, Outcome> {
    let absent = |at| word(wram, at).map(|surface| surface & 0x8000 != 0);
    Ok(if absent(0x195e)? && absent(0x1962)? {
        player::appearance::Air::Dry
    } else {
        player::appearance::Air::Other
    })
}

pub(crate) fn charge(wram: &[u8]) -> Result<Charge, Outcome> {
    Charge::new(word(wram, 0x0cd0)?).ok_or_else(|| data_failure(None, "observed charge"))
}

pub fn expected(wram: &[u8], content: &Content) -> Result<Vec<Observation>, Outcome> {
    Ok(initial(animation(wram, figure(wram, content)?)?, content))
}

pub fn actual(state: &AppearanceState, content: &Content) -> Vec<Observation> {
    initial(state.animation, content)
}

pub fn initial(state: Animation, _content: &Content) -> Vec<Observation> {
    let boost = match state.stage {
        BoostStage::Stage0 => 0,
        BoostStage::Stage1 => 1,
        BoostStage::Stage2 => 2,
        BoostStage::Stage3 => 3,
        BoostStage::Boosting => 4,
    };
    let laps = match state.laps_left {
        LapsLeft::WithoutBooster => 0,
        LapsLeft::WithBooster(laps) => laps.count(),
    };
    [
        ("appearance.step", state.playhead.step.0),
        ("appearance.time-left", state.playhead.time_left.0),
        ("appearance.boost-stage", boost),
        ("appearance.laps-left", laps),
    ]
    .into_iter()
    .map(|(field, value)| Observation::quantity(field, i64::from(value)))
    .collect()
}

pub(crate) fn sounds_waiting(prior: &[u8]) -> Result<player::appearance::SoundsWaiting, Outcome> {
    let waiting = crate::source::SOUND_3_QUEUE_END
        .read(prior)
        .map_err(|_| data_failure(None, "appearance sound queue write index"))?
        .wrapping_sub(
            crate::source::SOUND_3_QUEUE_START
                .read(prior)
                .map_err(|_| data_failure(None, "appearance sound queue read index"))?,
        )
        & 0x0f;
    player::appearance::SoundsWaiting::new(waiting)
        .ok_or_else(|| data_failure(None, "appearance sound queue count"))
}

#[cfg(test)]
mod tests;
