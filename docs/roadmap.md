# Roadmap

## Reduce native execution constraints

- Move more execution state into explicit interpreter frames to support deeper
  calls while preserving completions, suspension, tail calls, and realm restoration.
- Add safe collection points during evaluation. This requires explicit roots
  for live evaluation values and preserves the host's WeakRef and finalization
  checkpoints.

Current limits are documented in [compatibility](compatibility.md#native-constraints).

## Strengthen conformance coverage

Cover observable behavior where implementations can diverge, including
conversion and error order, getters and proxies, module cycles, suspension,
shared memory, and collection lifetimes. Review additional Test262 originals
against the published edition and run them in their declared modes.
[Test262 guide](../tests/test262/README.md)

## Maintain the language and data baseline

Pin and verify Unicode data and upstream fixtures. Review any future ECMAScript
edition across grammar, algorithms, host behavior, and tests before changing the
target. [Current language target](compatibility.md)
