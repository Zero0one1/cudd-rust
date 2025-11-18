# Miri Testing

Miri is Rust's interpreter for detecting undefined behavior at runtime.

## Requirements

Miri requires Rust nightly:

```bash
rustup +nightly component add miri
```

## Running Miri Tests

Run all tests under miri:

```bash
cargo +nightly miri test
```

Run specific test:

```bash
cargo +nightly miri test test_bdd_and
```

## Known Limitations

- Miri cannot detect all undefined behavior
- Some operations (like file I/O) are not fully supported
- Tests may run slower under miri (expected)

## What Miri Checks

- Use of uninitialized memory
- Use after free
- Invalid pointer arithmetic
- Data races (when using threads)
- Violating Rust's aliasing rules

## CI Integration

Add to your CI pipeline:

```yaml
- name: Install nightly and miri
  run: |
    rustup toolchain install nightly
    rustup +nightly component add miri

- name: Run miri tests
  run: cargo +nightly miri test
```

## Current Status

All core functionality should be miri-clean as we use safe Rust throughout the public API.
Limited unsafe code exists only in internal implementation details and has been carefully reviewed.
