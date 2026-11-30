# Unicode data

Spite pins Unicode 18.0.0 for identifiers, casing, normalization, and RegExp
properties. [Unicode License v3](LICENSE)

## Generated tables

| Data | Sources | Output |
| --- | --- | --- |
| Identifier ranges | DerivedCoreProperties.txt | [unicode_data.rs](../../crates/spite-unicode/src/unicode_data.rs) |
| Case mappings and folding | UnicodeData.txt, SpecialCasing.txt, DerivedCoreProperties.txt, CaseFolding.txt | [case_data.rs](../../crates/spite-unicode/src/case_data.rs) |
| Normalization | UnicodeData.txt, DerivedNormalizationProps.txt | [normalization_data.rs](../../crates/spite-unicode/src/normalization_data.rs) |
| RegExp property aliases | PropertyAliases.txt, PropertyValueAliases.txt | [property_data.rs](../../crates/spite-regexp-syntax/src/pattern/property_data.rs) |

Generators and output headers record the source URLs and SHA-256 hashes.
Regress keeps a separate source inventory for its matching tables.
[Regress source pins](../../vendor/regress/UNICODE-SOURCES.json)

Case conversion uses default mappings, including final sigma. Unicode RegExp
ignore-case uses simple folding. Normalization implements Hangul composition
and decomposition algorithmically. RegExp validation checks exact aliases
independently of the matcher. Native tests use unchanged UCD property files
and the pinned normalization fixture as references. [UCD reference files](../../crates/spite-core/src/testdata/README.md) · [NormalizationTest.txt](../../crates/spite-runtime/tests/fixtures/NormalizationTest-18.0.0.txt)

## Check or regenerate

Run the generators from the repository root with Python 3.

```sh
cargo xtask generate unicode --check
cargo xtask generate case-mappings --check
cargo xtask generate normalization --check
cargo xtask generate regexp-properties --check
```

Omit `--check` to regenerate. By default, generators download checksum-pinned
inputs. Pass a DerivedCoreProperties.txt file to `unicode`, or a UCD directory
to the other generators, to use local inputs. See each generator's `--help`.

When updating Unicode, update the source pins, regenerate the tables and
fixtures, refresh the backend data, and review expectations for changed
properties. [Generator guide](../../crates/xtask/codegen/README.md) · [Regress integration](../../vendor/regress/SPITE-PATCHES.md)
