//! Hook system for customizing CUDD behavior.
//!
//! Hooks allow users to register callbacks that are called at specific points
//! during CUDD operations, such as before/after garbage collection or reordering.

use std::time::Duration;

/// Type alias for simple hook functions.
pub type HookFn = Box<dyn FnMut() + Send>;

/// Type alias for timeout handler functions.
/// Returns true to continue operation, false to abort.
pub type TimeoutHandlerFn = Box<dyn FnMut() -> bool + Send>;

/// Type alias for out-of-memory handler functions.
/// Returns true if memory was freed and operation can continue, false to abort.
pub type OomHandlerFn = Box<dyn FnMut() -> bool + Send>;

/// Hook collection for the manager.
#[derive(Default)]
pub struct Hooks {
    /// Pre-garbage collection hooks.
    pre_gc_hooks: Vec<HookFn>,

    /// Post-garbage collection hooks.
    post_gc_hooks: Vec<HookFn>,

    /// Pre-reordering hooks.
    pre_reorder_hooks: Vec<HookFn>,

    /// Post-reordering hooks.
    post_reorder_hooks: Vec<HookFn>,

    /// Timeout handler.
    timeout_handler: Option<TimeoutHandlerFn>,

    /// Out-of-memory handler.
    oom_handler: Option<OomHandlerFn>,

    /// Operation timeout duration (None = no timeout).
    timeout: Option<Duration>,
}

impl Hooks {
    /// Create a new empty hook collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a pre-GC hook.
    ///
    /// The hook will be called before garbage collection starts.
    ///
    /// # Example
    /// ```ignore
    /// use std::sync::Arc;
    /// use std::sync::atomic::{AtomicUsize, Ordering};
    ///
    /// let gc_count = Arc::new(AtomicUsize::new(0));
    /// let gc_count_clone = gc_count.clone();
    ///
    /// manager.hooks_mut().add_pre_gc_hook(Box::new(move || {
    ///     gc_count_clone.fetch_add(1, Ordering::SeqCst);
    ///     println!("GC starting");
    /// }));
    /// ```
    pub fn add_pre_gc_hook(&mut self, hook: HookFn) {
        self.pre_gc_hooks.push(hook);
    }

    /// Add a post-GC hook.
    ///
    /// The hook will be called after garbage collection completes.
    ///
    /// # Example
    /// ```ignore
    /// manager.hooks_mut().add_post_gc_hook(Box::new(|| {
    ///     println!("GC complete");
    /// }));
    /// ```
    pub fn add_post_gc_hook(&mut self, hook: HookFn) {
        self.post_gc_hooks.push(hook);
    }

    /// Add a pre-reordering hook.
    ///
    /// The hook will be called before variable reordering starts.
    ///
    /// # Example
    /// ```ignore
    /// manager.hooks_mut().add_pre_reorder_hook(Box::new(|| {
    ///     println!("Reordering starting");
    /// }));
    /// ```
    pub fn add_pre_reorder_hook(&mut self, hook: HookFn) {
        self.pre_reorder_hooks.push(hook);
    }

    /// Add a post-reordering hook.
    ///
    /// The hook will be called after variable reordering completes.
    ///
    /// # Example
    /// ```ignore
    /// manager.hooks_mut().add_post_reorder_hook(Box::new(|| {
    ///     println!("Reordering complete");
    /// }));
    /// ```
    pub fn add_post_reorder_hook(&mut self, hook: HookFn) {
        self.post_reorder_hooks.push(hook);
    }

    /// Set a timeout handler.
    ///
    /// The handler will be called periodically during long operations.
    /// Return `true` to continue the operation, `false` to abort.
    ///
    /// # Example
    /// ```ignore
    /// use std::time::Instant;
    /// let start = Instant::now();
    /// manager.hooks_mut().set_timeout_handler(Box::new(move || {
    ///     start.elapsed() < Duration::from_secs(10)
    /// }));
    /// ```
    pub fn set_timeout_handler(&mut self, handler: TimeoutHandlerFn) {
        self.timeout_handler = Some(handler);
    }

    /// Clear the timeout handler.
    pub fn clear_timeout_handler(&mut self) {
        self.timeout_handler = None;
    }

    /// Set an out-of-memory handler.
    ///
    /// The handler will be called when memory limits are exceeded.
    /// Return `true` if memory was freed and the operation can continue,
    /// `false` to abort with an out-of-memory error.
    ///
    /// Note: The handler cannot directly modify the manager. To handle OOM,
    /// you should use external state or signals to coordinate memory management.
    ///
    /// # Example
    /// ```ignore
    /// use std::sync::Arc;
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let should_abort = Arc::new(AtomicBool::new(false));
    /// let should_abort_clone = should_abort.clone();
    ///
    /// manager.hooks_mut().set_oom_handler(Box::new(move || {
    ///     !should_abort_clone.load(Ordering::SeqCst)
    /// }));
    /// ```
    pub fn set_oom_handler(&mut self, handler: OomHandlerFn) {
        self.oom_handler = Some(handler);
    }

    /// Clear the out-of-memory handler.
    pub fn clear_oom_handler(&mut self) {
        self.oom_handler = None;
    }

    /// Set the timeout duration for operations.
    ///
    /// # Example
    /// ```ignore
    /// use std::time::Duration;
    /// manager.hooks_mut().set_timeout(Duration::from_secs(30));
    /// ```
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = Some(timeout);
    }

    /// Clear the timeout.
    pub fn clear_timeout(&mut self) {
        self.timeout = None;
    }

    /// Get the configured timeout, if any.
    pub fn get_timeout(&self) -> Option<Duration> {
        self.timeout
    }

    /// Call all pre-GC hooks.
    pub(crate) fn call_pre_gc_hooks(&mut self) {
        for hook in &mut self.pre_gc_hooks {
            hook();
        }
    }

    /// Call all post-GC hooks.
    pub(crate) fn call_post_gc_hooks(&mut self) {
        for hook in &mut self.post_gc_hooks {
            hook();
        }
    }

    /// Call all pre-reordering hooks.
    pub(crate) fn call_pre_reorder_hooks(&mut self) {
        for hook in &mut self.pre_reorder_hooks {
            hook();
        }
    }

    /// Call all post-reordering hooks.
    pub(crate) fn call_post_reorder_hooks(&mut self) {
        for hook in &mut self.post_reorder_hooks {
            hook();
        }
    }

    /// Call the timeout handler and return whether to continue.
    pub(crate) fn check_timeout(&mut self) -> bool {
        if let Some(handler) = &mut self.timeout_handler {
            handler()
        } else {
            true  // No timeout handler, continue
        }
    }

    /// Call the OOM handler and return whether to continue.
    pub(crate) fn handle_oom(&mut self) -> bool {
        if let Some(handler) = &mut self.oom_handler {
            handler()
        } else {
            false  // No OOM handler, abort
        }
    }
}
