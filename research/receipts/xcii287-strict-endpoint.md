# XCII.287 — the strict-certified endpoint is a function of the certificate ledger

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Item:** T11.50.2.2 (make the first-class certificate record the basis of the pilot's
  `strict_certified_invariant_count`).
- **Deliverable:** an endpoint counter over observed certificate ledgers, with a self-test and a
  positive-control gate. **No pilot run was executed; coverage is unchanged at 254/898.**

## 1. What was wired

XCII.280 made the certificate record first-class:

- `emit --certificates-out <path>` writes a `tekmerion.certificate-ledger.v1` ledger;
- `capture_outcome --ledger-in <path> --observed-out <path>` fills each record's observed
  `adjudication` from the capture (`strict-closed`, `strict-failed`, `not-run`, `pending`,
  `unobservable`).

`tools/strict_endpoint.py` is the counter. Its only input is the observed ledger — no flags, no
tactic text, no log scraping, no task names:

```
python3 tools/strict_endpoint.py --target T \
    --ledger <observed.json> --control-ledger <control-observed.json>
```

Rules:

- a **strict-certified invariant** is a record whose `adjudication` is `strict-closed`; `pending`,
  `not-run`, `unobservable` and `strict-failed` are never counted;
- a target's count is valid only if its **noop-control ledger** contains at least one
  `strict-failed` record (the control must fire); otherwise the tool exits **3** and says
  `CONTROL_DID_NOT_FIRE`;
- the total is the sum of per-target counts and is never averaged or merged with the secondary
  `full_target_proved` endpoint.

## 2. Self-test (verbatim)

```
$ python3 tools/strict_endpoint.py --self-test
self-test ok counts only strict-closed
self-test ok strict-failed is not a certificate
self-test ok empty ledger is zero
self-test ok control fires on strict-failed
self-test ok control with only strict-closed does not fire
self-test ok control with only pending does not fire
self-test ok empty control does not fire
self-test ok evaluate count
self-test ok evaluate control
self-test ok bad schema refused
self-test ok: 10 cases
```

## 3. End-to-end on synthetic ledgers (no HOL)

```
$ python3 tools/strict_endpoint.py --target T --ledger /tmp/ep_led.json --control-ledger /tmp/ep_ctl.json
TARGET T
STRICT_CERTIFIED_INVARIANTS 2
CONTROL_FIRES yes
rc=0

$ python3 tools/strict_endpoint.py --target T --ledger /tmp/ep_led.json --control-ledger /tmp/ep_ctl_empty.json
TARGET T
STRICT_CERTIFIED_INVARIANTS 2
CONTROL_FIRES no
CONTROL_DID_NOT_FIRE: the noop control produced no strict-failed record; the primary count for this target is not a result
rc=3
```

The second run is the important one: a plausible-looking count of 2 is **not** reported as a
result when the control did not fire.

## 4. Pre-registration

`research/sealed/endpoint.json` gains an additive `implementation` block naming the ledger schema,
the counter, the counted/control adjudications and the control rule. The pre-registered
`primary_endpoint.metric`, `definition` and `success_criterion` are **unchanged**; the target set
and manifest digest are unchanged.

## 5. Why there is no pilot result here

The 12 sealed targets still refuse at construction, now with named mathematical gaps
(XCII.278/279): `divrem_const`, `muladd_const`, `div_exact`, `amont_lowdigits`, `const_pow_mod`,
`linear_minus`, `word_mod`, `pow_mod`, plus the route gaps for `ksqr`/`kmul`/`montredc`. No route
reaches a strict-wrapped certificate boundary, so no observed ledger exists for any target. The
counter is ready for the run; it is not a result.

Coverage remains **254/898**. No proof was run and no target was proved.
