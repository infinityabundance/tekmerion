# Superseded observation record

`refusal.json` in this directory is a **historical** record: the strict-admission
observation path refused on 2026-12-10 with `no-audited-answer-identity`, so no
bound observation existed at that time. It is preserved byte-for-byte because
the failure store cites it as provenance and because the research record must
keep historical failures rather than rewrite them.

It is **superseded** by `observation.json` in the same directory (and by
`bound-observation.json` for the current-artifact claim): the observation path
now admits, and `--admit-observation` returns `admitted 1` (XCII.478,
XCII.479). Do not read `refusal.json` as the current state.

- Historical refusal sha256: `f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063`
- Current observation: `observation.json` (written by `tools/re_adjudicate.py --current-artifact`)
