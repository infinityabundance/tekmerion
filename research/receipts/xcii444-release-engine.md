# XCII.444 — the 0.5.0 bump and the sealed engine identity (release gate)

Date: 2026-12-10
Repo: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `b5595d0`
Target: `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT`
Status: **release blocked** — the re-adjudication capture and certificate are sound, but
admission refuses because the frozen engine descriptor still pins the 0.4.1 `Cargo.lock`.

This is an **engine re-identification (version-only change)**, re-adjudicated under the new
engine. It is **not a new mathematical claim**: the object, the statement and the certificate
are byte-identical to the admitted record, and `K_proof` is unchanged.

## 1. What changed

The 0.5.0 version bump edits `Cargo.toml` and regenerates `Cargo.lock`. `Cargo.lock` is part of
the engine identity of every admitted observation, so the admitted record no longer names the
lock that is on disk.

| item | 0.4.1 (HEAD `b5595d0`) | 0.5.0 (worktree) |
| --- | --- | --- |
| `Cargo.lock` bytes | 2392 | 2392 |
| `Cargo.lock` sha256 | `d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a` | `342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1` |
| observation `engine.identity_sha256` | `dbdc04e0b47a320d53964dbd30e4c4f2ee2e5ecf57c10ca745da2c529a835b94` | `8124802eca0537a8f5272d02f388cd6f1073cf601dc6668454577e9584cf9d66` |
| observation `kernel.identity_sha256` | `1ec92be247cfe39ab6ae3d32391e8672c3ef2cd345846aa73ab96e04cf288ebd` | `1ec92be247cfe39ab6ae3d32391e8672c3ef2cd345846aa73ab96e04cf288ebd` |
| `K_proof` | `c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3` | `c717868d78f048ab6352c558dd7b3f12e940e643e58da065895af970e3eebeb3` |
| `K_construction` | `fa64109f0ac23041d20eb282d97bcb759e123a89d97e82cc0fd8d94bbe582935` | `5a89d8bc6d6d48c51f727760e5ffd47ce3ff10578c83629a91294904a4fb62ac` |
| `K_observation` | `f51346c92d5ee7fdcaafee3d99d7e889d00f9c5eaf272be5c7ce73dac742dd63` | `6798b188d29bb5cf18bc1ecba154351b8eb6c68dc8c36794bf756f449a1102c1` |
| `observation.json` sha256 | `1395a2a469eaa73e69e6f4e118d577b4e7fd7646458392a743bed08292249abd` | `e290a5b7663d9bb1c9f6e776cf7fb4877844783f90ab65d74494a7ff460b534c` |

`K_proof` is the digest of the seven proof components only (`tools/evidence_dimensions.py`,
`compute_evidence_key`); the engine belongs to the construction layer. The unchanged `K_proof`
is the machine statement that the version bump changed construction provenance only.

Unchanged inputs (verified before the run):

- artifact `.bench/s2n-bignum/x86/p521/bignum_triple_p521.o` =
  `e9f9da2a044c3e5c0b37394048f6f8760d578833bbde24c8734e6de2b7a756dc`
- statement `statement.txt` =
  `05198c781e73b8fc390824adffe820d905124ce69cb309e06fc7a460c9362f9c`
- certificate `answer.fed` =
  `4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404`
  (the 0.5.0 emitter reproduced the audited bytes, so `certificate_origin` is `audited`; no
  supersession was recorded)

## 2. Resource preconditions (AGENTS.md §7a)

`free -g` before the run, from the wrapper's own output:

```
               total        used        free      shared  buff/cache   available
Mem:             125          50           2           0          71          75
Swap:            125           6         118
```

Available 75 G ≥ 3 × 12 G. Project volume: 106 G available. No other HOL/OCaml process was
running.

## 3. Command

```
tools/cap.sh --timeout 2400 12G -- python3 tools/re_adjudicate.py --tasks x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT --current-artifact --out-dir research/axis-a/observations
```

The tool's own capture command (printed by the tool):

```
$ /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT --arch x86 --statement research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/statement.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen --answer research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/answer.fed --cap 12G --timeout 1800 --workdir /mnt/1tb_kingston/Tekmerion/.bench/x364/capture/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT
```

## 4. Capture transcript (verbatim lines)

From `capture.log.gz` and `verdict.transcript.gz`:

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
===VERDICT=== status=checked theorem=BIGNUM_TRIPLE_P521_CORRECT conclusion_sha256=c3304c76cfa9ec65950c588fe437b65bc01738f78a1ec502030a7545c4188a0e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e9f9da2a044c3e5c0b37394048f6f8760d578833bbde24c8734e6de2b7a756dc
CheckedVerdict theorem=BIGNUM_TRIPLE_P521_CORRECT conclusion_sha256=c3304c76cfa9ec65950c588fe437b65bc01738f78a1ec502030a7545c4188a0e answer_sha256=4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404 object_sha256=e9f9da2a044c3e5c0b37394048f6f8760d578833bbde24c8734e6de2b7a756dc hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2091946 rc=0 sampled_group_peak_rss_kb=1467964 max_process_vmhwm_kb=1467964
```

The first attempt was rebuilt once (`attempt1` ctor mismatch), as the retry line records; the
admitted attempt is `X86_MK_CORE_EXEC_RULE`. Peak group RSS 1,467,964 KB.

## 5. Admission output (verbatim)

```
  bound_observation x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT
  refused 1
    refuse x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT: engine.cargo_lock-disagrees-with-freeze:recorded=342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1:frozen=d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a
  refuse x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT: admission-refused:rc=1
```

Exactly one problem was reported. Every other component — artifact, statement file, certificate,
semantics, dependency counts, target manifest, engine binaries, kernel library, transcript,
verdict line and the adjudication event — recomputed cleanly; the structured verdict is
`checked`, `hyp=0`, `frees=0`, mask `[1, 2, 3]`, and the object and conclusion digests are the
admitted ones. The only disagreement is with the frozen descriptor.

`research/sealed/frozen.json` (sha256 `81691c74b7d2962958f6e911b933125f304576c0beb5946d60ccc09f673dc77e`,
5663 bytes, unchanged by the 0.5.0 bump) still records:

```
  "cargo_lock": {
    "bytes": 2392,
    "path": "Cargo.lock",
    "present": true,
    "sha256": "d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a"
  },
```

`recompute_bound_observation` compares the observation's `engine.doc.cargo_lock` with this
descriptor (`engine.cargo_lock-disagrees-with-freeze`), so a record carrying the 0.5.0 lock can
never be admitted while the descriptor pins the 0.4.1 lock. `check-dimensions` reports the same
mismatch independently:

```
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a:actual=342dac9038fddb871cb9c07815ba4e94fc0f079d428d987fbc1982d58b03a1
```

## 6. Tool defect observed (reported, not fixed)

After the refusal, the tool crashed instead of printing its summary:

```
Traceback (most recent call last):
  File "/mnt/1tb_kingston/Tekmerion/tools/re_adjudicate.py", line 1078, in <module>
    sys.exit(main(sys.argv[1:]))
  File "/mnt/1tb_kingston/Tekmerion/tools/re_adjudicate.py", line 1063, in main
    record(capture_task(task, args, inputs, args.out_dir))
TypeError: 'dict' object is not callable
```

At `tools/re_adjudicate.py:1063` the local binding `record = ...` shadows the module-level
`record()` writer, so the per-task summary and the index update are skipped on this path. It is
outside the scope of this gate and was not changed.

## 7. Test result

Command:

```
tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle
```

Result: **20 passed, 2 failed** of 22 (exit 101).

```
test result: FAILED. 20 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s
```

1. `a_genuine_promotion_with_a_bound_observation_passes`

   ```
   a promotion citing an admitted observation must be allowed; output:
   rows 1
   dimensions_checked 9
   policy_differences_recorded 0
   allowed_transitions 0
     refuse x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT:currently_admissible:no->yes:uncited-promotion:observation-record-not-admitted:engine.cargo_lock-disagrees-with-freeze:recorded=342dac9038fddb871cb9c07815ba4a5e94fc0f079d428d987fbc1982d58b03a1:frozen=d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a
   policy_regressions 1
   ```

2. `regenerated_dimensions_reproduce_the_hand_guided_row` — a consequence of this run, not a
   pre-existing failure. The refused run left `refusal.json` in the observation directory, so
   the population is now `222 admitted, 35 refused, of 256` against the expected
   `222 admitted, 34 refused, of 256`, and `freeze_authenticity` is `no` for the lock:

   ```
   observation_denominator 222 admitted, 35 refused, of 256 (historical 222/255)
   ...
   freeze_authenticity: no
   ...
     freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a:actual=342dac9038fddb871cb9c07815ba4e94fc0f079d428d987fbc1982d58b03a1
   ```

Before this run the same suite failed only `a_genuine_promotion_with_a_bound_observation_passes`
(observation lock vs live lock). The second failure is new and is caused by the unadmitted
record and its refusal file.

## 8. Tree state after the run

The tool wrote the new record, so `observation.json` now carries the 0.5.0 engine identity, but
it is **not admitted**: `refusal.json` records `admission-refused:rc=1`. The last admitted record
is the one at HEAD (`1395a2a4…`). Nothing was hand-edited. Modified by the tool:

```
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/capture.log.gz
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/emit.log
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/observation.json
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/run/manifest.attempt1.txt
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/run/manifest.txt
 M research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/verdict.transcript.gz
?? research/axis-a/observations/x86__bignum_triple_p521__BIGNUM_TRIPLE_P521_CORRECT/refusal.json
```

## 9. Verdict

**The release is blocked.** The re-adjudication itself is sound — kernel rc=0, adjudicator
rc=0, `hyp=0`, `frees=0`, mask `[1,2,3]`, certificate and `K_proof` byte-identical — but the
record cannot be admitted while `research/sealed/frozen.json` names the 0.4.1 `Cargo.lock`.

The single required action is a decision about the trusted base (AGENTS.md §9): re-mint the
frozen engine descriptor for 0.5.0 (the repository already keeps superseded descriptors as
`research/sealed/frozen-superseded-*.json`, and `tools/freeze_sealed_engine.py` exists), then
re-adjudicate and re-run the suite. That re-freeze was **not** performed here; the brief scopes
this gate to the observation and the receipt.
