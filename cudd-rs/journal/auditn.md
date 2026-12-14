# AUDITN journal: side-by-side audit of nanotrav + ported C test programs

Status line (keep current): audit in progress; scope = nanotrav (bnet, main, ntr, mflow, short, heap,
zddtest, bddtest) and ctests (testcudd, testextra) + obj tests. Scratch: .temp/scratch-auditn/.

## 2026-12-14 03:20 UTC: start
- Read COMMON.md, PENDING_FIXES.md, DESIGN.md. Worktree at origin/trans-v2 29083ec.
- Plan: (1) bnet.c vs bnet.rs line by line (tokeniser, continuation, .names, .latch, .exdc,
  errors); (2) main.c option parsing + order files; (3) ntr.c traversal/closure/envelope,
  print formats; (4) ntrMflow/ntrShort/ntrHeap; (5) ctests vs testcudd.c/testextra.c, obj tests.
  Each suspected divergence gets a minimal reproducer run through C cbuild/nanotrav/nanotrav and
  the Rust binary.
- chkMterm.c has no Rust counterpart found by grep (to check: is it used by main.c?).

## 2026-12-14 03:40 UTC: bnet/main/ntr audited; first fix
- bnet.c (ReadNetwork, readString/readList, Print, BuildNodeBDD, exor/mux, ReadOrder, PrintOrder,
  bddDump/ArrayDump, level/DFS order) and main.c (main, ntrReadOptions, options file, readLine,
  startCudd, reorder, ntrReadTree) compared line by line: faithful. ~45 targeted C-vs-Rust runs
  (scratch-auditn/bnet/cmp.sh): .exdc, .wire_load_slope, continuation, '.model .inputs', no .end,
  unknown directive, constants, short cube lines, bad latch, comments, CRLF, empty .inputs,
  undriven output, latch-PO overlap dumps (all 6 formats, modulo addresses), order-file errors,
  -f option files, -clip/-dctest/-second/-verify/-sign/-part/-closure/-envelope/-scc/-from */
  -groupnsps/-store/-node/-local/-nobuild/-tree/-delta/-progress: identical.
- ntr.c audited (buildDDs, buildTR, Trav, SCC, Closure, TransitiveClosure, initState,
  getStateCube, Envelope, maxflow wrapper, image/preimage, chooseFrom, latch deps, eliminate deps,
  quantification schedule): faithful except Ntr_getStateCube:
  * ntr-fix: '\v' is white space for fscanf("%1s") (port used is_ascii_whitespace);
  * ntr-fix: a NUL byte passes strchr("012xX-", c) in C (port rejected it).
  Regression golden pairs: nanotrav/tests/regress_auditn.rs + tests/data/sink_{vt,nul}{,.out};
  both fail before the fix, pass after.
- C UB noted (not port bugs): Bnet_ReadNetwork reads freed savestring after .inputs/.outputs/.exdc
  (line 405); missing option value -> C segfault (port: usage error); cyclic network -> both crash
  (stack overflow); -f leaves argv[0] uninitialised.
