//! Port of `st/st.c`: the symbol table (chained hash table) package.
//!
//! The C table stores `void *` keys and records and calls user-supplied
//! comparison and hash functions. Here [`StTable<K, V>`] is generic and the
//! functions are closures. The bucket array, the collision chains (new entries
//! are pushed at the head), the growth rule (`rehash`), the optional
//! move-to-front on lookup, and the iteration order of `st_foreach` and the
//! generators are those of the C code, so any output that depends on the
//! order in which C visits a table is reproduced exactly.
//!
//! Entries live in a slab (`Vec`) and chains are linked by `u32` indices. The
//! links are `Cell`s so that lookups can take `&self` and still perform the
//! move-to-front of tables created with a non-zero `reorder_flag`.
//!
//! The C predefined functions `st_numhash`, `st_ptrhash`, `st_numcmp`,
//! `st_ptrcmp` work on the bits of a `void *`; here they work on any key that
//! implements [`StKeyBits`], which gives the `uintptr_t` value C would see.

use std::cell::Cell;
use std::rc::Rc;

/// Value returned if memory is exhausted (kept for faithful ports of C code
/// that test for it; the Rust table never returns it).
pub const ST_OUT_OF_MEM: i32 = -10000;
/// Default value for the maximum table density.
pub const ST_DEFAULT_MAX_DENSITY: i32 = 5;
/// Default value for the initial table size.
pub const ST_DEFAULT_INIT_TABLE_SIZE: i32 = 11;
/// Default table growth factor.
pub const ST_DEFAULT_GROW_FACTOR: f64 = 2.0;
/// Default table reorder flag.
pub const ST_DEFAULT_REORDER_FLAG: i32 = 0;

/// Return values of the function passed to [`StTable::foreach`]
/// (`enum st_retval`).
#[doc(alias = "st_retval")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StRetval {
    /// `ST_CONTINUE`
    Continue,
    /// `ST_STOP`
    Stop,
    /// `ST_DELETE`
    Delete,
}

/// Comparison function (`st_compare_t`): returns 0 iff the keys are equal.
pub type StCompareFn<K> = Rc<dyn Fn(&K, &K) -> i32>;
/// Hash function (`st_hash_t`): returns a value in `0..modulus`.
pub type StHashFn<K> = Rc<dyn Fn(&K, i32) -> i32>;

/// Keys that C would pass as a `void *` holding a number or a pointer: gives
/// the `uintptr_t` value used by `st_numhash`, `st_ptrhash`, `st_numcmp` and
/// `st_ptrcmp`. Signed integers are sign-extended, as with
/// `(void *)(intptr_t) n` in C.
pub trait StKeyBits {
    /// The `uintptr_t` value of the key.
    fn st_bits(&self) -> usize;
}

macro_rules! st_key_bits_unsigned {
    ($($t:ty),*) => {$(
        impl StKeyBits for $t {
            #[inline]
            fn st_bits(&self) -> usize { *self as usize }
        }
    )*};
}
macro_rules! st_key_bits_signed {
    ($($t:ty),*) => {$(
        impl StKeyBits for $t {
            #[inline]
            fn st_bits(&self) -> usize { *self as isize as usize }
        }
    )*};
}
st_key_bits_unsigned!(u8, u16, u32, u64, usize);
st_key_bits_signed!(i8, i16, i32, i64, isize);

/// Amount by which pointers are shifted right when hashing (64-bit C build).
const ST_SHIFT: u32 = 3;

/// Integral number hash function (`ST_NUMHASH`).
///
/// C origin: `st_numhash` (same name).
#[inline]
pub fn st_numhash<K: StKeyBits + ?Sized>(x: &K, size: i32) -> i32 {
    (x.st_bits() % (size as usize)) as i32
}

/// Pointer hash function (`ST_PTRHASH`).
///
/// C origin: `st_ptrhash` (same name).
#[inline]
pub fn st_ptrhash<K: StKeyBits + ?Sized>(x: &K, size: i32) -> i32 {
    ((x.st_bits() >> ST_SHIFT) % (size as usize)) as i32
}

/// Integral number comparison function (`ST_NUMCMP`): 0 iff equal.
///
/// C origin: `st_numcmp` (same name).
#[inline]
pub fn st_numcmp<K: StKeyBits + ?Sized>(x: &K, y: &K) -> i32 {
    (x.st_bits() != y.st_bits()) as i32
}

/// Pointer comparison function (`ST_NUMCMP`): 0 iff equal.
///
/// C origin: `st_ptrcmp` (same name).
#[inline]
pub fn st_ptrcmp<K: StKeyBits + ?Sized>(x: &K, y: &K) -> i32 {
    (x.st_bits() != y.st_bits()) as i32
}

/// String hash function. Bytes are taken as C `char` (signed on x86) and the
/// string ends at the first NUL, as in C.
///
/// Deviation where C has undefined behaviour: C returns
/// `((val < 0) ? -val : val) % modulus` with `int val`; for `val == INT_MIN`
/// the negation overflows (in practice it stays `INT_MIN`, and the result is a
/// negative bin index, a heap underflow in `st_insert`). The port takes the
/// absolute value as unsigned, so the result is always in `0..modulus`; for
/// every other `val` it equals C's. Example: `"dOhCPJ"` hashes to `INT_MIN`.
///
/// C origin: `st_strhash` (same name).
pub fn st_strhash<K: AsRef<[u8]> + ?Sized>(string: &K, modulus: i32) -> i32 {
    let mut val: i32 = 0;
    for &c in string.as_ref() {
        if c == 0 {
            break;
        }
        val = val.wrapping_mul(997).wrapping_add(c as i8 as i32);
    }
    (val.unsigned_abs() % modulus as u32) as i32
}

#[doc(alias = "strcmp")]
/// `strcmp` on the C-string view of two keys (sign of the first differing
/// `unsigned char`), for tables created as `st_init_table(strcmp, st_strhash)`.
pub fn st_strcmp<K: AsRef<[u8]> + ?Sized>(a: &K, b: &K) -> i32 {
    let a = a.as_ref();
    let b = b.as_ref();
    let mut i = 0;
    loop {
        let ca = a.get(i).copied().unwrap_or(0);
        let cb = b.get(i).copied().unwrap_or(0);
        if ca != cb || ca == 0 {
            return ca as i32 - cb as i32;
        }
        i += 1;
    }
}

/// Chain terminator (C `NIL(st_table_entry)`).
const NIL: u32 = u32::MAX;

/// Symbol table entry (`st_table_entry`).
#[doc(alias = "st_table_entry")]
#[derive(Clone)]
struct StTableEntry<K, V> {
    key: K,
    record: V,
    next: Cell<u32>,
}

/// Symbol table (`st_table`).
#[doc(alias = "st_table")]
pub struct StTable<K, V> {
    compare: StCompareFn<K>,
    hash: StHashFn<K>,
    num_bins: i32,
    num_entries: i32,
    max_density: i32,
    reorder_flag: i32,
    grow_factor: f64,
    bins: Vec<Cell<u32>>,
    entries: Vec<Option<StTableEntry<K, V>>>,
    free: Vec<u32>,
}

impl<K, V> std::fmt::Debug for StTable<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StTable")
            .field("num_bins", &self.num_bins)
            .field("num_entries", &self.num_entries)
            .finish()
    }
}

/// Symbol table generator (`st_generator`).
#[doc(alias = "st_generator")]
pub struct StGenerator<'a, K, V> {
    table: &'a StTable<K, V>,
    entry: u32,
    index: i32,
}

impl<K: StKeyBits + 'static, V> StTable<K, V> {
    /// `st_init_table(st_numcmp, st_numhash)`.
    pub fn new_num() -> Self {
        Self::init_table(|a: &K, b: &K| st_numcmp(a, b), |k: &K, m| st_numhash(k, m))
    }

    /// `st_init_table(st_ptrcmp, st_ptrhash)`.
    pub fn new_ptr() -> Self {
        Self::init_table(|a: &K, b: &K| st_ptrcmp(a, b), |k: &K, m| st_ptrhash(k, m))
    }
}

impl<K: AsRef<[u8]> + 'static, V> StTable<K, V> {
    /// `st_init_table(strcmp, st_strhash)`.
    pub fn new_str() -> Self {
        Self::init_table(|a: &K, b: &K| st_strcmp(a, b), |k: &K, m| st_strhash(k, m))
    }
}

impl<K, V> StTable<K, V> {
    /// Creates and initializes a table with the comparison function `compare`
    /// (0 iff equal) and the hash function `hash` (in `0..modulus`).
    #[doc(alias = "st_init_table")]
    pub fn init_table<C, H>(compare: C, hash: H) -> Self
    where
        C: Fn(&K, &K) -> i32 + 'static,
        H: Fn(&K, i32) -> i32 + 'static,
    {
        Self::init_table_with_params(
            compare,
            hash,
            ST_DEFAULT_INIT_TABLE_SIZE,
            ST_DEFAULT_MAX_DENSITY,
            ST_DEFAULT_GROW_FACTOR,
            ST_DEFAULT_REORDER_FLAG,
        )
    }

    /// Creates a table with given parameters: initial `size` (number of
    /// bins), maximum average chain length `density`, `grow_factor`, and
    /// `reorder_flag` (if non-zero, found entries move to the front of their
    /// chain).
    #[doc(alias = "st_init_table_with_params")]
    pub fn init_table_with_params<C, H>(
        compare: C,
        hash: H,
        size: i32,
        density: i32,
        grow_factor: f64,
        reorder_flag: i32,
    ) -> Self
    where
        C: Fn(&K, &K) -> i32 + 'static,
        H: Fn(&K, i32) -> i32 + 'static,
    {
        let size = if size <= 0 { 1 } else { size };
        StTable {
            compare: Rc::new(compare),
            hash: Rc::new(hash),
            num_bins: size,
            num_entries: 0,
            max_density: density,
            reorder_flag,
            grow_factor,
            bins: (0..size).map(|_| Cell::new(NIL)).collect(),
            entries: Vec::new(),
            free: Vec::new(),
        }
    }

    /// Like [`init_table_with_params`](Self::init_table_with_params), but the
    /// comparison and hash functions get the extra argument `arg`.
    #[doc(alias = "st_init_table_with_params_and_arg")]
    pub fn init_table_with_params_and_arg<A, C, H>(
        compare: C,
        hash: H,
        arg: A,
        size: i32,
        density: i32,
        growth_factor: f64,
        reorder_flag: i32,
    ) -> Self
    where
        A: 'static,
        C: Fn(&K, &K, &A) -> i32 + 'static,
        H: Fn(&K, i32, &A) -> i32 + 'static,
    {
        let arg = Rc::new(arg);
        let arg2 = Rc::clone(&arg);
        Self::init_table_with_params(
            move |a: &K, b: &K| compare(a, b, &arg),
            move |k: &K, m: i32| hash(k, m, &arg2),
            size,
            density,
            growth_factor,
            reorder_flag,
        )
    }

    /// Like [`init_table`](Self::init_table), but the comparison and hash
    /// functions get the extra argument `arg`.
    #[doc(alias = "st_init_table_with_arg")]
    pub fn init_table_with_arg<A, C, H>(compare: C, hash: H, arg: A) -> Self
    where
        A: 'static,
        C: Fn(&K, &K, &A) -> i32 + 'static,
        H: Fn(&K, i32, &A) -> i32 + 'static,
    {
        Self::init_table_with_params_and_arg(
            compare,
            hash,
            arg,
            ST_DEFAULT_INIT_TABLE_SIZE,
            ST_DEFAULT_MAX_DENSITY,
            ST_DEFAULT_GROW_FACTOR,
            ST_DEFAULT_REORDER_FLAG,
        )
    }

    #[inline]
    fn entry(&self, e: u32) -> &StTableEntry<K, V> {
        self.entries[e as usize].as_ref().expect("live st entry")
    }

    #[inline]
    fn entry_mut(&mut self, e: u32) -> &mut StTableEntry<K, V> {
        self.entries[e as usize].as_mut().expect("live st entry")
    }

    /// Sets the link `*last`, where `last` is either the bin head
    /// (`prev == None`) or the `next` field of entry `prev`.
    #[inline]
    fn set_link(&self, hash_val: usize, prev: Option<u32>, value: u32) {
        match prev {
            None => self.bins[hash_val].set(value),
            Some(p) => self.entry(p).next.set(value),
        }
    }

    /// Computes the hash of one entry.
    ///
    /// C origin: macro `do_hash` (same name).
    #[inline]
    fn do_hash(&self, key: &K) -> usize {
        (self.hash)(key, self.num_bins) as usize
    }

    /// `FIND_ENTRY`: returns the entry with `key` (or `NIL`) and its
    /// predecessor in the chain *before* the optional move-to-front.
    #[doc(alias = "FIND_ENTRY", alias = "PTR_NOT_EQUAL", alias = "EQUAL")]
    fn find_entry(&self, hash_val: usize, key: &K) -> (u32, Option<u32>) {
        let mut prev = None;
        let mut ptr = self.bins[hash_val].get();
        while ptr != NIL && (self.compare)(key, &self.entry(ptr).key) != 0 {
            prev = Some(ptr);
            ptr = self.entry(ptr).next.get();
        }
        if ptr != NIL && self.reorder_flag != 0 {
            let next = self.entry(ptr).next.get();
            self.set_link(hash_val, prev, next);
            self.entry(ptr).next.set(self.bins[hash_val].get());
            self.bins[hash_val].set(ptr);
        }
        (ptr, prev)
    }

    /// Allocates a new entry pushed at the head of bin `hash_val` (the body
    /// of `ADD_DIRECT` after the density check).
    #[doc(alias = "ADD_DIRECT")]
    fn push_entry(&mut self, hash_val: usize, key: K, record: V) -> u32 {
        let e = StTableEntry {
            key,
            record,
            next: Cell::new(self.bins[hash_val].get()),
        };
        let idx = match self.free.pop() {
            Some(i) => {
                self.entries[i as usize] = Some(e);
                i
            }
            None => {
                self.entries.push(Some(e));
                (self.entries.len() - 1) as u32
            }
        };
        self.bins[hash_val].set(idx);
        self.num_entries += 1;
        idx
    }

    /// Releases the slab slot of an entry that is no longer linked.
    fn release_entry(&mut self, e: u32) -> StTableEntry<K, V> {
        let entry = self.entries[e as usize].take().expect("live st entry");
        self.free.push(e);
        entry
    }

    /// Looks up `key`. Returns the associated value if found (C returns 1
    /// and stores the record through `value`).
    #[doc(alias = "st_lookup", alias = "st_lookup_int")]
    pub fn lookup(&self, key: &K) -> Option<&V> {
        let hash_val = self.do_hash(key);
        let (ptr, _) = self.find_entry(hash_val, key);
        if ptr == NIL {
            None
        } else {
            Some(&self.entry(ptr).record)
        }
    }

    /// Checks whether `key` is in the table (`st_is_member` macro).
    #[doc(alias = "st_is_member")]
    pub fn is_member(&self, key: &K) -> bool {
        self.lookup(key).is_some()
    }

    /// Inserts `value` under `key`. Returns 1 if there was already an entry
    /// under the key (its value is replaced and the old key is kept), 0 if a
    /// new entry was created.
    #[doc(alias = "st_insert")]
    pub fn insert(&mut self, key: K, value: V) -> i32 {
        let mut hash_val = self.do_hash(&key);
        let (ptr, _) = self.find_entry(hash_val, &key);
        if ptr == NIL {
            if self.num_entries / self.num_bins >= self.max_density {
                self.rehash();
                hash_val = self.do_hash(&key);
            }
            self.push_entry(hash_val, key, value);
            0
        } else {
            self.entry_mut(ptr).record = value;
            1
        }
    }

    /// Places `value` under `key` without checking whether `key` is already
    /// in the table. Returns 1.
    #[doc(alias = "st_add_direct")]
    pub fn add_direct(&mut self, key: K, value: V) -> i32 {
        if self.num_entries / self.num_bins >= self.max_density {
            self.rehash();
        }
        let hash_val = self.do_hash(&key);
        self.push_entry(hash_val, key, value);
        1
    }

    /// Looks up `key`; if not found, creates an entry whose value is
    /// `V::default()` (C: `NULL`). Returns 1 if the entry existed and 0 if it
    /// was created, together with the slot holding the value.
    #[doc(alias = "st_find_or_add")]
    pub fn find_or_add(&mut self, key: K) -> (i32, &mut V)
    where
        V: Default,
    {
        let mut hash_val = self.do_hash(&key);
        let (ptr, _) = self.find_entry(hash_val, &key);
        if ptr == NIL {
            if self.num_entries / self.num_bins >= self.max_density {
                self.rehash();
                hash_val = self.do_hash(&key);
            }
            let e = self.push_entry(hash_val, key, V::default());
            (0, &mut self.entry_mut(e).record)
        } else {
            (1, &mut self.entry_mut(ptr).record)
        }
    }

    /// Like [`find_or_add`](Self::find_or_add), but does not create an entry.
    #[doc(alias = "st_find")]
    pub fn find(&mut self, key: &K) -> Option<&mut V> {
        let hash_val = self.do_hash(key);
        let (ptr, _) = self.find_entry(hash_val, key);
        if ptr == NIL {
            None
        } else {
            Some(&mut self.entry_mut(ptr).record)
        }
    }

    /// Returns a copy of the table and all its members. As in C, each chain
    /// of the copy is in the reverse order of the original chain.
    #[doc(alias = "st_copy")]
    pub fn copy(&self) -> StTable<K, V>
    where
        K: Clone,
        V: Clone,
    {
        let mut new_table = StTable {
            compare: Rc::clone(&self.compare),
            hash: Rc::clone(&self.hash),
            num_bins: self.num_bins,
            num_entries: 0,
            max_density: self.max_density,
            reorder_flag: self.reorder_flag,
            grow_factor: self.grow_factor,
            bins: (0..self.num_bins).map(|_| Cell::new(NIL)).collect(),
            entries: Vec::with_capacity(self.num_entries as usize),
            free: Vec::new(),
        };
        for i in 0..self.num_bins as usize {
            let mut ptr = self.bins[i].get();
            while ptr != NIL {
                let e = self.entry(ptr);
                new_table.push_entry(i, e.key.clone(), e.record.clone());
                ptr = e.next.get();
            }
        }
        debug_assert_eq!(new_table.num_entries, self.num_entries);
        new_table
    }

    /// Deletes the entry with key `key`. Returns the stored key and value if
    /// found (C returns 1 and stores them through `keyp` and `value`).
    ///
    /// Deviation: for tables with a non-zero `reorder_flag`, C unlinks the
    /// entry through a stale pointer after moving it to the front of its
    /// chain (corrupting the chain unless the entry was already first); here
    /// the entry is unlinked correctly.
    #[doc(alias = "st_delete", alias = "st_delete_int")]
    pub fn delete(&mut self, key: &K) -> Option<(K, V)> {
        let hash_val = self.do_hash(key);
        let (ptr, prev) = self.find_entry(hash_val, key);
        if ptr == NIL {
            return None;
        }
        let next = self.entry(ptr).next.get();
        // After a move-to-front the entry is at the head of the chain.
        let prev = if self.reorder_flag != 0 { None } else { prev };
        self.set_link(hash_val, prev, next);
        self.num_entries -= 1;
        let e = self.release_entry(ptr);
        Some((e.key, e.record))
    }

    /// Returns the number of entries in the table.
    #[doc(alias = "st_count")]
    pub fn count(&self) -> i32 {
        self.num_entries
    }

    /// Iterates over the elements of the table in C order, calling
    /// `func(key, value)`. `Continue` goes on, `Stop` returns 0 at once,
    /// `Delete` removes (and drops) the entry and goes on. Returns 1 if all
    /// items were visited.
    #[doc(alias = "st_foreach")]
    pub fn foreach<F>(&mut self, mut func: F) -> i32
    where
        F: FnMut(&K, &mut V) -> StRetval,
    {
        for i in 0..self.num_bins as usize {
            let mut prev: Option<u32> = None;
            let mut ptr = self.bins[i].get();
            while ptr != NIL {
                let retval = {
                    let e = self.entry_mut(ptr);
                    func(&e.key, &mut e.record)
                };
                match retval {
                    StRetval::Continue => {
                        prev = Some(ptr);
                        ptr = self.entry(ptr).next.get();
                    }
                    StRetval::Stop => return 0,
                    StRetval::Delete => {
                        let next = self.entry(ptr).next.get();
                        self.set_link(i, prev, next);
                        self.num_entries -= 1;
                        self.release_entry(ptr);
                        ptr = next;
                    }
                }
            }
        }
        1
    }

    /// Returns a generator that yields each (key, value) pair in C order.
    #[doc(alias = "st_init_gen", alias = "st_foreach_item", alias = "st_foreach_item_int")]
    pub fn init_gen(&self) -> StGenerator<'_, K, V> {
        StGenerator {
            table: self,
            entry: NIL,
            index: 0,
        }
    }

    /// Same as [`init_gen`](Self::init_gen).
    pub fn iter(&self) -> StGenerator<'_, K, V> {
        self.init_gen()
    }

    /// Number of bins (for tests and statistics).
    pub fn num_bins(&self) -> i32 {
        self.num_bins
    }

    /// `rehash`: grows the bin array by `grow_factor` (made odd) and
    /// reinserts every entry at the head of its new chain, visiting the old
    /// bins in order.
    ///
    /// C origin: static `rehash` (same name).
    fn rehash(&mut self) -> i32 {
        let old_bins = std::mem::take(&mut self.bins);
        let old_num_bins = self.num_bins;
        self.num_bins = (self.grow_factor * old_num_bins as f64) as i32;
        if self.num_bins % 2 == 0 {
            self.num_bins += 1;
        }
        self.num_entries = 0;
        self.bins = (0..self.num_bins).map(|_| Cell::new(NIL)).collect();
        for bin in old_bins.iter().take(old_num_bins as usize) {
            let mut ptr = bin.get();
            while ptr != NIL {
                let next = self.entry(ptr).next.get();
                let hash_val = self.do_hash(&self.entry(ptr).key);
                self.entry(ptr).next.set(self.bins[hash_val].get());
                self.bins[hash_val].set(ptr);
                self.num_entries += 1;
                ptr = next;
            }
        }
        1
    }
}

impl<'a, K, V> StGenerator<'a, K, V> {
    /// Returns the next (key, value) pair in the generation sequence, or
    /// `None` when there are no more items.
    #[doc(alias = "st_gen", alias = "st_gen_int")]
    pub fn gen(&mut self) -> Option<(&'a K, &'a V)> {
        let table = self.table;
        if self.entry == NIL {
            // try to find next entry
            let mut i = self.index;
            while i < table.num_bins {
                if table.bins[i as usize].get() != NIL {
                    self.index = i + 1;
                    self.entry = table.bins[i as usize].get();
                    break;
                }
                i += 1;
            }
            if self.entry == NIL {
                return None; // that's all folks!
            }
        }
        let e = table.entry(self.entry);
        self.entry = e.next.get();
        Some((&e.key, &e.record))
    }
}

impl<'a, K, V> Iterator for StGenerator<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        self.gen()
    }
}

impl<'a, K, V> IntoIterator for &'a StTable<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = StGenerator<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.init_gen()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `"dOhCPJ"` makes the C hash accumulator `INT_MIN` (C: UB, negative bin
    /// index). The port's bin is `2^31 % modulus`, in range, and a string
    /// table stores and finds the key.
    #[test]
    fn strhash_int_min_is_in_range() {
        let mut val: i32 = 0;
        for &c in b"dOhCPJ" {
            val = val.wrapping_mul(997).wrapping_add(c as i8 as i32);
        }
        assert_eq!(val, i32::MIN);
        for m in [1, 2, 7, 11, 13, 1000, i32::MAX] {
            let h = st_strhash("dOhCPJ", m);
            assert_eq!(h as u32, (1u32 << 31) % m as u32);
            assert!((0..m).contains(&h));
        }
        // Other values are C's: `abs(val) % modulus`.
        assert_eq!(st_strhash("ab", 11), (97 * 997 + 98) % 11);
        let mut t: StTable<&str, i32> = StTable::new_str();
        for (i, k) in ["dOhCPJ", "a", "b", "dOhCPJ!"].into_iter().enumerate() {
            t.insert(k, i as i32);
        }
        assert_eq!(t.lookup(&"dOhCPJ"), Some(&0));
        assert_eq!(t.lookup(&"dOhCPJ!"), Some(&3));
    }
}
