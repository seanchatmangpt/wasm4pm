use crate::breeds::{
    BreedError, BreedId, BreedInput, BreedOutput, Candidate, CognitionBreed, Fact, TraceStep,
};
use std::collections::BTreeSet;

/// Answer Set Programming (stable models) breed.
pub struct Asp;

impl CognitionBreed for Asp {
    fn id(&self) -> BreedId {
        BreedId::Asp
    }

    fn capabilities(&self) -> Vec<String> {
        vec![
            "answer_set_programming".to_string(),
            "stable_models".to_string(),
            "gelfond_lifschitz_reduct".to_string(),
            "negation_as_failure".to_string(),
        ]
    }

    fn preconditions(&self, input: &BreedInput) -> Result<(), String> {
        if input.rules.is_empty() && input.facts.is_empty() {
            return Err("ASP requires at least one rule or fact".to_string());
        }
        Ok(())
    }

    fn run(&self, input: &BreedInput) -> Result<BreedOutput, BreedError> {
        let mut trace = Vec::new();

        trace.push(TraceStep {
            step: trace.len(),
            kind: "asp-load".to_string(),
            detail: format!(
                "Loaded {} rules, {} facts",
                input.rules.len(),
                input.facts.len()
            ),
            depth: 0,
            objects: vec![],
        });

        // 1. Partition atoms. Only atoms REFERENCED BY RULES (conclusions or premises,
        // positive or negated) can vary across stable models; an atom appearing only in
        // facts is a forced-true assumption (it is always in the least model of the
        // reduct), and an atom appearing only among candidate ids is never derivable, so
        // it is absent from every stable model. Enumerating over those atoms is wasted
        // work and let unrelated admitted context facts (e.g. benchmark noise rails)
        // trip the 16-atom exact-solver cap without changing any answer.
        let mut rule_atoms: BTreeSet<String> = BTreeSet::new();
        for r in &input.rules {
            rule_atoms.insert(r.conclusion.clone());
            for p in &r.premise {
                if let Some(atom) = p.strip_prefix("not ") {
                    rule_atoms.insert(atom.trim().to_string());
                } else {
                    rule_atoms.insert(p.clone());
                }
            }
        }

        // Fact atoms not referenced by any rule: forced-true, never enumerated.
        let mut forced_atoms: BTreeSet<String> = BTreeSet::new();
        for f in &input.facts {
            if !f.value.is_empty() && !rule_atoms.contains(&f.value) {
                forced_atoms.insert(f.value.clone());
            }
            if !f.key.is_empty() && f.key != "relation" && !rule_atoms.contains(&f.key) {
                forced_atoms.insert(f.key.clone());
            }
        }

        let atoms_list: Vec<String> = rule_atoms.into_iter().collect();

        trace.push(TraceStep {
            step: trace.len(),
            kind: "asp-solve".to_string(),
            detail: format!(
                "Solving over {} enumerated rule atoms ({} forced fact atoms): {:?}",
                atoms_list.len(),
                forced_atoms.len(),
                atoms_list
            ),
            depth: 0,
            objects: vec![],
        });

        // 2. Generate stable models. Enumerate assignments only over rule-referenced
        // atoms; forced fact atoms are present in every interpretation and every least
        // model, and candidate-id atoms are present in neither, so this yields exactly
        // the same stable models as enumerating the full atom set.
        let mut stable_models = Vec::new();
        let n_atoms = atoms_list.len();

        if n_atoms <= 16 {
            let limit = 1 << n_atoms;
            for mask in 0..limit {
                // Interpretation = forced fact atoms + this mask's rule atoms.
                let mut interpretation: BTreeSet<String> = forced_atoms.clone();
                for i in 0..n_atoms {
                    if (mask & (1 << i)) != 0 {
                        interpretation.insert(atoms_list[i].clone());
                    }
                }

                // Compute least model of the Gelfond-Lifschitz reduct P^I, seeded with
                // the forced facts (they are empty-body rules of the reduct).
                let mut least_model: BTreeSet<String> = forced_atoms.clone();
                loop {
                    let mut added = false;
                    for r in &input.rules {
                        let mut discard = false;
                        let mut pos_premises = Vec::new();
                        for p in &r.premise {
                            if let Some(atom) = p.strip_prefix("not ") {
                                if interpretation.contains(atom.trim()) {
                                    discard = true;
                                    break;
                                }
                            } else {
                                pos_premises.push(p.clone());
                            }
                        }
                        if !discard
                            && !least_model.contains(&r.conclusion)
                            && pos_premises
                                .iter()
                                .all(|p| least_model.contains(p))
                        {
                            least_model.insert(r.conclusion.clone());
                            added = true;
                        }
                    }
                    if !added {
                        break;
                    }
                }

                // If interpretation == least_model, then interpretation is stable!
                if interpretation == least_model {
                    let model_atoms: Vec<String> = interpretation.into_iter().collect();
                    stable_models.push(model_atoms);
                }
            }
        } else {
            return Err(BreedError {
                breed: BreedId::Asp,
                message: format!(
                    "Too many atoms for exact ASP solver (max 16, got {})",
                    n_atoms
                ),
            });
        }

        // Trace stable models
        for (idx, model) in stable_models.iter().enumerate() {
            trace.push(TraceStep {
                step: trace.len(),
                kind: "asp-model".to_string(),
                detail: format!("Model {}: {:?}", idx, model),
                depth: 0,
                objects: vec![],
            });
        }

        // Set up output facts and selection
        let mut out_facts = Vec::new();
        out_facts.push(Fact {
            key: "stable_models_count".to_string(),
            value: stable_models.len().to_string(),
        });

        let mut selected = None;
        let mut candidates = input.candidates.clone();

        if let Some(first_model) = stable_models.first() {
            for (i, atom) in first_model.iter().enumerate() {
                out_facts.push(Fact {
                    key: format!("model_0_{}", i),
                    value: atom.clone(),
                });
            }

            for cand in &mut candidates {
                if first_model.contains(&cand.id) {
                    cand.score = 1.0;
                    if selected.is_none() {
                        selected = Some(cand.id.clone());
                    }
                }
            }
        }

        let explanation = format!(
            "ASP: found {} stable model(s). Selected candidate: {:?}",
            stable_models.len(),
            selected
        );

        Ok(BreedOutput {
            breed: BreedId::Asp,
            candidates,
            facts: out_facts,
            selected,
            explanation,
            inference_trace: trace,
            ocel_log: None,
            retained_cases: vec![],
        })
    }

    fn postconditions(&self, _input: &BreedInput, output: &BreedOutput) -> Result<(), String> {
        if output.inference_trace.is_empty() {
            return Err("ASP must emit at least one trace step".to_string());
        }
        let has_load = output.inference_trace.iter().any(|t| t.kind == "asp-load");
        let has_solve = output.inference_trace.iter().any(|t| t.kind == "asp-solve");
        if !has_load || !has_solve {
            return Err("ASP trace must contain asp-load and asp-solve".to_string());
        }
        Ok(())
    }
}
