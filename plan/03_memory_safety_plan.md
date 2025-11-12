# Memory Safety Translation Plan

## Overview

CUDD's C implementation uses extensive manual memory management, pointer manipulation, and unsafe operations. This document details how to translate these patterns to safe Rust.

## Key Memory Safety Challenges

### 1. Pointer Tagging (Complement Bits)
### 2. Reference Counting with Cycles
### 3. Manual Memory Allocation
### 4. Intrusive Data Structures
### 5. Global Mutable State
### 6. Cache Invalidation
### 7. Garbage Collection

---

## Challenge 1: Pointer Tagging

### C Implementation
```c
// Stores complement bit in LSB of pointer
#define Cudd_Not(node) ((DdNode *)((uintptr_t)(node) ^ 1))
#define Cudd_Regular(node) ((DdNode *)((uintptr_t)(node) & ~1))
#define Cudd_IsComplement(node) ((int)((uintptr_t)(node) & 1))

// Assumes nodes are aligned (LSB always 0 for real pointer)
DdNode* result = Cudd_Not(someNode);
```

**Safety Issues**:
- Manipulating pointer bits
- Aliasing with different types
- Undefined behavior if misused

### Rust Solution: Separate Fields

```rust
/// A reference to a node, possibly complemented.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeRef {
    /// Index into the node arena
    id: NodeId,
    /// Whether this reference is complemented
    complemented: bool,
}

impl NodeRef {
    /// Create a new node reference
    pub fn new(id: NodeId, complemented: bool) -> Self {
        Self { id, complemented }
    }

    /// Get the complemented version of this reference
    pub fn complement(self) -> Self {
        Self {
            id: self.id,
            complemented: !self.complemented,
        }
    }

    /// Get the regular (uncomplemented) version
    pub fn regular(self) -> Self {
        Self {
            id: self.id,
            complemented: false,
        }
    }

    /// Check if this reference is complemented
    pub fn is_complemented(self) -> bool {
        self.complemented
    }

    /// Get the node ID
    pub fn id(self) -> NodeId {
        self.id
    }
}

/// Type-safe node identifier
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(u32);
```

**Advantages**:
- Type-safe: No pointer manipulation
- Explicit: Complement bit is visible
- Debug-friendly: Can print both fields
- Zero-cost: Same size as C version (u32 + padding)

**Memory Layout** (with optimization):
```rust
// Can be optimized to single u32 if needed:
#[repr(transparent)]
pub struct PackedNodeRef(u32);

impl PackedNodeRef {
    fn id(self) -> NodeId {
        NodeId(self.0 >> 1)
    }

    fn is_complemented(self) -> bool {
        (self.0 & 1) != 0
    }

    fn new(id: NodeId, complemented: bool) -> Self {
        Self((id.0 << 1) | (complemented as u32))
    }
}
```

---

## Challenge 2: Reference Counting

### C Implementation
```c
struct DdNode {
    DdHalfWord ref;  // Reference count
    // ...
};

void Cudd_Ref(DdNode *n) {
    if (n->ref != DD_MAXREF) n->ref++;
}

void Cudd_RecursiveDeref(DdManager *dd, DdNode *n) {
    if (n->ref != DD_MAXREF) {
        if (--n->ref == 0) {
            // Recursively deref children
            // Add to free list
        }
    }
}
```

**Safety Issues**:
- Manual reference counting error-prone
- Use-after-free if count wrong
- Reference cycles possible
- No automatic cleanup

### Rust Solution: Hybrid Approach

#### Option A: Managed References (Initial)
```rust
pub struct DdNode {
    index: u32,
    ref_count: u32,
    then_child: NodeRef,
    else_child: NodeRef,
}

pub struct DdManager {
    nodes: Vec<DdNode>,
    free_list: Vec<NodeId>,
}

impl DdManager {
    /// Increment reference count
    pub fn ref_node(&mut self, node_ref: NodeRef) {
        let id = node_ref.regular().id();
        let node = &mut self.nodes[id.0 as usize];
        if node.ref_count != u32::MAX {
            node.ref_count += 1;
        }
    }

    /// Decrement reference count
    pub fn deref_node(&mut self, node_ref: NodeRef) -> Result<()> {
        let id = node_ref.regular().id();
        self.deref_node_internal(id)
    }

    fn deref_node_internal(&mut self, id: NodeId) -> Result<()> {
        let node = &mut self.nodes[id.0 as usize];
        if node.ref_count == u32::MAX {
            return Ok(()); // Permanent node
        }

        node.ref_count -= 1;
        if node.ref_count == 0 {
            // Recursively deref children
            let then_child = node.then_child.regular().id();
            let else_child = node.else_child.regular().id();

            self.deref_node_internal(then_child)?;
            self.deref_node_internal(else_child)?;

            // Add to free list
            self.free_list.push(id);
        }
        Ok(())
    }
}
```

#### Option B: Arena with Generation Indices (Advanced)
```rust
use slotmap::{SlotMap, new_key_type};

new_key_type! {
    pub struct NodeId;
}

pub struct DdManager {
    // Automatically handles reclamation
    nodes: SlotMap<NodeId, DdNode>,
    // Track references separately
    ref_counts: HashMap<NodeId, u32>,
}
```

#### Option C: Rc/Arc for Shared Ownership (Alternative)
```rust
use std::rc::Rc;

pub struct DdNode {
    index: u32,
    then_child: Rc<DdNodeHandle>,
    else_child: Rc<DdNodeHandle>,
}

enum DdNodeHandle {
    Regular(Rc<DdNode>),
    Complemented(Rc<DdNode>),
}
```

**Recommendation**: Option A (managed references) for initial implementation
- Closest to C semantics
- Explicit control
- Can optimize later

---

## Challenge 3: Manual Memory Allocation

### C Implementation
```c
// Custom memory pool
DdNode **memoryList;
DdNode *nextFree;

DdNode* cuddAllocNode(DdManager *dd) {
    DdNode *node;
    if (dd->nextFree == NULL) {
        // Allocate a chunk
        node = (DdNode *)malloc(DD_MEM_CHUNK * sizeof(DdNode));
        // Add to memory list
    } else {
        node = dd->nextFree;
        dd->nextFree = node->next;
    }
    return node;
}
```

**Safety Issues**:
- Manual allocation/deallocation
- Memory leaks if not freed
- Use-after-free possible
- Fragmentation

### Rust Solution: Arena Allocation

```rust
pub struct DdManager {
    // All nodes stored in a growable vector
    nodes: Vec<DdNode>,

    // Free list indices
    free_list: Vec<NodeId>,

    // Water mark for allocation
    next_id: u32,
}

impl DdManager {
    pub fn new() -> Self {
        let mut nodes = Vec::with_capacity(1024);

        // Pre-allocate constant nodes
        nodes.push(DdNode::constant(0)); // Zero
        nodes.push(DdNode::constant(1)); // One

        Self {
            nodes,
            free_list: Vec::new(),
            next_id: 2,
        }
    }

    fn alloc_node(&mut self, index: u32, then_child: NodeRef, else_child: NodeRef) -> NodeId {
        let id = if let Some(id) = self.free_list.pop() {
            // Reuse free node
            self.nodes[id.0 as usize] = DdNode {
                index,
                ref_count: 0,
                then_child,
                else_child,
            };
            id
        } else {
            // Allocate new node
            let id = NodeId(self.next_id);
            self.next_id += 1;

            self.nodes.push(DdNode {
                index,
                ref_count: 0,
                then_child,
                else_child,
            });

            id
        };

        id
    }

    fn get_node(&self, id: NodeId) -> &DdNode {
        &self.nodes[id.0 as usize]
    }

    fn get_node_mut(&mut self, id: NodeId) -> &mut DdNode {
        &mut self.nodes[id.0 as usize]
    }
}
```

**Advantages**:
- Vec handles growth automatically
- No manual free needed
- Bounds checking in debug mode
- Cache-friendly (contiguous memory)
- Drop automatically cleans up

---

## Challenge 4: Intrusive Data Structures

### C Implementation
```c
struct DdNode {
    // ...
    DdNode *next;  // Next in unique table bucket
};

struct DdSubtable {
    DdNode **nodelist;  // Array of bucket heads
};

// Inserting into collision chain
void insertNode(DdSubtable *subtable, DdNode *node, int hash) {
    node->next = subtable->nodelist[hash];
    subtable->nodelist[hash] = node;
}
```

**Safety Issues**:
- Aliasing: Same node in both unique table and graph
- Unclear ownership
- Mutation through multiple paths

### Rust Solution: Separate Data Structures

```rust
pub struct DdNode {
    index: u32,
    ref_count: u32,
    then_child: NodeRef,
    else_child: NodeRef,
    // NO next pointer!
}

pub struct UniqueTable {
    // Separate hash table
    // Maps (index, then, else) -> NodeId
    buckets: Vec<Vec<NodeId>>,
    size: usize,
}

impl UniqueTable {
    pub fn lookup(&self, key: &NodeKey) -> Option<NodeId> {
        let hash = self.hash(key);
        let bucket = &self.buckets[hash % self.buckets.len()];

        bucket.iter()
            .find(|&&id| {
                // Compare with actual node
                self.manager.get_node(id).matches(key)
            })
            .copied()
    }

    pub fn insert(&mut self, key: NodeKey, id: NodeId) {
        let hash = self.hash(key);
        let bucket = &mut self.buckets[hash % self.buckets.len()];
        bucket.push(id);
        self.size += 1;

        if self.size > self.buckets.len() * 4 {
            self.resize();
        }
    }
}
```

**Advantages**:
- Clear separation of concerns
- No aliasing issues
- Can use HashMap for simplicity initially
- Easy to optimize with custom implementation

**Alternative with HashMap**:
```rust
use rustc_hash::FxHashMap;

pub struct UniqueTable {
    table: FxHashMap<NodeKey, NodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeKey {
    index: u32,
    then_child: NodeRef,
    else_child: NodeRef,
}
```

---

## Challenge 5: Global Mutable State

### C Implementation
```c
// Global variables
static unsigned long cuddRandomSeed = 0;

// Manager with extensive state
struct DdManager {
    DdNode *one;
    DdNode *zero;
    DdCache *cache;
    // ... 100+ fields
};
```

**Safety Issues**:
- Global mutable state
- Thread-unsafe
- Hard to reason about

### Rust Solution: Encapsulation

```rust
pub struct DdManager {
    // All state is owned by manager
    constants: Constants,
    unique_tables: Vec<UniqueTable>,
    cache: ComputedCache,
    options: ManagerOptions,
    statistics: Statistics,
    random_state: RandomState,
}

struct Constants {
    zero: NodeRef,
    one: NodeRef,
    plus_infinity: NodeRef,
    minus_infinity: NodeRef,
}

// No global state!
// All operations require &mut self or &self

impl DdManager {
    pub fn new() -> Self {
        Self::with_options(ManagerOptions::default())
    }

    pub fn with_options(options: ManagerOptions) -> Self {
        // Initialize all state
        // ...
    }

    // All operations take self
    pub fn bdd_and(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        // Can access all manager state
        // ...
    }
}
```

**Thread Safety** (Future):
```rust
pub struct DdManager {
    // Wrap interior state in Arc/RwLock if needed
    state: Arc<RwLock<ManagerState>>,
}

// Or: Multiple managers for parallelism
let mgr1 = DdManager::new();
let mgr2 = DdManager::new();
// Can use in parallel, no shared state
```

---

## Challenge 6: Cache Invalidation

### C Implementation
```c
struct DdCache {
    DdNode *f, *g;
    ptruint h;  // Operator or third operand
    DdNode *data;  // Result
};

// Cache cleared on GC, reordering, etc.
void clearCache(DdManager *dd) {
    for (int i = 0; i < dd->cacheSlots; i++) {
        dd->cache[i].data = NULL;  // Invalidate
    }
}
```

**Safety Issues**:
- Stale pointers in cache
- Use-after-free if not invalidated correctly
- Complex invalidation logic

### Rust Solution: Generation-Based Cache

```rust
#[derive(Clone, Debug)]
struct CacheEntry {
    key: CacheKey,
    result: NodeRef,
    generation: u32,  // When was this cached?
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CacheKey {
    op: Operation,
    f: NodeRef,
    g: NodeRef,
}

pub struct ComputedCache {
    entries: Vec<Option<CacheEntry>>,
    current_generation: u32,
}

impl ComputedCache {
    pub fn lookup(&self, key: &CacheKey) -> Option<NodeRef> {
        let hash = self.hash(key);
        let idx = hash % self.entries.len();

        self.entries[idx].as_ref().and_then(|entry| {
            if entry.key == *key && entry.generation == self.current_generation {
                Some(entry.result)
            } else {
                None  // Stale or wrong key
            }
        })
    }

    pub fn insert(&mut self, key: CacheKey, result: NodeRef) {
        let hash = self.hash(key);
        let idx = hash % self.entries.len();

        self.entries[idx] = Some(CacheEntry {
            key,
            result,
            generation: self.current_generation,
        });
    }

    /// Invalidate all cache entries
    pub fn invalidate(&mut self) {
        self.current_generation += 1;
        // No need to clear entries!
        // They become invalid automatically
    }
}
```

**Advantages**:
- Automatic invalidation
- No use-after-free possible
- Fast: no clearing needed
- Wrapping generation counter is fine (32-bit)

---

## Challenge 7: Garbage Collection

### C Implementation
```c
int Cudd_ReduceHeap(DdManager *dd) {
    // 1. Mark phase: traverse from roots
    // 2. Sweep phase: reclaim unmarked nodes
    // Complex interaction with reordering
}
```

**Safety Issues**:
- Manual mark-sweep
- Must trace all references
- Easy to miss references
- Dangling pointers if wrong

### Rust Solution: Automatic with Reference Counting

```rust
impl DdManager {
    /// Garbage collect unreferenced nodes
    pub fn garbage_collect(&mut self) {
        // Nodes with ref_count == 0 can be reclaimed
        let mut to_free = Vec::new();

        for (i, node) in self.nodes.iter().enumerate() {
            if node.ref_count == 0 && i >= 2 {  // Skip constants
                to_free.push(NodeId(i as u32));
            }
        }

        // Add to free list
        self.free_list.extend(to_free.iter().copied());

        // Remove from unique table
        for id in to_free {
            self.unique_table.remove(id);
        }
    }

    /// Automatic GC when memory pressure
    fn check_gc(&mut self) {
        let dead_fraction = self.free_list.len() as f64 / self.nodes.len() as f64;

        if dead_fraction < 0.25 && self.nodes.len() > 10000 {
            self.garbage_collect();
        }
    }
}
```

**Alternative: Generational GC**
```rust
pub struct DdManager {
    // Young generation: frequently accessed
    young_gen: Vec<DdNode>,

    // Old generation: rarely accessed
    old_gen: Vec<DdNode>,
}

impl DdManager {
    fn minor_gc(&mut self) {
        // Only GC young generation
    }

    fn major_gc(&mut self) {
        // GC both generations
    }
}
```

---

## Unsafe Code Policy

### When Unsafe is Necessary
1. **Performance-critical paths** (after profiling)
2. **FFI** (if providing C compatibility)
3. **Low-level optimizations** (with careful justification)

### Unsafe Code Requirements
```rust
/// SAFETY: This is safe because:
/// 1. The index is always in bounds (checked above)
/// 2. No other mutable references exist (unique borrow)
/// 3. The lifetime is correct (tied to manager)
unsafe {
    // unsafe code here
}
```

### Unsafe Isolation
```rust
// Bad: Unsafe spread throughout
pub fn operation(&mut self) -> Result<NodeRef> {
    unsafe { /* ... */ }
    // more code
    unsafe { /* ... */ }
}

// Good: Unsafe isolated in helper
pub fn operation(&mut self) -> Result<NodeRef> {
    let result = self.safe_operation()?;
    Ok(result)
}

/// SAFETY: ...
unsafe fn unsafe_helper(&mut self) -> NodeRef {
    // All unsafe in one place
    // Well-documented invariants
}
```

---

## Memory Safety Testing

### Miri
```bash
# Run under Miri (undefined behavior detector)
cargo +nightly miri test
```

### Sanitizers
```bash
# Address sanitizer
RUSTFLAGS="-Z sanitizer=address" cargo +nightly test

# Leak sanitizer
RUSTFLAGS="-Z sanitizer=leak" cargo +nightly test
```

### Valgrind
```bash
# Memory leak detection
cargo build --release
valgrind --leak-check=full ./target/release/cudd-test
```

### Loom (Concurrency Testing)
```rust
#[cfg(test)]
mod tests {
    use loom::sync::Arc;

    #[test]
    fn test_concurrent_access() {
        loom::model(|| {
            // Test concurrent scenarios
        });
    }
}
```

---

## Summary

| Challenge | C Approach | Rust Solution |
|-----------|-----------|---------------|
| Pointer tagging | Manipulate LSB | Separate bool field or packed struct |
| Reference counting | Manual ref/deref | Managed with Rust types |
| Memory allocation | malloc/free | Vec with free list |
| Intrusive structures | next pointers | Separate HashMap |
| Global state | Global vars | Encapsulated in manager |
| Cache invalidation | NULL pointers | Generation counters |
| Garbage collection | Mark-sweep | Reference counting + reclamation |

**Result**: 100% safe Rust for public API, minimal isolated unsafe for performance.
