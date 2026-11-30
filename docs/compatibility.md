# Compatibility and constraints

Spite targets the published 17th edition of ECMA-262 (ECMAScript 2026) in a
non-browser host. Browser APIs, Node.js APIs, and ECMA-402 internationalization
are outside that scope. [ECMA-262](https://262.ecma-international.org/17.0/) · [Specification pin](../tests/test262/audit/specification.json)

## Optional language features

| Feature | Choice |
| --- | --- |
| Annex B extensions | Default `annex_b` Cargo feature. Currently provides HTML-like comments, `escape`, `unescape`, and the legacy String and Date methods, legacy RegExp patterns and methods, labelled and block function declarations, catch parameter redeclarations, the Test262 IsHTMLDDA object, and initialized sloppy `for-in` bindings. |
| `Object.prototype.__proto__` accessor and legacy accessor helpers | Disabled |
| Optional function `caller` and `arguments` reflection | Disabled |
| `WeakRef.prototype.constructor` | Enabled |

Object-literal prototype initializers, the required throwing function
accessors, and legacy numeric literals and string escapes in non-strict code are
part of the core language.

Use `default-features = false` on the `spite` dependency to select the core
language. Build the CLI with `cargo build --release -p spite --no-default-features`.

## Host behavior

### Modules and jobs

The host provides module loading and chooses supported import-attribute keys
when creating the realm. By default, `import.meta` is an empty object with a
null prototype. Hosts drive Promise jobs, collection, and finalization.
Unhandled rejection tracking defaults to a no-op. [Embedding guide](embedding.md) · [CLI guide](cli.md)

### Dates and locales

Realms default to the system time zone. Named-zone lookup uses host data, with
the pinned IANA database as a fallback. Use `TimeZone::bundled` for reproducible
zone data. Invalid or unreadable host settings return a host error.

Locale methods use fixed fallbacks.

- Number and BigInt use ordinary numeric formatting.
- Dates use local date and time formats with English names.
- String comparison orders canonically decomposed UTF-16 sequences.
- Case conversion uses Unicode default casing.

`Date.parse` accepts the standard date-time format and the runtime's UTC and
local date-string formats. Other non-ISO forms can return `NaN`.

### Compilation, private elements, and buffers

String compilation and function source are available within resource limits.
The default private-element hook allows installation on non-extensible objects. Sparse
buffer storage can represent large untouched regions without allocating their
full length.

## Native constraints

Host quotas are opt-in through `Limits`. Exhaustion is reported to the host
and bypasses JavaScript exception handling. [Configuring limits](embedding.md#resource-limits)

- Provide a native thread stack of at least 2 MiB.
- Calls and construction share a 32-frame budget. Direct evaluation in
  resumable bodies reserves three extra frames while it can re-enter the
  interpreter.
- Recursive grammar, expressions, and templates have parser stack guards.
- Platform capacities and allocation failures can stop evaluation.
- Garbage collection runs at explicit idle checkpoints. Long evaluations can
  retain substantial memory before returning control to the host.

The [resource-stress records](../tests/test262/audit/resource-stress.json)
document limits observed when running upstream originals, along with any
external diagnostic ceilings.

## Specification interpretations

- Unicode RegExp matches starting inside a surrogate pair use its leading
  boundary for the whole match and captures. [Matching details](design.md#starts-inside-a-surrogate-pair)
- Class field initializers use an ordinary-function context. Computed names
  retain their enclosing context. [Field parsing](design.md#public-class-fields)

## Conformance evidence

Native tests cover parser and runtime behavior. The pinned Test262 corpus
executes reviewed originals in their declared modes. The scope records account
for excluded originals separately from passing tests. [Test262 guide](../tests/test262/README.md) · [Scope records](../tests/test262/audit/README.md)
