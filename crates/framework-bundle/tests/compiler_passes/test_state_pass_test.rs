//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\TestStatePassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/TestStatePassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::TestStatePass;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

use super::{none, reference, register};

const SERVICES_RESETTER: Option<&str> =
    Some("Symfony\\Component\\DependencyInjection\\ServicesResetter");

fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    register(
        &mut container,
        "test.service_container",
        Some("Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer"),
    )
    .set_arguments(php_array![
        reference("kernel"),
        "test.private_services_locator",
        none(),
        none(),
        none(),
        none()
    ]);
    container
}

/// The values of an `IteratorArgument` of references: key, service id and
/// behaviour.
fn references(argument: &Value) -> Vec<(String, String, InvalidBehavior)> {
    IteratorArgument::from_value(argument)
        .unwrap()
        .values()
        .iter()
        .map(|(key, value)| {
            let reference = Reference::from_value(value).unwrap();
            (
                String::from_utf8_lossy(&key.bytes()).into_owned(),
                reference.id().to_owned(),
                reference.invalid_behavior(),
            )
        })
        .collect()
}

fn entry(id: &str, behavior: InvalidBehavior) -> (String, String, InvalidBehavior) {
    (id.to_owned(), id.to_owned(), behavior)
}

fn kept(id: &str) -> Value {
    Value::from(Reference::with_behavior(
        id,
        InvalidBehavior::IgnoreUninitialized,
    ))
}

#[test]
fn testProcess() {
    let mut container = create_container();
    let keep = || php_array!["keep" => true];
    let method = |name: &str| php_array!["method" => name];
    register(&mut container, "kept", None).add_tag("kernel.test_state", keep());
    register(&mut container, "cleared", None)
        .add_tag("kernel.test_state", method("clear"))
        .add_tag("kernel.test_state", method("prune"));
    register(&mut container, "kept_and_cleared", None).add_tag(
        "kernel.test_state",
        php_array!["keep" => true, "method" => "clear"],
    );
    register(&mut container, "untagged", None);

    TestStatePass::new().process(&mut container).unwrap();

    let definition = container.get_definition("test.service_container").unwrap();
    assert_eq!(
        vec![
            entry("kept", InvalidBehavior::IgnoreUninitialized),
            entry("kept_and_cleared", InvalidBehavior::IgnoreUninitialized),
        ],
        references(&definition.argument(4).unwrap())
    );
    assert_eq!(
        Value::Array(php_array![
            "cleared" => php_array!["clear", "prune"],
            "kept_and_cleared" => php_array!["clear"],
        ]),
        definition.argument(5).unwrap()
    );
}

#[test]
fn testTheTestContainerKeepsTheStateBeforeTheOtherServicesAreReset() {
    let mut container = create_container();
    register(&mut container, "kept", None).add_tag("kernel.test_state", php_array!["keep" => true]);
    let reset = || php_array![php_array!["reset", false, Value::Null]];
    register(&mut container, "services_resetter", SERVICES_RESETTER).set_arguments(php_array![
        IteratorArgument::new(php_array!["kept" => kept("kept")]),
        php_array!["kept" => reset()]
    ]);

    TestStatePass::new().process(&mut container).unwrap();

    let resetter = container.get_definition("services_resetter").unwrap();
    assert_eq!(
        vec![
            entry("test.service_container", InvalidBehavior::Exception),
            entry("kept", InvalidBehavior::IgnoreUninitialized),
        ],
        references(&resetter.argument(0).unwrap())
    );
    assert_eq!(
        Value::Array(php_array![
            "test.service_container" => php_array![php_array!["keepStateBeforeReset", false, "flag"]],
            "kept" => reset(),
        ]),
        resetter.argument(1).unwrap()
    );
}

#[test]
fn testTheResetterIsLeftAsIsWithoutServicesToKeep() {
    let mut container = create_container();
    register(&mut container, "cleared", None)
        .add_tag("kernel.test_state", php_array!["method" => "clear"]);
    register(&mut container, "services_resetter", SERVICES_RESETTER)
        .set_arguments(php_array![IteratorArgument::new(none()), none()]);

    TestStatePass::new().process(&mut container).unwrap();

    let arguments = container
        .get_definition("services_resetter")
        .unwrap()
        .arguments();
    assert_eq!(2, arguments.len());
    assert_eq!(0, references(arguments.get(&Key::Int(0)).unwrap()).len());
    assert_eq!(
        Some(&Value::Array(PhpArray::new())),
        arguments.get(&Key::Int(1))
    );
}

#[test]
fn testTagRequiresKeepOrMethod() {
    let mut container = create_container();
    register(&mut container, "foo", None).add_tag("kernel.test_state", php_array!["keep" => false]);

    let error = TestStatePass::new().process(&mut container).unwrap_err();

    assert!(error.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "Tag \"kernel.test_state\" requires the \"keep\" or the \"method\" attribute to be set on service \"foo\".",
        error.message()
    );
}
