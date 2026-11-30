# Test262 provenance and scope

Select tests by the published language edition and host choices.

| Record | Purpose |
| --- | --- |
| [specification.json](specification.json) | Published ECMA-262 source identity |
| [upstream-commit.txt](upstream-commit.txt) | Git commit named by [REVISION](../REVISION) |
| [upstream-tree.tsv](upstream-tree.tsv) | Entries of the pinned upstream tree |
| [scope.tsv](scope.tsv) | Reason for excluding each unretained original |
| [staging-reviewed.tsv](staging-reviewed.tsv) | Source review and pinned Git blob for staging exclusions |
| [unicode-witnesses.tsv](unicode-witnesses.tsv) | Code points with changed Unicode properties |
| [published-policy-probes.js](published-policy-probes.js) | Checks of published algorithms and host choices |
| [resource-stress.json](resource-stress.json) | Native-limit outcomes and diagnostic conditions |

## What verification establishes

`cargo xtask verify` reconstructs the pinned Git commit and trees, verifies
retained files against upstream blobs and their local SHA-256 hashes, and
accounts for every upstream original across the runner and scope records.
`_FIXTURE` files are support files.

A staging exclusion needs a source-specific reason and pinned Git blob. A
Unicode-property exclusion needs a witness of changed membership. A resource
exclusion needs a pinned, nonpassing limit result in each execution mode.
[Core review](core-review.md) · [Later proposals](post-baseline.md) · [Staging review](staging.md)

## Commands

Run from the repository root.

```sh
cargo xtask verify
cargo test -p xtask --locked
cargo xtask verify-spec
```

`verify` checks local records, and the tests exercise the verifier.
`verify-spec` downloads the exact published specification or verifies a local
copy supplied as its final argument.
