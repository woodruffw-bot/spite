# Development guide

Use Rust 1.99 or later. Install rustfmt and Clippy with rustup.

```sh
rustup component add rustfmt clippy
cargo build --workspace --locked
```

## Test and check commands

Run from the repository root.

| Command | Purpose |
| --- | --- |
| `cargo test --workspace --locked` | Unit, integration, and documentation tests |
| `cargo xtask check` | Formatting, Clippy, API docs, dependency policy, provenance, and generated data |
| `cargo xtask test262` | Complete pinned Test262 corpus |
| `cargo xtask verify` | Local dependency and fixture checks |

`xtask check` uses Python 3 and downloads pinned specification and Unicode
sources. CI runs the workspace and Test262 suites on Linux and Windows with
stable Rust and the minimum supported version. [CI workflow](../.github/workflows/ci.yml)

### Focused tests

```sh
cargo test -p spite-core --locked
cargo test -p spite-parser --test parser_integration --locked regexp_metadata
cargo test -p spite-runtime --test integration --locked regexp_exec::
```

Parser cases live under `crates/spite-parser/tests/`. Runtime cases live under
`crates/spite-runtime/tests/cases/` and use helpers from `tests/common/`. Run
`cargo xtask generate test-modules` after adding or removing a case file. Put
runtime fixture helpers in `cases/fixtures/`.

### Readable test cases

Use named `#[test_case(...; "case_name")]` cases for common setup and assertions.
Format embedded JavaScript over several lines unless the test depends on its
exact spelling, whitespace, or offsets.

Assert simple results directly. Use insta snapshots for syntax trees, diagnostics,
or structured output. Use inline snapshots up to 100 lines and sidecar files
for longer output.

### Updating snapshots

```sh
cargo install cargo-insta --locked
INSTA_UPDATE=new cargo test -p spite-parser --test parser_integration --locked regexp_metadata
cargo insta review
```

Review the diff, then rerun the tests with `INSTA_UPDATE=no`.

## Generated data

```sh
cargo xtask generate all --check
```

Replace `all` with a generator name for a focused check. The generator guide
lists prerequisites, source inputs, and the command for refreshing RegExp
reference results. [Generator guide](../crates/xtask/codegen/README.md)

## Code and documentation

Use focused modules, explicit imports, and direct control flow. Qualify calls to
free functions from other modules. Use named fields and enums when tuple
positions or Boolean arguments obscure meaning. Return `Result` when callers
need to distinguish recoverable errors. Use `expect` to name the failed invariant
when a panic is necessary. Clippy checks production runtime code for bare
`unwrap` calls. [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html) · [Repository rules](../AGENTS.md)

Cite the specification for subtle language behavior and test observable effects,
including error order. Keep host failures distinct from JavaScript exceptions.

Document current behavior and useful commands. Keep run logs and benchmark
results outside the repository. [Benchmarking](benchmarking.md)
