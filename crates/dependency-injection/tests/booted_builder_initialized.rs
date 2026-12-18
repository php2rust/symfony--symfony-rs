//! A booted kernel's container is its compiled builder, run as the
//! container `PhpDumper` writes from it (`run_as_dumped_container()`):
//! `initialized()` of an alias is that of the service the alias names, as
//! the dumped container's `$aliases` resolve it (`Container::initialized()`).
//! A builder that is not run so keeps `ContainerBuilder`'s own, which knows
//! no alias there. The services it holds (`$services`,
//! `ContainerProtected::has_service()`) are no aliases.
//!
//! Upstream: none

use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::container_interface::{ContainerProtected as _, InvalidBehavior};

/// A compiled builder: the public service `foo` and its public aliases
/// `bar` and `baz` (`baz` names `bar`).
fn compiled() -> ContainerBuilder {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true);
    builder.set_alias("bar", "foo").unwrap().set_public(true);
    builder.set_alias("baz", "bar").unwrap().set_public(true);
    builder.compile(false).unwrap();
    builder
}

#[test]
fn the_dumped_container_follows_aliases() {
    let mut builder = compiled();
    builder.run_as_dumped_container();

    assert!(!builder.initialized("bar"));
    builder.get("foo", InvalidBehavior::Exception).unwrap();

    assert!(builder.initialized("foo"));
    assert!(builder.initialized("bar"));
    assert!(builder.initialized("baz"));
    assert!(!builder.initialized("service_container"));
}

#[test]
fn a_builder_knows_no_alias_in_initialized() {
    let mut builder = compiled();
    builder.get("foo", InvalidBehavior::Exception).unwrap();

    assert!(builder.initialized("foo"));
    assert!(!builder.initialized("bar"));
}

#[test]
fn the_services_it_holds_are_no_aliases() {
    let mut builder = compiled();
    builder.run_as_dumped_container();
    builder.get("foo", InvalidBehavior::Exception).unwrap();
    let container = std::sync::Mutex::new(builder);

    assert!(container.has_service("foo"));
    assert!(!container.has_service("bar"));
    assert!(!container.has_service("service_container"));
}
