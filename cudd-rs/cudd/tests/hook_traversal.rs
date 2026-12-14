//! Hook lists are traversed live, as in C (`hook = hook->next` after each
//! call): a hook added by a running hook runs in the same traversal, a later
//! hook removed by a running hook does not. Regression test for the V-stress
//! finding (the port used to iterate over a snapshot of the list).

use std::cell::{Cell, RefCell};

use cudd::{CuddHookType, CuddReorderingType, DdManager};

thread_local! {
    static CALLS: RefCell<String> = const { RefCell::new(String::new()) };
    static WHERE: Cell<usize> = const { Cell::new(0) };
    static REMOVE: Cell<bool> = const { Cell::new(false) };
}

const LISTS: [CuddHookType; 4] =
    [CuddHookType::PreGcHook, CuddHookType::PostGcHook, CuddHookType::PreReorderingHook, CuddHookType::PostReorderingHook];

fn a(dd: &mut DdManager, _: &str, _: usize) -> i32 {
    CALLS.with(|c| c.borrow_mut().push('A'));
    let w = LISTS[WHERE.with(|w| w.get())];
    if REMOVE.with(|r| r.get()) {
        dd.remove_hook(b, w);
    } else {
        dd.add_hook(b, w);
    }
    1
}

fn b(_: &mut DdManager, _: &str, _: usize) -> i32 {
    CALLS.with(|c| c.borrow_mut().push('B'));
    1
}

fn run(remove: bool) -> Vec<String> {
    REMOVE.with(|r| r.set(remove));
    (0..4)
        .map(|w| {
            WHERE.with(|x| x.set(w));
            let mut dd = DdManager::init(4, 0, 256, 4096, 0).unwrap();
            dd.add_hook(a, LISTS[w]);
            if remove {
                dd.add_hook(b, LISTS[w]);
            }
            for k in 0..2 {
                if k == 1 {
                    CALLS.with(|c| c.borrow_mut().push('|'));
                }
                if w < 2 {
                    dd.garbage_collect();
                } else {
                    dd.reduce_heap(CuddReorderingType::Sift, 0);
                }
            }
            CALLS.with(|c| std::mem::take(&mut *c.borrow_mut()))
        })
        .collect()
}

#[test]
fn hook_added_during_traversal_runs_in_it() {
    assert_eq!(run(false), ["AB|AB"; 4]);
}

#[test]
fn hook_removed_during_traversal_does_not_run() {
    assert_eq!(run(true), ["A|A"; 4]);
}
