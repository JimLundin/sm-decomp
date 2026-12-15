use super::{
    AdmissionFault, Pair, Production, ProductionContent, ProductionRules, ProductionSeed,
    SaveFault, Scope, Wrapping, movement, played,
};
use scenes::intro::{DissolveSets, IntroContent, Language, Rules};
use types::program::Program;

#[test]
fn intro_admission_keeps_the_unsupported_checkpoint_boundary() {
    let (systems, systems_content, _) = movement();
    let saved = systems.save().unwrap();
    let content = ProductionContent::Intro(Box::new(IntroContent {
        pages: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
        eyes: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
        baby: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
        caret: enum_map::EnumMap::from_fn(|_| Program(Vec::new())),
        full: render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]),
        sets: enum_map::EnumMap::from_fn(|_| DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        }),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
    }));
    let rules = ProductionRules::Intro(Rules::REFERENCE);
    let intro = Production::admit(
        ProductionSeed::Intro(Box::new(played::intro::begins(Language::English).unwrap())),
        content.clone(),
        rules.clone(),
    )
    .unwrap();

    assert_eq!(intro.save(), Err(SaveFault::Unsupported(Scope::Intro)));
    assert_eq!(
        intro.restore_from(&saved),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(&saved, content, rules.clone()),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(&saved, systems_content, rules),
        Err(AdmissionFault::RulesChanged)
    );
}
