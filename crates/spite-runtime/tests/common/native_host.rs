//! Native host fixtures for reentrant scripts and same-agent realms.

use spite_core::Span;
use spite_runtime::host::{self, Function, NativeFunction};
use spite_runtime::{Error, Realm, Value};

pub(crate) fn install_script_evaluator(realm: &mut Realm) {
    install_global_function(realm, "evalTestScript", Function::EvalScript);
}

pub(crate) fn install_realm_factory(realm: &mut Realm) {
    let create = Function::Native(NativeFunction {
        name: "createTestRealm",
        length: 0.0,
        call: create_realm,
    });
    install_global_function(realm, "createTestRealm", create);
}

fn install_global_function(realm: &mut Realm, name: &str, function: Function) {
    let span = Span::new(0, 0);
    host::prepare_installation(realm).unwrap();
    let global = host::global_object(realm);
    let function = host::create_function(realm, function, span).unwrap();
    host::define_object_property(realm, &global, name, function, span).unwrap();
}

fn create_realm(
    realm: &mut Realm,
    _receiver: Value,
    _arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    host::with_new_realm(realm, span, |realm| {
        Ok(Value::Object(host::global_object(realm)))
    })
}
