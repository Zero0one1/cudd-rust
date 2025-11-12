# CUDD to Rust Translation Project

Translating the CUDD (Colorado University Decision Diagram) library from C to safe Rust.

## Current Status

**Phase 1: COMPLETE ✅**
- **Build Status**: ✅ Successful
- **Test Status**: ✅ 47/47 tests passing (100%)
- **Progress**: ~35-40% of total project
- **Timeline**: On schedule or ahead

## Overview

- **Original Code**: ~60k lines of C
- **Translated So Far**: ~10k lines C → ~2.9k lines Rust (73% reduction)
- **Timeline**: 6 months with 1-2 developers
- **Approach**: Safe Rust first, zero unsafe in public API

## Completed Modules

- ✅ `util/` - Timing, memory tracking, sorting (350 lines)
- ✅ `st/` - Symbol table/hash table (180 lines)
- ✅ `mtr/` - Multi-way tree for variable grouping (400 lines)
- ✅ `epd/` - Extended precision arithmetic (450 lines)
- ✅ `cudd/` - Core BDD operations (1,500 lines)
  - Node representation with safe pointer tagging
  - Manager with arena allocation
  - Unique table for canonicalization
  - Computed cache with generation-based invalidation
  - 18 BDD operations (ITE, AND, OR, XOR, quantification, etc.)

## Next Steps

See `plan/NEXT_STEPS.md` for detailed roadmap.

**Immediate priorities:**
1. Complete remaining Week 13-14 operations (6 operations, ~1-2 days)
2. Implement ADD operations (Week 15-16, ~5-7 days)
3. Implement ZDD operations (Week 17, ~4-5 days)
4. Variable reordering algorithms (Week 18-19)

## Documentation

- `plan/README.md` - Documentation hub
- `plan/SUMMARY.md` - Executive summary
- `plan/NEXT_STEPS.md` - Current status and next actions
- `plan/trans_report/REPORT_s00.md` - Phase 1 translation report
- `plan/trans_review/REVIEW_s00.md` - Phase 1 review
- `plan/00_overview.md` through `plan/06_roadmap.md` - Comprehensive planning docs

## Project Structure

```
cudd/
├── src_c/              # Original C CUDD source
├── trans_rs/           # Rust translation
│   ├── src/
│   │   ├── util/      # Utility modules
│   │   ├── st/        # Symbol table
│   │   ├── mtr/       # Multi-way tree
│   │   ├── epd/       # Extended precision
│   │   └── cudd/      # Core CUDD (BDD/ADD/ZDD)
│   ├── examples/      # Example programs
│   └── tests/         # Integration tests
└── plan/              # Planning and documentation

```

## Building and Testing

```bash
cd trans_rs
cargo build
cargo test
cargo run --example simple_bdd
```

## Key Achievements

1. **100% Safe Rust** - No unsafe code in public API
2. **100% Test Pass Rate** - All 47 tests passing
3. **73% Code Reduction** - Much more concise than C
4. **Better Design** - Generation-based cache is O(1) vs O(n) in C
5. **Memory Safety** - Guaranteed by Rust's type system

## Translation Approach

1. ✅ **Planning Phase** - Comprehensive documentation (complete)
2. ✅ **Phase 1** - Foundation and core BDD operations (complete)
3. 🔄 **Phase 2** - ADD operations (in progress)
4. ⏳ **Phase 3** - ZDD operations (upcoming)
5. ⏳ **Phase 4** - Variable reordering (upcoming)
6. ⏳ **Phase 5** - Serialization and polish (upcoming)

## References

- Original CUDD: http://vlsi.colorado.edu/~fabio/CUDD/
- Bryant (1986) - "Graph-Based Algorithms for Boolean Function Manipulation"
- Rust translation documentation in `plan/` directory