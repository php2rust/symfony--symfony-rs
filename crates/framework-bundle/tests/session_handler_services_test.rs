//! The constructors of the session handler services of `session.php`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::run_time_classes;
use symfony_dependency_injection::class_metadata::{ClassRegistry, Implementation};
use symfony_http_foundation::session::storage::handler::{
    native_file_session_handler, session_handler_factory, strict_session_handler,
};
use symfony_http_foundation::session_object::SessionHandlerObject;

fn constructor(registry: &ClassRegistry, class: &str) -> Implementation {
    registry.class(class).unwrap().constructor.clone().unwrap()
}

fn factory(registry: &ClassRegistry) -> Implementation {
    let factory = registry.class(session_handler_factory::CLASS).unwrap();
    let method = factory.methods.iter().find(|m| m.name == "createHandler");
    method.unwrap().implementation.clone().unwrap()
}

/// `session.handler.native_file`.
#[test]
fn native_file_handler_in_a_strict_handler() {
    let registry = run_time_classes();
    let dir = std::env::temp_dir();
    let native = constructor(&registry, native_file_session_handler::CLASS)
        .call(&php_array![dir.to_str().unwrap()])
        .unwrap();
    let strict = constructor(&registry, strict_session_handler::CLASS)
        .call(&php_array![native])
        .unwrap();
    assert_eq!(strict.debug_type(), strict_session_handler::CLASS);
    let object = strict.as_object().unwrap();
    assert!(object.instance_of("SessionHandlerInterface"));
    assert!(object.instance_of("SessionUpdateTimestampHandlerInterface"));
    assert!(
        SessionHandlerObject::handler(&strict)
            .unwrap()
            .as_any()
            .is_none()
    );
}

/// `session.handler.native`: `new StrictSessionHandler(new \SessionHandler())`.
#[test]
fn native_handler_in_a_strict_handler() {
    let registry = run_time_classes();
    let native = constructor(&registry, "SessionHandler")
        .call(&PhpArray::new())
        .unwrap();
    let strict = constructor(&registry, strict_session_handler::CLASS)
        .call(&php_array![native])
        .unwrap();
    assert!(
        SessionHandlerObject::handler(&strict)
            .unwrap()
            .is_strict_wrapper()
    );
}

#[test]
fn strict_handler_needs_a_handler() {
    let error = constructor(&run_time_classes(), strict_session_handler::CLASS)
        .call(&php_array!["files"])
        .unwrap_err();
    assert_eq!(error.class(), "TypeError");
}

#[test]
fn factory_gives_upstream_s_error_for_an_unknown_dsn() {
    let error = factory(&run_time_classes())
        .call(&php_array!["bogus://localhost", PhpArray::new()])
        .unwrap_err();
    assert_eq!(error.class(), "InvalidArgumentException");
    assert_eq!(
        error.message(),
        "No session handler supports the given DSN."
    );
}

#[cfg(feature = "pdo")]
#[test]
fn pdo_handler_of_the_factory_and_of_its_class() {
    use symfony_http_foundation::session::storage::handler::pdo_session_handler::{
        self, PdoSessionHandler,
    };

    let registry = run_time_classes();
    let made = factory(&registry)
        .call(&php_array![
            "sqlite://localhost/:memory:",
            php_array!["db_table" => "s"]
        ])
        .unwrap();
    let constructed = constructor(&registry, pdo_session_handler::CLASS)
        .call(&php_array![
            "sqlite::memory:",
            php_array!["db_table" => "s"]
        ])
        .unwrap();
    for value in [made, constructed] {
        let handler = SessionHandlerObject::handler(&value).unwrap();
        let pdo = handler
            .as_any()
            .unwrap()
            .downcast_ref::<PdoSessionHandler>();
        assert!(pdo.is_some());
        assert_eq!(value.debug_type(), pdo_session_handler::CLASS);
    }

    let error = constructor(&registry, pdo_session_handler::CLASS)
        .call(&php_array![1])
        .unwrap_err();
    assert_eq!(error.class(), "TypeError");
}
