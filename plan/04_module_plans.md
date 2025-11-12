# Detailed Module-by-Module Translation Plans

## Module 1: util (~1,720 lines)

### Purpose
Low-level utilities: memory allocation, timing, sorting, string operations.

### Files to Translate
- `cpu_time.c` - CPU time measurement
- `cpu_stats.c` - CPU statistics
- `safe_mem.c` - Safe memory allocation
- `strsav.c` - String save operations
- `texpand.c` - Table expansion
- `ptime.c` - Print time
- `prtime.c` - Process time
- `cstringstream.c` - String streams
- `pathsearch.c` - Path searching
- `pipefork.c` - Process forking
- `qsort.c` - Quicksort implementation

### Translation Strategy

#### cpu_time.c, cpu_stats.c → timing.rs
```rust
use std::time::{Duration, Instant};

pub struct CpuStats {
    start_time: Instant,
    user_time: Duration,
    system_time: Duration,
}

impl CpuStats {
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
            user_time: Duration::ZERO,
            system_time: Duration::ZERO,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.start_time.elapsed()
    }
}
```

#### safe_mem.c → allocator.rs
```rust
// C uses ALLOC/FREE macros
// Rust uses built-in allocation

pub struct MemoryTracker {
    allocated: usize,
    max_allocated: usize,
}

impl MemoryTracker {
    pub fn alloc<T>(&mut self, count: usize) -> Vec<T> {
        let size = std::mem::size_of::<T>() * count;
        self.allocated += size;
        self.max_allocated = self.max_allocated.max(self.allocated);
        Vec::with_capacity(count)
    }

    pub fn current_usage(&self) -> usize {
        self.allocated
    }
}
```

#### qsort.c → sorting.rs
```rust
// C implementation for portability
// Rust: use std::sort or custom if needed

pub fn cudd_sort<T, F>(slice: &mut [T], compare: F)
where
    F: FnMut(&T, &T) -> std::cmp::Ordering,
{
    slice.sort_by(compare);
}

// For stable sort (if needed):
pub fn cudd_stable_sort<T, F>(slice: &mut [T], compare: F)
where
    F: FnMut(&T, &T) -> std::cmp::Ordering,
{
    slice.sort_by(compare);  // Rust's sort is stable
}
```

### Dependencies
- Standard library only
- No external crates required

### Testing
- Unit test each utility function
- Compare results with C version
- Performance benchmarks for sorting

---

## Module 2: st (~1,573 lines)

### Purpose
Symbol table (hash table) for generic key-value storage.

### Files to Translate
- `st.c` - Main hash table implementation
- `testst.c` - Test suite (for validation)

### C API
```c
st_table *st_init_table(st_compare_t, st_hash_t);
void st_free_table(st_table *);
int st_lookup(st_table *, void const *, void **);
int st_insert(st_table *, void *, void *);
int st_delete(st_table *, void **, void **);
int st_foreach(st_table *, st_foreach_t, void *);
```

### Translation Options

#### Option A: Wrapper around HashMap (Simple)
```rust
use std::collections::HashMap;
use std::hash::Hash;

pub struct StTable<K, V> {
    map: HashMap<K, V>,
}

impl<K: Hash + Eq, V> StTable<K, V> {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.map.insert(key, value)
    }

    pub fn lookup(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    pub fn delete(&mut self, key: &K) -> Option<V> {
        self.map.remove(key)
    }

    pub fn foreach<F>(&self, mut f: F)
    where
        F: FnMut(&K, &V),
    {
        for (k, v) in &self.map {
            f(k, v);
        }
    }
}
```

#### Option B: Port C Implementation (Compatible)
```rust
pub struct StTable {
    buckets: Vec<Option<Box<StEntry>>>,
    num_bins: usize,
    num_entries: usize,
    max_density: usize,
    reorder_flag: bool,
    compare: CompareFn,
    hash: HashFn,
}

struct StEntry {
    key: *mut std::ffi::c_void,
    value: *mut std::ffi::c_void,
    next: Option<Box<StEntry>>,
}

// Custom hash function support
type HashFn = fn(*const std::ffi::c_void, usize) -> usize;
type CompareFn = fn(*const std::ffi::c_void, *const std::ffi::c_void) -> i32;
```

**Recommendation**: Start with Option A, implement Option B only if performance requires.

### Key Design Decisions

1. **Generic vs. Void Pointers**: Use Rust generics
2. **Hash Function**: Use Rust's Hash trait
3. **Comparison**: Use Eq trait
4. **Iteration**: Use Iterator trait

```rust
pub struct StTable<K, V>
where
    K: Hash + Eq,
{
    map: HashMap<K, V>,
}

impl<K, V> StTable<K, V>
where
    K: Hash + Eq,
{
    // API matching C semantics
    pub fn init_table() -> Self {
        Self::new()
    }

    pub fn free_table(self) {
        // Drop handles cleanup
    }

    pub fn st_lookup(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    pub fn st_insert(&mut self, key: K, value: V) -> bool {
        self.map.insert(key, value).is_none()
    }
}
```

### Dependencies
- `std::collections::HashMap` or
- `rustc-hash::FxHashMap` (faster for small keys)

### Testing
- Port testst.c to Rust
- Test all operations
- Performance comparison with C

---

## Module 3: mtr (~1,527 lines)

### Purpose
Multi-way tree for variable grouping in reordering.

### Files to Translate
- `mtrBasic.c` - Basic tree operations
- `mtrGroup.c` - Group operations
- `testmtr.c` - Test suite

### C Structure
```c
struct MtrNode_ {
    MtrHalfWord index;
    MtrHalfWord low;
    MtrHalfWord size;
    unsigned int flags;
    struct MtrNode_ *parent;
    struct MtrNode_ *child;
    struct MtrNode_ *elder;   // Older sibling
    struct MtrNode_ *younger; // Younger sibling
};
```

### Rust Translation

#### Option A: Safe with Indices
```rust
#[derive(Clone, Debug)]
pub struct MtrNode {
    index: u16,
    low: u16,
    size: u16,
    flags: MtrFlags,
    parent: Option<MtrNodeId>,
    child: Option<MtrNodeId>,
    elder_sibling: Option<MtrNodeId>,
    younger_sibling: Option<MtrNodeId>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MtrNodeId(usize);

bitflags::bitflags! {
    pub struct MtrFlags: u32 {
        const DEFAULT = 0x00;
        const TERMINAL = 0x01;
        const SOFT = 0x02;
        const FIXED = 0x04;
        const NEWNODE = 0x08;
    }
}

pub struct MtrTree {
    nodes: Vec<MtrNode>,
    root: Option<MtrNodeId>,
}

impl MtrTree {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            root: None,
        }
    }

    pub fn alloc_node(&mut self) -> MtrNodeId {
        let id = MtrNodeId(self.nodes.len());
        self.nodes.push(MtrNode::default());
        id
    }

    pub fn get_node(&self, id: MtrNodeId) -> &MtrNode {
        &self.nodes[id.0]
    }

    pub fn get_node_mut(&mut self, id: MtrNodeId) -> &mut MtrNode {
        &mut self.nodes[id.0]
    }
}
```

#### API Translation
```rust
impl MtrTree {
    /// Allocate a new node
    pub fn alloc_node(&mut self) -> MtrNodeId { /* ... */ }

    /// Deallocate a node
    pub fn dealloc_node(&mut self, id: MtrNodeId) { /* ... */ }

    /// Initialize tree
    pub fn init_tree() -> Self { /* ... */ }

    /// Free tree
    pub fn free_tree(self) { /* Drop handles it */ }

    /// Make first child
    pub fn make_first_child(&mut self, parent: MtrNodeId, child: MtrNodeId) {
        let parent_node = self.get_node_mut(parent);
        if let Some(old_child) = parent_node.child {
            // Make old child the younger sibling
            let child_node = self.get_node_mut(child);
            child_node.younger_sibling = Some(old_child);

            let old_child_node = self.get_node_mut(old_child);
            old_child_node.elder_sibling = Some(child);
        }

        let parent_node = self.get_node_mut(parent);
        parent_node.child = Some(child);

        let child_node = self.get_node_mut(child);
        child_node.parent = Some(parent);
    }

    /// Print tree structure
    pub fn print_tree(&self, root: MtrNodeId) { /* ... */ }

    /// Initialize group tree
    pub fn init_group_tree(lower: usize, size: usize) -> Self { /* ... */ }

    /// Make a group
    pub fn make_group(
        &mut self,
        root: MtrNodeId,
        low: u16,
        high: u16,
        flags: MtrFlags,
    ) -> MtrNodeId { /* ... */ }

    /// Find a group
    pub fn find_group(
        &self,
        root: MtrNodeId,
        low: u16,
        high: u16,
    ) -> Option<MtrNodeId> { /* ... */ }
}
```

### Dependencies
- `bitflags` crate for flags

### Testing
- Port testmtr.c
- Test tree construction
- Test group operations
- Verify tree structure invariants

---

## Module 4: epd (~1,053 lines)

### Purpose
Extended precision floating-point arithmetic.

### File
- `epd.c` - All operations

### C Structure
```c
struct EpDoubleStruct {
    int type;  // EPD_NAN, EPD_INF, EPD_ZERO, EPD_NORMAL
    int exponent;
    double value;
};
```

### Rust Translation

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct EpDouble {
    type_: EpdType,
    exponent: i32,
    significand: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpdType {
    Normal,
    Zero,
    Infinity,
    NaN,
}

impl EpDouble {
    /// Create from regular double
    pub fn from_f64(value: f64) -> Self {
        if value.is_nan() {
            return Self::nan();
        }
        if value.is_infinite() {
            return Self::infinity(value.is_sign_positive());
        }
        if value == 0.0 {
            return Self::zero(value.is_sign_positive());
        }

        // Extract exponent and significand
        let bits = value.to_bits();
        let sign = (bits >> 63) != 0;
        let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
        let mantissa = if exp == -1023 {
            // Denormal
            (bits & 0xfffffffffffff) | 0x0000000000000
        } else {
            // Normal
            (bits & 0xfffffffffffff) | 0x10000000000000
        };

        let significand = f64::from_bits(
            (if sign { 0x8000000000000000 } else { 0 })
                | 0x3ff0000000000000
                | (mantissa >> 1)
        );

        Self {
            type_: EpdType::Normal,
            exponent: exp,
            significand,
        }
    }

    /// Multiply two EpDoubles
    pub fn multiply(&self, other: &EpDouble) -> EpDouble {
        match (self.type_, other.type_) {
            (EpdType::NaN, _) | (_, EpdType::NaN) => Self::nan(),
            (EpdType::Infinity, EpdType::Zero) | (EpdType::Zero, EpdType::Infinity) => {
                Self::nan()
            }
            (EpdType::Infinity, _) | (_, EpdType::Infinity) => {
                let sign = self.significand.is_sign_negative()
                    ^ other.significand.is_sign_negative();
                Self::infinity(!sign)
            }
            (EpdType::Zero, _) | (_, EpdType::Zero) => {
                let sign = self.significand.is_sign_negative()
                    ^ other.significand.is_sign_negative();
                Self::zero(!sign)
            }
            (EpdType::Normal, EpdType::Normal) => {
                let mut result = Self {
                    type_: EpdType::Normal,
                    exponent: self.exponent + other.exponent,
                    significand: self.significand * other.significand,
                };
                result.normalize();
                result
            }
        }
    }

    /// Normalize the representation
    fn normalize(&mut self) {
        if self.type_ != EpdType::Normal {
            return;
        }

        let abs_sig = self.significand.abs();
        if abs_sig >= 2.0 {
            self.significand /= 2.0;
            self.exponent += 1;
        } else if abs_sig < 1.0 && abs_sig != 0.0 {
            self.significand *= 2.0;
            self.exponent -= 1;
        }
    }

    /// Create NaN
    pub fn nan() -> Self {
        Self {
            type_: EpdType::NaN,
            exponent: 0,
            significand: f64::NAN,
        }
    }

    /// Create infinity
    pub fn infinity(positive: bool) -> Self {
        Self {
            type_: EpdType::Infinity,
            exponent: 0,
            significand: if positive { f64::INFINITY } else { f64::NEG_INFINITY },
        }
    }

    /// Create zero
    pub fn zero(positive: bool) -> Self {
        Self {
            type_: EpdType::Zero,
            exponent: 0,
            significand: if positive { 0.0 } else { -0.0 },
        }
    }

    /// Convert to string
    pub fn to_string(&self) -> String {
        match self.type_ {
            EpdType::NaN => "NaN".to_string(),
            EpdType::Infinity => {
                if self.significand.is_sign_positive() {
                    "+Inf".to_string()
                } else {
                    "-Inf".to_string()
                }
            }
            EpdType::Zero => {
                if self.significand.is_sign_positive() {
                    "+0.0".to_string()
                } else {
                    "-0.0".to_string()
                }
            }
            EpdType::Normal => {
                format!("{}e{}", self.significand, self.exponent)
            }
        }
    }
}

// Arithmetic operations
impl std::ops::Add for EpDouble {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        // Implementation
        todo!()
    }
}

impl std::ops::Mul for EpDouble {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        self.multiply(&other)
    }
}
```

### Dependencies
- Standard library only

### Testing
- Test arithmetic operations
- Test special values (NaN, Inf, zero)
- Test normalization
- Compare with C version

---

## Module 5: cudd (Main Library)

### Overview
The core CUDD library is the most complex module with ~71,344 lines across 63 C files. This requires a phased approach.

### Phase 5.1: Core Infrastructure

#### Files
- `cuddAPI.c` - Public API functions
- `cuddInit.c` - Initialization
- `cuddUtil.c` - Utility functions
- `cuddTable.c` - Unique table
- `cuddCache.c` - Computed cache
- `cuddRef.c` - Reference counting

#### Key Structures

**DdNode**:
```rust
#[derive(Clone, Debug)]
pub struct DdNode {
    index: u32,
    ref_count: u32,
    then_child: NodeRef,
    else_child: NodeRef,
}

impl DdNode {
    pub fn is_constant(&self) -> bool {
        self.index == CUDD_CONST_INDEX
    }

    pub fn is_var(&self) -> bool {
        !self.is_constant()
            && self.then_child.id() == CONST_ONE
            && self.else_child.id() == CONST_ZERO
    }
}
```

**DdManager**:
```rust
pub struct DdManager {
    // Nodes
    nodes: Vec<DdNode>,
    free_list: Vec<NodeId>,

    // Constants
    zero: NodeRef,
    one: NodeRef,
    plus_infinity: NodeRef,
    minus_infinity: NodeRef,

    // Unique table
    unique_tables: Vec<UniqueTable>,

    // Computed cache
    cache: ComputedCache,

    // Variables
    vars: Vec<NodeRef>,
    perm: Vec<usize>,      // index to level
    inv_perm: Vec<usize>,  // level to index

    // Parameters
    options: ManagerOptions,

    // Statistics
    stats: Statistics,
}

impl DdManager {
    pub fn new() -> Self {
        Self::with_options(ManagerOptions::default())
    }

    pub fn with_options(options: ManagerOptions) -> Self {
        let mut mgr = Self {
            nodes: Vec::with_capacity(1024),
            free_list: Vec::new(),
            // ... initialize other fields
        };

        // Create constant nodes
        mgr.zero = mgr.alloc_constant(0.0);
        mgr.one = mgr.alloc_constant(1.0);

        mgr
    }
}
```

### Phase 5.2: BDD Operations

#### Core Operations (cuddBddIte.c)
```rust
impl DdManager {
    /// ITE operation: if f then g else h
    pub fn bdd_ite(
        &mut self,
        f: NodeRef,
        g: NodeRef,
        h: NodeRef,
    ) -> Result<NodeRef> {
        // Check cache
        if let Some(result) = self.cache.lookup_ite(f, g, h) {
            return Ok(result);
        }

        // Terminal cases
        if f == self.one {
            return Ok(g);
        }
        if f == self.zero {
            return Ok(h);
        }
        if g == h {
            return Ok(g);
        }
        if g == self.one && h == self.zero {
            return Ok(f);
        }

        // Find top variable
        let f_level = self.node_level(f);
        let g_level = self.node_level(g);
        let h_level = self.node_level(h);
        let top_level = f_level.min(g_level).min(h_level);

        // Cofactor with respect to top variable
        let f_then = if f_level == top_level {
            self.then_child(f)
        } else {
            f
        };
        let f_else = if f_level == top_level {
            self.else_child(f)
        } else {
            f
        };

        let g_then = if g_level == top_level {
            self.then_child(g)
        } else {
            g
        };
        let g_else = if g_level == top_level {
            self.else_child(g)
        } else {
            g
        };

        let h_then = if h_level == top_level {
            self.then_child(h)
        } else {
            h
        };
        let h_else = if h_level == top_level {
            self.else_child(h)
        } else {
            h
        };

        // Recursive calls
        let t = self.bdd_ite(f_then, g_then, h_then)?;
        let e = self.bdd_ite(f_else, g_else, h_else)?;

        // Get unique node
        let result = self.unique(top_level, t, e)?;

        // Cache result
        self.cache.insert_ite(f, g, h, result);

        Ok(result)
    }

    /// AND operation (implemented via ITE)
    pub fn bdd_and(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.bdd_ite(f, g, self.zero)
    }

    /// OR operation
    pub fn bdd_or(&mut self, f: NodeRef, g: NodeRef) -> Result<NodeRef> {
        self.bdd_ite(f, self.one, g)
    }

    /// NOT operation (complement edge)
    pub fn bdd_not(&self, f: NodeRef) -> NodeRef {
        f.complement()
    }
}
```

### Translation Priority for cudd Files

**Critical Path** (implement first):
1. `cuddAPI.c` - Manager init/destroy
2. `cuddTable.c` - Unique table
3. `cuddCache.c` - Computed cache
4. `cuddRef.c` - Reference counting
5. `cuddBddIte.c` - ITE operation (core!)
6. `cuddBddAbs.c` - Quantification

**Secondary**:
7. `cuddCompose.c` - Composition
8. `cuddCof.c` - Cofactoring
9. `cuddAndAbs.c` - AndAbstract
10. `cuddPriority.c` - Priority functions

**Reordering** (complex, do later):
- `cuddReorder.c` - Main reordering
- `cuddGroup.c` - Grouping
- All algorithm files

**ADD/ZDD** (after BDD works):
- `cuddAddApply.c`, etc. - ADD operations
- `cuddZddReord.c`, etc. - ZDD operations

### Dependencies
- All previous modules (util, st, mtr, epd)
- `rustc-hash` for fast hashing
- `typed-arena` for arena allocation (optional)

---

## Module 6: dddmp (~12,987 lines)

### Purpose
Serialization/deserialization of decision diagrams.

### Strategy
Translate after core CUDD is working. Consider using Rust's serde framework.

```rust
use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize)]
pub struct SerializedBdd {
    num_vars: usize,
    num_nodes: usize,
    nodes: Vec<SerializedNode>,
}

#[derive(Serialize, Deserialize)]
pub struct SerializedNode {
    index: u32,
    then_id: u32,
    else_id: u32,
}

impl DdManager {
    pub fn save_bdd(&self, root: NodeRef, path: &Path) -> Result<()> {
        // Serialize to file
    }

    pub fn load_bdd(&mut self, path: &Path) -> Result<NodeRef> {
        // Deserialize from file
    }
}
```

---

## Testing Strategy Per Module

### Unit Tests
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bdd_and() {
        let mut mgr = DdManager::new();
        let x = mgr.bdd_new_var().unwrap();
        let y = mgr.bdd_new_var().unwrap();

        let result = mgr.bdd_and(x, y).unwrap();
        assert_ne!(result, x);
        assert_ne!(result, y);
    }
}
```

### Integration Tests
```rust
// tests/integration_test.rs
use cudd::DdManager;

#[test]
fn test_complex_formula() {
    let mut mgr = DdManager::new();
    // Build complex formula
    // Verify correctness
}
```

### Property Tests
```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn test_and_commutative(x: u32, y: u32) {
        let mut mgr = DdManager::new();
        let bdd_x = mgr.bdd_var(x % 10).unwrap();
        let bdd_y = mgr.bdd_var(y % 10).unwrap();

        let xy = mgr.bdd_and(bdd_x, bdd_y).unwrap();
        let yx = mgr.bdd_and(bdd_y, bdd_x).unwrap();

        assert_eq!(xy, yx);
    }
}
```
