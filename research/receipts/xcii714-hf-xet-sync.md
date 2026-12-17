# XCII.714 — Hugging Face Xet-backed mirror sync (T11.113.9)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Canonical base/replayed HEAD:** `cff7f13cbc9c4bea80f6ae2c9e7a0454247daf6c`
- **Previous HF staging:** `374f0921241d39ea7315315a9ccb3886ea5a1ebd`
- **New HF staging:** `6f62b503594645ea6799a96ff0af7a92844d0109`
- **HF main (unchanged):** `ee5e93b760dab4428a40de8e497f8d9b6e71aa3c`
- **Deliverable:** update Hugging Face through the installed Xet/LFS path after the
  direct canonical push remained blocked by the historical 14.8 MiB raw blob.

## 1. Xet tooling and direct-push retry

```text
$ which git-xet hf
/home/one/.local/bin/git-xet
/home/one/.local/bin/hf
$ git-xet --version
git-xet 0.2.1
$ git config --global --list | grep -E 'xet|lfs'
lfs.customtransfer.xet.path=git-xet
lfs.customtransfer.xet.args=transfer
lfs.customtransfer.xet.concurrent=true
lfs.concurrenttransfers=3
```

The HF Python environment has `huggingface_hub 2.7.0` and `hf_xet` installed.
The canonical direct push was retried with `git-xet` configured:

```text
$ GIT_TERMINAL_PROMPT=0 timeout 1200 git push \
    --force-with-lease=refs/heads/staging:374f0921241d39ea7315315a9ccb3886ea5a1ebd \
    huggingface staging:refs/heads/staging
...
remote: Your push was rejected because it contains files larger than 10 MiB.
remote: Please use https://git-lfs.github.com/ to store large files.
remote: Offending files:
remote:   - research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz (ref: refs/heads/staging)
error: failed to push some refs to 'https://huggingface.co/riaandebeer/tekmerion'
push_rc=1
```

The historical raw blob is still in canonical history, so direct canonical
refs remain blocked; the Xet path was used on the existing mirror history.

## 2. Mirror alignment and Xet-backed replay

The mirror clone `/tmp/hf-rebuild2` was aligned one-to-one with canonical
`staging` through canonical `74e39b51…` (mirror `374f0921…`): 1,532 commits in
each history before the replay, with 29 canonical commits outstanding
(`74e39b51..cff7f13c`). Union mirror `.gitattributes` tracks the existing
binary extensions plus canonical future ML formats and adds `*.image`:

```text
*.gz *.o *.ots *.bin *.out *.proof *.xz *.crate  filter=lfs
*.safetensors *.gguf *.parquet *.arrow *.pt *.pth *.onnx filter=lfs
*.image filter=lfs diff=lfs merge=lfs -text
```

The 29 commits were replayed individually onto mirror `374f0921…` with canonical
subjects/dates and Riaan de Beer identity, preserving the mirror `.gitattributes`
union and applying `git add -A` so git-lfs moves tracked binary blobs to
pointers. The first push attempt uploaded LFS objects but HF rejected the new
untracked `.image` binary:

```text
Uploading LFS objects: 100% (14/14), 25 MB | 1.4 MB/s, done.
remote: Your push was rejected because it contains binary files.
remote: Please use https://huggingface.co/docs/hub/xet to store binary files.
remote: Offending files:
remote:   - research/dev-corpus/mont/mont_help.image (ref: refs/heads/staging)
```

After adding `*.image` to the mirror `.gitattributes` and replaying cleanly from
backup `374f0921…`, the image is an LFS/Xet pointer:

```text
$ git -C /tmp/hf-rebuild2 ls-files -s research/dev-corpus/mont/mont_help.image
100644 efca620e5d8eb68ba8a5ce5fd301320374c4e421 0	research/dev-corpus/mont/mont_help.image
$ git -C /tmp/hf-rebuild2 show HEAD:research/dev-corpus/mont/mont_help.image | head -c 80
version https://git-lfs.github.com/spec/v1
oid sha256:34b5c7adf78fb81188cee35c280...
$ git -C /tmp/hf-rebuild2 lfs ls-files | grep mont_help.image
34b5c7adf7 * research/dev-corpus/mont/mont_help.image
```

Mirror head after replay: `486d4574…` initially, then `6f62b503…` after the
clean replay with `*.image`; the mirror status was clean before push.

## 3. Successful Xet/LFS push and verification

```text
$ GIT_TERMINAL_PROMPT=0 timeout 1200 git -C /tmp/hf-rebuild2 push hf staging:refs/heads/staging
To https://huggingface.co/riaandebeer/tekmerion
   374f0921..6f62b503  staging -> staging
push_rc=0
```

Remote verification:

```text
$ git ls-remote --heads huggingface
ee5e93b760dab4428a40de8e497f8d9b6e71aa3c	refs/heads/main
6f62b503594645ea6799a96ff0af7a92844d0109	refs/heads/staging
$ git ls-remote --tags huggingface
(no output; zero tags)
$ python3 ... urllib ... /api/models/riaandebeer/tekmerion/refs
{"tags":[],"branches":[{"name":"staging","ref":"refs/heads/staging","targetCommit":"6f62b503594645ea..."} ...]}
```

The HF raw endpoint returns the newly mirrored receipt:

```text
https://huggingface.co/riaandebeer/tekmerion/raw/staging/research/receipts/xcii713-carry-bound-canonical-relational.md
HTTP 200, 25,234 bytes, begins "# XCII.713 — obstruction-directed carry-bound..."
```

## 4. Honest limits

- Canonical history was not rewritten; canonical `staging` remains
  `cff7f13c…` and Gitea/Bitbucket remain canonical.
- HF staging is the fast-forwarded deterministic mirror history
  (`6f62b503…`), not a canonical-hash ref; the historical raw blob blocker for
  direct canonical push remains open and requires a human policy decision
  (canonical rewrite or HF exemption).
- HF `main` remains the published v0.5.6 snapshot `ee5e93b7…`; no new release or
  tag was created.
- The historical `research/hf-mirror-map.json` was not regenerated; decision 0003
  declared it historical, and this fallback is recorded in decision 0008 and
  this receipt.
- 29 canonical commits were replayed; the receipt and decision-record commit
  that follow this receipt are mirrored as subsequent fast-forward commits so
  HF staging tracks the canonical documentation state.
