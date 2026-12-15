use super::escape_departure::State as Escape;
use super::{
    AdmissionFault, AdvanceInput, ProductionContent, ProductionFault, ProductionOutputs,
    ProductionRules, ProductionSeed, Unsupported,
};
use crate::state::owned::OwnedState;

pub(super) fn admit(
    seed: ProductionSeed,
    content: &ProductionContent,
    rules: &ProductionRules,
) -> Result<OwnedState, AdmissionFault> {
    Ok(match (seed, content, rules) {
        (
            ProductionSeed::Escape(state),
            ProductionContent::Departure(content),
            ProductionRules::Departure(_),
        ) => {
            let Escape::Departure(run) = state.as_ref() else {
                return Err(AdmissionFault::WrongScope);
            };
            run.validate(content).map_err(AdmissionFault::Departure)?;
            OwnedState::Escape(state)
        }
        (
            ProductionSeed::Escape(state),
            ProductionContent::Escape(content),
            ProductionRules::Departure(_),
        ) => {
            state.validate(content)?;
            OwnedState::Escape(state)
        }
        (
            ProductionSeed::Blackout(state),
            ProductionContent::Blackout(content),
            ProductionRules::Blackout,
        ) => {
            state.validate(content).map_err(AdmissionFault::Blackout)?;
            OwnedState::Blackout(state)
        }
        (seed, content, rules) => admit_standalone(seed, content, rules)?,
    })
}

fn admit_standalone(
    seed: ProductionSeed,
    content: &ProductionContent,
    rules: &ProductionRules,
) -> Result<OwnedState, AdmissionFault> {
    Ok(match (seed, content, rules) {
        (ProductionSeed::Intro(state), ProductionContent::Intro(_), ProductionRules::Intro(_)) => {
            OwnedState::Intro(state)
        }
        (
            ProductionSeed::IntroRooms(state),
            ProductionContent::IntroRooms(content),
            ProductionRules::IntroRooms(_),
        ) => {
            content.movement.validate()?;
            OwnedState::IntroRooms(state)
        }
        (
            ProductionSeed::Discovery(state),
            ProductionContent::Discovery(_),
            ProductionRules::Discovery,
        ) => OwnedState::Discovery(state),
        (
            ProductionSeed::Escape(state),
            ProductionContent::LandingSite(_),
            ProductionRules::LandingSite,
        ) => {
            let Escape::LandingSite(_) = state.as_ref() else {
                return Err(AdmissionFault::WrongScope);
            };
            OwnedState::Escape(state)
        }
        (
            ProductionSeed::Escape(state),
            ProductionContent::Zebes(content),
            ProductionRules::Zebes(_),
        ) => {
            let Escape::Zebes(flight) = state.as_ref() else {
                return Err(AdmissionFault::WrongScope);
            };
            flight
                .flight
                .validate(content)
                .map_err(AdmissionFault::Zebes)?;
            OwnedState::Escape(state)
        }
        (
            ProductionSeed::Audio(state),
            ProductionContent::Audio(content),
            ProductionRules::Audio,
        ) => {
            super::audio::validate(&state, content)?;
            OwnedState::Audio(state)
        }
        (
            ProductionSeed::Progress(state),
            ProductionContent::Progress,
            ProductionRules::Progress(_),
        ) => OwnedState::Progress(state),
        _ => return Err(AdmissionFault::WrongScope),
    })
}

pub(super) fn advance_scene(
    state: &mut OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
    input: AdvanceInput<'_>,
) -> Result<ProductionOutputs, ProductionFault> {
    Ok(match (state, content, rules, input) {
        (
            OwnedState::Escape(state),
            ProductionContent::Escape(content),
            ProductionRules::Departure(rules),
            AdvanceInput::Departure(input),
        ) => state.advance(content, *rules, input)?,
        (
            OwnedState::IntroMissiles(state),
            ProductionContent::IntroMissiles(content),
            ProductionRules::IntroMissiles(rules),
            AdvanceInput::IntroMissiles(input),
        ) => ProductionOutputs::IntroMissiles(Box::new(super::intro_missile_scope::advance(
            state, input, content, *rules,
        )?)),
        (
            OwnedState::Intro(state),
            ProductionContent::Intro(content),
            ProductionRules::Intro(rules),
            AdvanceInput::Intro(frame),
        ) => ProductionOutputs::Intro(
            super::played::intro::played(state, frame, content, *rules)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Intro(fault)))?
                .map(Box::new),
        ),
        (
            OwnedState::Discovery(state),
            ProductionContent::Discovery(art),
            ProductionRules::Discovery,
            AdvanceInput::Discovery(cut),
        ) => ProductionOutputs::Discovery(art.scoped(state, cut)),
        (
            OwnedState::Escape(state),
            ProductionContent::Zebes(content),
            ProductionRules::Zebes(rules),
            AdvanceInput::Zebes(cut),
        ) => {
            let Escape::Zebes(state) = state.as_mut() else {
                return Err(ProductionFault::WrongScope);
            };
            ProductionOutputs::Zebes(Box::new(
                state
                    .flight
                    .advance(
                        content,
                        super::played::zebes::Frame { rules: *rules, cut },
                        state.capacity,
                    )
                    .map_err(|fault| {
                        ProductionFault::Unsupported(super::Unsupported::Zebes(fault))
                    })?,
            ))
        }
        (
            OwnedState::Escape(state),
            ProductionContent::LandingSite(content),
            ProductionRules::LandingSite,
            AdvanceInput::LandingSite(work),
        ) => {
            let Escape::LandingSite(state) = state.as_mut() else {
                return Err(ProductionFault::WrongScope);
            };
            state
                .advance(content, work)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::LandingSite(fault)))?;
            ProductionOutputs::LandingSite
        }
        (
            OwnedState::Escape(state),
            ProductionContent::Departure(content),
            ProductionRules::Departure(rules),
            AdvanceInput::Departure(input),
        ) => {
            let Escape::Departure(run) = state.as_mut() else {
                return Err(ProductionFault::WrongScope);
            };
            run.advance(content, *rules, input)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Departure(fault)))?
        }
        (state, content, rules, input) => advance(state, content, rules, input)?,
    })
}

fn advance(
    state: &mut OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
    input: AdvanceInput<'_>,
) -> Result<ProductionOutputs, ProductionFault> {
    Ok(match (state, content, rules, input) {
        (
            OwnedState::Blackout(state),
            ProductionContent::Blackout(content),
            ProductionRules::Blackout,
            AdvanceInput::Blackout(cut),
        ) => state.output(content, cut)?,
        (
            OwnedState::WeaponsContact(state),
            ProductionContent::WeaponsContact(content),
            ProductionRules::WeaponsContact(rules),
            AdvanceInput::WeaponsContactDrawing { shot, drawing },
        ) => {
            let weapons = super::weapons::advance(state, shot, content, *rules)?;
            ProductionOutputs::WeaponsContactDrawing(Box::new(super::weapons::draw_flying(
                state, weapons, content, drawing,
            )?))
        }
        (
            OwnedState::Progress(state),
            ProductionContent::Progress,
            ProductionRules::Progress(rules),
            AdvanceInput::Progress(reports),
        ) => ProductionOutputs::Progress(state.apply(rules, reports)),
        (
            OwnedState::Audio(state),
            ProductionContent::Audio(content),
            ProductionRules::Audio,
            AdvanceInput::Audio { offers, cadence },
        ) => {
            super::audio::play(state, content, offers, cadence);
            ProductionOutputs::Audio
        }
        _ => return Err(ProductionFault::WrongScope),
    })
}
