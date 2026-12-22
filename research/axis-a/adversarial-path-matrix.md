# Adversarial corpus path matrix (T11.120.15)

- schema: `tekmerion.adversarial-path-matrix/1`
- task: `T11.120.15`
- paths exercised: 6/6
- cells refused: 72/72
- all paths refused: true

| path | exercised | disabled | cases | refused | all refused |
|---|---|---|---|---|---|
| cold | true | false | 12 | 12 | true |
| warm_reused | true | false | 12 | 12 | true |
| snapshot_restored | true | false | 12 | 12 | true |
| canonicalised | true | false | 12 | 12 | true |
| parallel | true | false | 12 | 12 | true |
| api_mediated_structured | true | false | 12 | 12 | true |

## Required release/issuance hook

- gate manifest: `research/protocols/adversarial-corpus-release-gate.json`
- required test: `cargo test --offline --test t11_120_adversarial_path_matrix`
- native gate: `adversarial_path_matrix --release-gate`

## Limitations

- The dedicated reference API exposes claim.assess and proof.adjudicate structured operations; only the forged-verdict case is additionally routed through claim.assess here, while all twelve cases cross the structured request JSON boundary.
- The full twelve-category permanent corpus deep checks remain in redteam_corpus; this matrix exercises one canonical refusal per category on every path.
- resource_exhaustion is exercised through attempt-ledger budget refusal here; the RLIMIT_AS cap check remains in redteam_corpus.
