use super::escape_departure::State as Escape;
use super::{
    AdmissionFault, AdvanceInput, OwnedState, ProductionContent, ProductionFault,
    ProductionOutputs, ProductionRules, Unsupported,
};

pub(super) fn validate(
    state: &OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
) -> Result<(), AdmissionFault> {
    match (state, content, rules) {
        (
            OwnedState::FrontEnd(state),
            ProductionContent::FrontEnd(content),
            ProductionRules::FrontEnd(_),
        ) => state.validate(content).map_err(AdmissionFault::FrontEnd),
        (
            OwnedState::Played(state),
            ProductionContent::Played(content),
            ProductionRules::Played(_),
        ) => super::room_admission::validate(state, content),
        (
            OwnedState::Escape(state),
            ProductionContent::Departure(content),
            ProductionRules::Departure(_),
        ) => {
            let Escape::Departure(run) = state.as_ref() else {
                return Err(AdmissionFault::WrongScope);
            };
            run.validate(content).map_err(AdmissionFault::Departure)
        }
        (
            OwnedState::Escape(state),
            ProductionContent::Escape(content),
            ProductionRules::Departure(_),
        ) => state.validate(content),
        (
            OwnedState::Blackout(state),
            ProductionContent::Blackout(content),
            ProductionRules::Blackout,
        ) => state.validate(content).map_err(AdmissionFault::Blackout),
        (seed, content, rules) => validate_standalone(seed, content, rules),
    }
}

fn validate_standalone(
    state: &OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
) -> Result<(), AdmissionFault> {
    match (state, content, rules) {
        (
            OwnedState::Escape(state),
            ProductionContent::LandingSite(_),
            ProductionRules::LandingSite,
        ) => {
            let Escape::LandingSite(_) = state.as_ref() else {
                return Err(AdmissionFault::WrongScope);
            };
            Ok(())
        }
        (
            OwnedState::Escape(state),
            ProductionContent::Zebes(content),
            ProductionRules::Zebes(_),
        ) => {
            let Escape::Zebes(flight) = state.as_ref() else {
                return Err(AdmissionFault::WrongScope);
            };
            flight
                .flight
                .validate(content)
                .map_err(AdmissionFault::Zebes)
        }
        _ => Err(AdmissionFault::WrongScope),
    }
}

pub(super) fn advance_scene(
    state: &mut OwnedState,
    content: &ProductionContent,
    rules: &ProductionRules,
    input: AdvanceInput<'_>,
) -> Result<ProductionOutputs, ProductionFault> {
    Ok(match (state, content, rules, input) {
        (
            OwnedState::FrontEnd(state),
            ProductionContent::FrontEnd(content),
            ProductionRules::FrontEnd(rules),
            AdvanceInput::FrontEnd(cut),
        ) => ProductionOutputs::FrontEnd(Box::new(
            state
                .advance(content, rules, cut)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::FrontEnd(fault)))?,
        )),
        (
            OwnedState::Played(state),
            ProductionContent::Played(content),
            ProductionRules::Played(rules),
            AdvanceInput::Played(frame),
        ) => ProductionOutputs::Played(Box::new(
            state
                .step(frame, content, rules)
                .map_err(|fault| ProductionFault::Unsupported(Unsupported::Played(fault)))?,
        )),
        (
            OwnedState::Escape(state),
            ProductionContent::Escape(content),
            ProductionRules::Departure(rules),
            AdvanceInput::Departure(input),
        ) => state.advance(content, *rules, input)?,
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
        _ => return Err(ProductionFault::WrongScope),
    })
}
