# spite

Spite is a JavaScript parser and interpreter written in safe Rust. It provides a
command-line runner and a Rust embedding library. Its language target is the
published 17th edition of ECMA-262 (ECMAScript 2026), with Annex B enabled by
default. [Compatibility and limits](docs/compatibility.md)

## Run JavaScript

These commands clone and run Spite with Rust 1.99 or later.

```sh
git clone https://github.com/woodruffw-bot/spite.git
cd spite
cargo run --release -p spite -- --eval '6 * 7'
```

This prints `42`. For files, modules, standard input, and syntax checks, see
the [CLI guide](docs/cli.md).

## Embed the interpreter

Add `spite` as a Cargo path dependency. The embedding guide shows how to create
a realm, run Promise jobs, and collect garbage. [Embedding guide](docs/embedding.md)

## Develop and test

```sh
cargo test --workspace --locked
cargo xtask check
cargo xtask test262
```

See the [development guide](docs/development.md) for tool requirements and
focused checks.

## Documentation

- [CLI](docs/cli.md)
- [Embedding](docs/embedding.md)
- [Compatibility](docs/compatibility.md)
- [Architecture](docs/design.md)
- [Development](docs/development.md)
- [Test262](tests/test262/README.md)
- [Roadmap](docs/roadmap.md)
