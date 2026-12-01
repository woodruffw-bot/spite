//! Test262's $262 object and attached native worker host.

mod agent;
pub use agent::finish_agents;

use spite_core::{JsString, Span};
use spite_runtime::host::{self, Function, NativeFunction};
use spite_runtime::object::{DataDescriptor, DescriptorKind, PropertyDescriptor};
use spite_runtime::{Error, ObjectHandle, Realm, Value};

/// Installs the Test262 host object in the current realm.
pub fn install_host(realm: &mut Realm) -> Result<(), Error> {
    host::prepare_installation(realm)?;
    let span = Span::new(0, 0);
    let object = host::create_object(realm, span)?;
    let create_realm = Function::Native(NativeFunction {
        name: "createRealm",
        length: 0.0,
        call: create_realm,
    });
    for (name, function) in [
        ("detachArrayBuffer", Function::DetachArrayBuffer),
        ("evalScript", Function::EvalScript),
        ("createRealm", create_realm),
        ("gc", Function::RequestGc),
    ] {
        let method = host::create_function(realm, function, span)?;
        host::define_object_property(realm, &object, name, method, span)?;
    }
    let global = host::global_object(realm);
    host::define_object_property(realm, &object, "global", global.clone(), span)?;
    let agent = agent::create_object(realm, span)?;
    host::define_object_property(realm, &object, "agent", agent, span)?;
    if let Some(html_dda) = host::create_html_dda(realm, span)? {
        host::define_object_property(realm, &object, "IsHTMLDDA", html_dda, span)?;
    } else {
        define_unavailable(realm, &object, "IsHTMLDDA", "get IsHTMLDDA", span)?;
    }
    define_unavailable(
        realm,
        &object,
        "AbstractModuleSource",
        "get AbstractModuleSource",
        span,
    )?;
    host::define_property(
        realm,
        &global,
        JsString::from("$262"),
        DataDescriptor {
            value: Some(Value::Object(object)),
            writable: Some(true),
            enumerable: Some(false),
            configurable: Some(true),
        }
        .into(),
        span,
    )
}

fn define_unavailable(
    realm: &mut Realm,
    object: &ObjectHandle,
    name: &str,
    getter_name: &'static str,
    span: Span,
) -> Result<(), Error> {
    let getter = host::create_function(realm, Function::Unavailable(getter_name), span)?;
    host::define_property(
        realm,
        object,
        JsString::from(name),
        PropertyDescriptor {
            kind: DescriptorKind::Accessor {
                get: Some(Some(getter)),
                set: Some(None),
            },
            enumerable: Some(false),
            configurable: Some(true),
        },
        span,
    )
}

fn create_realm(
    realm: &mut Realm,
    _receiver: Value,
    _arguments: std::vec::IntoIter<Value>,
    span: Span,
) -> Result<Value, Error> {
    host::with_new_realm(realm, span, |realm| {
        install_host(realm)?;
        // This fresh data property cannot run user code during bootstrap.
        let global = host::global_object(realm);
        host::get_property(realm, &global, &JsString::from("$262"), span)
    })
}
