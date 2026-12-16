# XCII.669 — x86 `bignum_madd` schedule robustness verification (T11.108.4)

Task: T11.108.4. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`
at base commit `89da091` (HEAD). Date: 2026-12-16. No commit, push, tag or
branch switch was performed. No engine rebuild/refreeze was performed.

Every number below is derived from
`research/experiments/xcii669/generator-manifest.json`,
`research/experiments/xcii669/variant-manifest.json`,
`.bench/xcii669/part_a_plan.json`, `.bench/xcii669/results.jsonl`,
`.bench/xcii669/sessions.jsonl`, or a verbatim command output quoted below.

## 0. Resource record

Before (`.bench/xcii669/resource_before.txt`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          56          36           0          31          68
Swap:            125         111          14
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  148G  89% /mnt/1tb_kingston
```

Before sweep (`.bench/xcii669/resource_before_sweep.txt`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          57          36           0          31          68
Swap:            125         111          14
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  148G  89% /mnt/1tb_kingston
               total        used        free      shared  buff/cache   available
Mem:             125          57          36           0          31          68
Swap:            125         110          14
```

After (`.bench/xcii669/resource_after.txt`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          66          36           0          22          58
Swap:            125         107          18
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  147G  89% /mnt/1tb_kingston
```

Available RAM was 68 GB before, 68 GB at sweep start
and 58 GB after — above the 3 × 12 GB = 36 GB gate recorded
in AGENTS.md §7a. Project-volume free space was 148G before and
147G after, above the 3 GB gate. All capped commands used
`tools/cap.sh` with a 12 GB cap and an absolute `TEKMERION_CAP_LEDGER`; no cap
fired and every kernel build/kernel session had `rc=0` except the expected
outer wrapper refusals described below.

## 1. Frozen engine and baseline

`research/sealed/frozen.json` (sha256
`b8a53011cc2759bdd416ab57725f11daa64d5b835adc2a8a0769f5f6df42e259`) was not modified. The live release
engine matched it before and after generation and before and after the sweep
(git revision `89da0912335a70972d1f78300b516e3f65c7a5b4`). Digests used:

| artifact | sha256 | bytes |
| --- | --- | ---: |
| `target/release/emit_x86` | `546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2` | 6147592 |
| `target/release/emit` | `55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9` | 6054072 |
| `Cargo.lock` | `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d` | 2392 |

Baseline original `bignum_madd` inputs and answer:

| item | value |
| --- | --- |
| source `.bench/s2n-bignum/x86/generic/bignum_madd.S` | `731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e` |
| object `.bench/s2n-bignum/x86/generic/bignum_madd.o` | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` |
| frozen query `.bench/xcii339/x86madd/query.txt` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` |
| baseline original madd answer (emitted once, capped) | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169177 bytes) |
| original ret/layout | full `0x92`, stripped `0x8e`, span `0x8f`, exit `0x84` |

The explicit post-sweep live check (`.bench/xcii669/freeze_verify.txt`) reported
`match: true` for `emit_x86`, `emit` and `Cargo.lock` with the same live sha256
values above.

## 2. Part A — the 27 previously transferred XCII.464 schedule rows

Set verification:

- `research/experiments/xcii464/variant-manifest.json`
  (sha256 `8663d2f9a01b84b972ee6edc320f9c267654385a44006aa52ba7a04f8c555449`):
  schedule rows whose `answer_sha256` equals the standard answer
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` are exactly
  `[1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24, 25, 28, 42, 43, 44, 45, 46, 47, 48, 49]` — identical to the XCII.542 list.
- `research/receipts/xcii542-verdict-transfer.md`
  (sha256 `5f551cf6311d6412f25dd45b820f08e3ad364f1e227b351d9d3a3fd30ace98ac`) lists the same
  27 indices.
- `research/experiments/xcii533/variant-manifest.json`
  (sha256 `c96b5ee969dd0d26fd06e65e4a08fcd9aa48a07387092f81a2fc27681b298a83`) was
  used for cross-check; 13 of these object digests also appear in XCII.533 schedule rows, and the
  current status agrees with the old XCII.533 status on 13/13 of those overlaps
  (7 checked / 6 tactic-failed).
- Object/query availability: `27` requested,
  `27` available, `0` missing. All
  original object and query file digests matched the manifest; originals were
  not modified. Objects were copied to
  `.bench/s2n-bignum/x86/generic/bignum_madd_xcii669_<idx>.o` (47 staged
  objects total across both parts, all git-ignored).

Emission (once per row, frozen release emitter, capped):

```
tools/cap.sh --timeout 300 12G -- target/release/emit_x86 \
  --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
  --query <abs variant.query> --object <abs staged object> \
  --mode answer --out <abs new answer>
```

Verbatim last line (`.bench/xcii669/part_a_prepare.out`):

```
part-a plan: requested=27 available=27 missing=0 emitted=27 standard_match=27 standard_differs=0
```

All 27/27 emissions returned rc=0.
Answer digests: 27/27 byte-identical to the standard answer
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`; 0 differed. They also matched the old manifest
answer digest for 27/27 rows. Answer-digest equality was not used as
verification: every row was kernel-checked against its own variant object.

Kernel check command pattern (one at a time, absolute statement/object/answer
and absolute workdir):

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii669/sessions.jsonl \
tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
  --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
  --statement <abs variant.query> --library-dir .bench/xcii34/gen \
  --object <abs variant.object> --answer <abs new answer> \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii669/transferred_<idx>
```

Part A per-variant verdict table (`checked` = verdict line has
`status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3` and
`object_sha256` equal to the variant object; all wrapper `sealed_rc=5`):

| part | idx | object_sha256 | answer_sha256 | kernel_status | verdict fields | object_bound | admission_class | exception |
| --- | ---: | --- | --- | --- | --- | --- | --- | --- |
| transferred | 001 | `62d056afe9b3fcf0a40c16319b5ab9714341ce3c9ead4d1c0ed79535bb15b1a7` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 003 | `e18f2d74401fe0341001e3494752828f17320c7e5dc5155095d4d91ff31968eb` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 004 | `88b5970966ce872403f890f7b7f2304a03dee4eef9f30aae9914b865291b326e` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 005 | `bace43e425981a3e79a6acff2bd6f3725a0dfee3690cbc705058e889b8b95a16` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |
| transferred | 006 | `35b7a6f113200cec6427c54175ce7968b85f7afee803f48ef7d32fdc54f77a1b` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 007 | `37165fe17dc29aada7812b27607137dede221d7bf9e653154622743db46a1f86` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 008 | `cbaafc3c91c2566d6eda8bf9be95a77e4e9bfde8654bff3c5bda2d36dfd4ed57` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 009 | `779de6f0c90f190f1cb69073f4feb4b3c72adf77a0cfa56df53296b63a0f0839` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |
| transferred | 010 | `3a59e42063bbc0ad074c91a12b6cd2b099c53193d452bd937ef44cee30d21ffa` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 011 | `68fda7eab40e4162eae5a8831ca40ff6e64a17c58630a6b946004b5ed08ce8b0` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 012 | `06c730025204e2b3dc995a1cbe3005cd65b4c223d4be080d5f872a14e08bf1ce` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 013 | `4148976f44e991630dd56c3cc202ab79947b60e96428ad95bb371db07fc47f82` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 014 | `21b8deccd3749a10b92b5fe47068b0072910639571b362ea4a485ad5d16b7430` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 015 | `982ab11471de24b683d4cf1bfbbae30203770497c052fce7040d1c314b017377` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |
| transferred | 022 | `a5d5c501f7f645f308265ca29a147b67f53ffbea4f56f1f440f0e0a46e1410fb` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| transferred | 023 | `87c450f9b162a7a0a00c8bcac9b8d5fe20c6aded0803bef5d756bc7e368f9cd0` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |
| transferred | 024 | `77369cbdd95f7efd1b1279e64caa3777ecfcace76c9ab36139c46ee0bf27b999` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 025 | `0b1f90387d85287dd0619b1c8ceb849f155237009fefcf000e5b1258c4b0423b` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 028 | `79b868525b12a2c8d3ffe890643d69db61de241f632c266668e3d4d62d8af4e0` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 042 | `54cd1eff7c1717b02503c51e32604ae9bc145d233454c5fdee4b45de8fd9f1f0` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 043 | `f8c5847cd60e35c96452b86f750b75ed44587e1277f9a498b67a18a574add024` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 044 | `fe7be28d2afaf05b30417a896471fa986312cb28f26d2898b5d52cc83ecc0fca` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |
| transferred | 045 | `88b473f0a055ab088d80ad03b959e40fb27f55d8ee460f578c9b5f5f6f04124c` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 046 | `477d2e2e072c27123486d178f848b7f4b3aaffc2363a0d4d5f9a765efc231e01` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 047 | `43c4799bdf50374c24da1c1cb1c077a4eca8778b65180c1d355e9a530c7d578c` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| transferred | 048 | `bdcdfba54e4a5c21be53c19a38ae68bfb1ec38fb6689249fc8182c7d99e0fc3e` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |
| transferred | 049 | `3877211e547a47d19a651707240f9af6f12806c33302a75ef60fc52321b5951b` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("hd") |

Part A counts: emitted 27/27,
checked 9/27
(33.33%), tactic-failed
18/27, residual-goals 0,
capped 0, no-verdict 0, compile/link failures 0. Admission classes:
{'ObjectMismatch': 9, 'TacticException': 18}.

## 3. Part B — fresh-seed schedule-reordering population

Generator is a new adapted copy under
`research/experiments/xcii669/generate_madd_variants.py`; it imports
`research/experiments/xcii464/asm_mutations.py` and
`generate_variants.py` read-only (historical files were not modified).

Prior madd seeds enumerated from the committed manifests:
`[464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336]` (XCII.464 seeds 464/4641/4661; XCII.533 seeds
5331/5332/5333; XCII.534 seed 5334; XCII.548 seeds 5334/5335/5336; XCII.548
does not use a seed named 548). Fresh seed:
`6692` with window `3` and candidate
budget `200`.

Dedupe against the original object and every selected object digest in these
manifests (the exact sets used):

| manifest label | path | sha256 | digests |
| --- | --- | --- | ---: |
| prior-xcii464-manifest | `research/experiments/xcii464/manifest.json` | `c3c6986b17004210279575d9e91a358c0ac62bfc72ff482023c97c6b23ebc28c` | 150 |
| prior-xcii533-variant | `research/experiments/xcii533/variant-manifest.json` | `c96b5ee969dd0d26fd06e65e4a08fcd9aa48a07387092f81a2fc27681b298a83` | 150 |
| prior-xcii534-generator | `research/experiments/xcii534/generator-manifest.json` | `b151fc898ab44f48e71ce3b5228517ba5ca319610e754b36b6b408ce0762c595` | 50 |
| prior-xcii548-generator | `research/experiments/xcii548/generator-manifest.json` | `ef60ddd95455636d89ae74dfa4598ceb262fe151f5aa1e60f216cef45f54be2d` | 148 |

Union of prior selected digests: 461 (plus the original object = 462 known digests).
Selected fresh objects: 20, distinct
20, prior overlap 0,
original not in variants `True`. Duplicates
skipped by kind: `{'original': 0, 'prior-manifest': 17, 'previously-selected-this-run': 0}`.

Generation consumed 37 of
200 candidates to select
20 (target
20); assemble failures 0, source
control-flow/label failures 0, layout failures 0, decoded control-flow failures 0.
The preprocessed original assembled byte-identically (`c35422613aaba99ea706642def8e94daee4c545a0c10c407ab7254694671020f`).
Generated queries changed only the two layout numerals; 20/20
equal the frozen query because the code layout was unchanged. Emission:
20/20 rc=0; refusal classes
`{}`. Distinct answer
digests across the 20 emitted answers: 5
(duplicate answer groups are recorded in `generator-manifest.json`; each
variant was still kernel-checked against its own object).

Kernel check workdirs were
`/mnt/1tb_kingston/Tekmerion/.bench/xcii669/fresh_<idx>` using the same command
pattern as Part A.

Part B per-variant verdict table:

| part | idx | object_sha256 | answer_sha256 | kernel_status | verdict fields | object_bound | admission_class | exception |
| --- | ---: | --- | --- | --- | --- | --- | --- | --- |
| fresh | 000 | `097540a56f1d7c14c372294bc0c90b06fa635f89155b51a36e24feeab656e7ce` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 001 | `9751463660f3e19e27a8fe81e77b5aa988d3829d8e48fb089ccb7e7711db48e0` | `7139899c16395feacc11bff357a33963b2530e21c17baf0d95bae14607ddd583` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 002 | `25994a0172534d80b82d3e2348df26993157fa5865c7a8f8bef5f589f0642b84` | `7139899c16395feacc11bff357a33963b2530e21c17baf0d95bae14607ddd583` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 003 | `3e9728a0cf1714771d14951320b99ace96abba98ab47c78edd48cc4b0ec9081d` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 004 | `ec8597e7275c66cc7469632c387f4f9135410e3f96b7f5bc66ec7acf5ae4beec` | `13ceb9020acd45cd14f193ce051242593a5041444f2c3ead930ff78011f86192` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 005 | `746736b5a462c54679d7455d696f361b9e5bbeacbd05759825c65c140a71d07d` | `7139899c16395feacc11bff357a33963b2530e21c17baf0d95bae14607ddd583` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 006 | `b6dafccaadd5063e9630769bc7b7d864937bce8a88191536151cee702efa1696` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| fresh | 007 | `52b6da86304348f6dcd912aa50442243c8dced34d0a051fce07face736dcd7ca` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 008 | `4ffac027b6dcfdbdd0e0f2cd11de6ee3826e59604b7ffcd1104c48f504086347` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 009 | `7367fd8410232140a94b6a5e890fa5d4e0d466914f57e1a441c4fdbe4752e612` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 010 | `7694638a5abce01121ace6c39d0909366bd19ed7e10c0968e852bcb6bf4d7a9a` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 011 | `1f77daf1facbba4214dc1e2dda3df2bd6c445c645cd0d4f7e0b732e4ba78b212` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 012 | `d8805e44cd2ba7bda0f48455ab40e1034c4fc23b92aa936c2fa8c4aee67378ed` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 013 | `88d76a5d402ac2e31b6e5d3349cbdb424d64599d21c8257080b87a3afdf7f01c` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 014 | `e6f14b10dd96321d20c753e371ae55d64f1eed2b5a006089297433a9708bdeb5` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 015 | `d5949074d0e21a3f8f7a04ae9c058fda6afdb20edec594be39060d8060fc2631` | `0d4fe663c9027af05320515193d07d8ed764f1b2298c7c9c65b147037be55580` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 016 | `ccfc090cc9f2be61866a70328d8dc5fdce75fd9fd0ed8052e1d7efdfeefeddd8` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| fresh | 017 | `a3d52a5bd3977146f43642fdbf2e907c6a63de0fbf580312c53c662264a29f41` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | tactic-failed | — | False | TacticException | Failure("dest_eq") |
| fresh | 018 | `0c4deafd68b80783d65835733b1e783fcef694d6a3a0dcf1c108f15dbe0fe2a4` | `7139899c16395feacc11bff357a33963b2530e21c17baf0d95bae14607ddd583` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |
| fresh | 019 | `c97dfe1ad2794bb1a4dc292244003fd5cb19ac8719753fac012f6b22d1556cb5` | `ace4b3037631a68b1b52a178d7e37d09554696a3136d47494d2fa3b1c701e8fa` | checked | status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3 | True | ObjectMismatch | — |

Part B counts: emitted 20/20,
checked 17/20
(85.0%), tactic-failed
3/20, residual-goals 0,
capped 0, no-verdict 0, compile/link failures 0. Admission classes:
{'ObjectMismatch': 17, 'TacticException': 3}.

## 4. Combined pass rates and exact failures

| scope | emitted/total | checked/total | checked/emitted | percent |
| --- | ---: | ---: | ---: | ---: |
| overall | 47/47 | 26/47 | 26/47 | 55.32% |
| operator `schedule_reordering` | 47/47 | 26/47 | 26/47 | 55.32% |
| Part A transferred / schedule_reordering | 27/27 | 9/27 | 9/27 | 33.33% |
| Part B fresh / schedule_reordering | 20/20 | 17/20 | 17/20 | 85.0% |

Admission class counts (overall): `{'ObjectMismatch': 26, 'TacticException': 21}`. All 26
checked rows have verdict line `status=checked theorem=BIGNUM_MADD_CORRECT
hyp=0 frees=0 axiom_mask=1,2,3` with `object_sha256` equal to the variant object;
their wrapper rc=5 is the expected `ObjectMismatch` adjudicator identity refusal
(the expected object binding is the pinned original object). All 21 failures
have `status` absent, `admission_class=TacticException`, no verdict line, and
the exact tactic exception:

- `Failure("dest_eq")` (14): transferred:004, transferred:006, transferred:010, transferred:024, transferred:025, transferred:028, transferred:042, transferred:043, transferred:045, transferred:046, transferred:047, fresh:006, fresh:016, fresh:017.
- `Failure("hd")` (7): transferred:005, transferred:009, transferred:015, transferred:023, transferred:044, transferred:048, transferred:049.
- Any other failure text: `[]` (none).

No variant was `residual-goals`, `capped`, `no-verdict`, `compile-failed`,
`link-failed`, or `not-emitted`.

## 5. Session budget

Command and verbatim output (the marked block below is inserted by
`python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii669/sessions.jsonl --receipt research/receipts/xcii669-madd-schedule-verification.md`):

```
$ python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii669/sessions.jsonl --receipt research/receipts/xcii669-madd-schedule-verification.md
<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=237 elapsed_s=11813.431 max_session_s=129.224 nonzero_rc=47
<!-- END TEKMERION_HARNESS_SESSIONS -->
```

Scope note: `tools/cap.sh` records every capped invocation, including nested
compile/link/kernel invocations inside `sealed_capture.sh` and capped emitter
runs. The 47 kernel checks themselves took `sum=5905.948s`
(min 122.465s, max 129.228s) from
`variant-manifest.json`; the ledger summary line is the tool's exact
deterministic summary over all capped records (237 records at the end of the
sweep; 47 nonzero records are the 47 outer kernel-wrapper rc=5 adjudicator
refusals).

## 6. Verbatim key outputs

Unit tests (`.bench/xcii669/test_generator.out`):

```
test_baseline_answer_contract (__main__.MaddGeneratorTests.test_baseline_answer_contract) ... ok
test_capped_emitter_command (__main__.MaddGeneratorTests.test_capped_emitter_command) ... ok
test_fresh_seed_and_experiment (__main__.MaddGeneratorTests.test_fresh_seed_and_experiment) ... ok
test_frozen_layout_tokens (__main__.MaddGeneratorTests.test_frozen_layout_tokens) ... ok
test_generated_original_query_is_identical (__main__.MaddGeneratorTests.test_generated_original_query_is_identical) ... ok
test_generated_query_changes_only_layout_numerals (__main__.MaddGeneratorTests.test_generated_query_changes_only_layout_numerals) ... ok
test_original_layout_matches_frozen_query (__main__.MaddGeneratorTests.test_original_layout_matches_frozen_query) ... ok
test_prior_manifests_loaded_for_dedupe (__main__.MaddGeneratorTests.test_prior_manifests_loaded_for_dedupe) ... ok
test_schedule_candidates_are_sound_and_change_source (__main__.MaddGeneratorTests.test_schedule_candidates_are_sound_and_change_source) ... ok
test_target_and_candidate_budget (__main__.MaddGeneratorTests.test_target_and_candidate_budget) ... ok

----------------------------------------------------------------------
Ran 10 tests in 0.021s

OK
```

Generator (`.bench/xcii669/generate.out`, summary lines):

```
[schedule_reordering] variant 019 (cand 036): ret=0x8e span=0x8f exit=0x84 object=c97dfe1ad279 emitted

schedule_reordering        attempts=37 generated=200 consumed=37 selected=20 emitted=20 refused=0 duplicates=17 skipped=17 classes={}
total_variants=20 distinct=20
manifest=research/experiments/xcii669/generator-manifest.json
```

Final combined sweep (`.bench/xcii669/sweep_final.out`):

```
sweep: ledger=.bench/xcii669/sessions.jsonl records_before=237
sweep: freeze ok emit_x86=546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=89da0912335a
sweep: freeze unchanged after run
counts: {"fresh": {"capped": 0, "compile_or_link_failed": 0, "emitted": 20, "kernel_checked": 17, "kernel_not_checked": 3, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 3, "total": 20}, "fresh_schedule_reordering": {"capped": 0, "compile_or_link_failed": 0, "emitted": 20, "kernel_checked": 17, "kernel_not_checked": 3, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 3, "total": 20}, "operator_schedule_reordering": {"capped": 0, "compile_or_link_failed": 0, "emitted": 47, "kernel_checked": 26, "kernel_not_checked": 21, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 21, "total": 47}, "overall": {"capped": 0, "compile_or_link_failed": 0, "emitted": 47, "kernel_checked": 26, "kernel_not_checked": 21, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 21, "total": 47}, "transferred": {"capped": 0, "compile_or_link_failed": 0, "emitted": 27, "kernel_checked": 9, "kernel_not_checked": 18, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 18, "total": 27}, "transferred_schedule_reordering": {"capped": 0, "compile_or_link_failed": 0, "emitted": 27, "kernel_checked": 9, "kernel_not_checked": 18, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 18, "total": 27}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 47, "kernel_checked": 26, "kernel_not_checked": 21, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 21, "total": 47}
pass_rates: {"fresh": {"emitted_over_total": "20/20", "emitted_percent": 100.0, "kernel_checked_over_emitted": "17/20", "kernel_checked_over_emitted_percent": 85.0, "kernel_checked_over_total": "17/20", "kernel_checked_over_total_percent": 85.0}, "fresh/schedule_reordering": {"emitted_over_total": "20/20", "emitted_percent": 100.0, "kernel_checked_over_emitted": "17/20", "kernel_checked_over_emitted_percent": 85.0, "kernel_checked_over_total": "17/20", "kernel_checked_over_total_percent": 85.0}, "operator:schedule_reordering": {"emitted_over_total": "47/47", "emitted_percent": 100.0, "kernel_checked_over_emitted": "26/47", "kernel_checked_over_emitted_percent": 55.32, "kernel_checked_over_total": "26/47", "kernel_checked_over_total_percent": 55.32}, "overall": {"emitted_over_total": "47/47", "emitted_percent": 100.0, "kernel_checked_over_emitted": "26/47", "kernel_checked_over_emitted_percent": 55.32, "kernel_checked_over_total": "26/47", "kernel_checked_over_total_percent": 55.32}, "transferred": {"emitted_over_total": "27/27", "emitted_percent": 100.0, "kernel_checked_over_emitted": "9/27", "kernel_checked_over_emitted_percent": 33.33, "kernel_checked_over_total": "9/27", "kernel_checked_over_total_percent": 33.33}, "transferred/schedule_reordering": {"emitted_over_total": "27/27", "emitted_percent": 100.0, "kernel_checked_over_emitted": "9/27", "kernel_checked_over_emitted_percent": 33.33, "kernel_checked_over_total": "9/27", "kernel_checked_over_total_percent": 33.33}}
admission_class_counts: {"ObjectMismatch": 26, "TacticException": 21}
stop: completed all 47 variants
manifest: research/experiments/xcii669/variant-manifest.json
```

Frozen engine verification after sweep (`.bench/xcii669/freeze_verify.txt`):

```
{
  "frozen_json": "research/sealed/frozen.json",
  "frozen_json_sha256": "b8a53011cc2759bdd416ab57725f11daa64d5b835adc2a8a0769f5f6df42e259",
  "git_revision": "89da0912335a70972d1f78300b516e3f65c7a5b4",
  "checks": [
    {
      "label": "emit_x86",
      "path": "target/release/emit_x86",
      "expected_sha256": "546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2",
      "live_sha256": "546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2",
      "expected_bytes": 6147592,
      "live_bytes": 6147592,
      "match": true
    },
    {
      "label": "emit",
      "path": "target/release/emit",
      "expected_sha256": "55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9",
      "live_sha256": "55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9",
      "expected_bytes": 6054072,
      "live_bytes": 6054072,
      "match": true
    },
    {
      "label": "Cargo.lock",
      "path": "Cargo.lock",
      "expected_sha256": "259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d",
      "live_sha256": "259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d",
      "expected_bytes": 2392,
      "live_bytes": 2392,
      "match": true
    }
  ],
  "match": true
}
```

Manifest digests at receipt time:

- `research/experiments/xcii669/generator-manifest.json`: `93bff6386900b3d78e0d5a36f33ba09871e3becf6ab67b31457f2eee9c51ec42`
- `research/experiments/xcii669/variant-manifest.json`: `51f71fe2dbe034d0c50aefe7755b807d0e63aa44930f29fd68eab8398ba94bb9`
- `.bench/xcii669/part_a_plan.json`: `4de6c01b47153f3a4f40ded162d79d39c46f84f91d9c35e3755efac4e16c30db`

## 7. Changed files

Created (commit-ready):

- `research/experiments/xcii669/README.md`
- `research/experiments/xcii669/generate_madd_variants.py`
- `research/experiments/xcii669/run_sweep.py`
- `research/experiments/xcii669/test_generator.py`
- `research/experiments/xcii669/generator-manifest.json`
- `research/experiments/xcii669/variant-manifest.json`
- `research/receipts/xcii669-madd-schedule-verification.md`

Scratch under `.bench/xcii669/**` and staged variant objects under
`.bench/s2n-bignum/x86/generic/bignum_madd_xcii669_*.o` are git-ignored and not
committed. No historical files, `TODO.md`, `README.md`, `CHANGELOG.md`,
`research/sealed/frozen.json`, `research/axis-a/**`, or historical experiment
files were modified.

## 8. Honesty and limits

- Part A re-checks development-exposed XCII.464 madd schedule mutations that
  were previously labelled `checked` only by answer-digest transfer. Part B is a
  fresh-seed population, but the seed becomes development-exposed after this
  run. Neither part is coverage, blind synthesis, or independent construction.
- Generated queries change only the two layout numerals; for these schedule
  reorderings the layout was unchanged so every generated query equals the
  frozen query. This is still a specification-layout adaptation, not an official
  benchmark pass@1 result.
- Answer-digest equality with `ac6c4c0e…` is recorded but not treated as
  verification. `checked` is bound to the variant's own `object_sha256` in the
  kernel verdict line. The 21 failures are reported as failures with exact
  `TacticException` text; they are not suppressed or reframed.
