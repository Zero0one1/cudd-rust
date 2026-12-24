//! Local caches and local hash tables (partial port of `cuddLCache.c`).
//!
//! Ported: all of the file compiled in the reference build: local caches
//! (`DdLocalCache`, owned by the manager and addressed by handle) and local
//! hash tables (`DdHashTable`). `cuddLocalCacheProfile` exists only with
//! `DD_CACHE_PROFILE` and is not ported.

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
#[doc(alias = "ddLCHash")]
fn dd_lc_hash(key: &[DdNode], shift: i32) -> u32 {
    let mut val = uptr(key[0].ptr()).wrapping_mul(DD_P2);
    for k in &key[1..] {
        val = val.wrapping_mul(DD_P1).wrapping_add(uptr(k.ptr()));
    }
    val >> shift
}

/// Local hash table item (`DdHashItem`), 24 bytes. A one-pointer key lives
/// in the item (`key1`), next to the value; longer keys live in
/// `DdHashTable::keys` at `item * keysize`.
#[derive(Clone, Copy, Debug)]
struct DdHashItem {
    /// collision list link
    next: u32,
    /// value DD
    value: DdNode,
    /// the key of a table with `keysize == 1`
    key1: DdNode,
    /// reference count of item; in a generic table (where C stores the
    /// `void *` value in `value` and sets `count` to 0, which nothing reads
    /// afterwards) it holds the generic value instead
    count: isize,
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
    #[doc(alias = "cuddHashTableInit")]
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
    #[doc(alias = "cuddHashTableQuit")]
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
    #[doc(alias = "cuddHashTableGenericQuit")]
    pub(crate) fn cudd_hash_table_generic_quit(self) {}

    #[inline(always)]
    fn key(&self, item: u32) -> &[DdNode] {
        let ks = self.keysize as usize;
        &self.keys[item as usize * ks..(item as usize + 1) * ks]
    }

    /// Port of `cuddHashTableInsert`: inserts an item in a hash table when
    /// the key has more than three pointers. Returns 1 if successful; 0
    /// otherwise.
    #[doc(alias = "cuddHashTableInsert")]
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
    #[doc(alias = "cuddHashTableLookup")]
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
    #[doc(alias = "cuddHashTableInsert1")]
    #[inline]
    pub(crate) fn cudd_hash_table_insert1(&mut self, dd: &mut DdManager, f: DdNode, value: DdNode, count: isize) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        dd.cudd_ref(value);
        let posn = dd_lc_hash1(f, self.shift) as usize;
        let head = self.bucket[posn];
        self.items[item as usize] = DdHashItem { next: head, value, key1: f, count };
        self.bucket[posn] = item;
        1
    }

    /// Port of `cuddHashTableLookup1`: looks up a key consisting of one
    /// pointer.
    #[doc(alias = "cuddHashTableLookup1")]
    #[inline]
    pub(crate) fn cudd_hash_table_lookup1(&mut self, dd: &mut DdManager, f: DdNode) -> Option<DdNode> {
        let posn = dd_lc_hash1(f, self.shift) as usize;
        let mut item = self.bucket[posn];
        let mut prev = NO_ITEM;

        while item != NO_ITEM {
            let it = &self.items[item as usize];
            if f == it.key1 {
                return Some(self.lookup_hit(dd, posn, prev, item));
            }
            prev = item;
            item = it.next;
        }
        None
    }

    /// Port of `cuddHashTableGenericInsert`: inserts an item in a hash table
    /// when the key is one pointer and the value is not a DD. The value is
    /// an opaque `usize` (the C `void *`).
    #[doc(alias = "cuddHashTableGenericInsert")]
    pub(crate) fn cudd_hash_table_generic_insert(&mut self, f: DdNode, value: usize) -> i32 {
        if self.size > self.maxsize {
            let result = self.cudd_hash_table_resize();
            if result == 0 {
                return 0;
            }
        }
        let item = self.cudd_hash_table_alloc();
        self.size += 1;
        let posn = dd_lc_hash1(f, self.shift) as usize;
        let head = self.bucket[posn];
        /* C: item->value = value; item->count = 0 (see DdHashItem::count). */
        let old = self.items[item as usize].value;
        self.items[item as usize] = DdHashItem { next: head, value: old, key1: f, count: value as isize };
        self.bucket[posn] = item;
        1
    }

    /// Port of `cuddHashTableGenericLookup`: looks up a key consisting of one
    /// pointer in a hash table when the value is not a DD.
    #[doc(alias = "cuddHashTableGenericLookup")]
    pub(crate) fn cudd_hash_table_generic_lookup(&self, f: DdNode) -> Option<usize> {
        let posn = dd_lc_hash1(f, self.shift) as usize;
        let mut item = self.bucket[posn];

        while item != NO_ITEM {
            let it = &self.items[item as usize];
            if f == it.key1 {
                return Some(it.count as usize);
            }
            item = it.next;
        }
        None
    }

    /// Port of `cuddHashTableInsert2`: inserts an item in a hash table when
    /// the key is composed of two pointers.
    #[doc(alias = "cuddHashTableInsert2")]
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
    #[doc(alias = "cuddHashTableLookup2")]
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
    #[doc(alias = "cuddHashTableInsert3")]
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
    #[doc(alias = "cuddHashTableLookup3")]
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
    #[doc(alias = "cuddHashTableResize")]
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
                    1 => dd_lc_hash2(self.items[item as usize].key1, self.items[item as usize].key1, shift),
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
    #[doc(alias = "cuddHashTableAlloc")]
    fn cudd_hash_table_alloc(&mut self) -> u32 {
        if self.next_free == NO_ITEM {
            let start = self.items.len() as u32;
            let ks = self.keysize as usize;
            for i in 0..DD_MEM_CHUNK as u32 {
                let next = if i + 1 < DD_MEM_CHUNK as u32 { start + i + 1 } else { NO_ITEM };
                self.items.push(DdHashItem { next, value: DdNode::NULL, key1: DdNode::NULL, count: 0 });
            }
            if ks > 1 {
                self.keys.resize(self.items.len() * ks, DdNode::NULL);
            }
            self.next_free = start;
        }
        let item = self.next_free;
        self.next_free = self.items[item as usize].next;
        item
    }
}

/// `sizeof(DdLocalCache)` in the C reference build (memory accounting).
const SIZEOF_DDLOCALCACHE: usize = 72;

/// Handle of a local cache (`DdLocalCache *`), returned by
/// [`DdManager::cudd_local_cache_init`]. The cache itself is owned by the
/// manager (C keeps every local cache on the manager's `localCaches` list so
/// that garbage collection can clear dead entries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DdLocalCache(usize);

/// Local cache data (`struct DdLocalCache`). Item `i` has key
/// `keys[i*keysize..(i+1)*keysize]` and value `values[i]` (`NULL` = empty).
#[derive(Debug)]
pub(crate) struct DdLocalCacheData {
    values: Vec<DdNode>,
    keys: Vec<DdNode>,
    /// size of an item in bytes in C (`(keysize + 1) * sizeof(DdNode *)`)
    itemsize: u32,
    keysize: u32,
    slots: u32,
    shift: i32,
    look_ups: f64,
    min_hit: f64,
    hits: f64,
    maxslots: u32,
}

impl DdLocalCacheData {
    /// Sets every item to the C all-zero state (`memset(item, 0, ...)`).
    fn clear(&mut self) {
        self.values.iter_mut().for_each(|v| *v = DdNode::NULL);
        self.keys.iter_mut().for_each(|k| *k = DdNode::NULL);
    }
}

impl DdManager {
    fn local_cache(&mut self, cache: DdLocalCache) -> &mut DdLocalCacheData {
        self.local_caches[cache.0].as_mut().expect("local cache already shut down")
    }

    /// Port of `cuddLocalCacheInit`: initializes a computed table (local
    /// cache) with `key_size` operands. Returns the cache handle.
    #[doc(alias = "cuddLocalCacheInit")]
    pub(crate) fn cudd_local_cache_init(
        &mut self,
        key_size: u32,
        cache_size: u32,
        max_cache_size: u32,
    ) -> Option<DdLocalCache> {
        let itemsize = (key_size + 1) * SIZEOF_PTR as u32;
        let log_size = super::cache::cudd_compute_floor_log2(std::cmp::max(cache_size, self.slots / 2));
        let cache_size = 1u32 << log_size;
        let min_hit = self.min_hit;
        let data = DdLocalCacheData {
            values: vec![DdNode::NULL; cache_size as usize],
            keys: vec![DdNode::NULL; cache_size as usize * key_size as usize],
            itemsize,
            keysize: key_size,
            slots: cache_size,
            shift: (SIZEOF_INT * 8) as i32 - log_size,
            maxslots: std::cmp::min(max_cache_size, self.slots),
            min_hit,
            /* Initialize to avoid division by 0 and immediate resizing. */
            look_ups: (cache_size as f64 * min_hit + 1.0) as i32 as f64,
            hits: 0.0,
        };
        self.memused += cache_size as usize * itemsize as usize + SIZEOF_DDLOCALCACHE;

        /* Add to manager's list of local caches for GC. */
        let id = match self.local_caches.iter().position(|c| c.is_none()) {
            Some(i) => {
                self.local_caches[i] = Some(data);
                i
            }
            None => {
                self.local_caches.push(Some(data));
                self.local_caches.len() - 1
            }
        };
        Some(DdLocalCache(id))
    }

    /// Port of `cuddLocalCacheQuit`: shuts down a local cache.
    #[doc(alias = "cuddLocalCacheQuit")]
    pub(crate) fn cudd_local_cache_quit(&mut self, cache: DdLocalCache) {
        let data = self.local_caches[cache.0].take().expect("local cache already shut down");
        self.memused -= data.slots as usize * data.itemsize as usize + SIZEOF_DDLOCALCACHE;
    }

    /// Port of `cuddLocalCacheInsert`: inserts a result in a local cache.
    #[doc(alias = "cuddLocalCacheInsert")]
    pub(crate) fn cudd_local_cache_insert(&mut self, cache: DdLocalCache, key: &[DdNode], value: DdNode) {
        let c = self.local_cache(cache);
        let ks = c.keysize as usize;
        let posn = dd_lc_hash(&key[..ks], c.shift) as usize;
        c.keys[posn * ks..(posn + 1) * ks].copy_from_slice(&key[..ks]);
        c.values[posn] = value;
    }

    /// Port of `cuddLocalCacheLookup`: looks up in a local cache. Returns
    /// the result if found; `None` otherwise.
    #[doc(alias = "cuddLocalCacheLookup")]
    pub(crate) fn cudd_local_cache_lookup(&mut self, cache: DdLocalCache, key: &[DdNode]) -> Option<DdNode> {
        let c = self.local_cache(cache);
        c.look_ups += 1.0;
        let ks = c.keysize as usize;
        let posn = dd_lc_hash(&key[..ks], c.shift) as usize;
        let value = c.values[posn];
        if !value.is_null() && c.keys[posn * ks..(posn + 1) * ks] == key[..ks] {
            c.hits += 1.0;
            let v = value.regular();
            if self.nodes[v.idx()].ref_ == 0 {
                self.cudd_reclaim(v);
            }
            return Some(value);
        }

        /* Cache miss: decide whether to resize */
        if c.slots < c.maxslots && c.hits > c.look_ups * c.min_hit {
            self.cudd_local_cache_resize(cache);
        }

        None
    }

    /// Port of `cuddLocalCacheClearDead`: clears the dead entries of the
    /// local caches of a manager. Used during garbage collection.
    #[doc(alias = "cuddLocalCacheClearDead")]
    pub(crate) fn cudd_local_cache_clear_dead(&mut self) {
        let (local_caches, t) = self.local_caches_and_tables();
        let nodes = &t.nodes;
        for c in local_caches.iter_mut().flatten() {
            let ks = c.keysize as usize;
            for i in 0..c.slots as usize {
                let v = c.values[i];
                if !v.is_null() {
                    if nodes[v.idx()].ref_ == 0 {
                        c.values[i] = DdNode::NULL;
                    } else if c.keys[i * ks..(i + 1) * ks].iter().any(|k| nodes[k.idx()].ref_ == 0) {
                        c.values[i] = DdNode::NULL;
                    }
                }
            }
        }
    }

    /// Port of `cuddLocalCacheClearAll`: clears the local caches of a
    /// manager. Used before reordering.
    #[doc(alias = "cuddLocalCacheClearAll")]
    pub(crate) fn cudd_local_cache_clear_all(&mut self) {
        for c in self.local_caches.iter_mut().flatten() {
            c.clear();
        }
    }

    /// Port of `cuddLocalCacheResize`: resizes a local cache (doubling it).
    #[doc(alias = "cuddLocalCacheResize")]
    fn cudd_local_cache_resize(&mut self, cache: DdLocalCache) {
        let c = self.local_caches[cache.0].as_mut().expect("local cache already shut down");
        let oldslots = c.slots;
        let slots = oldslots << 1;
        c.slots = slots;
        let ks = c.keysize as usize;

        let old_values = std::mem::replace(&mut c.values, vec![DdNode::NULL; slots as usize]);
        let old_keys = std::mem::replace(&mut c.keys, vec![DdNode::NULL; slots as usize * ks]);
        c.shift -= 1;
        let shift = c.shift;
        let grow = (slots - oldslots) as usize * c.itemsize as usize;

        /* Copy from old cache to new one. */
        for (i, &v) in old_values.iter().enumerate() {
            if !v.is_null() {
                let key = &old_keys[i * ks..(i + 1) * ks];
                let posn = dd_lc_hash(key, shift) as usize;
                c.keys[posn * ks..(posn + 1) * ks].copy_from_slice(key);
                c.values[posn] = v;
            }
        }

        /* Reinitialize measurements so as to avoid division by 0 and
        ** immediate resizing.
        */
        c.look_ups = (slots as f64 * c.min_hit + 1.0) as i32 as f64;
        c.hits = 0.0;
        self.memused += grow;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_cache_and_hash_table() {
        let mut dd = DdManager::init(4, 0, 256, 262144, 0).unwrap();
        let mem0 = dd.read_memory_in_use();
        let x: Vec<DdNode> = (0..4).map(|i| dd.bdd_ith_var(i).unwrap()).collect();
        let c = dd.cudd_local_cache_init(2, 16, 1024).unwrap();
        // slots = max(16, 1024/2) rounded down to a power of 2 = 512.
        assert_eq!(dd.read_memory_in_use(), mem0 + 512 * 24 + 72);
        let f = dd.bdd_and(x[0], x[1]).unwrap();
        dd.ref_(f);
        dd.cudd_local_cache_insert(c, &[x[0], x[1]], f);
        assert_eq!(dd.cudd_local_cache_lookup(c, &[x[0], x[1]]), Some(f));
        assert_eq!(dd.cudd_local_cache_lookup(c, &[x[1], x[0]]), None);
        // A dead value is dropped by garbage collection.
        dd.recursive_deref(f);
        dd.garbage_collect();
        assert_eq!(dd.cudd_local_cache_lookup(c, &[x[0], x[1]]), None);
        dd.cudd_local_cache_quit(c);
        assert_eq!(dd.read_memory_in_use(), mem0);

        let mut h = DdHashTable::cudd_hash_table_init(&mut dd, 2, 2).unwrap();
        let one = dd.read_one();
        for i in 0..4 {
            for j in 0..4 {
                assert_eq!(h.cudd_hash_table_insert2(&mut dd, x[i], x[j], one, 2), 1);
            }
        }
        // Resized several times; two-key items are rehashed correctly.
        assert_eq!(h.cudd_hash_table_lookup2(&mut dd, x[3], x[2]), Some(one));
        assert_eq!(h.cudd_hash_table_lookup2(&mut dd, x[3], x[2]), Some(one));
        assert_eq!(h.cudd_hash_table_lookup2(&mut dd, x[3], x[2]), None);
        h.cudd_hash_table_quit(&mut dd);
        assert_eq!(dd.debug_check(), 0);
    }
}
