# Core scope decisions

## Unicode differences

The published edition requires current Unicode data. Some upstream originals
expect an older property set. The witnesses identify changed code points using
UCD ranges independent of the generated matcher tables. [Unicode witnesses](unicode-witnesses.tsv) · [Source pins](../../../vendor/regress/UNICODE-SOURCES.json)

Join-control identity escapes are a separate grammar decision. The runner
checks that the published grammar rejects those escapes.

## Optional facilities

An original can depend on an optional feature indirectly, such as a String
test that uses an Annex B RegExp escape. Policy probes check the enabled
behavior, including shared throwing function accessors. [Host choices](../../../docs/compatibility.md#optional-language-features) · [Policy probes](published-policy-probes.js)

## Iterator limits

The published `Iterator.prototype.take` and `drop` reject NaN and negative
limits. Finite limits above the maximum safe integer remain valid. Policy
probes check conversion order, method lookup, and iterator closing.
[Policy probes](published-policy-probes.js)

## Sparse allocation

Ordinary and shared buffers can represent large logical zero regions without
dense allocation. Tests that require allocation failure at such lengths assume
a different storage model.

For TypedArray construction from array-like input, `ToLength` clamps the length.
Getter sentinels check that the runtime reads elements after accepting
the length. Primitive `ToIndex` range checks and explicit host quotas still apply.
