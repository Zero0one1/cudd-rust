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

## 2026-12-14 03:35 UTC: sub-audits merged, more fixes
- Fork "mflow" (ntrMflow, ntrShort, ntrHeap, ntrZddTest + callers; ~140 targeted runs): no port
  bugs; rediscovered the two getStateCube bugs; new: `-sink <directory>` (C fopen succeeds,
  fscanf EOF; port "Unable to open") -> fixed a19008a with golden pair sink_dir.
  Proposed new C defects: getStateCube reads uninitialised `c`/`state[i+1..]` on an empty/short
  sink file (ntr.c:1470, echo shows garbage); Bellman (ntrShort.c:291) stops at i < 2^vars so a
  counter whose longest shortest path is 2^vars-1 prints a spurious "Negative cycle" (C and
  port agree). Known: CD-117 (NULL results), CD-118 (neW[MAXLAYER]).
- ntr-fix ae79eac: nanotrav atof now converts hex floats like glibc strtod (-clip 0x1p-2 was 0
  in the port: clipping test skipped). Unit test values from glibc %a; golden pair clip_hex.
- Fork "ctests" (testcudd, testextra, golden runner, testobj/testmulti, testdddmp): 4 observable
  divergences fixed in 910fe1f (atoi saturation, testextra %d truncation, -g outside 0..9,
  perror text) with ctests/tests/regress_auditn.rs (C behaviour re-checked by hand).
  C UB documented only: testcudd `-d -` fclose(stdout) then writes (C loses 70 lines);
  uninitialised m/n when addRead fails early; testHamming Cudd_Ref(NULL) on a full pattern;
  testXor reads vars[nvars/2] with 0 vars; testdddmp sscanf "%d-%d" mismatch leaves vi0/vi1
  uninitialised. CD-121 (test_obj sed) already catalogued.
- Lexer state across the two networks (-second after '.end .model' on the same line): same.
- nanotrav golden 13/13 (release). Running `cargo test --workspace` (debug) for the gates.

## 2026-12-14 03:44 UTC
- testcudd -H -m (multiple Harwell matrices) and -m without -H: C vs Rust SAME under the ctests filter (Average distance / Cache used slots lines are address-dependent and already filtered). Closes the ctests fork's "-m not tested" gap.
- More BLIF cases (offset cover, mixed phases, 5-token latch, short/bad cube chars, bad output char, duplicate definition/input/output, .names with no cover): stdout/stderr/rc SAME; blif/mv/daVinci/ddcal dumps SAME after address canonicalisation, fact dumps byte-identical.
- Gates: cargo test --workspace (debug) 84 binaries, 368 passed, 0 failed, 60 ignored, exit 0; cargo build --workspace --all-targets 0 warnings; release build 0 warnings; nanotrav golden 13/13.
