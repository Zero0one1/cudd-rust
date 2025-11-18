# Fuzzing Infrastructure

This directory contains fuzz targets for the CUDD Rust translation.

## Requirements

Fuzzing requires Rust nightly:

```bash
rustup install nightly
```

## Running Fuzz Tests

### BDD Operations Fuzzer

Tests random sequences of BDD operations to find crashes and panics:

```bash
cargo +nightly fuzz run bdd_ops
```

Run for a specific duration:

```bash
cargo +nightly fuzz run bdd_ops -- -max_total_time=60
```

## Fuzz Targets

- **bdd_ops**: Fuzzes BDD operations (AND, OR, XOR, ITE, quantification, etc.)

## Adding New Fuzz Targets

```bash
cargo fuzz add <target_name>
```

Then edit `fuzz_targets/<target_name>.rs` to implement your fuzz logic.

## CI Integration

For CI systems, consider running fuzzing for a limited time:

```bash
# Run each target for 1 minute
cargo +nightly fuzz run bdd_ops -- -max_total_time=60
```

## Coverage

To generate coverage information:

```bash
cargo +nightly fuzz coverage bdd_ops
```

## Corpus

Fuzz inputs that trigger new code paths are saved in `corpus/bdd_ops/`.
Inputs that cause crashes are saved in `artifacts/bdd_ops/`.
