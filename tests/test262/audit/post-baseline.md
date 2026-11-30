# Facilities outside ECMAScript 2026

The tables compare tested requirements with the pinned published edition.
An existing clause name can appear in metadata for a later proposal.
[Specification pin](specification.json)

## Syntax and module loading

| Scope feature | Difference from the published edition |
| --- | --- |
| `decorators` | No decorator or auto-accessor class-element grammar |
| `explicit-resource-management` | No using/await-using declarations, disposal symbols, DisposableStack, AsyncDisposableStack, or SuppressedError |
| `source-phase-imports` | No source-phase import syntax, module-source objects, or source-phase loading algorithms |
| `import-defer` | No deferred import syntax, deferred namespace methods, or defer import option |
| `import-text` | No text-module creation or loading contract |

The import comparisons follow the published [import grammar](https://262.ecma-international.org/17.0/#sec-imports) and
[dynamic import evaluation](https://262.ecma-international.org/17.0/#sec-import-call-runtime-semantics-evaluation),
including their module records and loading algorithms.

## APIs and algorithm changes

| Scope feature | Difference from the published edition |
| --- | --- |
| `Temporal` | No Temporal API or `Date.prototype.toTemporalInstant` |
| `ShadowRealm` | No ShadowRealm constructor, evaluation, or `importValue` |
| `await-dictionary` | No `Promise.allKeyed` or `Promise.allSettledKeyed` |
| `joint-iteration` | No `Iterator.zip`, `Iterator.zipKeyed`, or zip iterator modes |
| `iterator-chunking` | No `Iterator.prototype.chunks` or `windows` |
| `iterator-includes` | No `Iterator.prototype.includes` |
| `Iterator.prototype.join` | No `Iterator.prototype.join` |
| `immutable-arraybuffer` | No immutable backing slot, accessor, `sliceToImmutable`, or `transferToImmutable` |
| `error-stack-accessor` | No standard `Error.prototype.stack` getter/setter or their receiver and descriptor requirements |
| `legacy-regexp` | Adds RegExp constructor accessors and restricts `RegExp.prototype.compile` receivers |
| `nonextensible-applies-to-private` | Published private-element installation does not reject an object solely because it is non-extensible |

The private-element comparison follows
[PrivateFieldAdd](https://262.ecma-international.org/17.0/#sec-privatefieldadd) and
[PrivateMethodOrAccessorAdd](https://262.ecma-international.org/17.0/#sec-privatemethodoraccessoradd).
Neither checks `[[Extensible]]`; installing a distinct private name succeeds.
Tests requiring a `TypeError` for non-extensibility assert a different algorithm.

## Promise.try result identity

The published algorithm creates and validates a new promise capability before
calling the callback. It passes the returned value to that capability's resolve
function and returns the new promise. [Promise.try](https://262.ecma-international.org/17.0/#sec-promise.try)

`Promise/try/avoids-wrap.js` and `Promise/try/avoids-wrap-for-subclass.js` expect
the callback's promise by identity. Both are recorded as
`post-publication-assertion` exclusions.
