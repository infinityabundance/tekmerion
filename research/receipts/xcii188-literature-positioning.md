# XCII.188 — literature and novelty positioning (T11.40.12.1–.3, T11.40.13.1–.2, T11.40.1.1)

**Status: the literature register, the frontier-positioning file, and the manifest-completeness
reporting rule are written. This is a documentation-only change; no source, test, `TODO.md`,
`coverage.csv` or HOL file is touched. No experimental advantage is claimed. Citations that could
not be independently re-checked are marked `verified: no`; entries 6 and 8 are marked `verified:
yes` from the orchestrator's verification, as instructed.**

Branch `staging` at `abf4cf6`. No branch created, nothing committed, nothing pushed.

---

## 1. Resources (`AGENTS.md` §7, §7a)

`free -g` at session start:

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          92           0          15         106
Swap:            125          22         103
```

`cat /proc/pressure/memory` at session start:

```
some avg10=0.00 avg60=0.09 avg300=0.39 total=1053213214
full avg10=0.00 avg60=0.08 avg300=0.37 total=1044589613
```

Disk:

```
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.1T  158G  88% /mnt/1tb_kingston
```

Available memory **106 GB**, far above 3× any cap; disk **158 GB** free, above the 3 GB floor.

**No heavy command was run.** This task is documentation only; no `cargo build`, `cargo test`,
kernel capture, or proof run was executed. Consequently there is **no** `cap.sh: group=…` line to
record, and no cap fired. (If a test had been run it would have used `tools/cap.sh 12G -- cargo test
--offline`.)

---

## 2. What was produced

### 2.1 `research/04-NOVELTY-REGISTER.md` — appended `## Table D` (T11.40.12.1–.3)

- Eight entries, each with an explicit `verified:` field:
  1. Gosper (1978) — `verified: no` (as cited in the 6 December review; title attributed).
  2. Karr (1981) / Schneider difference fields — `verified: no`.
  3. Bundy (1991), *The Use of Proof Plans to Sum Series* — `verified: no`.
  4. Ireland & Bundy (1996), *Productive Use of Failure in Inductive Proof* — `verified: no`.
  5. Craig (1957) interpolation — `verified: no` (standard reference stated, not re-checked).
  6. Humenberger, Jaroschek, Kovács (2017), DOI 10.1145/3087604.3087623, arXiv:1705.02863 — `verified: yes`.
  7. CryptoLine (2017) — `verified: no` (ePrint id unverified; title/authors not confirmed).
  8. Flatt, Coward, Willsey, Tatlock, Panchekha (2022), arXiv:2209.03398 — `verified: yes`.
- §D.2 separates **prior art** / **contribution hypothesis** / **not established** explicitly, and
  records that no advantage over the prior methods is established.
- §D.3 carries the `madd` contamination note.

### 2.2 `research/16-DSFB-FRONTIER-2026-12.md` — new (T11.40.13.1–.2)

- Capability matrix with all eight required rows, each marked measured / not measured.
- Five scoreboards kept separate: retrospective coverage (253/898, measured), independent synthesis
  (not established), unseen-code generalisation (not established), DSFB causal advantage (not
  established), executable assurance (partial).
- Honest verdict; the “no material move toward industrial autonomous proof synthesis” statement.
- Challenge **protocol** (unseen routine + specification, proof withheld, autonomous construction,
  lower cost), explicitly not a result.
- Contamination note citing `.bench/s2n-bignum-bench/s2n-bignum/arm/proofs/bignum_madd.ml:128`
  (and the x86 line 147).

### 2.3 `research/CLAIMS.md` — appended `## Manifest completeness (reporting rule)` (T11.40.1.1)

- Contains the exact sentence:
  > Completeness of an environment manifest is relative to its declared components, not proof of exhaustive system-dependency closure.
- Records the counts: logical library **6** hashed / complete; kernel **4** hashed / complete;
  execution environment **13** hashed + **3** declared unhashed / open.
- Source cited: `research/receipts/xcii168-observation-honesty.md` §4.4 (which reports the verbatim
  `manifest=library closure=complete hashed=6 …`, `manifest=kernel … hashed=4 …`,
  `manifest=execution closure=open hashed=13 unhashed=3 …` lines).

`CLAIMS.md` was chosen because it already carries claim discipline (“The five claims, separated” and
the Rule that one claim's status is not evidence for another).

---

## 3. Verification actually run (verbatim results)

Entry count in Table D (`D.1` bullets):

```
$ awk '/### D.1/{f=1;next}/### D.2/{f=0} f&&/^- \*\*/{c++} END{print c}' research/04-NOVELTY-REGISTER.md
8
```

`verified:` fields in Table D:

```
$ awk '/## Table D/{f=1} f&&/verified:/{print NR": "$0}' research/04-NOVELTY-REGISTER.md
141: … Gosper … verified: no (…)
143: … Karr/Schneider … verified: no (…)
145: … Bundy (1991) … verified: no (…)
147: … Ireland & Bundy (1996) … verified: no (…)
149: … Craig (1957) … verified: no (…)
151: … Humenberger et al. (2017) … verified: yes (DOI …; arXiv:1705.02863)
153: … CryptoLine (2017) … verified: no (…)
155: … Flatt et al. (2022) … verified: yes (arXiv:2209.03398)
```

Capability rows (8) and scoreboards (5) confirmed by reading the matrix:

```
$ awk '/## 1. Capability matrix/{f=1} /## 2. Five/{f=0} f&&/^\| /{print}' research/16-DSFB-FRONTIER-2026-12.md | grep -v '^| Capability\|^|---'
| Arithmetic structure compilation | **measured** | …
| Reusable mathematical foundations | **measured** | …
| Memory-semantic certification | **measured** | …
| Kernel integration | **measured** | …
| Certified theorem application | **measured, incomplete** | … 5 subgoals … 2 remain …
| Autonomous DSFB discovery | **not measured** | …
| Independent unseen-code synthesis | **not measured** | …
| DSFB comparative advantage | **not measured** | …
```

Manifest sentence present in `CLAIMS.md`:

```
$ grep -Fn 'Completeness of an environment manifest is relative to its declared components, not proof of' research/CLAIMS.md
322:> **Completeness of an environment manifest is relative to its declared components, not proof of
```

Grounding facts re-checked in the tree:

```
$ grep -rn '2 EXP (64 \* k) \* (2 EXP 64' .bench/s2n-bignum-bench/s2n-bignum/*/proofs/bignum_madd.ml
…/arm/proofs/bignum_madd.ml:128:          2 EXP (64 * k) * (2 EXP 64 * val(read X7 s) + val(read X6 s)) +
…/x86/proofs/bignum_madd.ml:147:          2 EXP (64 * k) * (2 EXP 64 * val(read R14 s) + val(read R13 s)) +
```

(The brief's `bignum_madd.ml:128` matches the **arm** proof; the x86 proof carries the analogous
expression at line 147. This is noted so the citation is not misread.)

---

## 4. Files changed (exactly)

```
 M research/04-NOVELTY-REGISTER.md      (appended Table D; 67 insertions)
 M research/CLAIMS.md                   (appended Manifest completeness section; 24 insertions)
?? research/16-DSFB-FRONTIER-2026-12.md (new)
?? research/receipts/xcii188-literature-positioning.md (this file, new)
```

No other path was modified. Source, tests, `TODO.md`, `coverage.csv`, `.bench/**` and HOL files were
not touched.

---

## 5. What was verified and what was not

**Verified:** all eight entries are present with explicit `verified:` fields; the three-way novelty
separation (prior art / hypothesis / not established) is present; the frontier file has the
capability matrix, five separate scoreboards, the verdict, the challenge protocol and the
contamination note; the manifest sentence is exact and appears in `CLAIMS.md` with the counts and the
XCII.168 source; the Harrison `2 EXP` expression exists at `arm/proofs/bignum_madd.ml:128`; the
`madd` residual history (5 subgoals; 3 discharged, 2 remain) is in `xcii150-madd-discharge.md`.

**Not verified (and marked so in the register):** the bibliographic details for Gosper (1978), Karr
(1981) / Schneider, Bundy (1991), Ireland & Bundy (1996), Craig (1957), and CryptoLine (2017),
including the review's CryptoLine ePrint id. No network lookup was performed. Entries 6 and 8 are
`verified: yes` on the orchestrator's authority, as instructed.

**Not measured:** every comparative/advantage statement. The receipt makes none.
