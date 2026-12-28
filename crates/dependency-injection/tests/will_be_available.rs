//! `ContainerBuilder::willBeAvailable()` with Composer's data: a package
//! only the root's require-dev reaches is available only when one of its
//! parent packages is the root or dev-only too. Upstream has no test of
//! it; the cases follow its code. The packages are this test's own, so
//! the process-wide Composer data does not change other tests' answers.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_rustfony_dependency_injection::ContainerBuilder;
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

const CLASS: &str = "Acme\\WillBeAvailable\\Thing";

fn container() -> ContainerBuilder {
    symfony_config::composer::set_installed_versions([
        ("acme/will-be-available-prod", Some("1.0.0.0")),
        ("acme/will-be-available-dev", Some("1.0.0.0")),
        ("acme/will-be-available-dev-parent", Some("1.0.0.0")),
    ]);
    symfony_config::composer::set_dev_requirements([
        "acme/will-be-available-dev",
        "acme/will-be-available-dev-parent",
    ]);
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::class(CLASS));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
}

#[test]
fn a_missing_class_is_not_available() {
    assert!(!container().will_be_available("acme/will-be-available-prod", "Acme\\Missing", &[]));
}

#[test]
fn a_package_composer_does_not_know_is_available() {
    assert!(container().will_be_available("acme/will-be-available-unknown", CLASS, &[]));
}

#[test]
fn a_production_package_is_available() {
    assert!(container().will_be_available("acme/will-be-available-prod", CLASS, &[]));
}

#[test]
fn a_dev_only_package_with_production_parents_is_not_available() {
    assert!(!container().will_be_available(
        "acme/will-be-available-dev",
        CLASS,
        &["acme/will-be-available-prod"]
    ));
}

#[test]
fn a_dev_only_package_with_a_dev_only_parent_is_available() {
    assert!(container().will_be_available(
        "acme/will-be-available-dev",
        CLASS,
        &[
            "acme/will-be-available-prod",
            "acme/will-be-available-dev-parent"
        ]
    ));
}
