# Architecture

See the [compatibility guide](compatibility.md) for language scope and limits,
and the [embedding guide](embedding.md) for the host API.

## Crates

| Crate | Responsibility |
| --- | --- |
| `spite-bigint` | Arbitrary-precision integer arithmetic and conversion |
| `spite-heap` | Generational handles, roots, and tracing |
| `spite-source` | UTF-16 strings, source spans, diagnostics, and digit parsing |
| `spite-core` | Symbols, property keys, and Date arithmetic |
| `spite-unicode` | Pinned Unicode properties, casing, and normalization |
| `spite-regexp-syntax` | Pattern validation, capture metadata, and pattern serialization |
| `spite-regexp` | UTF-16 matching, text escaping, and replacement syntax |
| `spite-parser` | Lexical goals, syntax trees, early errors, and JSON grammar |
| `spite-time-zone` | Host time-zone discovery and loading |
| `spite-runtime` | Objects, environments, evaluation, built-ins, and host jobs |
| `spite` | Embedding facade and command-line host |
| `spite-test262` | Conformance metadata, harness loading, execution, and reporting |
| `xtask` | Repository checks and data generation |

The `spite` facade re-exports the public parser and runtime APIs.
Inside `spite-runtime`, the embedding `Realm` owns an agent. The agent owns the
heap and job queues shared by its realms. Each realm record owns its globals,
intrinsics, and time zone. A realm handle identifies the heap slot shared by
its global environment and saved realm record. An execution context holds the
active scopes and source settings, including when a function suspends.

## Source and parsing

JavaScript strings are UTF-16 code-unit sequences and can contain lone
surrogates. Source spans use UTF-8 byte offsets, with three bytes counted for
each lone surrogate in dynamically compiled UTF-16 source.

The parser and RegExp syntax share the source types and Unicode tables.
The parser controls the lexer goals for division, RegExp, and template
substitutions. Script and module parsing, strict mode, private names, and direct
eval each carry the context needed to check early errors before evaluation.
Parser diagnostics distinguish syntax errors, unsupported syntax, and limits.

## Values, objects, and environments

Objects and environments share a generational heap. Handles validate heap
identity and generation. A reference carries the resolved environment,
receiver, and property key across side effects so a subsequent write targets
the original reference.

Environments hold bindings and function context, including `this`,
`new.target`, and method home objects. Direct eval receives its caller's
specified context. Cross-realm calls use their creation realm's intrinsics
and restore the caller's state on return or failure.

Ordinary and exotic object operations share property descriptor validation.
The evaluator tracks normal and abrupt completions separately from host
failures. Ordinary and resumable execution share frames for `try` completions
and synchronous iterator loops. Resumable frames refer to statements by IDs
scoped to their shared source body.

## Memory and resource accounting

The collector traces objects, environments, suspended continuations, and queued
jobs. Host-held results need explicit roots across collection. Evaluation
frames on the native stack are outside the trace, so collection runs at idle
checkpoints. [Rooting and collection](embedding.md#rooting-values-and-collecting-garbage)

Optional work quotas account for evaluation and built-in operations. Stack and
platform limits also apply. [Native constraints](compatibility.md#native-constraints)

## Jobs, modules, and agents

Promise jobs run in enqueue order. The host also advances timeout and
finalization jobs. Async functions, generators, and modules retain their state
while suspended.

The host supplies module sources and identities. The runtime links live
bindings, resolves cycles, and caches evaluation promises. Static and dynamic
imports use the same graph machinery.

Independent agents have separate heaps. The `spite-test262` crate installs
`$262` and runs its workers using the runtime’s native host hooks. Test262
agents communicate through host messages and shared buffers.

## Regular expressions

`spite-regexp-syntax` validates patterns for the parser and runtime.
`spite-regexp` wraps the matcher, which receives the original UTF-16 input.
It reads code units in ordinary mode and decodes valid surrogate pairs in
Unicode modes. The runtime owns RegExp objects, `lastIndex`, and results. [Backend integration](../vendor/regress/SPITE-PATCHES.md)

### Starts inside a surrogate pair

The published `RegExpBuiltinExec` can produce a start index inside a valid
surrogate pair even though the matcher reads the whole code point. Spite uses
the pair's leading boundary for the whole match and its captures, including
empty matches. [RegExpBuiltinExec](https://262.ecma-international.org/17.0/#sec-regexpbuiltinexec)

## Public class fields

The published field grammar forwards the surrounding `Yield` and `Await`
parameters, while field evaluation creates an ordinary function. Spite parses
field initializers in that function context and computed names in the enclosing
context. A script initializer can reference an identifier named `await`. The
same rules apply to public and private fields. [ECMA-262 issue 2437](https://github.com/tc39/ecma262/issues/2437) · [ECMA-262 issue 3333](https://github.com/tc39/ecma262/issues/3333)
