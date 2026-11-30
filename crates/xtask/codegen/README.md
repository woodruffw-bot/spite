# Data generation

Run `cargo xtask generate NAME [ARGS]` from the repository root. Ordinary Cargo
builds and tests use checked-in output.

## Reproducible generators

These generators use Python 3.

| Name | Output |
| --- | --- |
| `unicode` | Unicode identifier ranges |
| `case-mappings` | Casing and folding tables, including regress legacy expansions |
| `normalization` | Normalization tables and the upstream normalization fixture |
| `regexp-properties` | RegExp property aliases |
| `number-radix` | Binary64 radix-conversion expectations |
| `number-sum` | Correctly rounded summation expectations |

```sh
cargo xtask generate all --check
```

`all` runs the generators above. Omit `--check` to write output. Unicode
generators verify pinned downloads or local inputs. See each generator's
`--help` for options. Numeric generators use independent exact rational
arithmetic. [Unicode sources and licenses](../../../third-party/unicode/README.md)

## Integration-test module lists

Run `cargo xtask generate test-modules` after adding or removing parser or
runtime case files. Use `--check` to verify the lists. This Rust generator
runs separately from `all`. `cargo xtask check` verifies both.

## RegExp comparison fixtures

Refreshing the reference results requires Node.js 24.19 and Python 3.

```sh
capture_dir=$(mktemp -d)
SPITE_REGEXP_ORACLE_CAPTURE="$capture_dir/results.tsv" \
  cargo test -p spite-runtime --test integration --locked
cargo xtask generate regexp-results "$capture_dir/results.tsv"
```

Capture mode still compares Spite's result with the reference result. Run the
full target, or supply all captures, because the generator replaces the table.
Review the diff against the published specification. `regexp-results` runs
separately from `all` and accepts capture files as input.
