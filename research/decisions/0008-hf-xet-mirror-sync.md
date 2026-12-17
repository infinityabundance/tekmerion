# 0008 — Hugging Face Xet-backed mirror fallback after direct canonical push blocker

- **Status:** Accepted (user-directed fallback; amends decision 0003 only for the blocked HF sync path)
- **Date:** 2026-12-17
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (record drafted with agent assistance on 2026-12-17; no session identifier or model name is recorded in the repository for that drafting session)
- **Related decisions:** `research/decisions/0001-canonical-history-and-mirror-provenance.md` (canonical history definition and never-rewrite rule retained), `research/decisions/0003-hf-direct-canonical-sync.md` (direct canonical-ref target; mirror replay retired for the direct path), `research/decisions/0005-preloaded-mont-help-image.md`
- **Related receipt:** `research/receipts/xcii714-hf-xet-sync.md`

## Context

Decision 0001 forbids rewriting canonical history. Decision 0003 targeted direct
canonical refs on Hugging Face, but the historical 14.8 MiB non-LFS blob
`research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz` remains in
canonical history. A direct push of canonical `staging` was retried on
2026-12-17 with the Xet client configured and was still rejected by HF
pre-receive for that historical raw blob.

The user directed that Hugging Face be updated via Xet rather than left stale.
`git-xet` 0.2.1 is installed, the git LFS custom transfer is configured as
`lfs.customtransfer.xet.path = git-xet` with `args = transfer`, and the HF
Python environment also carries `hf_xet`.

## Decision

1. **Canonical refs remain unchanged and unrewritten.** Canonical `staging`
   stays the local/Gitea/Bitbucket history with canonical hashes. The
   never-rewrite-canonical rule of 0001 remains in force.
2. **HF staging is advanced fast-forward through the existing mirror history
   using Git LFS + the Xet custom transfer.** Starting from the last aligned HF
   mirror commit `374f0921…` (mirror of canonical `74e39b51…`, 1,532 commits),
   the 29 subsequent canonical commits through `cff7f13c…` were replayed
   individually onto the mirror with canonical subjects/dates/identity,
   normalised LFS pointers and the union mirror `.gitattributes` policy. The
   union preserves existing binary patterns (`*.gz`, `*.o`, `*.ots`, `*.bin`,
   `*.out`, `*.proof`, `*.xz`, `*.crate`), canonical future ML formats, and adds
   `*.image` for the Xet/LFS binary `research/dev-corpus/mont/mont_help.image`.
3. **Xet path evidence.** The first push uploaded 14 LFS objects (25 MB) through
   the configured custom transfer and then exposed the untracked `.image` file;
   after adding `*.image` and replaying cleanly from the backup, the push
   fast-forwarded `374f0921..6f62b503` successfully. HF `staging` is now
   `6f62b503…`, `main` is unchanged at `ee5e93b7…` (v0.5.6 snapshot), and HF
   has zero tags.
4. **No canonical map regeneration is claimed.** The historical map remains an
   audit artifact for its original range and is not rewritten; the new mirror
   mapping and the exact Xet fallback procedure are recorded in the receipt.
   Direct canonical sync remains blocked until a policy decision changes the
   historical-blob rule or HF grants an exemption.

## Consequences

- Hugging Face is current with the canonical development tree through
  `cff7f13c…` (via mirror commit `6f62b503…`), rather than stale at
  `374f0921…`.
- Canonical hashes and receipts remain unchanged; HF mirror hashes continue to
  differ by the documented mirror filters (LFS pointers, excluded historical
  `.xz` blob, union `.gitattributes`).
- Future updates can use the same Xet-backed fast-forward replay; a proper
  reusable sync tool and policy decision are still desirable for direct
  canonical-ref convergence.
