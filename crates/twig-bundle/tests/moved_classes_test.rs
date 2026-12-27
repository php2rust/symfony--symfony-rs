//! Port of Symfony\Bundle\TwigBundle\Tests\MovedClassesTest.php, on the
//! kernel of `functional.rs`, with what PHP gave (`data/functional.json`).
//!
//! The old name is an alias in the class registry; loading it first is
//! `trigger_class_deprecation()`.
//!
//! Upstream: symfony/twig-bundle Tests/MovedClassesTest.php

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_framework_bundle::moved_classes::trigger_class_deprecation;

use crate::functional::{DATA, Test, class_of, registry, service, with_kernel};

const TEMPLATE_CONTROLLER: &str = "Symfony\\Bundle\\TwigBundle\\Controller\\TemplateController";
const LEGACY_TEMPLATE_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\TemplateController";

fn classes() -> ClassRegistry {
    registry("ROOT")
}

#[test]
fn testTemplateControllerSatisfiesTheLegacyType() {
    assert!(classes().is_a(TEMPLATE_CONTROLLER, LEGACY_TEMPLATE_CONTROLLER));
}

#[test]
fn testLoadingTheLegacyNameFirstTriggersADeprecation() {
    let ((), deprecations) = symfony_deprecation_contracts::collect(|| {
        trigger_class_deprecation(LEGACY_TEMPLATE_CONTROLLER);
    });
    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert_eq!(
        [format!(
            "Since symfony/framework-bundle 8.2: The \"{LEGACY_TEMPLATE_CONTROLLER}\" class is deprecated, use the \"template\" routing option instead."
        )]
        .as_slice(),
        messages
    );

    let class = classes()
        .class(LEGACY_TEMPLATE_CONTROLLER)
        .expect("the class");
    assert_eq!(TEMPLATE_CONTROLLER, class.name);
}

#[test]
fn testAnAppGetsTheMovedServicesAsInstancesOfTheirLegacyTypes() {
    let expected = &DATA["tests"]["MovedClassesTest"];
    let classes = classes();
    with_kernel(Test::MovedClasses, "moved-classes", |kernel| {
        kernel.boot().expect("boot");

        for (id, legacy_class) in [
            (TEMPLATE_CONTROLLER, LEGACY_TEMPLATE_CONTROLLER),
            (
                "routing.loader",
                "Symfony\\Bundle\\FrameworkBundle\\Routing\\DelegatingLoader",
            ),
        ] {
            let class = class_of(&service(kernel, id));
            assert_eq!(expected[id], class.as_str());
            assert!(
                classes.is_a(&class, legacy_class),
                "The \"{id}\" service is a \"{class}\", not a \"{legacy_class}\"."
            );
        }
    });
}
