# Embedding guide

## Create a realm

A project beside a Spite checkout can add this Cargo path dependency.

```toml
[dependencies]
spite = { path = "../spite/crates/spite" }
```

A realm holds JavaScript state between evaluations. The example allocates the
required 2 MiB native stack.

```rust
use spite::{Realm, Value};

fn main() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let mut realm = Realm::default();
            realm.eval("let answer = 40").expect("initialize answer");
            let value = realm.eval("answer += 2").expect("evaluate expression");
            assert_eq!(value, Value::Number(42.0));
        })
        .expect("create interpreter thread")
        .join()
        .expect("interpreter thread panicked");
}
```

Object handles belong to their originating heap. The examples below assume a
mutable `realm` on an interpreter thread.

Generate the API reference with `cargo doc --workspace --no-deps --open`.

## Errors

Evaluation returns `Result<Value, Error>`.

| Variant | Meaning |
| --- | --- |
| `Parse` | Syntax error, unsupported syntax, or parser limit |
| `Exception` | Interpreter-created JavaScript exception |
| `Thrown` | Value thrown by JavaScript |
| `Unsupported` | Unimplemented operation |
| `Host` | Host operation failed |
| `Limit` | Execution or platform limit |
| `InvalidObject` | Foreign, stale, or otherwise invalid object handle |

JavaScript handles language exceptions with `try` and `catch`. Host failures,
unsupported operations, and limits exit evaluation, bypassing `catch` and
`finally`.

## Promise jobs

After evaluation, advance the Promise job queue until it is empty.

```rust
use spite::PromiseJobOutcome;

realm
    .eval("Promise.resolve(42).then(value => { globalThis.answer = value; })")
    .expect("queue reaction");

loop {
    match realm.run_next_promise_job().expect("run Promise job") {
        PromiseJobOutcome::NoJob => break,
        PromiseJobOutcome::Completed => {}
        PromiseJobOutcome::Reported(error) => panic!("Promise job failed: {error}"),
    }
}

assert_eq!(
    realm.eval("answer").expect("read answer"),
    spite::Value::Number(42.0),
);
```

`NoJob` means the queue is empty. Pending promises can remain. The default
unhandled rejection tracker is a no-op. Drive the separate Atomics timeout and
finalization APIs while JavaScript is idle.

## Rooting values and collecting garbage

Collect at idle checkpoints. Long evaluations can retain garbage until the host
regains control. Root any object-valued results you need across collection,
including values carried by `Error::Thrown`. The collector traces bindings,
intrinsics, and queued jobs.

```rust
use spite::{JsString, Value};

let object = realm.eval("({ answer: 42 })").expect("create object");
let saved = realm.root_value(object, usize::MAX).expect("root result");

realm.clear_kept_objects().expect("finish host sequence");
realm.collect(usize::MAX).expect("collect garbage");

assert_eq!(
    realm
        .read_property(saved.value(), &JsString::from("answer"))
        .expect("read rooted object"),
    Value::Number(42.0),
);
```

Keep the `RootedValue` token or a clone for as long as you need the root. The
object-valued `Value` carries an unrooted handle. Pass `usize::MAX` to rooting
and collection for an unrestricted work budget.

Call `clear_kept_objects` after the whole synchronous host sequence, including
its callbacks. This releases temporary WeakRef roots. Collection can enqueue
callbacks for `run_finalization_cleanup_job`.

## Resource limits

All `Limits` fields default to `None`. Set the quotas you need when creating
the realm.

```rust
use spite::{Limits, Realm};

let mut realm = Realm::new(Limits {
    max_steps: Some(100_000),
    max_source_bytes: Some(1_000_000),
    ..Limits::default()
});

assert_eq!(
    realm.eval("6 * 7").expect("evaluate expression"),
    spite::Value::Number(42.0),
);
```

Work quotas apply per evaluation or job. Other quotas cover source, strings,
BigInts, arguments, heap slots, and properties. Use a parser source limit when
parsing separately. [Native constraints](compatibility.md#native-constraints)

## Modules

The host resolves and loads module sources.

1. Create a record with `create_module` or `create_module_from_ast`.
2. Call `load_module_graph` with a resolver that reuses records for the same
   module identity.
3. Call `evaluate_module_record` to link and start evaluation.
4. Drive Promise jobs and inspect the returned evaluation Promise.

Reusing records preserves shared dependencies and cycles. Reevaluation returns
the cached Promise. A `ModuleHandle` roots its record.

Choose supported import-attribute keys when creating the realm with
`new_with_supported_import_attributes`. [CLI file loader](cli.md#modules-and-imports)

## Time zones and waiting

Realms default to the system time zone. Use `set_time_zone` with a `TimeZone`
to select UTC, a fixed offset, or a named zone.

Hosts that support blocking can use `Realm::new_suspending` to permit
`Atomics.wait`.
Use `Realm::atomics_wait_status` to distinguish no pending waits, a timeout delay,
and a wait for external notification.
