# Module Dependencies and Translation Order

## Dependency Graph

```
                    ┌─────────────┐
                    │   nanotrav  │ (example app)
                    └──────┬──────┘
                           │
                    ┌──────▼──────┐
                    │    dddmp    │ (dump/load)
                    └──────┬──────┘
                           │
         ┌─────────────────┼─────────────────┐
         │                 │                 │
    ┌────▼────┐      ┌─────▼─────┐    ┌────▼────┐
    │   mtr   │      │   cudd    │    │   epd   │
    └────┬────┘      │  (main)   │    └────┬────┘
         │           └─────┬─────┘         │
         │                 │               │
         │           ┌─────▼─────┐         │
         │           │    st     │         │
         │           └─────┬─────┘         │
         │                 │               │
         └─────────────────┼───────────────┘
                           │
                     ┌─────▼─────┐
                     │   util    │ (foundation)
                     └───────────┘
```

## Module Details

### Layer 0: Foundation
- **util** - No dependencies except stdlib
  - Memory allocation wrappers
  - Timing utilities
  - Sorting utilities
  - String utilities

### Layer 1: Basic Data Structures
- **st** (Symbol Table) - Depends on: util
  - Hash table implementation
  - Generic key-value storage
  - Used for caching and lookups

- **epd** (Extended Precision Double) - Depends on: util (minimal)
  - Independent arithmetic module
  - Can be translated in parallel with st

- **mtr** (Multi-way Tree) - Depends on: util
  - Tree structure for variable grouping
  - Independent of other modules
  - Can be translated in parallel with st and epd

### Layer 2: Core Library
- **cudd** (Main Library) - Depends on: util, st, mtr, epd
  - Core BDD/ADD/ZDD algorithms
  - Variable reordering
  - Cache management
  - Garbage collection
  - This is the largest and most complex module

### Layer 3: Extensions
- **dddmp** (Serialization) - Depends on: cudd, util
  - Load/save decision diagrams
  - File I/O operations
  - Various format support

### Layer 4: Applications
- **nanotrav** (Example) - Depends on: cudd, dddmp
  - FSM traversal example
  - Testing application
  - Can be skipped in initial translation

## Translation Order

### Priority 1: Foundation (Week 1)
**Module**: util

**Why First**:
- No dependencies
- Used by all other modules
- Small and manageable (~1,720 lines)

**Key Components**:
- Memory allocation → Rust allocators
- Timing → `std::time`
- Sorting → `std::sort` or custom
- Error handling → Result types

**Deliverable**: `cudd-util` module

---

### Priority 2: Data Structures (Weeks 2-3)
**Modules**: st, mtr, epd (in parallel)

#### st (Symbol Table)
**Lines**: ~1,573
**Dependencies**: util

**Why Now**:
- Needed by cudd main library
- Self-contained hash table
- Good practice for Rust patterns

**Decision**: Use Rust's `HashMap` or implement custom?
- **Option A**: Wrap `std::collections::HashMap`
  - Pros: Fast, well-tested, idiomatic
  - Cons: Different performance characteristics
- **Option B**: Port C implementation
  - Pros: Identical behavior, performance
  - Cons: More work, less idiomatic

**Recommendation**: Start with Option A, consider Option B if performance issues arise.

#### mtr (Multi-way Tree)
**Lines**: ~1,527
**Dependencies**: util

**Why Now**:
- Needed for variable grouping in cudd
- Self-contained tree structure
- Can be done in parallel with st

**Key Structures**:
```rust
pub struct MtrNode {
    low: u32,
    size: u32,
    flags: MtrFlags,
    parent: Option<NodeId>,
    child: Option<NodeId>,
    younger_sibling: Option<NodeId>,
    elder_sibling: Option<NodeId>,
}
```

**Challenge**: Intrusive linked list → Safe Rust references
**Solution**: Use indices instead of pointers

#### epd (Extended Precision Double)
**Lines**: ~1,053
**Dependencies**: util (minimal)

**Why Now**:
- Independent module
- Can be done in parallel
- Used in some ADD operations

**Key Structure**:
```rust
pub struct EpDouble {
    type_: EpdType,  // NAN, INF, ZERO, or NORMAL
    exponent: i32,
    significand: f64,
}
```

**Challenge**: IEEE 754 edge cases
**Solution**: Carefully handle NaN, Inf, denormals

---

### Priority 3: Core CUDD (Weeks 4-14)
**Module**: cudd

**Lines**: ~71,344 (largest module!)
**Dependencies**: util, st, mtr, epd

**Sub-phases**:

#### Phase 3.1: Basic Infrastructure (Weeks 4-5)
- DdNode structure
- DdManager structure
- Unique table
- Reference counting
- Basic node creation/destruction

**Key Design Decisions**:
```rust
// Node representation
struct DdNode {
    index: u32,
    ref_count: u32,
    then_child: NodeRef,
    else_child: NodeRef,
}

// Manager as central coordinator
pub struct DdManager {
    nodes: Vec<DdNode>,
    unique_table: HashMap<NodeKey, NodeId>,
    cache: ComputedCache,
    constants: Constants,
    // ... many fields
}
```

#### Phase 3.2: BDD Operations (Weeks 6-8)
**Order of Implementation**:
1. Constants (zero, one)
2. Variable creation (`Cudd_bddIthVar`)
3. NOT operation (trivial with complement edges)
4. ITE operation (if-then-else - core operation)
5. AND operation (implemented via ITE)
6. OR operation (implemented via AND and NOT)
7. XOR, NAND, NOR, etc.
8. Cofactor operations
9. Quantification (Exist, Forall)
10. Composition

**Files to Translate** (in suggested order):
- `cuddAPI.c` - Manager initialization/destruction
- `cuddUtil.c` - Utility functions
- `cuddRef.c` - Reference counting
- `cuddTable.c` - Unique table management
- `cuddCache.c` - Cache management
- `cuddInit.c` - Initialization
- `cuddBddIte.c` - ITE operation (CORE!)
- `cuddBddAbs.c` - Quantification
- `cuddCompose.c` - Composition
- `cuddBddCof.c` - Cofactoring
- ... (many more)

#### Phase 3.3: Variable Reordering (Weeks 9-11)
**Files**:
- `cuddReorder.c` - Main reordering
- `cuddGroup.c` - Variable grouping
- `cuddSymmetry.c` - Symmetry detection
- `cuddInteract.c` - Variable interaction
- Plus algorithm-specific files (sift, window, etc.)

**Challenge**: Complex algorithms, many heuristics
**Approach**: Translate conservatively, optimize later

#### Phase 3.4: ADD Operations (Week 12)
**Files**:
- `cuddAddApply.c`
- `cuddAddFind.c`
- `cuddAddInv.c`
- `cuddAddWalsh.c`
- ... (ADD-specific operations)

#### Phase 3.5: ZDD Operations (Week 13)
**Files**:
- `cuddZddReord.c`
- `cuddZddSetop.c`
- `cuddZddFunc.c`
- ... (ZDD-specific operations)

#### Phase 3.6: Advanced Features (Week 14)
- Priority functions
- Hooks (callbacks)
- Custom reordering
- Statistics and debugging

---

### Priority 4: Serialization (Weeks 15-16)
**Module**: dddmp

**Lines**: ~12,987
**Dependencies**: cudd, util

**Why Later**:
- Not needed for core functionality
- Depends on complete cudd implementation
- Can use Rust's serde framework

**Approach**:
1. Define serializable representation
2. Implement format readers/writers
3. Maintain compatibility with C formats
4. Add Rust-native formats (bincode, JSON)

**Files**:
- `dddmpBinary.c` - Binary format
- `dddmpLoad.c` - Loading
- `dddmpLoadCnf.c` - CNF loading
- `dddmpNodeBdd.c` - BDD node I/O
- `dddmpNodeAdd.c` - ADD node I/O
- `dddmpStoreBdd.c` - BDD storage
- `dddmpStoreAdd.c` - ADD storage
- ... (more format handlers)

---

### Priority 5: Examples (Week 17+)
**Module**: nanotrav

**Optional**: Can be translated or replaced with Rust examples

**Alternative**: Create new Rust examples
- Simple BDD operations
- N-queens solver
- Boolean function manipulation
- Model checking examples

## Dependency Management in Rust

### Cargo.toml Structure

```toml
[package]
name = "cudd"
version = "4.0.0"
edition = "2021"

[dependencies]
# External dependencies
rustc-hash = "1.1"  # Fast hashing
typed-arena = "2.0"  # Arena allocator
thiserror = "1.0"   # Error handling

[dev-dependencies]
criterion = "0.5"   # Benchmarking
proptest = "1.0"    # Property-based testing

[features]
default = ["std"]
std = []
dddmp = []  # Optional serialization
statistics = []  # Optional statistics gathering
```

### Optional Features
- **std**: Standard library (can target no_std later)
- **dddmp**: Serialization support
- **statistics**: Detailed operation statistics
- **parallel**: Parallel operations (future)

## Build Strategy

### Incremental Builds
1. Start with minimal core
2. Add features incrementally
3. Test continuously
4. Keep builds fast

### Testing Strategy per Layer
- **util**: Unit tests for each function
- **st, mtr, epd**: Unit + integration tests
- **cudd**: Extensive unit, integration, and property tests
- **dddmp**: Format compatibility tests

### Continuous Integration
```yaml
# .github/workflows/ci.yml
name: CI
on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v2
      - uses: actions-rs/toolchain@v1
      - run: cargo test --all-features
      - run: cargo clippy -- -D warnings
      - run: cargo fmt -- --check
```

## Migration Path

### Phase 1: Side-by-side
- Keep C implementation
- Build Rust implementation in parallel
- Cross-validate outputs

### Phase 2: Rust Primary
- Use Rust as primary implementation
- Keep C for validation
- Performance comparison

### Phase 3: Rust Only
- Remove C dependency
- Full Rust ecosystem
- Native Rust tools and integrations

## Risk Mitigation

### Risk: Translation errors
**Mitigation**: Cross-validation with C implementation

### Risk: Performance regression
**Mitigation**: Continuous benchmarking, profile-guided optimization

### Risk: API incompatibility
**Mitigation**: Compatibility layer, comprehensive migration guide

### Risk: Missing edge cases
**Mitigation**: Extensive testing, fuzzing, property-based tests

### Risk: Memory management bugs
**Mitigation**: Rust's safety guarantees, careful unsafe review
