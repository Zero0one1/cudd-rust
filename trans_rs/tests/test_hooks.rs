//! Tests for the hook system.

use cudd::cudd::manager::DdManager;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[test]
fn test_pre_gc_hook() {
    let mut mgr = DdManager::new();

    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = count.clone();

    // Add a hook that increments a counter
    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        count_clone.fetch_add(1, Ordering::SeqCst);
    }));

    // Trigger GC
    mgr.garbage_collect();

    // Hook should have been called once
    assert_eq!(count.load(Ordering::SeqCst), 1);

    // Trigger GC again
    mgr.garbage_collect();

    // Hook should have been called twice
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn test_post_gc_hook() {
    let mut mgr = DdManager::new();

    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = count.clone();

    // Add a post-GC hook
    mgr.hooks_mut().add_post_gc_hook(Box::new(move || {
        count_clone.fetch_add(1, Ordering::SeqCst);
    }));

    // Trigger GC
    mgr.garbage_collect();

    // Hook should have been called
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_multiple_gc_hooks() {
    let mut mgr = DdManager::new();

    let pre_count = Arc::new(AtomicUsize::new(0));
    let post_count = Arc::new(AtomicUsize::new(0));

    let pre_clone = pre_count.clone();
    let post_clone = post_count.clone();

    // Add both pre and post hooks
    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        pre_clone.fetch_add(1, Ordering::SeqCst);
    }));

    mgr.hooks_mut().add_post_gc_hook(Box::new(move || {
        post_clone.fetch_add(1, Ordering::SeqCst);
    }));

    // Trigger GC
    mgr.garbage_collect();

    // Both hooks should have been called
    assert_eq!(pre_count.load(Ordering::SeqCst), 1);
    assert_eq!(post_count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_pre_reorder_hook() {
    let mut mgr = DdManager::new();

    // Create some variables
    for _ in 0..3 {
        mgr.bdd_new_var().unwrap();
    }

    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = count.clone();

    // Add a pre-reordering hook
    mgr.hooks_mut().add_pre_reorder_hook(Box::new(move || {
        count_clone.fetch_add(1, Ordering::SeqCst);
    }));

    // Trigger reordering
    mgr.reorder_sift().unwrap();

    // Hook should have been called
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_post_reorder_hook() {
    let mut mgr = DdManager::new();

    // Create some variables
    for _ in 0..3 {
        mgr.bdd_new_var().unwrap();
    }

    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = count.clone();

    // Add a post-reordering hook
    mgr.hooks_mut().add_post_reorder_hook(Box::new(move || {
        count_clone.fetch_add(1, Ordering::SeqCst);
    }));

    // Trigger reordering
    mgr.reorder_sift().unwrap();

    // Hook should have been called
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_multiple_reorder_hooks() {
    let mut mgr = DdManager::new();

    // Create some variables
    for _ in 0..3 {
        mgr.bdd_new_var().unwrap();
    }

    let pre_count = Arc::new(AtomicUsize::new(0));
    let post_count = Arc::new(AtomicUsize::new(0));

    let pre_clone = pre_count.clone();
    let post_clone = post_count.clone();

    // Add both pre and post hooks
    mgr.hooks_mut().add_pre_reorder_hook(Box::new(move || {
        pre_clone.fetch_add(1, Ordering::SeqCst);
    }));

    mgr.hooks_mut().add_post_reorder_hook(Box::new(move || {
        post_clone.fetch_add(1, Ordering::SeqCst);
    }));

    // Trigger reordering
    mgr.reorder_sift().unwrap();

    // Both hooks should have been called
    assert_eq!(pre_count.load(Ordering::SeqCst), 1);
    assert_eq!(post_count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_multiple_hooks_same_type() {
    let mut mgr = DdManager::new();

    let count1 = Arc::new(AtomicUsize::new(0));
    let count2 = Arc::new(AtomicUsize::new(0));

    let clone1 = count1.clone();
    let clone2 = count2.clone();

    // Add two pre-GC hooks
    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        clone1.fetch_add(1, Ordering::SeqCst);
    }));

    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        clone2.fetch_add(10, Ordering::SeqCst);
    }));

    // Trigger GC
    mgr.garbage_collect();

    // Both hooks should have been called
    assert_eq!(count1.load(Ordering::SeqCst), 1);
    assert_eq!(count2.load(Ordering::SeqCst), 10);
}

#[test]
fn test_hook_with_state() {
    let mut mgr = DdManager::new();

    let gc_times = Arc::new(std::sync::Mutex::new(Vec::new()));
    let gc_times_clone = gc_times.clone();

    // Hook that records timestamps
    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        gc_times_clone.lock().unwrap().push(std::time::Instant::now());
    }));

    // Trigger GC multiple times
    mgr.garbage_collect();
    mgr.garbage_collect();
    mgr.garbage_collect();

    // Should have 3 timestamps
    assert_eq!(gc_times.lock().unwrap().len(), 3);
}

#[test]
fn test_timeout_handler_set() {
    let mut mgr = DdManager::new();

    let count = Arc::new(AtomicUsize::new(0));
    let count_clone = count.clone();

    // Set a timeout handler that allows 3 checks
    mgr.hooks_mut().set_timeout_handler(Box::new(move || {
        let current = count_clone.fetch_add(1, Ordering::SeqCst);
        current < 3
    }));

    // The handler is now set (actual timeout checking happens internally)
    // We can verify it was set by clearing it and checking timeout duration
    mgr.hooks_mut().clear_timeout_handler();
}

#[test]
fn test_oom_handler_set() {
    let mut mgr = DdManager::new();

    let should_continue = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let should_continue_clone = should_continue.clone();

    // Set an OOM handler
    mgr.hooks_mut().set_oom_handler(Box::new(move || {
        should_continue_clone.load(Ordering::SeqCst)
    }));

    // Handler is set (actual OOM handling happens internally during operations)
    mgr.hooks_mut().clear_oom_handler();
}

#[test]
fn test_timeout_duration() {
    let mut mgr = DdManager::new();

    // Initially no timeout
    assert!(mgr.hooks().get_timeout().is_none());

    // Set a timeout
    let timeout = std::time::Duration::from_secs(10);
    mgr.hooks_mut().set_timeout(timeout);

    // Should return the timeout
    assert_eq!(mgr.hooks().get_timeout(), Some(timeout));

    // Clear the timeout
    mgr.hooks_mut().clear_timeout();

    // Should be None again
    assert!(mgr.hooks().get_timeout().is_none());
}

#[test]
fn test_hook_ordering() {
    let mut mgr = DdManager::new();

    let order = Arc::new(std::sync::Mutex::new(Vec::new()));

    let order1 = order.clone();
    let order2 = order.clone();
    let order3 = order.clone();

    // Add hooks in specific order
    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        order1.lock().unwrap().push(1);
    }));

    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        order2.lock().unwrap().push(2);
    }));

    mgr.hooks_mut().add_pre_gc_hook(Box::new(move || {
        order3.lock().unwrap().push(3);
    }));

    // Trigger GC
    mgr.garbage_collect();

    // Hooks should be called in order they were added
    assert_eq!(*order.lock().unwrap(), vec![1, 2, 3]);
}
