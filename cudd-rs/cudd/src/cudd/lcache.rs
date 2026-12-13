//! Local caches and local hash tables (partial port of `cuddLCache.c`).
//!
//! Ported: the local hash table (`DdHashTable` and all `cuddHashTable*`
//! functions), which the core needs for `Cudd_CountMinterm`.
//!
//! TODO(G5): the local caches (`DdLocalCache`, `cuddLocalCacheInit`, ...).
//! `cuddLocalCacheClearDead` and `cuddLocalCacheClearAll` exist as no-ops
//! because no local cache can exist yet.

use super::cudd_int::*;

/// Tells when to resize a table (`DD_MAX_HASHTABLE_DENSITY`).
const DD_MAX_HASHTABLE_DENSITY: u32 = 2;

/// End of a collision list / free list (C `NULL` item pointer).
const NO_ITEM: u32 = u32::MAX;

/// `ddLCHash1`.
#[inline(always)]
fn dd_lc_hash1(f: DdNode, shift: i32) -> u32 {
    uptr(f.ptr()).wrapping_mul(DD_P1) >> shift
}

/// `ddLCHash2`.
#[inline(always)]
fn dd_lc_hash2(f: DdNode, g: DdNode, shift: i32) -> u32 {
    (uptr(f.ptr()).wrapping_mul(DD_P1).wrapping_add(uptr(g.ptr()))).wrapping_mul(DD_P2) >> shift
}

/// `ddLCHash3(f,g,h,shift)` = `ddCHash2(f,g,h,shift)`.
#[inline(always)]
fn dd_lc_hash3(f: DdNode, g: DdNode, h: DdNode, shift: i32) -> u32 {
    dd_chash2(uptr(f.ptr()), uptr(g.ptr()), uptr(h.ptr()), shift)
}

/// Port of `ddLCHash`: computes the hash value for a local cache or hash
/// table key.
fn dd_lc_hash(key: &[DdNode], shift: i32) -> u32 {
    let mut val = uptr(key[0].ptr()).wrapping_mul(DD_P2);
    for k in &key[1..] {
        val = val.wrapping_mul(DD_P1).wrapping_add(uptr(k.ptr()));
    }
    val >> shift
}

/// Local hash table item (`DdHashItem`). The keys live in
/// `DdHashTable::keys` at `item * keysize`.
#[derive(Clone, Copy, Debug)]
struct DdHashItem {
    /// collision list link
    next: u32,
    /// reference count of item
    count: isize,
    /// value DD
    value: DdNode,
    /// value of the generic functions (`void *` in C)
    gvalue: usize,
}

/// Local hash table (`DdHashTable`).
///
/// Items are allocated in blocks of `DD_MEM_CHUNK` and recycled through a
/// free list, as in C. The table does not borrow the manager; functions that
/// reference or dereference nodes take it as an argument.
#[derive(Debug)]
pub(crate) struct DdHashTable {
    /// number of pointers in the key
    keysize: u32,
    /// array of buckets
    bucket: Vec<u32>,
    /// item free list
    next_free: u32,
    items: Vec<DdHashItem>,
    keys: Vec<DdNode>,
    /// number of buckets in array
    num_buckets: u32,
    /// shift used in hash function
    shift: i32,
    /// number of items stored in table
    size: u32,
    /// threshold for table resizing
    maxsize: u32,
}

impl DdHashTable {
    /// Port of `cuddHashTableInit`: initializes a hash table.
    pub(crate) fn cudd_hash_table_init(_manager: &mut DdManager, key_size: u32, init_size: u32) -> Option<DdHashTable> {
        /* We have to guarantee that the shift be < 32. */
        let init_size = if init_size < 2 { 2 } else { init_size };
        let log_size = super::cache::cudd_compute_floor_log2(init_size);
        let num_buckets = 1u32 << log_size;
        Some(DdHashTable {
            keysize: key_size,
            bucket: vec![NO_ITEM; num_buckets as usize],
            next_free: NO_ITEM,
            items: Vec::new(),
            keys: Vec::new(),
            num_buckets,
            shift: (SIZEOF_INT * 8) as i32 - log_size,
            size: 0,
            maxsize: num_buckets * DD_MAX_HASHTABLE_DENSITY,
        })
    }

    /// Port of `cuddHashTableQuit`: shuts down a hash table, dereferencing
    /// all the values.
    pub(crate) fn cudd_hash_table_quit(self, dd: &mut DdManager) {
        for i in 0..self.num_buckets as usize {
            let mut b = self.bucket[i];
            while b != NO_ITEM {
                dd.recursive_deref(self.items[b as usize].value);
                b = self.items[b as usize].next;
            }
        }
    }

    /// Port of `cuddHashTableGenericQuit`: shuts down a hash table without
    /// dereferencing the values.
    pub(crate) fn cudd_hash_table_generic_quit(self) {}

    #[inline(always)]
    fn key(&self, item: u32) -> &[DdNode] {
        let ks = self.keysize as usize;
        &self.keys[item as usize * ks..(item as usize + 1) * ks]
    }

    /// Port of `cuddHashTableInsert`: inserts an item in a hash table when
    /// the key has more than three pointers. Returns 1 if successful; 0
    /// otherwise.
    pub(crate) fn cudd_hash_table_insert(&mut self, dd: &mut DdManager, key: &[DdNode], value: DdNode, count: isize) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        self.items[item as usize].value = value;
        dd.cudd_ref(value);
        self.items[item as usize].count = count;
        let ks = self.keysize as usize;
        self.keys[item as usize * ks..(item as usize + 1) * ks].copy_from_slice(&key[..ks]);
        let posn = dd_lc_hash(&key[..ks], self.shift) as usize;
        self.items[item as usize].next = self.bucket[posn];
        self.bucket[posn] = item;
        1
    }

    /// Removes `item` (predecessor `prev`) from bucket `posn` if its count
    /// dropped to 0 (common tail of all `cuddHashTableLookup*` functions).
    #[inline]
    fn lookup_hit(&mut self, dd: &mut DdManager, posn: usize, prev: u32, item: u32) -> DdNode {
        let it = &mut self.items[item as usize];
        let value = it.value;
        it.count = it.count.wrapping_sub(1); /* cuddSatDec */
        if it.count == 0 {
            dd.cudd_deref(value);
            let next = it.next;
            if prev == NO_ITEM {
                self.bucket[posn] = next;
            } else {
                self.items[prev as usize].next = next;
            }
            self.items[item as usize].next = self.next_free;
            self.next_free = item;
            self.size -= 1;
        }
        value
    }

    /// Port of `cuddHashTableLookup`: looks up a key consisting of more than
    /// three pointers. If the entry is present, its reference count is
    /// decremented; when it reaches 0 the entry is freed and its value
    /// dereferenced (without recursion).
    pub(crate) fn cudd_hash_table_lookup(&mut self, dd: &mut DdManager, key: &[DdNode]) -> Option<DdNode> {
        let ks = self.keysize as usize;
        let posn = dd_lc_hash(&key[..ks], self.shift) as usize;
        let mut item = self.bucket[posn];
        let mut prev = NO_ITEM;

        while item != NO_ITEM {
            if self.key(item) == &key[..ks] {
                return Some(self.lookup_hit(dd, posn, prev, item));
            }
            prev = item;
            item = self.items[item as usize].next;
        }
        None
    }

    /// Port of `cuddHashTableInsert1`: inserts an item in a hash table when
    /// the key is one pointer.
    pub(crate) fn cudd_hash_table_insert1(&mut self, dd: &mut DdManager, f: DdNode, value: DdNode, count: isize) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        self.items[item as usize].value = value;
        dd.cudd_ref(value);
        self.items[item as usize].count = count;
        self.keys[item as usize] = f;
        let posn = dd_lc_hash1(f, self.shift) as usize;
        self.items[item as usize].next = self.bucket[posn];
        self.bucket[posn] = item;
        1
    }

    /// Port of `cuddHashTableLookup1`: looks up a key consisting of one
    /// pointer.
    pub(crate) fn cudd_hash_table_lookup1(&mut self, dd: &mut DdManager, f: DdNode) -> Option<DdNode> {
        let posn = dd_lc_hash1(f, self.shift) as usize;
        let mut item = self.bucket[posn];
        let mut prev = NO_ITEM;

        while item != NO_ITEM {
            if f == self.keys[item as usize] {
                return Some(self.lookup_hit(dd, posn, prev, item));
            }
            prev = item;
            item = self.items[item as usize].next;
        }
        None
    }

    /// Port of `cuddHashTableGenericInsert`: inserts an item in a hash table
    /// when the key is one pointer and the value is not a DD. The value is
    /// an opaque `usize` (the C `void *`).
    pub(crate) fn cudd_hash_table_generic_insert(&mut self, f: DdNode, value: usize) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        self.items[item as usize].gvalue = value;
        self.items[item as usize].count = 0;
        self.keys[item as usize] = f;
        let posn = dd_lc_hash1(f, self.shift) as usize;
        self.items[item as usize].next = self.bucket[posn];
        self.bucket[posn] = item;
        1
    }

    /// Port of `cuddHashTableGenericLookup`: looks up a key consisting of one
    /// pointer in a hash table when the value is not a DD.
    pub(crate) fn cudd_hash_table_generic_lookup(&self, f: DdNode) -> Option<usize> {
        let posn = dd_lc_hash1(f, self.shift) as usize;
        let mut item = self.bucket[posn];

        while item != NO_ITEM {
            if f == self.keys[item as usize] {
                return Some(self.items[item as usize].gvalue);
            }
            item = self.items[item as usize].next;
        }
        None
    }

    /// Port of `cuddHashTableInsert2`: inserts an item in a hash table when
    /// the key is composed of two pointers.
    pub(crate) fn cudd_hash_table_insert2(
        &mut self,
        dd: &mut DdManager,
        f: DdNode,
        g: DdNode,
        value: DdNode,
        count: isize,
    ) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        self.items[item as usize].value = value;
        dd.cudd_ref(value);
        self.items[item as usize].count = count;
        self.keys[item as usize * 2] = f;
        self.keys[item as usize * 2 + 1] = g;
        let posn = dd_lc_hash2(f, g, self.shift) as usize;
        self.items[item as usize].next = self.bucket[posn];
        self.bucket[posn] = item;
        1
    }

    /// Port of `cuddHashTableLookup2`: looks up a key consisting of two
    /// pointers.
    pub(crate) fn cudd_hash_table_lookup2(&mut self, dd: &mut DdManager, f: DdNode, g: DdNode) -> Option<DdNode> {
        let posn = dd_lc_hash2(f, g, self.shift) as usize;
        let mut item = self.bucket[posn];
        let mut prev = NO_ITEM;

        while item != NO_ITEM {
            let k = item as usize * 2;
            if f == self.keys[k] && g == self.keys[k + 1] {
                return Some(self.lookup_hit(dd, posn, prev, item));
            }
            prev = item;
            item = self.items[item as usize].next;
        }
        None
    }

    /// Port of `cuddHashTableInsert3`: inserts an item in a hash table when
    /// the key is composed of three pointers.
    pub(crate) fn cudd_hash_table_insert3(
        &mut self,
        dd: &mut DdManager,
        f: DdNode,
        g: DdNode,
        h: DdNode,
        value: DdNode,
        count: isize,
    ) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        self.items[item as usize].value = value;
        dd.cudd_ref(value);
        self.items[item as usize].count = count;
        self.keys[item as usize * 3] = f;
        self.keys[item as usize * 3 + 1] = g;
        self.keys[item as usize * 3 + 2] = h;
        let posn = dd_lc_hash3(f, g, h, self.shift) as usize;
        self.items[item as usize].next = self.bucket[posn];
        self.bucket[posn] = item;
        1
    }

    /// Port of `cuddHashTableLookup3`: looks up a key consisting of three
    /// pointers.
    pub(crate) fn cudd_hash_table_lookup3(
        &mut self,
        dd: &mut DdManager,
        f: DdNode,
        g: DdNode,
        h: DdNode,
    ) -> Option<DdNode> {
        let posn = dd_lc_hash3(f, g, h, self.shift) as usize;
        let mut item = self.bucket[posn];
        let mut prev = NO_ITEM;

        while item != NO_ITEM {
            let k = item as usize * 3;
            if f == self.keys[k] && g == self.keys[k + 1] && h == self.keys[k + 2] {
                return Some(self.lookup_hit(dd, posn, prev, item));
            }
            prev = item;
            item = self.items[item as usize].next;
        }
        None
    }

    /// Port of `cuddHashTableResize`: resizes a hash table (doubling the
    /// number of buckets).
    ///
    /// Faithful to C including its quirk for one-pointer keys: they are
    /// rehashed with `ddLCHash2(key[0], key[0])` although lookups use
    /// `ddLCHash1`, so entries inserted before a resize are usually no longer
    /// found afterwards (which only costs recomputation).
    fn cudd_hash_table_resize(&mut self) -> i32 {
        let old_num_buckets = self.num_buckets;
        /* Compute the new size of the table. */
        let num_buckets = old_num_buckets << 1;
        let old_buckets = std::mem::replace(&mut self.bucket, vec![NO_ITEM; num_buckets as usize]);
        self.num_buckets = num_buckets;
        self.shift -= 1;
        let shift = self.shift;
        self.maxsize <<= 1;
        let ks = self.keysize as usize;
        for &head in old_buckets.iter() {
            let mut item = head;
            while item != NO_ITEM {
                let next = self.items[item as usize].next;
                let k = item as usize * ks;
                let posn = match ks {
                    1 => dd_lc_hash2(self.keys[k], self.keys[k], shift),
                    2 => dd_lc_hash2(self.keys[k], self.keys[k + 1], shift),
                    3 => dd_lc_hash3(self.keys[k], self.keys[k + 1], self.keys[k + 2], shift),
                    _ => dd_lc_hash(&self.keys[k..k + ks], shift),
                } as usize;
                self.items[item as usize].next = self.bucket[posn];
                self.bucket[posn] = item;
                item = next;
            }
        }
        1
    }

    /// Port of `cuddHashTableAlloc`: allocates a hash table item (in blocks
    /// of `DD_MEM_CHUNK` items).
    fn cudd_hash_table_alloc(&mut self) -> u32 {
        if self.next_free == NO_ITEM {
            let start = self.items.len() as u32;
            let ks = self.keysize as usize;
            for i in 0..DD_MEM_CHUNK as u32 {
                let next = if i + 1 < DD_MEM_CHUNK as u32 { start + i + 1 } else { NO_ITEM };
                self.items.push(DdHashItem {
                    next,
                    count: 0,
                    value: DdNode::NULL,
                    gvalue: 0,
                });
            }
            self.keys.resize(self.items.len() * ks, DdNode::NULL);
            self.next_free = start;
        }
        let item = self.next_free;
        self.next_free = self.items[item as usize].next;
        item
    }
}

impl DdManager {
    /// Port of `cuddLocalCacheClearDead`: clears the dead entries of the
    /// local caches of a manager.
    ///
    /// TODO(G5): no-op until local caches are ported (none can exist yet).
    pub(crate) fn cudd_local_cache_clear_dead(&mut self) {}

    /// Port of `cuddLocalCacheClearAll`: clears the local caches of a
    /// manager.
    ///
    /// TODO(G5): no-op until local caches are ported (none can exist yet).
    pub(crate) fn cudd_local_cache_clear_all(&mut self) {}
}
