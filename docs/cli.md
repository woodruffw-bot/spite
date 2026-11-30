# Command-line guide

Build the release executable from the repository root.

```sh
cargo build --release -p spite --locked
```

The examples use a POSIX shell. On Windows, use `target\release\spite.exe` in the commands below.

## Scripts

Pass source through an argument, a file, or standard input.

```sh
./target/release/spite --eval '6 * 7'
./target/release/spite example.js
printf '6 * 7' | ./target/release/spite -
```

The runner reads UTF-8 into a fresh realm. It drains queued Promise jobs and
prints the script's completion value. Strings are quoted, with escapes for lone
surrogates. Pending promises with an empty job queue let the runner exit.

## Modules and imports

The `--module` flag works with every input mode.

```sh
./target/release/spite --module main.js
./target/release/spite --module --eval 'export const answer = await Promise.resolve(42)'
```

The runner waits for top-level `await`. Successful evaluation normally prints
`undefined`. Rejected or idle, unsettled module evaluations fail.

Imports use exact filesystem paths. Relative paths resolve from the importing
file's directory, or from the current directory for
`--eval` and standard input. Static and dynamic imports share module records by
canonical path and module type. Scripts also support dynamic imports.

### JSON modules

The import attribute `type: "json"` selects JSON and gives the module a default
export.

```js
import settings from "./settings.json" with { type: "json" };
const { default: other } = await import("./other.json", {
  with: { type: "json" },
});
```

The loader accepts only this attribute. With no attributes, it parses JavaScript
regardless of the file's extension.

## Check syntax

Use `--check` to parse and check early errors. A successful check prints
nothing. Module syntax checks examine only the supplied source.

```sh
./target/release/spite --check example.js
./target/release/spite --module --check main.js
```

## Options and resource limits

```text
spite [--max-steps N] [--max-source-bytes N] [--module] [--check] (--eval SOURCE | FILE | -)
```

Place options before the input argument.

| Option | Effect |
| --- | --- |
| `--eval SOURCE` | Read source from the argument |
| `--module` | Use module mode |
| `--check` | Check syntax only |
| `--max-steps N` | Limit interpreter and built-in work per evaluation or job |
| `--max-source-bytes N` | Limit the encoded size of each input |
| `--help`, `-h` | Print usage |

Quotas are opt-in. The source limit applies to main input, imported JavaScript
and JSON, and source compiled by `eval` or function constructors. An unpaired
surrogate in generated source counts as three bytes. Native stack and platform
checks always apply. Use `--max-source-bytes` to bound syntax-only inputs.
[Native constraints](compatibility.md#native-constraints)

## Diagnostics and exit codes

Diagnostics go to standard error. Dynamic imports reject with a `SyntaxError`
for syntax errors in imported source. Filesystem errors, unsupported operations,
and resource limits are host failures. [Error types](embedding.md#errors)

| Exit code | Meaning |
| --- | --- |
| `0` | Evaluation or syntax check succeeded |
| `1` | Input, parsing, loading, or evaluation failed |
| `2` | Invalid option argument or input combination |
