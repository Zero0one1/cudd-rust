# Journal: V-deduct (deductive verification feasibility study)

**Now:** APA helpers proved in Verus (add, subtract, short division, shift right, set-to-literal, compare; int division panic-free only). Next: handle encoding, hashes, Cudd_Random.

Append-only below. Times are `date -u`. Entries before 01:41 were written at 01:41 from the session log and commit times.

## 2026-12-14 ~01:25 UTC: plan
- Read COMMON.md and verif/REPORT.md (Kani: pure kernels verified bounded; the manager itself is intractable for CBMC, since one symbolic cuddUniqueInter step needs more than 8 GB).
- Tool preference: Verus. Fallback: Kani function contracts.
- Approach: Verus cannot run on the real `cudd` crate, because the code must sit inside `verus!{}` and the crate uses traits, I/O and so on. So: annotated copies in `cudd-rs/verif-deduct/src/`, plus `check_sync.py`, which erases the annotations and token-compares each copy with the port.

## 2026-12-14 01:31 UTC: Verus install
- Downloaded the release zip `verus-0.2026.12.06.d8ac11a-x86-linux.zip` (40 MB) to `.temp/tools/verus-dl/`. It bundles Z3 4.16.0.
- It needs rustc 1.100.1. I installed that into an isolated `RUSTUP_HOME=.temp/tools/rustup` (profile minimal), so the shared toolchains are untouched.
- Side effect: `rustup` self-updated the shared `~/.cargo/bin/rustup` from 1.29.1 to 1.29.3. This is harmless, but noted. Next time set `RUSTUP_UPDATE_ROOT`, or pass `--no-self-update`.
- The install took about 5 minutes in total. The smoke test passed.
- Also downloaded the matching Verus source to `.temp/tools/verus-src/`. I only use it to read the vstd specs and docs.

## 2026-12-14 01:33 UTC: probing what Verus accepts from the real code
- Accepted unchanged: `for i in (0..n).rev()`, `digits.max(0)`, slice `IndexMut`, `wrapping_*`, `as` casts, `isize` while loops, `break`/`return` inside loops.
- Obstacles:
  - `const DD_APA_MASK = DD_APA_BASE - 1` fails the overflow check, because Verus does not evaluate `1 << DD_APA_BITS` in another const. I worked around it by moving BASE into its own module with a bit-vector `broadcast` lemma and adding a module-level `broadcast use`. Putting them in the same module makes Verus report a definition cycle.
  - New mut-ref syntax: postconditions must say `final(x)` or `old(x)`.
  - Rev-iterator invariants go through `it.seq()` and `it.index()`, with `for i in it: ...`.
  - `bit_vector` proofs cannot mention `a[0]`; copy the value into a local first.
  - f64 is uninterpreted in Verus. So `c_double_to_uint` is `external_body` (trusted), and `apa_int_division` gets panic-freedom only.

## 2026-12-14 01:37 UTC: ApaAdd proved; first commit
- `bignum.rs` holds the spec: `val` is the big-endian value, `bpow(k) = 2^(32k)`, plus lemmas for prepend, append, split, bound, skip-zeros and first-diff.

## 2026-12-14 01:40 UTC: all APA targets done
- Proved: subtract (exact borrow semantics), short_division (`val(dividend) = val(q)*d + r`, `r < d`), shift_right (`2*val(b) + lsb(a) = val(a) + (in&1)*B^n`), set_to_literal, and compare (sign of the `val` difference, mixed lengths).
- `apa_int_division`: memory safety only.
- 66 obligations in about 4 s.
- `check_sync.py`: 15 items in sync. Its `--selftest` detects all 905 single-token mutations.
