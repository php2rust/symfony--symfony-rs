//! Port of Tests/DependencyInjection/RegisterProviderTest.php.
//!
//! Upstream: symfony/scheduler Tests/DependencyInjection/RegisterProviderTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_scheduler::dependency_injection::AddScheduleMessengerPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind};

const SOME_SCHEDULE_PROVIDER: &str =
    "Symfony\\Component\\Scheduler\\Tests\\Fixtures\\SomeScheduleProvider";

#[test]
fn testErrorOnMultipleProvidersForTheSameSchedule() {
    let mut container = ContainerBuilder::new();

    for id in ["provider_a", "provider_b"] {
        let definition = Definition::with_class(SOME_SCHEDULE_PROVIDER);
        definition.add_tag(
            "scheduler.schedule_provider",
            php_array!["name" => "default"],
        );
        container.set_definition(id, definition).unwrap();
    }

    let error = AddScheduleMessengerPass::new()
        .process(&mut container)
        .unwrap_err();

    assert_eq!(&ErrorKind::InvalidArgument, error.kind());
    assert_eq!(1, error.code());
}
