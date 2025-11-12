# Translation Strategy

## Overall Approach

We will follow a **bottom-up, incremental translation** strategy:
1. Translate foundational modules first (util, st, mtr, epd)
2. Build and test each module independently
3. Translate core CUDD with dependencies available
4. Continuous testing and validation
5. Optimize performance after correctness is established

## Translation Philosophy

### Safe Rust First
- Start with 100% safe Rust
- Introduce `unsafe` only when necessary and well-justified
- Each `unsafe` block must have detailed safety comments
- Prefer performance tradeoffs for safety when in doubt

### Modern Rust Idioms
- Use `Result<T, E>` instead of error codes
- Use `Option<T>` instead of NULL pointers
- Use `Vec<T>` and `Box<T>` instead of manual allocation
- Use traits instead of function pointers where appropriate
- Use iterator patterns instead of manual loops

### API Design Principles
1. **Type Safety**: Encode invariants in types
2. **Ownership Clarity**: Clear ownership of nodes and managers
3. **Error Handling**: Explicit error types and handling
4. **Documentation**: Every public item documented
5. **Testing**: Unit tests for every module

## Translation Phases

### Phase 1: Foundation Modules (Weeks 1-3)

**Modules**: util, st, mtr, epd

**Approach**:
- Translate util first (memory utilities → Rust allocators)
- Symbol table (st) as Rust HashMap wrapper or custom implementation
- Multi-way tree (mtr) with safe Rust references
- Extended precision (epd) as a Rust struct with operations

**Deliverables**:
- `cudd-util` crate
- `cudd-st` crate (or integrated into main crate)
- `cudd-mtr` crate
- `cudd-epd` crate
- Unit tests for each

### Phase 2: Core Data Structures (Weeks 4-6)

**Focus**: DdNode, DdManager, reference counting

**Approach**:
- Design safe abstractions for DdNode
- Implement smart pointers for node management
- Handle complement edges safely
- Design DdManager as the main interface

**Key Decisions**:
```rust
// Node representation
struct DdNode {
    index: u32,
    // Safe representation of children with complement bits
    then_child: NodeRef,
    else_child: NodeRef,
}

// Manager owns all nodes
pub struct DdManager {
    // Arena allocator for nodes
    nodes: Arena<DdNode>,
    // Unique table
    unique_table: HashMap<NodeKey, NodeId>,
    // Cache for computed results
    cache: Cache,
}

// Safe reference to node
pub struct NodeRef {
    id: NodeId,
    complemented: bool,
}
```

### Phase 3: Core Operations (Weeks 7-10)

**Focus**: BDD operations (AND, OR, ITE, etc.)

**Approach**:
- Implement basic operations one by one
- Implement caching mechanism
- Reference counting and garbage collection
- Test each operation thoroughly

**Order**:
1. Constant nodes (zero, one)
2. Variable creation
3. Basic logic operations (AND, OR, NOT)
4. ITE (if-then-else) operation
5. Exist/Forall quantification
6. Composition and substitution

### Phase 4: Advanced Features (Weeks 11-14)

**Focus**: Reordering, ADDs, ZDDs

**Approach**:
- Variable reordering algorithms
- ADD operations
- ZDD operations
- Optimization and performance tuning

### Phase 5: Serialization (Weeks 15-16)

**Focus**: dddmp module

**Approach**:
- Implement serialization using serde
- File I/O with Rust's std::fs
- Backward compatibility with CUDD formats

### Phase 6: Testing & Validation (Weeks 17-20)

**Focus**: Comprehensive testing

**Activities**:
- Port all CUDD test cases
- Create additional edge case tests
- Performance benchmarking
- Fuzzing for robustness
- Memory leak detection

### Phase 7: Documentation (Weeks 21-22)

**Focus**: Documentation and examples

**Deliverables**:
- API documentation (rustdoc)
- Migration guide from C to Rust
- Tutorial and examples
- Performance comparison report

## Memory Management Strategy

### Problem
CUDD uses:
- Manual memory allocation
- Reference counting
- Garbage collection
- Custom memory pools
- Pointer tagging (complement bits)

### Solution

#### 1. Arena Allocation
```rust
use typed_arena::Arena;

pub struct DdManager {
    // All nodes allocated in arena
    // Provides fast allocation and bulk deallocation
    node_arena: Arena<DdNode>,
}
```

#### 2. Indexed References
Instead of raw pointers, use indices:
```rust
// Safe, non-nullable reference
#[derive(Copy, Clone, Debug)]
pub struct NodeId(u32);

// With complement bit encoded separately
pub struct NodeRef {
    id: NodeId,
    complemented: bool,
}
```

#### 3. Reference Counting
```rust
struct DdNode {
    index: u32,
    ref_count: AtomicU32,  // Thread-safe reference counting
    then_child: NodeRef,
    else_child: NodeRef,
}

impl DdManager {
    pub fn ref_node(&mut self, node: NodeRef) {
        // Increment reference count
    }

    pub fn deref_node(&mut self, node: NodeRef) {
        // Decrement and potentially garbage collect
    }
}
```

#### 4. Garbage Collection
```rust
impl DdManager {
    pub fn garbage_collect(&mut self) {
        // Mark-and-sweep or reference counting GC
        // Safe because we own all nodes
    }
}
```

## Pointer Tagging Strategy

CUDD uses the LSB of pointers to store the complement bit. In Rust:

```rust
// C code:
// #define Cudd_Not(node) ((DdNode *)((uintptr_t)(node) ^ 1))
// #define Cudd_Regular(node) ((DdNode *)((uintptr_t)(node) & ~1))

// Rust equivalent - type safe:
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NodeRef {
    id: NodeId,
    complemented: bool,
}

impl NodeRef {
    pub fn complement(self) -> Self {
        Self {
            id: self.id,
            complemented: !self.complemented,
        }
    }

    pub fn is_complemented(self) -> bool {
        self.complemented
    }

    pub fn regular(self) -> Self {
        Self {
            id: self.id,
            complemented: false,
        }
    }
}
```

## Error Handling Strategy

### C Pattern
```c
DdNode* Cudd_bddAnd(DdManager *dd, DdNode *f, DdNode *g) {
    // Returns NULL on error
    if (out_of_memory) return NULL;
    return result;
}
```

### Rust Pattern
```rust
#[derive(Debug, Clone)]
pub enum CuddError {
    OutOfMemory,
    TooManyNodes,
    MaxMemoryExceeded,
    TimeoutExpired,
    InvalidArgument(String),
    InternalError(String),
}

pub type Result<T> = std::result::Result<T, CuddError>;

impl DdManager {
    pub fn bdd_and(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        if self.out_of_memory() {
            return Err(CuddError::OutOfMemory);
        }
        Ok(result)
    }
}
```

## Concurrency Considerations

### Current C Implementation
- Not thread-safe
- Single-threaded access assumed
- Global state with no synchronization

### Rust Translation Options

#### Option 1: Single-threaded (Initial)
```rust
pub struct DdManager {
    // No special synchronization
    // User must ensure single-threaded access
}

// Not Send or Sync
impl !Send for DdManager {}
impl !Sync for DdManager {}
```

#### Option 2: Thread-safe (Future)
```rust
pub struct DdManager {
    // Use Arc for shared ownership
    // Use RwLock or Mutex for interior mutability
    nodes: Arc<RwLock<NodeArena>>,
}

// Can be shared across threads
unsafe impl Send for DdManager {}
unsafe impl Sync for DdManager {}
```

**Decision**: Start with Option 1 (single-threaded), add Option 2 in a later phase.

## Testing Strategy

### Unit Tests
- Test each function in isolation
- Mock dependencies
- Edge cases and error conditions

### Integration Tests
- Test modules working together
- Complex operation sequences
- Memory management under load

### Property-based Testing
```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn bdd_and_commutative(f: BddNode, g: BddNode) {
        let mgr = DdManager::new();
        let fg = mgr.bdd_and(f, g)?;
        let gf = mgr.bdd_and(g, f)?;
        assert_eq!(fg, gf);
    }
}
```

### Comparison Testing
- Run same operations in C and Rust
- Compare results for correctness
- Compare performance

### Fuzzing
```rust
#[cfg(fuzzing)]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut mgr = DdManager::new();
    // Parse operations from fuzz input
    // Execute and check for panics
});
```

## Performance Optimization

### After Correctness
1. Profile to find hotspots
2. Optimize critical paths
3. Consider unsafe for tight loops (with justification)
4. Use SIMD where applicable
5. Optimize cache locality

### Benchmarking
```rust
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bdd_and_benchmark(c: &mut Criterion) {
    c.bench_function("bdd_and", |b| {
        let mut mgr = DdManager::new();
        let f = mgr.bdd_var(0).unwrap();
        let g = mgr.bdd_var(1).unwrap();

        b.iter(|| {
            mgr.bdd_and(black_box(f), black_box(g))
        });
    });
}
```

## Code Organization

```
cudd-rs/
├── Cargo.toml
├── src/
│   ├── lib.rs           # Main library entry
│   ├── manager.rs       # DdManager
│   ├── node.rs          # DdNode, NodeRef
│   ├── bdd.rs           # BDD operations
│   ├── add.rs           # ADD operations
│   ├── zdd.rs           # ZDD operations
│   ├── cache.rs         # Computed table cache
│   ├── unique.rs        # Unique table
│   ├── reorder.rs       # Variable reordering
│   ├── garbage.rs       # Garbage collection
│   ├── error.rs         # Error types
│   └── util/
│       ├── mod.rs
│       ├── hash.rs      # st module
│       ├── tree.rs      # mtr module
│       └── epd.rs       # epd module
├── tests/
│   ├── integration_tests.rs
│   └── compatibility_tests.rs
├── benches/
│   └── benchmarks.rs
└── examples/
    ├── simple_bdd.rs
    └── n_queens.rs
```
