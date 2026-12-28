//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\RegisterLocaleAwareServicesPassTest.php.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/RegisterLocaleAwareServicesPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_kernel::dependency_injection::RegisterLocaleAwareServicesPass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Reference};

const LOCALE_AWARE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\LocaleAwareListener";
const LOCALE_AWARE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\LocaleAwareInterface";

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register("locale_aware_listener", Some(LOCALE_AWARE_LISTENER))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Null, Value::Null]));
    container
}

fn compile(container: &mut ContainerBuilder) {
    container
        .add_compiler_pass(
            Pass::new(RegisterLocaleAwareServicesPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
}

#[test]
fn testCompilerPass() {
    let mut container = container();

    for id in ["some_locale_aware_service", "another_locale_aware_service"] {
        container
            .register(id, Some(LOCALE_AWARE_INTERFACE))
            .unwrap()
            .set_public(true)
            .add_tag("kernel.locale_aware", PhpArray::new());
    }

    compile(&mut container);

    let expected = PhpArray::list([
        Value::from(IteratorArgument::new(PhpArray::list([
            Value::from(Reference::new("some_locale_aware_service")),
            Value::from(Reference::new("another_locale_aware_service")),
        ]))),
        Value::Null,
    ]);
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(
            container
                .get_definition("locale_aware_listener")
                .unwrap()
                .arguments()
        )
    ));
}

#[test]
fn testListenerUnregisteredWhenNoLocaleAwareServices() {
    let mut container = container();

    compile(&mut container);

    assert!(!container.has_definition("locale_aware_listener"));
}
