//! A booted kernel's container is its compiled builder, run as the
//! container `PhpDumper` writes from it (`run_as_dumped_container()`):
//! `initialized()` of an alias is that of the service the alias names, as
//! the dumped container's `$aliases` resolve it (`Container::initialized()`).
//! A builder that is not run so keeps `ContainerBuilder`'s own, which knows
//! no alias there, and its iterators keep a service that is not shared. The services it holds (`$services`,
//! `ContainerProtected::has_service()`) are no aliases.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{IteratorArgument, RewindableGenerator};
use php2rs_rustfony_dependency_injection::container_interface::{
    ContainerProtected as _, InvalidBehavior,
};
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Reference};
use rstest::rstest;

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

/// The iterator of the service `holder`.
fn foos(builder: &Arc<Mutex<ContainerBuilder>>) -> Value {
    let mut locked = builder.lock().unwrap();
    locked.set_shared(Arc::downgrade(builder));
    let holder = locked
        .get("holder", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let properties = holder.as_object().unwrap().properties();
    properties.get(&Key::from("foos")).unwrap().clone()
}

/// A compiled builder whose service `holder` has an iterator of `foo`,
/// which is not shared.
fn with_iterator() -> ContainerBuilder {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_shared(false);
    let foos = IteratorArgument::new(php_array![Reference::new("foo")]);
    builder
        .register("holder", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("foos", foos);
    builder.compile(false).unwrap();
    builder
}

#[rstest]
#[case::the_dumped_container(true)]
#[case::a_builder(false)]
fn an_iterator_makes_a_service_that_is_not_shared_again(#[case] dumped: bool) {
    let mut builder = with_iterator();
    if dumped {
        builder.run_as_dumped_container();
    }
    let builder = Arc::new(Mutex::new(builder));
    let foos = foos(&builder);
    let generator = downcast::<RewindableGenerator>(&foos).unwrap();
    let foo = || generator.get_iterator().next().unwrap().unwrap().1;

    // A builder keeps it in `$inlineServices`.
    assert_eq!(dumped, !foo().identical(&foo()));
}
