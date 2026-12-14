# Journal: CATFIX (apply the upstream agents' corrections to the C defect catalogue)

**What:** fold the corrections found by UPSTREAM-A/B/C (journals upstream-{a,b,c}.md, upstream_reports/README.md)
into `C_DEFECTS.md` / `C_DEFECTS_R2.md`; add "Upstream report" links; recount; add the issues "seen while writing,
not reported" as CD-152 onwards. Brief: `.temp/briefs/CATFIX.md`. Branch trans-v2-catfix. Scratch: `.temp/scratch-catfix/`.
**Where up to:** see the latest entry at the bottom.

## 2026-12-14 10:28 UTC start
- Machine diff of README index vs catalogue tables (scratch-catfix/cmp.py): severities differ only for CD-027 and
  CD-103 (index medium, catalogue low); CD-029 and CD-044 reports suggest a raise but keep the catalogue value in the
  index. Evidence differs for CD-044 (partly), 071, 088, 089, 103, 118, 140 (reproduced now); 092/120 stay source-only.
  No report: CD-042, 111, 148, 150 (not reproduced), 131 (duplicate).
- Corrections to apply (journals): A 13 items (002 003 004 011 013 014 017 023 027 029 032 039 044, + 046 site :1571);
  B (052 056 060 064 070 071 072 073 075 084 087 088 089 091 096 098); C (103 117 118 120 121 127 136 140 143 151).
- New ids planned: CD-152 EpdNormalize subnormals; 153 EpdGetString(NaN); 154 addResidue `&&`; 155 DebugCheck
  debugFindParent segfault; 156 dddmpLoadCnf.c:1070 frees caller's variable; 157 DisplayBinary file not closed;
  158 make install headers; 159 DD_NON_CONSTANT not public; 160 testdddmp 80-char file names; 161 nanotrav -f
  without file prints (null); 162 checkSymmInfo lower > 0 (unverified); 163 ANNEALING 1 var + group of 2 (unverified).
  Not new: CNF mode 1 cube leak = CD-098 (already in its title); ADD store failure path = CD-103 missed site;
  CD-046 nested read :1571 = CD-046 missed site.
- Plan: two forks reproduce CD-152..157 and CD-158..163 (entries into scratch, repros into c_defects/repro);
  I edit the catalogue entries meanwhile.

## 2026-12-14 10:58 UTC corrections applied (commits ec58024..), F1 done
- Upstream-report line added to all 151 entries (146 links; 042/111/148/150 not reproduced, 131 duplicate).
- Entries corrected: A (002 003 004 011 013 014 017 023 027 029 032 039 044 046), B (052 056 060 064 070 071 072
  073 075 084 087 088 089 091 096 098), C (103 117 118 120 121 127 136 140 143 151); tables follow.
- Status: 071 088 089 103 118 140(memset) -> VERIFIED (reproducers named in the upstream reports, not copied to
  c_defects/repro). Severity: 027 low->medium, 029 medium->high, 044 low->medium, 103 low->medium. Category:
  027 UB->wrong result, 032 doc mismatch->wrong result. Totals before new ids: 150 = 144 V / 2 SO / 4 NR;
  16 high / 46 medium / 88 low (scratch-catfix/count.py).
- Inconsistency kept: upstream README index still lists CD-029 medium and CD-044 low (its reports suggest the
  raise), so README says 15/46/85 while the catalogue now has 16 high.
- F1: CD-152..157 all VERIFIED, 6 reproducers PASS (re-run by me: 6/6).

## 2026-12-14 10:39 UTC DONE
- (Timestamp note: the entry above headed "10:58" was written at about 10:33; the clock was misread.)
- F2: CD-158 (install headers), 159 (DD_NON_CONSTANT not public), 160 (testdddmp 80-char names), 162 (checkSymmInfo,
  performance only) VERIFIED; CD-161 DUPLICATE of CD-119 (missed `-f` site), CD-163 DUPLICATE of CD-132; all 6 repros
  PASS (re-run by me). Merged into C_DEFECTS_R2.md "Round 3"; CD-119/CD-132/CD-021 cross-referenced.
- Final totals: 160 defects = 154 VERIFIED / 2 SOURCE-ONLY (092, 120) / 4 NOT REPRODUCED (042, 111, 148, 150);
  16 high / 47 medium / 97 low; categories 44 wrong result, 29 crash, 32 memory safety, 15 doc, 11 UB, 9 accounting,
  11 ref leak, 4 nondeterminism, 5 other. Changelog at the top of C_DEFECTS.md; table column check clean.
- Extra fix found by a location diff (scratch-catfix/loc.py): CD-077's dispatch is in zddReorderChildren
  (cuddZddGroup.c:445-457). Other report-vs-catalogue location differences checked and consistent.
- Not done: the reproducers of the six newly VERIFIED round-1/2 entries live in upstream_reports/ and were not copied
  into c_defects/repro (several need a patched lib, --wrap=malloc or an ASan nanotrav).
- Cleanup queued: review_queue/catfix-scratch-cleanup.py (16 MB). No cargo builds were made.
