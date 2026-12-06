# XCII.216 — P3 built from the frame discovery's certificate (T11.42.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `62bc605` (`TODO: T11.42 intake … reviewer's items 5A-5D`)
- Deliverable: introduce `CarrierConstruction { Discovered, Template }`, render the
  exit carrier's **P3** `B^i*C + (B^i*Zi + rest) = c + S` from the frame
  discovery's certificate `D_T I = W*(pass)` (`discover_madd_correction`) instead
  of a hand-written chain, keep/record P1's provenance, capture at 6 G.
- **Result, in one line: P3 was built by the discovery path
  (`construction = discovered`) and still closed. The residual stayed at 3 goals;
  the emitted artifact is the XCII.214 artifact plus exactly the two construction
  markers (165 B), the P3 HOL text being byte-identical.**

## 1. What changed

`src/tools/emit.rs`, only the `madd` inner-exit carrier region:

1. **`CarrierConstruction { Discovered, Template }`** — records, at the carrier
   construction site, whether P3 came from the certificate. It is emitted as a
   tactic comment:
   `(* carrier construction: discovered via D_T I = W*(pass) *)`.
2. **`carrier_ledger_from_certificate`** — reads the conservation ledger from the
   `FrameDiscoveryResult` the remainder discovery carries
   (`discovery.correction`, which is `discover_madd_correction`): the single
   chosen `W*C` generator, its coefficient, and the `Z`/`S` coefficients of the
   solved `invariant`. It refuses (`Err`, with the reason) unless the certificate
   has the unit-coefficient single-generator shape the emitted `EQ_TRANS` chain
   realises, the certificate `D_T I` is non-zero, and a symbolic weight exists.
3. **`carrier_p3_chain`** — assembles P3's `SUBGOAL_THEN`/`EQ_TRANS` chain from
   that ledger. The correction term, its coefficient, the destination coefficient
   and the sum coefficient are the certificate's; the decomposition expanded is
   relation (1) of the remainder discovery; the weight `W = B^i` is lowered to
   the plan exactly as the derived exit arithmetic lowers it.
4. If the ledger is refused, the hand-written chain is kept and `Template` is
   recorded with the reason in the marker. P1 is **not** covered by the
   conservation certificate, so it stays `Template` and says so.

The 3 existing `derived_exit_facts`-driven exit arithmetic (XCII.178) is
untouched.

### The certificate the ledger reads (engine output, verbatim)

From `cargo test --offline --test xcii179_monomials_w
the_madd_discovery_returns_a_candidate_with_the_discovery_branch -- --nocapture`:

```
D_T F = C_k*W = B*C_{k+1}*W
generators: C_k*W
chosen: (-1)*C_k*W
G =  = C_k*W
I = Z_k + C_k*W = S_k
D_T I =  =
certificate D_T I = W*x1[x9]' + B*C_{k+1}*W = W*x1[x9] + W*nsum {k | k < N} (\k. (x11 k * x12 k)) + C_k*W
```

So `G = -W*C_k`, `I = Z + W*C - S`, and the certificate is `W*(per-pass)`.
`carrier_ledger_from_certificate` turns this into:

```
correction_coefficient = 1   ( = -chosen coefficient )
z_coefficient          = 1   ( invariant's Z )
sum_coefficient        = 1   ( -invariant's S, moved to P3's right-hand side )
weight                 = 2 EXP (64 * i)
```

These are pinned by `tests/xcii216_construction.rs::the_carrier_ledger_is_the_discovered_invariant`.

## 2. P1 and P3 construction, and whether P3 closed

- **P3** `B^i*C + (B^i*Zi + rest) = c + S`: **certificate-built**
  (`construction = discovered`). The certificate supplies the invariant's
  terms/coefficients/weight; relation (1) supplies the decomposition
  `Z(s1) = B^i*Zi + rest`; the conservation value `I(s1) = c` is the outer rule's
  hypothesis (H44). The emitted HOL text coincides with the previous template
  because the `madd` ledger is the same object the template spelled by hand — but
  it is now selected from the certificate (negative controls below).
- **P1** `A = C + Zi + D`: **template**. The frame certificate is the conservation
  transition, not the pointwise carrier decomposition, so P1 is not certificate-
  built and the marker says so.
- **P3 closed.** The 3-goal residual below no longer contains the P3 premise.

### Artifact identity (the only delta is the markers)

```
wc -c .bench/xcii214/verify/emitted.tactic .bench/xcii216/final/emitted.tactic
417094 .bench/xcii214/verify/emitted.tactic
417259 .bench/xcii216/final/emitted.tactic

sha256sum .bench/xcii214/verify/emitted.tactic .bench/xcii216/final/emitted.tactic
ad9f4e612c4834465ca319f2c609de74986e683d884c516bd8acdce92415c0ff  .bench/xcii214/verify/emitted.tactic
a157be3af7039526931455e8ed629488556a76e28940f53b518df8cc2097e7c5  .bench/xcii216/final/emitted.tactic
```

`a157be3a…` is `ad9f4e61…` plus the two markers. Removing the two marker
substrings from the new artifact reproduces the HEAD artifact exactly:

```
head_bytes 417077 new_bytes 417242 delta 165
stripped_equals_head True
head_sha ad9f4e612c4834465ca319f2c609de74986e683d884c516bd8acdce92415c0ff
new_sha a157be3af7039526931455e8ed629488556a76e28940f53b518df8cc2097e7c5
```

(The `head_bytes`/`new_bytes` there are Python **character** counts; `wc -c`
above gives the byte counts. The equality is exact.)

## 3. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          80           0          20          99
Swap:            125          31          94
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.00 total=1099332138
full avg10=0.00 avg60=0.00 avg300=0.00 total=1088680102
```

Immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          26          79           0          20          98
Swap:            125          32          93
some avg10=0.19 avg60=0.10 avg300=0.11 total=1100412460
full avg10=0.19 avg60=0.10 avg300=0.09 total=1089648052
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
```

Immediately before capture 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          27          78           0          20          98
Swap:            125          32          93
some avg10=0.00 avg60=0.00 avg300=0.06 total=1100422560
full avg10=0.00 avg60=0.00 avg300=0.05 total=1089658066
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
```

Available memory (~98 G) is far above 3× the 6 G cap; disk had 151 G free. Both
captures ran through `tools/cap.sh` at 6 G, one at a time, no other proof build
running. These are the only two capture runs.

## 4. Capture 1 — artifact identical, first observation

Command (the brief's command):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii216/final
```

Verbatim (tail):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii216/final/emitted.tactic bytes=417259 sha256=a157be3af7039526931455e8ed629488556a76e28940f53b518df8cc2097e7c5
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"707044ddafc1fb6cb85797cdf6126ee96c93f24077e61a45bb739aa3a0c00239","subgoals":3,"snapshot_sha256":"088d74c9cb682dcb956dae786db3dcffab6b94cb4e8430954e61477896bfcb8a","snapshot_bytes":12939,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2239259 rc=20 sampled_group_peak_rss_kb=134932 max_process_vmhwm_kb=130176
```

This run happened while the editor had reflowed `src/tools/emit.rs`; the artifact
is determined by the emitted text, and the reflow did not change it (same
`sha256`, confirmed after the splice in §6). It is archived under
`.bench/xcii216/capture1/`.

## 5. Capture 2 — final spliced tree (the reported capture)

Same command, after the source splice of §6 and a rebuild of `target/debug/emit`;
same workdir (`.bench/xcii216/final`). Verbatim (tail):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii216/final/emitted.tactic bytes=417259 sha256=a157be3af7039526931455e8ed629488556a76e28940f53b518df8cc2097e7c5
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"8e55b59674b2a0d0e4d69000ec80747fa671b1b0cffcb1387e8048947f4794e0","subgoals":3,"snapshot_sha256":"088d74c9cb682dcb956dae786db3dcffab6b94cb4e8430954e61477896bfcb8a","snapshot_bytes":12939,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=2242429 rc=20 sampled_group_peak_rss_kb=142532 max_process_vmhwm_kb=137684
```

`rc=20` is the residual exit code (not a compiler error). The snapshot is
`088d74c9…` (`12939` B), the same residual shape as the XCII.214/215 tree.

### `list-goals` (verbatim, first line of each goal)

```
GOALS 3
GOAL index=0 hypotheses=19 conclusion=forall i'. 0 <= i' /\ i' < MIN (i + 1) m - ((i + 1) - n) /\ ~(i' = MIN (i + 1) m - ((i + 1) - n)) /\ ~
GOAL index=1 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read
GOAL index=2 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read
```

PC targets (pre → post) per goal: index 0 `80 → 112`, index 1 `16 → 80`, index 2
`16 → 132`. So the residual is: index 0 the inner-body accumulator
(`forall i' …`), and indices 1/2 the two branch `ensures` obligations. **The P3
premise is not among them: it closed.**

## 6. Source splice (undoing an editor reflow)

The editor reflowed the whole of `src/tools/emit.rs` (a 1155/618-line diff). Per
`AGENTS.md`, HEAD was restored and the same changes spliced minimally with a
script that starts from `git show HEAD:src/tools/emit.rs` and replaces only:

1. the new helper block (inserted before the `XCII.161` doc comment),
2. the `// XCII.208` … `let p3 = …;` region, and
3. the carrier's final `format!`.

Final diff: `1 file changed, 249 insertions(+), 18 deletions(-)`. After the
splice and a rebuild, `target/debug/emit` reproduces
`sha256=a157be3a…` / `417259` B — identical to capture 1 — which is why capture 2
is the same artifact.

## 7. Why the "discovered" label is earned (negative controls)

`tests/xcii216_construction.rs` pins both directions:

- `the_carrier_ledger_is_the_discovered_invariant` — the real certificate yields
  the ledger `(1, 1, 1)`, weight `2 EXP (64 * i)`.
- `the_emitted_carrier_records_the_discovered_p3` — the tactic carries
  `(* carrier construction: discovered via D_T I = W*(pass) *)`, the P1 template
  marker, and P3's `W*C + (W*Zi + rest) = c + S`.
- `a_wrong_signed_generator_is_refused_to_the_template` — flipping the chosen
  coefficient to `+1` makes the ledger refuse, so it cannot be labelled
  discovered.
- `a_zero_certificate_is_refused_to_the_template` — a zero `D_T I` refuses with
  the reason.
- `a_certificate_without_a_symbolic_weight_is_refused_to_the_template` — no
  relation-(5) weight refuses.

The honest scope: the certificate selects the invariant's terms, coefficients and
weight (and hence P3's linear combination); relation (1) gives the decomposition;
the constant `c` is the outer rule's conservation hypothesis. The certificate does
not, by itself, prove the base value `I(s1) = c`; P3 is that hypothesis expanded
through the discovered ledger. The `madd` ledger happens to equal the hand-written
combination, so the emitted text is unchanged — the provenance, not the string, is
what the marker reports.

## 8. Validation

- `cargo test --offline` — passes (no `test result: FAILED`, no
  `error: test failed`).
- `cargo clippy --offline --all-targets -- -D warnings` — clean
  (`Finished … in 2.62s`, `rc=0`).
- `wc -c`/`sha256sum`/strip-and-compare as in §2.
- Two 6 G captures, both `Residual`/`subgoals:3`, snapshot `088d74c9…`.

## 9. Tree state

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
?? tests/xcii216_construction.rs
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change. `.bench/` artifacts are git-ignored.
