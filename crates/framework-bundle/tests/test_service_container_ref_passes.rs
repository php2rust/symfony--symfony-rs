//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\TestServiceContainerRefPassesTest.php.
//!
//! `assertEquals()` of the locator's service closure arguments compares
//! each one's reference (id and invalid behavior).
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/TestServiceContainerRefPassesTest.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::{
    TestServiceContainerRealRefPass, TestServiceContainerWeakRefPass,
};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const KERNEL: &str = "Symfony\\Component\\HttpKernel\\Kernel";
const TEST_CONTAINER: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer";

#[test]
#[expect(clippy::too_many_lines, reason = "one upstream test")]
fn testProcess() {
    let mut container = ContainerBuilder::new();
    container
        .register("test.private_services_locator", Some(SERVICE_LOCATOR))
        .unwrap()
        .set_public(true)
        .add_argument(Value::Array(PhpArray::new()));

    container
        .add_compiler_pass(
            Pass::new(TestServiceContainerWeakRefPass::new()),
            PassType::BeforeRemoving,
            -32,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(TestServiceContainerRealRefPass::new()),
            PassType::AfterRemoving,
            0,
        )
        .unwrap();

    container
        .register("test.public_service", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("test.private_used_shared_service"))
        .add_argument(Reference::new("test.private_used_non_shared_service"))
        .add_argument(Reference::new("test.soon_private_service"));

    container
        .register("test.soon_private_service", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_tag(
            "container.private",
            php_array!["package" => "foo/bar", "version" => "1.42"],
        );
    container
        .register("test.soon_private_service_decorated", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_tag(
            "container.private",
            php_array!["package" => "foo/bar", "version" => "1.42"],
        );
    container
        .register("test.soon_private_service_decorator", Some("stdClass"))
        .unwrap()
        .set_decorated_service(
            Some("test.soon_private_service_decorated"),
            None,
            0,
            InvalidBehavior::Exception,
        )
        .unwrap()
        .set_arguments(php_array!["test.soon_private_service_decorator.inner"]);

    container
        .register("test.private_used_shared_service", Some("stdClass"))
        .unwrap();
    container
        .register("test.private_unused_shared_service", Some("stdClass"))
        .unwrap();
    container
        .register("test.private_used_non_shared_service", Some("stdClass"))
        .unwrap()
        .set_shared(false);
    container
        .register("test.private_unused_non_shared_service", Some("stdClass"))
        .unwrap()
        .set_shared(false);

    container.register("kernel", Some(KERNEL)).unwrap();

    container
        .register("test.service_container", Some(TEST_CONTAINER))
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("kernel"))
        .add_argument("id")
        .add_argument(Value::Array(PhpArray::new()));

    container.compile(false).unwrap();

    let expected = [
        (
            "test.private_used_shared_service",
            "test.private_used_shared_service",
        ),
        (
            "test.private_used_non_shared_service",
            "test.private_used_non_shared_service",
        ),
        (
            "test.soon_private_service",
            ".container.private.test.soon_private_service",
        ),
        (
            "test.soon_private_service_decorator",
            ".container.private.test.soon_private_service_decorated",
        ),
        (
            "test.soon_private_service_decorated",
            ".container.private.test.soon_private_service_decorated",
        ),
        ("kernel", "kernel"),
    ];

    let Value::Array(mut private_services) = container
        .get_definition("test.private_services_locator")
        .unwrap()
        .argument(0)
        .unwrap()
    else {
        panic!("an array of service closures");
    };
    private_services.remove(&Key::from(
        "Symfony\\Component\\DependencyInjection\\ContainerInterface",
    ));
    private_services.remove(&Key::from("Psr\\Container\\ContainerInterface"));

    // assertEquals() ignores the order of string keys.
    assert_eq!(expected.len(), private_services.len());
    for (id, target) in expected {
        let closure = private_services
            .get(&Key::from(id))
            .and_then(ServiceClosureArgument::from_value)
            .unwrap_or_else(|| panic!("{id}: a service closure"));
        let value = closure.value();
        let reference = Reference::from_value(&value).unwrap();
        assert_eq!(
            (target, InvalidBehavior::Exception),
            (reference.id(), reference.invalid_behavior()),
            "{id}"
        );
    }
    assert!(
        !container
            .get_definition("test.private_used_non_shared_service")
            .unwrap()
            .is_shared()
    );

    assert_eq!(
        Value::Array(php_array!["test.private_used_non_shared_service" => true]),
        container
            .get_definition("test.service_container")
            .unwrap()
            .argument(3)
            .unwrap()
    );
}
