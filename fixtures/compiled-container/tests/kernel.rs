//! A kernel whose `initializeContainer()` takes the container compiled at
//! build time, as Symfony's takes the cached one: after `boot()`, its
//! container creates the services and holds the kernel as `kernel`.
//!
//! Upstream: none

use std::sync::Arc;

use compiled_container_fixture::container;
use symfony_dependency_injection::kernel::KernelInterface;
use symfony_dependency_injection::kernel::abstract_kernel::{AbstractKernel, KernelSubclass};
use symfony_dependency_injection::{InvalidBehavior, Result};

struct FixtureKernel;

impl KernelSubclass for FixtureKernel {
    fn class(&self) -> &'static str {
        "App\\Kernel"
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(env!("CARGO_MANIFEST_DIR").replace('\\', "/"))
    }

    fn initialize_container(&self, kernel: &AbstractKernel<Self>) -> Result<()> {
        kernel.do_initialize_compiled_container(container()?)
    }
}

#[test]
fn the_kernel_boots_with_the_compiled_container() {
    let kernel = AbstractKernel::new("test", false, FixtureKernel).unwrap();
    kernel.boot().unwrap();
    let container = kernel.get_container().unwrap();

    let mailer = container
        .get("mailer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert_eq!(mailer.as_object().unwrap().class(), "App\\Mailer");

    let held = container
        .get("kernel", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let expected = kernel.to_value().unwrap();
    assert!(
        held.identical(&expected),
        "the kernel is the `kernel` service"
    );

    // A second boot keeps the container.
    kernel.boot().unwrap();
    assert!(Arc::ptr_eq(&container, &kernel.get_container().unwrap()));
}
