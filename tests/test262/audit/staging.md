# Staging scope decisions

Review each staging original against the published edition and host choices.
The staging review records the reason and pinned Git blob for each exclusion.
[Source reviews](staging-reviewed.tsv)

## Required facilities

Staging originals can require later proposals or disabled optional features.
The source determines which facilities a test uses. [Later proposals](post-baseline.md) · [Optional features](../../../docs/compatibility.md#optional-language-features)

## Host choices and data versions

- Non-ISO `Date.parse` formats are implementation-defined.
- `EscapeRegExpPattern` permits equivalent source spellings that preserve
  literal parsing and matching.
- Some casing expectations use an older Unicode version.

Policy probes and Unicode witnesses check the selected behavior. [Policy probes](published-policy-probes.js) · [Unicode witnesses](unicode-witnesses.tsv)

## Native resource constraints

The stress records document limits reached by original tests for infinite
recursion, repeated Date operations, and very large replacement strings.
External diagnostic ceilings are recorded separately from runtime defaults.
[Stress records](resource-stress.json) · [Native constraints](../../../docs/compatibility.md#native-constraints)
