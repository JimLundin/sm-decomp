//! Runs every vector of the sprite budget's vector file through the model.

#[cfg(test)]
mod tests {
    use game_sprite_budget::{
        BehaviourId, Placement, Rules, TableSize, begin_frame, catalogue, draw, finish_frame,
    };
    use serde::Deserialize;
    use types::Checked;
    use types::sprite_budget::{Draw, Pieces, SlotsUsed};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct VectorFile {
        vector: Vec<Vector>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        id: String,
        #[expect(
            dead_code,
            reason = "the source says where a vector came from; the run ignores it"
        )]
        source: String,
        entries: Vec<String>,
        rules: Option<RulesRow>,
        before: StateRow,
        steps: Vec<Step>,
        after: StateRow,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RulesRow {
        slots: u16,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StateRow {
        used: u16,
    }

    #[derive(Clone, Copy, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum DrawName {
        Wrapping,
        Capped,
        Lone,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        begin: Option<bool>,
        draw: Option<DrawName>,
        pieces: Option<u16>,
        placed: Option<Vec<Run>>,
        unshown: Option<u16>,
        refused: Option<bool>,
        finish: Option<bool>,
        hidden: Option<HiddenRow>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Run {
        at: Option<u16>,
        count: Option<u16>,
        beyond: Option<u16>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct HiddenRow {
        from: Option<u16>,
        to: Option<u16>,
    }

    /// A placement as the vectors write it.
    #[derive(Debug, PartialEq, Eq)]
    enum Placed {
        Slot(u16),
        Beyond(u16),
    }

    fn vectors() -> Vec<Vector> {
        let text = vector_file::read("game-sprite-budget").unwrap();
        toml::from_str::<VectorFile>(&text).unwrap().vector
    }

    fn rules_of(vector: &Vector) -> Rules {
        vector.rules.as_ref().map_or(Rules::REFERENCE, |row| Rules {
            slots: TableSize::new(row.slots).expect("a table size"),
        })
    }

    fn expected_placements(runs: &[Run]) -> Vec<Placed> {
        runs.iter()
            .flat_map(|run| match (run.at, run.count, run.beyond) {
                (Some(at), Some(count), None) => {
                    (at..at.strict_add(count)).map(Placed::Slot).collect()
                }
                (None, None, Some(beyond)) => vec![Placed::Beyond(beyond)],
                _ => panic!("a run is `at` with `count`, or `beyond`"),
            })
            .collect()
    }

    fn as_placed(placement: Placement) -> Placed {
        match placement {
            Placement::Slot(slot) => Placed::Slot(slot.get()),
            Placement::Beyond(setting) => Placed::Beyond(setting.get()),
        }
    }

    fn run_draw(
        rules: Rules,
        used: &mut SlotsUsed,
        step: &Step,
        name: DrawName,
    ) -> Result<(), String> {
        let pieces = Pieces(step.pieces.unwrap_or(0));
        let the_draw = match name {
            DrawName::Wrapping => Draw::Wrapping(pieces),
            DrawName::Capped => Draw::Capped(pieces),
            DrawName::Lone => Draw::Lone,
        };
        let answer = draw(rules, used, the_draw);
        if step.refused == Some(true) {
            return answer.map_or(Ok(()), |drawn| {
                Err(format!("{the_draw:?}: expected refused, got {drawn:?}"))
            });
        }
        let drawn = answer.map_err(|_| format!("{the_draw:?}: refused"))?;
        let placed: Vec<Placed> = drawn.placements.into_iter().map(as_placed).collect();
        let expected = expected_placements(step.placed.as_deref().unwrap_or_default());
        if placed != expected {
            return Err(format!(
                "{the_draw:?}: placed {placed:?}, expected {expected:?}"
            ));
        }
        let unshown = step.unshown.unwrap_or(0);
        if drawn.unshown != Pieces(unshown) {
            return Err(format!(
                "{the_draw:?}: unshown {:?}, expected {unshown}",
                drawn.unshown
            ));
        }
        Ok(())
    }

    fn run_finish(rules: Rules, used: &mut SlotsUsed, hidden: &HiddenRow) -> Result<(), String> {
        let actual = finish_frame(rules, used).map(|slots| (slots.first.get(), slots.last.get()));
        let expected = hidden.from.zip(hidden.to);
        if actual == expected {
            Ok(())
        } else {
            Err(format!("finish: hidden {actual:?}, expected {expected:?}"))
        }
    }

    fn run_step(rules: Rules, used: &mut SlotsUsed, step: &Step) -> Result<(), String> {
        match (step.begin, step.draw, step.finish, step.hidden.as_ref()) {
            (Some(true), None, None, None) => {
                begin_frame(used);
                Ok(())
            }
            (None, Some(name), None, None) => run_draw(rules, used, step, name),
            (None, None, Some(true), Some(hidden)) => run_finish(rules, used, hidden),
            _ => Err("a step is a begin, a draw or a finish".to_owned()),
        }
    }

    fn run(vector: &Vector) -> Result<(), String> {
        let rules = rules_of(vector);
        let mut used = SlotsUsed(vector.before.used);
        for (number, step) in vector.steps.iter().enumerate() {
            run_step(rules, &mut used, step).map_err(|e| format!("step {number}: {e}"))?;
        }
        if used == SlotsUsed(vector.after.used) {
            Ok(())
        } else {
            Err(format!(
                "after: used {}, expected {}",
                used.0, vector.after.used
            ))
        }
    }

    #[test]
    fn every_vector_passes() {
        let vectors = vectors();
        assert!(!vectors.is_empty());
        let failures: Vec<String> = vectors
            .iter()
            .filter_map(|vector| run(vector).err().map(|e| format!("{}: {e}", vector.id)))
            .collect();
        assert!(failures.is_empty(), "{failures:#?}");
    }

    fn id_name(id: BehaviourId) -> String {
        format!("{id:?}")
    }

    #[test]
    fn every_vector_names_known_entries() {
        let known: Vec<String> = catalogue().into_iter().map(|(id, _)| id_name(id)).collect();
        for vector in vectors() {
            for entry in &vector.entries {
                assert!(
                    known.contains(entry),
                    "{}: unknown entry {entry}",
                    vector.id
                );
            }
        }
    }

    #[test]
    fn every_entry_checked_by_vectors_has_one() {
        let vectors = vectors();
        for (id, behaviour) in catalogue() {
            let named = vectors.iter().any(|v| v.entries.contains(&id_name(id)));
            assert_eq!(behaviour.checked == Checked::ByVectors, named, "{id:?}");
        }
    }

    #[test]
    fn the_catalogue_has_one_row_for_each_entry() {
        for (id, behaviour) in catalogue() {
            assert_eq!(behaviour.id, id);
            assert!(!behaviour.summary.is_empty(), "{id:?}");
        }
    }
}
