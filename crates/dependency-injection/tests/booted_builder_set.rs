//! A booted kernel's container is its compiled `ContainerBuilder`, shared
//! (no container is dumped). `set()` on it follows the dumped container's
//! `Container::set()`: a public service that is not created yet can be
//! replaced (as `KernelTestCase` tests do), an initialized or a private
//! one cannot.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_dependency_injection::container_interface::{
    ContainerInterface, InvalidBehavior,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Reference};

/// A compiled, shared builder: the public services `foo` and `bar`
/// (`bar` takes the private, inlined `baz`), `stdClass` all.
fn booted() -> Arc<Mutex<ContainerBuilder>> {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true);
    builder
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("baz", Value::from(Reference::new("baz")));
    builder.register("baz", Some("stdClass")).unwrap();
    builder.compile(false).unwrap();
    Arc::new(Mutex::new(builder))
}

/// The message of `set()`'s error.
fn set_error(container: &Mutex<ContainerBuilder>, id: &str) -> String {
    ContainerInterface::set(container, id, Some(Value::from("replacement")))
        .unwrap_err()
        .to_string()
}

#[test]
fn a_public_service_not_yet_created_can_be_replaced() {
    let booted = booted();
    ContainerInterface::set(booted.as_ref(), "foo", Some(Value::from("replacement"))).unwrap();

    let foo = booted.get("foo", InvalidBehavior::Exception).unwrap();
    assert!(Value::from("replacement").identical(&foo.unwrap_or_default()));
}

#[test]
fn an_initialized_service_cannot_be_replaced() {
    let booted = booted();
    booted.get("foo", InvalidBehavior::Exception).unwrap();

    assert!(
        set_error(&booted, "foo")
            .contains("The \"foo\" service is already initialized, you cannot replace it.")
    );
}

#[test]
fn a_private_service_cannot_be_replaced() {
    let booted = booted();
    assert!(
        set_error(&booted, "baz")
            .contains("The \"baz\" service is private, you cannot replace it.")
    );
}
