> Copy of a 2026-12-14 agent brief (originally in `.temp/briefs/`). Paths under `.temp/` refer to scratch that no longer
> exists; the shared rules are in `AGENT_BRIEF_COMMON.md` (was `.temp/briefs/COMMON.md`).

# Brief: make the upstream reports understandable to undergraduates (PRIMER, PLAIN-A/B/C)

Follow the hard rules in `/utils/trans_proj/.temp/briefs/COMMON.md` (no rm/kill, review queue, scratch only in
`.temp/scratch-<agent>/`, journal `cudd-rs/journal/<agent>.md`, small commits ending with
`Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, never push, quoted heredocs, timeouts,
**commit at least every 10 files**). Never contact external services.

## The user's request (verbatim)
"Make them easy to understand; give a context of cudd also. Think as undergrads w/o backgrounds can get it."

"Them" = the 146 draft bug reports in `cudd-rs/upstream_reports/CD-*.md` (index: `README.md` there).
Reader: a computer-science undergraduate who knows C and basic data structures (hash tables, trees,
pointers, malloc) but has never heard of BDDs or CUDD. The reports must stay correct and keep every
technical section the maintainers need.

## PRIMER agent: write `cudd-rs/upstream_reports/PRIMER.md`
A plain-language introduction, about 250-450 lines, with these exact anchors (as `<a id="..."></a>`
before each heading) so the report agents can link to them while you write:
`what-is-cudd`, `history-and-versions`, `bdd`, `add`, `zdd`, `nodes-and-edges`, `complement-edges`,
`variable-order`, `manager`, `unique-table`, `canonicity`, `constants`, `computed-table`, `ite-and-apply`,
`cofactor`, `quantification`, `minterm-count`, `reference-counting`, `dead-nodes`, `garbage-collection`,
`dynamic-reordering`, `sifting`, `variable-groups`, `extended-precision` (EPD/APA), `dddmp`, `cnf`,
`nanotrav`, `mtr`, `st`, `cpp-wrapper`, `failure-paths` (out-of-memory, timeouts, termination callbacks),
`undefined-behaviour-and-sanitizers`, `make-check`, `how-to-read-a-report`.
Content: what CUDD is and who uses it (model checking, synthesis, verification tools), its history
(Fabio Somenzi, University of Colorado; 3.0.0 in 2015; the `ivmai/cudd` mirror; the `cuddorg` GitHub
organisation since 2025 with a `4.0.0` branch: check `src_c/README.md`; don't browse the web), small
worked examples (e.g. the BDD of `x AND y`, a 3-variable example with a picture in ASCII), and for each
internal concept *why it exists* and *what goes wrong when it is violated* (this is what the reports are
about). Plain short sentences, define every term at first use, no jargon without explanation. Point to the
source file in `src_c/cudd/` where each concept lives. Accuracy matters: check claims against `src_c`.
Then update `cudd-rs/upstream_reports/README.md` only by inserting, right after its first paragraph, a short
"New to CUDD? Read PRIMER.md first" paragraph (2-3 lines). Don't touch anything else in README.md.

## PLAIN-A/B/C agents: add a plain-language section to each report in your range
For every `CD-NNN.md` in your range, insert right after the header table:

```
## In plain words
<4-8 sentences for an undergraduate: what this part of CUDD is for (one sentence of context), what goes
wrong, a tiny concrete example if it helps, and why it matters to a user (wrong answer? crash? memory
leak? only on out-of-memory?). Link each CUDD concept to the primer at first use, e.g.
[computed table](PRIMER.md#computed-table).>

**Who is affected:** <one line: which callers/situations trigger it, how likely in practice>.
```

Rules:
- Don't change any other section, numbers, outputs, diffs or the table. Only fix a typo or an unclear
  sentence elsewhere if it is plainly wrong (say so in your journal).
- Be accurate: read the report's Analysis and the C code before simplifying. Simplify, never distort.
  If the report says "only on allocation failure" or "only with a sanitizer", say that plainly.
- No hype ("critical", "catastrophic") beyond the severity in the table. No mention of Rust, agents, our
  port, P-ids.
- Use only the anchors listed above. The PRIMER agent writes PRIMER.md in parallel; don't wait for it.
- Commit every ~10 reports. Final reply: count done, any report you found unclear or wrong (with why).
