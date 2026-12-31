# Mathematical dependency-compression metrics (T11.120.12)

- schema: `tekmerion.math-dependency-compression-metrics/1`
- scope: derived metric over committed repository files only; no coverage, synthesis, admission or soundness claim.

## Derived values

- `L_math = N_supported_obligations / N_specialised_construction_rules = 292 / 81 = 3.604938`
- sensitivity with used templates denominator (71): `4.112676`
- specialised mathematical rules: 81 templates (77 const + 4 dynamic; 44 consulted-proof-derived)
- general certified primitives: 26 (three committed inventories; mul_library lemmas reported separately)
- obligations per primitive: `292 / 26 = 11.230769`
- routine-specific proof text: 3 across 20 official accepted construction records
- private-corpus success: 5/5 committed private dev-corpus construction records; success outside the sealed/private corpus remains 0
- construction effort per obligation: aggregate 9.571918 kernel sessions and 363.702312 s per accepted obligation; construction-linked sample (5 rows) 199.479000 s per obligation
- strictly admissible coverage: 259/898 = 28.841871% of all tasks (and 0.886986 of official_accepted)

## Desired trajectories

- `target_coverage`: 898/898 official_accepted tasks (current 292/898)
- `L_math`: {"direction": "increase", "current": "3.604938", "mechanical_projection_at_898_holding_81_rules": "11.086420", "note": "Projection is arithmetic only, not a forecast; the denominator must grow sublinearly with accepted obligations."}
- `routine_specific_proof_text`: {"direction": "decrease to zero for new constructions", "current_official_records": 3, "note": "Only 20 of 292 accepted rows have a committed construction record, so this is not a full-corpus count."}
- `specialised_mathematical_rules`: {"direction": "sublinear growth relative to accepted obligations", "current": 81}
- `general_certified_primitives`: {"direction": "increase by certified reusable lemmas/constructions", "current": 26}
- `obligations_per_primitive`: {"direction": "increase", "current": "11.230769", "mechanical_projection_at_898_holding_26_primitives": "34.538462"}
- `private_corpus_success`: {"direction": "measure on a broader private corpus without claiming external unfamiliar success", "current_committed_dev_construction_records": "5/5", "note": "Bounded to 5 private dev-corpus construction records; success outside the sealed/private corpus remains 0; not a generalisation claim."}
- `construction_effort_per_obligation`: {"direction": "decrease", "current_aggregate_elapsed_s_per_obligation": "363.702312", "current_construction_linked_elapsed_s_per_obligation": "199.479000"}
- `strictly_admissible_coverage`: {"direction": "increase toward 898/898 strict self-contained", "current_fraction": "0.288419", "current_percent": "28.841871%"}

## Limitations

- Supported obligations are the 292 official_accepted rows; the 898 target is the full benchmark denominator.
- Specialised construction rules are the 81 named templates in template-provenance.json, not every hand-authored line or proof step.
- Routine-specific proof text is inventoried only for the 20 official accepted construction records and 5 dev-corpus records; the remaining accepted rows have no committed construction record.
- General certified primitives use the narrow three-inventory denominator (26); additional kernel mul_library lemmas (30) are reported separately and not counted.
- Construction effort aggregates measured sessions across development history and is not per-row attributable; the construction-linked window sample covers only 5 accepted rows.
- Private-corpus success is 5/5 over committed dev-corpus construction records only; success outside the sealed/private corpus remains 0 and no independent unfamiliar-population or external-generalisation claim is made.
- Strictly admissible coverage is the committed self-containment status (259/898) and is separate from the 292/898 historical accepted ledger.
