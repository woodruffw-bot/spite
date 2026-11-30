# Test262 corpus

The corpus selects upstream tests for Spite's ECMAScript 2026 target. An
**original** is a test case. Harness and support files can accompany it.
[Audited scope](audit/README.md) · [Pinned revision](REVISION) · [Upstream license](LICENSE)

## Run the tests

Run from the repository root.

```sh
cargo xtask test262
```

This uses the optimized conformance profile with debug assertions and overflow
checks. Each original runs with the harness, modes, and phases in its frontmatter. Each variant starts in a fresh realm with runtime quotas
disabled. The gate uses three workers and preserves manifest order in its report.
The default `annex_b` feature adds the cases in `runner-annex-b.tsv`.
The runner executes each inventory's serial tail after its parallel cases.

Run the same gate with Annex B disabled.

```sh
cargo test -p spite-test262 --profile conformance --test conformance --locked --no-default-features
```

Use the serial CLI to print a report for each variant.

```sh
cargo run -p spite-test262 --profile conformance --locked -- tests/test262
```

## Understand results

| Outcome | Meaning |
| --- | --- |
| `passed` | The variant met its expectations |
| `failed` | An unexpected result or JavaScript exception |
| `unsupported` | A required language feature or host facility is missing |
| `limit` | A quota or native resource limit was reached |
| `unverified` | A parse failure differs from its reviewed syntax diagnostic |
| `setup-failure` | Harness setup failed |
| `metadata-invalid`, `metadata-unsupported`, `metadata-limit` | Frontmatter could not be processed |

Parse negatives must match the reviewed syntax diagnostic and span. Runtime
and resolution negatives require the expected exception constructor in the
declared phase. Host errors and limits are separate outcomes. Async tests must
call `$DONE` exactly once. Scope records account for excluded originals
separately from passes.

## Manifests

| File | Contents |
| --- | --- |
| [manifest.tsv](manifest.tsv) | File kind, SHA-256, and upstream path |
| [runner.tsv](runner.tsv) | Selected originals and reviewed parse diagnostics |
| [runner-annex-b.tsv](runner-annex-b.tsv) | Selected Annex B originals and reviewed parse diagnostics |
| [audit/](audit/README.md) | Git identities, exclusions, and supporting evidence |

Run `cargo xtask verify` to check fixture provenance and scope offline.

## Admit or update an original

1. Review the source against the published edition and host choices. Metadata
   tags can describe proposals even when a test uses baseline behavior.
2. Copy the original and required harness or support files byte for byte.
3. Add manifest and runner entries. Preserve the declared modes and phases.
   Record the exact diagnostic and span for parse negatives.
4. Update the scope entry and any associated review or witness.
5. Run `cargo xtask verify` and `cargo xtask test262`.
