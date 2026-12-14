//! Port of `nanotrav/ntrHeap.c`: a heap-based priority queue.
//!
//! The C queue stores `void *` items; this one is generic over the item type
//! (nanotrav stores `DdNode` handles). The slot array keeps C's explicit
//! `size` and doubling policy.

/// Entry of NtrHeap (`NtrHeapSlot`).
#[derive(Clone, Copy, Debug)]
struct NtrHeapSlot<T> {
    item: T,
    key: i32,
}

/// Heap-based priority queue (`NtrHeap`).
#[derive(Clone, Debug)]
pub struct NtrHeap<T> {
    size: i32,
    slots: Vec<NtrHeapSlot<T>>,
}

fn parent(i: usize) -> usize {
    (i - 1) >> 1
}
fn right(i: usize) -> usize {
    (i + 1) << 1
}
fn left(i: usize) -> usize {
    (i << 1) | 1
}

impl<T: Copy> NtrHeap<T> {
    /// Port of `Ntr_InitHeap`: initializes a priority queue with room for
    /// `size` items.
    #[doc(alias = "Ntr_InitHeap")]
    pub fn init_heap(size: i32) -> Option<NtrHeap<T>> {
        Some(NtrHeap {
            size,
            slots: Vec::with_capacity(size.max(0) as usize),
        })
    }

    /// Port of `Ntr_HeapInsert`: inserts an item in a priority queue.
    /// Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Ntr_HeapInsert")]
    pub fn heap_insert(&mut self, item: T, key: i32) -> i32 {
        let mut i = self.slots.len();
        if i as i32 == self.size && !self.heap_resize() {
            return 0;
        }
        self.slots.push(NtrHeapSlot { item, key });
        while i > 0 && self.slots[parent(i)].key > key {
            self.slots[i] = self.slots[parent(i)];
            i = parent(i);
        }
        self.slots[i] = NtrHeapSlot { item, key };
        1
    }

    /// Port of `Ntr_HeapExtractMin`: extracts the element with the minimum
    /// key from a priority queue. Returns the item and its key, or `None` if
    /// the queue is empty (C returns 0).
    #[doc(alias = "Ntr_HeapExtractMin")]
    pub fn heap_extract_min(&mut self) -> Option<(T, i32)> {
        if self.slots.is_empty() {
            return None;
        }
        let min = self.slots[0];
        let last = self.slots.pop().expect("non-empty heap");
        if !self.slots.is_empty() {
            self.slots[0] = last;
            self.heapify(0);
        }
        Some((min.item, min.key))
    }

    /// Port of `Ntr_HeapCount`: returns the number of items in a priority
    /// queue.
    #[doc(alias = "Ntr_HeapCount")]
    pub fn heap_count(&self) -> i32 {
        self.slots.len() as i32
    }

    /// Port of `Ntr_HeapClone`: clones a priority queue.
    #[doc(alias = "Ntr_HeapClone")]
    pub fn heap_clone(&self) -> Option<NtrHeap<T>> {
        Some(self.clone())
    }

    /// Port of `Ntr_HeapForeach`: calls a function on all items in a heap,
    /// in slot order.
    #[doc(alias = "Ntr_HeapForeach")]
    pub fn heap_foreach<F: FnMut(T)>(&self, mut f: F) {
        for slot in &self.slots {
            f(slot.item);
        }
    }

    /// Port of `Ntr_TestHeap`: tests the heap property of a priority queue
    /// below slot `i`. Returns 1 if successful; 0 otherwise.
    #[doc(alias = "Ntr_TestHeap")]
    pub fn test_heap(&self, i: usize) -> i32 {
        let nslots = self.slots.len();
        if i > 0 && self.slots[i].key < self.slots[parent(i)].key {
            return 0;
        }
        if left(i) < nslots && self.test_heap(left(i)) == 0 {
            return 0;
        }
        if right(i) < nslots && self.test_heap(right(i)) == 0 {
            return 0;
        }
        1
    }

    /// Port of `ntrHeapify`: maintains the heap property of a priority
    /// queue.
    fn heapify(&mut self, i: usize) {
        let l = left(i);
        let r = right(i);
        let nslots = self.slots.len();
        let key = self.slots[i].key;
        let mut smallest = if l < nslots && self.slots[l].key < key { l } else { i };
        if r < nslots && self.slots[r].key < self.slots[smallest].key {
            smallest = r;
        }
        if smallest != i {
            self.slots.swap(i, smallest);
            self.heapify(smallest);
        }
    }

    /// Port of `ntrHeapResize`: doubles the number of available slots.
    /// (C would keep a size of 0 at 0 and then write past the array; here
    /// the size becomes at least 1.)
    fn heap_resize(&mut self) -> bool {
        let newlength = (2 * self.size).max(1);
        self.slots.reserve((newlength - self.size).max(0) as usize);
        self.size = newlength;
        debug_assert!(self.test_heap(0) == 1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heap_orders_by_key() {
        let mut h: NtrHeap<u32> = NtrHeap::init_heap(2).unwrap();
        for (item, key) in [(1, 5), (2, 3), (3, 9), (4, 1), (5, 3)] {
            assert_eq!(h.heap_insert(item, key), 1);
            assert_eq!(h.test_heap(0), 1);
        }
        let mut keys = Vec::new();
        while let Some((_, k)) = h.heap_extract_min() {
            keys.push(k);
        }
        assert_eq!(keys, vec![1, 3, 3, 5, 9]);
    }
}
