//! Level queues (port of `cuddLevelQ.c`).
//!
//! A level queue is a queue where inserts are based on the levels of the
//! nodes. Within each level the policy is FIFO. Level queues are useful in
//! traversing a BDD top-down. Queue items are kept in a free list when
//! dequeued for efficiency.
//!
//! C stores caller-defined structs whose first three fields are `next`,
//! `cnext` and `key`; the queue allocates `itemSize` bytes per item and
//! clears them with `memset`. Here the queue is generic over the caller's
//! payload `T`, items live in an arena addressed by `u32` handles, and
//! `T::default()` plays the role of the cleared memory.

use super::cudd_int::*;

/// End of a list (C `NULL` item pointer).
pub(crate) const LQ_NIL: u32 = u32::MAX;

/// Port of `DdQueueItem`: one item of a level queue.
#[derive(Debug, Clone)]
pub(crate) struct DdQueueItem<T> {
    /// next item in the queue
    next: u32,
    /// next item in the collision chain of the hash table
    cnext: u32,
    /// the key (a node)
    pub(crate) key: DdNode,
    /// caller-defined fields (zeroed on allocation)
    pub(crate) data: T,
}

/// Port of `DdLevelQueue`.
#[derive(Debug)]
pub(crate) struct DdLevelQueue<T> {
    /// first item of the queue (`LQ_NIL` if empty)
    pub(crate) first: u32,
    /// insertion points for all levels
    last: Vec<u32>,
    /// list of free items
    freelist: u32,
    /// hash table buckets
    buckets: Vec<u32>,
    /// item storage (C allocates each item separately)
    items: Vec<DdQueueItem<T>>,
    /// number of levels
    levels: i32,
    /// number of items in the queue
    pub(crate) size: i32,
    /// threshold for hash table resizing
    maxsize: i32,
    /// number of hash buckets
    num_buckets: i32,
    /// shift used in the hash function
    shift: i32,
}

/// `lqHash`: hash function for the table of a level queue.
#[doc(alias = "lqHash")]
#[inline(always)]
fn lq_hash(key: DdNode, shift: i32) -> u32 {
    uptr(key.ptr()).wrapping_mul(DD_P1) >> shift
}

impl<T: Default> DdLevelQueue<T> {
    /// Port of `cuddLevelQueueInit`: initializes a level queue.
    ///
    /// `itemSize` is implied by `T`. Returns `None` only where C fails to
    /// allocate (never, in Rust).
    #[doc(alias = "cuddLevelQueueInit")]
    pub(crate) fn cudd_level_queue_init(levels: i32, num_buckets: i32, _manager: &DdManager) -> Option<Self> {
        /* Use a hash table to test for uniqueness. */
        let num_buckets = if num_buckets < 2 { 2 } else { num_buckets };
        let log_size = super::cache::cudd_compute_floor_log2(num_buckets as u32);
        let nb = 1i32 << log_size;
        Some(DdLevelQueue {
            first: LQ_NIL,
            last: vec![LQ_NIL; levels.max(0) as usize],
            freelist: LQ_NIL,
            buckets: vec![LQ_NIL; nb as usize],
            items: Vec::new(),
            levels,
            size: 0,
            maxsize: nb * DD_MAX_SUBTABLE_DENSITY as i32,
            num_buckets: nb,
            shift: (SIZEOF_INT * 8) as i32 - log_size,
        })
    }

    /// Port of `cuddLevelQueueQuit`: shuts down a level queue and releases
    /// all the associated memory.
    #[doc(alias = "cuddLevelQueueQuit")]
    pub(crate) fn cudd_level_queue_quit(self) {}

    /// Key of item `item`.
    #[inline]
    pub(crate) fn key(&self, item: u32) -> DdNode {
        self.items[item as usize].key
    }

    /// Caller-defined fields of item `item`.
    #[inline]
    pub(crate) fn data(&self, item: u32) -> &T {
        &self.items[item as usize].data
    }

    /// Caller-defined fields of item `item` (mutable).
    #[inline]
    pub(crate) fn data_mut(&mut self, item: u32) -> &mut T {
        &mut self.items[item as usize].data
    }

    /// Gets a free item from either the free list or the memory manager
    /// and initializes it (C: `memset(item, 0, itemsize); item->key = key`).
    fn get_item(&mut self, key: DdNode) -> u32 {
        let item = if self.freelist == LQ_NIL {
            self.items.push(DdQueueItem { next: LQ_NIL, cnext: LQ_NIL, key, data: T::default() });
            (self.items.len() - 1) as u32
        } else {
            let item = self.freelist;
            self.freelist = self.items[item as usize].next;
            item
        };
        let it = &mut self.items[item as usize];
        it.next = LQ_NIL;
        it.cnext = LQ_NIL;
        it.data = T::default();
        it.key = key;
        item
    }

    /// Port of `cuddLevelQueueEnqueue`: inserts a new key in a level queue.
    ///
    /// A new entry is created in the queue only if the node is not already
    /// enqueued. Returns the queue item if successful; `None` otherwise.
    #[doc(alias = "cuddLevelQueueEnqueue")]
    pub(crate) fn cudd_level_queue_enqueue(&mut self, key: DdNode, level: i32) -> Option<u32> {
        debug_assert!(level < self.levels);
        /* Check whether entry for this node exists. */
        if let Some(item) = self.hash_lookup(key) {
            return Some(item);
        }

        /* Get a free item from either the free list or the memory manager. */
        let item = self.get_item(key);

        /* Update stats. */
        self.size += 1;

        let level = level as usize;
        if self.last[level] != LQ_NIL {
            /* There are already items for this level in the queue. */
            let l = self.last[level] as usize;
            self.items[item as usize].next = self.items[l].next;
            self.items[l].next = item;
        } else {
            /* There are no items at the current level.  Look for the first
            ** non-empty level preceeding this one. */
            let mut plevel = level;
            while plevel != 0 && self.last[plevel] == LQ_NIL {
                plevel -= 1;
            }
            if self.last[plevel] == LQ_NIL {
                /* No element precedes this one in the queue. */
                self.items[item as usize].next = self.first;
                self.first = item;
            } else {
                let l = self.last[plevel] as usize;
                self.items[item as usize].next = self.items[l].next;
                self.items[l].next = item;
            }
        }
        self.last[level] = item;

        /* Insert entry for the key in the hash table. */
        if self.hash_insert(item) == 0 {
            return None;
        }
        Some(item)
    }

    /// Port of `cuddLevelQueueFirst`: inserts the first key in a level
    /// queue. Returns the queue item if successful; `None` otherwise.
    #[doc(alias = "cuddLevelQueueFirst")]
    pub(crate) fn cudd_level_queue_first(&mut self, key: DdNode, level: i32) -> Option<u32> {
        debug_assert!(level < self.levels);
        debug_assert!(self.hash_lookup(key).is_none());

        /* Get a free item from either the free list or the memory manager. */
        let item = self.get_item(key);

        /* Update stats. */
        self.size = 1;

        /* No element precedes this one in the queue. */
        self.first = item;
        self.last[level as usize] = item;

        /* Insert entry for the key in the hash table. */
        if self.hash_insert(item) == 0 {
            return None;
        }
        Some(item)
    }

    /// Port of `cuddLevelQueueDequeue`: removes an item from the front of a
    /// level queue.
    #[doc(alias = "cuddLevelQueueDequeue")]
    pub(crate) fn cudd_level_queue_dequeue(&mut self, level: i32) {
        let item = self.first;

        /* Delete from the hash table. */
        self.hash_delete(item);

        /* Since we delete from the front, if this is the last item for
        ** its level, there are no other items for the same level. */
        if self.last[level as usize] == item {
            self.last[level as usize] = LQ_NIL;
        }

        self.first = self.items[item as usize].next;
        /* Put item on the free list. */
        self.items[item as usize].next = self.freelist;
        self.freelist = item;
        /* Update stats. */
        self.size -= 1;
    }

    /// Port of `hashLookup`: looks up a key in the hash table of a level
    /// queue.
    #[doc(alias = "hashLookup")]
    fn hash_lookup(&self, key: DdNode) -> Option<u32> {
        let posn = lq_hash(key, self.shift) as usize;
        let mut item = self.buckets[posn];

        while item != LQ_NIL {
            if self.items[item as usize].key == key {
                return Some(item);
            }
            item = self.items[item as usize].cnext;
        }
        None
    }

    /// Port of `hashInsert`: inserts an item in the hash table of a level
    /// queue. No check is performed to see if an item with the same key is
    /// already in the hash table. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "hashInsert")]
    fn hash_insert(&mut self, item: u32) -> i32 {
        if self.size > self.maxsize {
            let result = self.hash_resize();
            if result == 0 {
                return 0;
            }
        }

        let posn = lq_hash(self.items[item as usize].key, self.shift) as usize;
        self.items[item as usize].cnext = self.buckets[posn];
        self.buckets[posn] = item;
        1
    }

    /// Port of `hashDelete`: removes an item from the hash table of a level
    /// queue. Nothing is done if the item is not in the table.
    #[doc(alias = "hashDelete")]
    fn hash_delete(&mut self, item: u32) {
        let posn = lq_hash(self.items[item as usize].key, self.shift) as usize;
        let mut prev_item = self.buckets[posn];

        if prev_item == LQ_NIL {
            return;
        }
        if prev_item == item {
            self.buckets[posn] = self.items[prev_item as usize].cnext;
            return;
        }

        while self.items[prev_item as usize].cnext != LQ_NIL {
            if self.items[prev_item as usize].cnext == item {
                self.items[prev_item as usize].cnext = self.items[item as usize].cnext;
                return;
            }
            prev_item = self.items[prev_item as usize].cnext;
        }
    }

    /// Port of `hashResize`: resizes the hash table of a level queue.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "hashResize")]
    fn hash_resize(&mut self) -> i32 {
        let old_num_buckets = self.num_buckets;
        /* Compute the new size of the subtable. */
        let num_buckets = old_num_buckets << 1;
        let old_buckets = std::mem::replace(&mut self.buckets, vec![LQ_NIL; num_buckets as usize]);
        self.num_buckets = num_buckets;
        self.shift -= 1;
        let shift = self.shift;
        self.maxsize <<= 1;
        for j in 0..old_num_buckets as usize {
            let mut item = old_buckets[j];
            while item != LQ_NIL {
                let next = self.items[item as usize].cnext;
                let posn = lq_hash(self.items[item as usize].key, shift) as usize;
                self.items[item as usize].cnext = self.buckets[posn];
                self.buckets[posn] = item;
                item = next;
            }
        }
        1
    }
}
