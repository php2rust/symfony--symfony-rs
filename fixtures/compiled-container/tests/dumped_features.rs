//! What the compiled container does as `PhpDumper`'s container does,
//! where `ContainerBuilder::get()` creates nothing: parameters holding
//! `%env()%` (`getDynamicParameter()`), service closures and iterators
//! (`RewindableGenerator`).
//!
//! Upstream: none

use compiled_container_fixture::container;
use php_value::Value;
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::service_object::call_method;

#[test]
fn an_env_parameter_is_read_on_first_use() {
    let c = container().unwrap();
    assert!(c.has_parameter("app.name"));
    // Cargo sets CARGO_PKG_NAME for the tests.
    assert_eq!(
        Value::from("compiled-container-fixture"),
        c.get_parameter("app.name").unwrap()
    );
    let greeter = c
        .get("App\\Greeter", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let properties = greeter.as_object().unwrap().properties();
    assert_eq!(
        Some(&Value::from("compiled-container-fixture")),
        properties.get(&"name".into())
    );
    assert_eq!(
        Some(&Value::from("Hello compiled-container-fixture!")),
        properties.get(&"greeting".into())
    );
}

#[test]
fn a_service_closure_creates_its_service_when_called() {
    let c = container().unwrap();
    let user = c
        .get("App\\MailerUser", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(!c.initialized("App\\Mailer"), "not created before the call");
    let mailer = call_method(&user, "mailer", &[]).unwrap();
    assert!(c.initialized("App\\Mailer"));
    let shared = c
        .get("App\\Mailer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(
        mailer.identical(&shared),
        "the closure gives the shared service"
    );
    // `@?missing`: fn () => null.
    assert_eq!(Value::Null, call_method(&user, "missing", &[]).unwrap());
}

#[test]
fn an_iterator_yields_the_services_that_exist() {
    let c = container().unwrap();
    let chain = c
        .get("App\\Chain", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    // The missing service is left out; the uninitialized clock is not
    // yielded nor counted until it exists.
    let Value::Array(all) = call_method(&chain, "all", &[]).unwrap() else {
        panic!("not an array");
    };
    let keys: Vec<String> = all.keys().map(|k| format!("{k:?}")).collect();
    assert_eq!(keys, ["\"first\"", "\"count\""]);
    assert_eq!(Some(&Value::Int(1)), all.get(&"count".into()));

    c.get("App\\Clock", InvalidBehavior::Exception).unwrap();
    let Value::Array(all) = call_method(&chain, "all", &[]).unwrap() else {
        panic!("not an array");
    };
    let keys: Vec<String> = all.keys().map(|k| format!("{k:?}")).collect();
    assert_eq!(keys, ["\"first\"", "\"clock\"", "\"count\""]);
}

#[test]
fn a_closure_outliving_its_container_is_an_error() {
    let user = container()
        .unwrap()
        .get("App\\MailerUser", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let e = call_method(&user, "mailer", &[]).unwrap_err();
    assert_eq!(
        e.to_string(),
        "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException: The container of this closure or generator no longer exists."
    );
}
