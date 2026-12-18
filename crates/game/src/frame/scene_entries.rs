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
            OwnedState::Blackout(state),
            ProductionContent::Blackout(content),
            ProductionRules::Blackout,
        ) => state.validate(content).map_err(AdmissionFault::Blackout),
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
