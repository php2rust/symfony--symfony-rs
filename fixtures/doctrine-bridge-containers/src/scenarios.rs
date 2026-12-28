//! The containers of `ManagerRegistryTest`, as each test (or data
//! provider) builds and compiles them before `new PhpDumper($container)`.
//! `build.rs` compiles each one to Rust. The emitter writes one module
//! per container: there is no `as_files` layout.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::classes::{DUMMY_MANAGER, OBJECT_MANAGER, registry};

/// A scenario: its module name, the container's class name, and its
/// compiled builder.
pub struct Scenario {
    pub name: &'static str,
    pub class: &'static str,
    pub build: fn() -> Result<ContainerBuilder>,
}

fn builder() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// testResetService and
/// testResetServiceWillNotNestFurtherLazyServicesWithinEachOther: a lazy
/// `foo` proxied by its `ObjectManager` interface.
fn lazy_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(DUMMY_MANAGER))?
        .set_public(true)
        .set_lazy(true)
        .add_tag("proxy", php_array!["interface" => OBJECT_MANAGER]);
    container.compile(false)?;
    Ok(container)
}

/// provideResetNonLazyServiceCases: the registry knows the manager by an
/// alias, as it does when the manager is decorated.
fn non_lazy_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo.manager", Some(DUMMY_MANAGER))?
        .set_public(true);
    container.set_alias("foo", "foo.manager")?.set_public(true);
    container.compile(false)?;
    Ok(container)
}

/// provideResetServiceWithNativeLazyObjectsCases: a lazy `foo`.
fn native_lazy_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(DUMMY_MANAGER))?
        .set_public(true)
        .set_lazy(true);
    container.compile(false)?;
    Ok(container)
}

/// The scenarios; `compiled!()` in `lib.rs` lists the same names.
pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "lazy_service",
        class: "LazyServiceDoctrineBridgeContainer",
        build: lazy_service,
    },
    Scenario {
        name: "non_lazy_service",
        class: "NonLazyServiceDoctrineBridgeContainer",
        build: non_lazy_service,
    },
    Scenario {
        name: "native_lazy_service",
        class: "NativeLazyServiceDoctrineBridgeContainer",
        build: native_lazy_service,
    },
];
