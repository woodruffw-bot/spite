# Benchmarking

Run from the repository root.

```sh
cargo run -p spite-runtime --profile conformance --example bench --locked -- 7 10 > bench.csv
```

The optional positive arguments set the number of samples and iterations per sample.
The CSV reports median sample averages in microseconds.

## What is measured

Parsing and realm initialization include destruction costs. Evaluation reuses a
realm and a parsed script after warm-up, with host quotas disabled. Collection is timed separately after
each evaluation. Include both times when comparing a complete host turn.
[Benchmark source](../crates/spite-runtime/examples/bench.rs)

## Compare changes

Use the same machine and toolchain, repeat runs, and record the compiler,
profile, machine, and revision. Keep raw measurements outside the repository.
