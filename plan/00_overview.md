# CUDD to Rust Translation - Project Overview

## Project Summary

**Source**: CUDD (Colorado University Decision Diagram) Library v3.0.0+
**Language**: C → Safe Rust
**Total Lines**: ~102,000 lines of C code
**License**: BSD-style (University of Colorado)

## What is CUDD?

CUDD is a widely-used library for manipulating decision diagrams:
- **BDDs** (Binary Decision Diagrams)
- **ADDs** (Algebraic Decision Diagrams)
- **ZDDs** (Zero-Suppressed BDDs)

It's used in formal verification, model checking, combinatorial optimization, and other applications requiring efficient representation of boolean functions and sets.

## Repository Structure

```
src_c/
├── cudd/      # Main CUDD library (~71,344 lines, 63 .c files, 2 .h files)
├── dddmp/     # Decision diagram dump/load (~12,987 lines, 14 .c files, 2 .h files)
├── st/        # Symbol table/hash table (~1,573 lines, 2 .c files, 1 .h file)
├── util/      # Utilities (~1,720 lines, 11 .c files, 2 .h files)
├── mtr/       # Multi-way tree (~1,527 lines, 3 .c files, 2 .h files)
├── epd/       # Extended precision double (~1,053 lines, 1 .c file, 2 .h files)
└── nanotrav/  # Example application (~9 .c files, 2 .h files)
```

## Module Overview

### 1. **st** - Symbol Table (Hash Table)
- Generic hash table implementation
- Used throughout CUDD for symbol lookups
- Simple, self-contained module
- **Priority**: High (foundation for other modules)

### 2. **epd** - Extended Precision Double
- Extended precision floating-point arithmetic
- Uses double for significand, int for exponent
- Relatively isolated module
- **Priority**: Medium (used in some CUDD operations)

### 3. **mtr** - Multi-way Tree
- Tree structure for variable grouping
- Used in group sifting (reordering algorithm)
- Depends only on standard library
- **Priority**: High (needed for main CUDD)

### 4. **util** - Utilities
- Memory allocation wrappers
- Sorting, timing, and misc utilities
- Foundation for other modules
- **Priority**: Highest (foundation)

### 5. **cudd** - Main CUDD Library
- Core BDD/ADD/ZDD operations
- Variable reordering algorithms
- Cache management
- Garbage collection
- Most complex module
- **Priority**: Core functionality

### 6. **dddmp** - Decision Diagram Dump/Load
- Serialization/deserialization
- File I/O for decision diagrams
- Depends on main CUDD library
- **Priority**: Lower (can be done after core)

### 7. **nanotrav** - Example Application
- FSM traversal example
- Testing/demonstration code
- **Priority**: Lowest (example only)

## Translation Goals

### Primary Goals
1. **Memory Safety**: Eliminate all undefined behavior through Rust's type system
2. **API Compatibility**: Maintain similar API structure for ease of adoption
3. **Performance**: Match or exceed C performance
4. **Maintainability**: Create idiomatic Rust code that's easier to maintain

### Safety Targets
- No unsafe pointer arithmetic
- No manual memory management bugs
- No use-after-free errors
- No buffer overflows
- Thread-safe by default where possible

## Key Challenges

1. **Complex pointer manipulation**: CUDD uses pointer tagging (complement bits in LSB)
2. **Manual memory management**: Custom allocators, reference counting, garbage collection
3. **Intrusive data structures**: Linked lists embedded in nodes
4. **Global state**: Manager structure with complex state
5. **C callbacks**: Function pointers for hooks, comparison functions
6. **Recursive algorithms**: Deep recursion with manual stack management
7. **Cache invalidation**: Complex caching with precise invalidation

## Estimated Effort

- **util, st, mtr, epd**: 2-3 weeks (foundational modules)
- **cudd core**: 8-12 weeks (main library translation)
- **dddmp**: 2-3 weeks (serialization)
- **Testing & validation**: 4-6 weeks (comprehensive testing)
- **Documentation**: 2-3 weeks (API docs, migration guide)

**Total Estimate**: 4-6 months for full translation with comprehensive testing

## Success Criteria

1. All core CUDD functionality translated to safe Rust
2. Pass all original CUDD test cases
3. Performance within 10% of original C implementation
4. Zero unsafe blocks in public API (unsafe only in well-documented internal code)
5. Comprehensive Rust documentation
6. Example programs demonstrating usage
