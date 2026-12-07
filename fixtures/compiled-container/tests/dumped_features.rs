//! What the compiled container does as `PhpDumper`'s container does,
//! where `ContainerBuilder::get()` creates nothing: parameters holding
//! `%env()%` (`getDynamicParameter()`), service closures, iterators
//! (`RewindableGenerator`) and service locators
//! (`Argument\ServiceLocator`).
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

#[test]
fn a_service_locator_creates_its_services_on_demand() {
    let c = container().unwrap();
    let registry = c
        .get("App\\Registry", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let get = |id: &str| call_method(&registry, "get", &[Value::from(id)]);
    assert!(!c.initialized("App\\Mailer"), "not created before get()");
    let mailer = get("mailer").unwrap();
    assert!(c.initialized("App\\Mailer"));
    let shared = c
        .get("App\\Mailer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(mailer.identical(&shared));
    // A private shared service is created once.
    assert!(get("logger").unwrap().identical(&get("logger").unwrap()));
    // A non-shared one each time.
    assert!(!get("counter").unwrap().identical(&get("counter").unwrap()));
    // `@!App\Clock`: null until the clock exists.
    assert_eq!(Value::Null, get("clock").unwrap());
    let clock = c
        .get("App\\Clock", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(get("clock").unwrap().identical(&clock));
    assert!(get("container").unwrap().identical(&c.to_value()));
    assert_eq!(
        Value::Bool(true),
        call_method(&registry, "has", &[Value::from("counter")]).unwrap()
    );
    assert_eq!(
        Value::Bool(false),
        call_method(&registry, "has", &[Value::from("nope")]).unwrap()
    );
    let e = get("nope").unwrap_err();
    assert_eq!(
        e.to_string(),
        r#"Symfony\Component\DependencyInjection\Exception\ServiceNotFoundException: Service "nope" not found: the container inside "Symfony\Component\DependencyInjection\Argument\ServiceLocator" is a smaller service locator that only knows about the "mailer", "counter", "logger", "clock" and "container" services."#
    );
}
