//! Port of Symfony\Bundle\DebugBundle\Tests\DependencyInjection\Compiler\DumpDataCollectorPassTest.php.
//!
//! Upstream: symfony/debug-bundle Tests/DependencyInjection/Compiler/DumpDataCollectorPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_debug_bundle::dependency_injection::compiler::DumpDataCollectorPass;
use rstest::{fixture, rstest};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const DUMP_DATA_COLLECTOR: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DumpDataCollector";
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";
/// `WebDebugToolbarListener::DISABLED` and `::ENABLED`.
const TOOLBAR_DISABLED: i64 = 1;
const TOOLBAR_ENABLED: i64 = 2;

/// `new Definition(DumpDataCollector::class, [null, null, '%kernel.charset%', new Reference('.virtual_request_stack'), null, '%kernel.runtime_mode.web%'])`.
#[fixture]
fn definition() -> Definition {
    Definition::new(
        Some(DUMP_DATA_COLLECTOR),
        PhpArray::list([
            Value::Null,
            Value::Null,
            Value::from("%kernel.charset%"),
            Value::from(Reference::new(".virtual_request_stack")),
            Value::Null,
            Value::from("%kernel.runtime_mode.web%"),
        ]),
    )
}

/// A container with the pass added, and the request stacks registered
/// when the test registers them.
fn container(request_stacks: &[&str]) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    for id in request_stacks {
        container.register(id, Some(REQUEST_STACK)).unwrap();
    }
    container
        .add_compiler_pass(
            Pass::new(DumpDataCollectorPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
}

fn compile(mut container: ContainerBuilder, definition: &Definition) {
    container
        .set_definition("data_collector.dump", definition.clone())
        .unwrap();
    container.compile(false).unwrap();
}

#[rstest]
fn testProcessWithoutFileLinkFormatParameter(definition: Definition) {
    compile(container(&[]), &definition);

    assert_eq!(Value::Null, definition.argument(1).unwrap());
}

#[rstest]
fn testProcessWithToolbarEnabledAndVirtualRequestStackPresent(definition: Definition) {
    let mut container = container(&["request_stack", ".virtual_request_stack"]);
    container
        .set_parameter("web_profiler.debug_toolbar.mode", TOOLBAR_ENABLED)
        .unwrap();
    compile(container, &definition);

    assert!(phpunit_equals(
        &Value::from(Reference::new(".virtual_request_stack")),
        &definition.argument(3).unwrap()
    ));
}

#[rstest]
fn testProcessWithToolbarEnabledAndVirtualRequestStackNotPresent(definition: Definition) {
    let mut container = container(&["request_stack"]);
    container
        .set_parameter("web_profiler.debug_toolbar.mode", TOOLBAR_ENABLED)
        .unwrap();
    compile(container, &definition);

    assert!(phpunit_equals(
        &Value::from(Reference::new("request_stack")),
        &definition.argument(3).unwrap()
    ));
}

#[rstest]
fn testProcessWithToolbarDisabled(definition: Definition) {
    let mut container = container(&[]);
    container
        .set_parameter("web_profiler.debug_toolbar.mode", TOOLBAR_DISABLED)
        .unwrap();
    compile(container, &definition);

    assert_eq!(Value::Null, definition.argument(3).unwrap());
}

#[rstest]
fn testProcessWithoutToolbar(definition: Definition) {
    compile(container(&[]), &definition);

    assert_eq!(Value::Null, definition.argument(3).unwrap());
}

#[rstest]
fn testProcessWithRuntimeModeSet(definition: Definition) {
    let mut container = container(&[]);
    container.set_parameter("kernel.charset", "UTF-8").unwrap();
    container
        .set_parameter("kernel.runtime_mode.web", false)
        .unwrap();
    compile(container, &definition);

    assert_eq!(Value::Bool(false), definition.argument(5).unwrap());
    assert_eq!(0, definition.errors().len());
}

#[rstest]
fn testProcessWithRuntimeModeNotSet(definition: Definition) {
    let mut container = container(&[]);
    container.set_parameter("kernel.charset", "UTF-8").unwrap();
    compile(container, &definition);

    assert_eq!(Value::Null, definition.argument(5).unwrap());
    assert_eq!(0, definition.errors().len());
}
