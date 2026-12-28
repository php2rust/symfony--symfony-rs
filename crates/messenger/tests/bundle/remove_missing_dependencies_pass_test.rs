//! Port of RemoveMissingDependenciesPassTest.php.
//!
//! Upstream: symfony/messenger Tests/DependencyInjection/RemoveMissingDependenciesPassTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_messenger::bundle::MessengerBundle;
use php2rs_rustfony_messenger::dependency_injection::RemoveMissingDependenciesPass;
use php2rs_rustfony_messenger::dependency_injection::services::register_classes;
use rstest::rstest;
use symfony_bundle_test::{configured, container, registry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
};
use symfony_dependency_injection::loader::{ConfigArguments, lock};
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::messenger_bundle_extension_test::{
    messenger, middleware_ids, register_bridges, register_optional_classes,
};

type Configure = fn(&mut ContainerBuilder) -> Result<()>;

/// The anonymous pass that calls `$configure`.
#[derive(Debug)]
struct ConfigurePass(Option<Configure>);

impl CompilerPassInterface for ConfigurePass {
    fn class(&self) -> &'static str {
        "ConfigurePass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        self.0.map_or(Ok(()), |configure| configure(container))
    }
}

/// `$this->process($configure, $debug)`.
#[track_caller]
fn process(configure: Option<Configure>, debug: bool) -> ContainerBuilder {
    let registry = registry(|registry| {
        symfony_uid::bundle::services::register_classes(registry);
        register_classes(registry);
        register_bridges(registry);
        register_optional_classes(registry);
    });
    let parameters = php_array![
        "kernel.debug" => debug,
        "kernel.project_dir" => "/project",
        "kernel.secret" => "s3cr3t",
    ];
    let mut container = configured(
        &[&MessengerBundle::bundle()],
        container(&registry, &parameters).unwrap(),
        |file: &ConfigArguments| {
            lock(&file.container).load_from_extension("messenger", Some(messenger()))?;
            Ok(())
        },
    )
    .unwrap();
    let config = container.get_compiler_pass_config();
    config.set_before_optimization_passes(vec![
        Pass::new(ConfigurePass(configure)),
        Pass::new(ContainerRemoveMissingDependenciesPass),
        Pass::new(RemoveMissingDependenciesPass),
    ]);
    config.set_optimization_passes(Vec::new());
    config.set_before_removing_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container.compile(false).unwrap();
    container
}

const DEDUPLICATE_MIDDLEWARE: &str = "messenger.middleware.deduplicate_middleware";
const RELEASE_LOCK_LISTENER: &str =
    "messenger.failure.release_deduplication_lock_on_failure_listener";
const RESTART_LISTENER: &str = "messenger.listener.stop_worker_on_restart_signal_listener";
const STOP_WORKERS_COMMAND: &str = "console.command.messenger_stop_workers";

/// Whether the default bus has this middleware.
fn has_middleware(container: &ContainerBuilder, id: &str) -> bool {
    middleware_ids(container, "messenger.bus.default").contains(&id.to_owned())
}

#[test]
fn testTheDeduplicationServicesAreRemovedWithoutALockFactory() {
    let container = process(None, false);

    assert!(!container.has_definition(DEDUPLICATE_MIDDLEWARE));
    assert!(!container.has_definition(RELEASE_LOCK_LISTENER));
    assert!(!has_middleware(&container, "deduplicate_middleware"));
}

#[test]
fn testTheDeduplicationServicesAreKeptWithALockFactory() {
    let container = process(
        Some(|container| {
            container.register("my_lock_factory", None)?;
            container.set_alias("lock.factory", "my_lock_factory")?;
            Ok(())
        }),
        false,
    );

    assert!(container.has_definition(DEDUPLICATE_MIDDLEWARE));
    assert!(container.has_definition(RELEASE_LOCK_LISTENER));
    assert!(has_middleware(&container, "deduplicate_middleware"));
}

#[test]
fn testTheTraceableMiddlewareIsRemovedWithoutAStopwatch() {
    let container = process(None, true);

    assert!(!container.has_definition("messenger.middleware.traceable"));
    assert!(!has_middleware(&container, "traceable"));
}

#[test]
fn testTheTraceableMiddlewareIsKeptWithAStopwatch() {
    let container = process(
        Some(|container| {
            container.register("debug.stopwatch", Some("stdClass"))?;
            Ok(())
        }),
        true,
    );

    assert!(container.has_definition("messenger.middleware.traceable"));
    assert!(has_middleware(&container, "traceable"));
}

#[rstest]
#[case::without_debug(false)]
#[case::with_debug(true)]
fn testTheDataCollectorIsRemovedWithoutAProfiler(#[case] debug: bool) {
    assert!(!process(None, debug).has_definition("data_collector.messenger"));

    let container = process(
        Some(|container| {
            container.register("profiler", Some("stdClass"))?;
            Ok(())
        }),
        debug,
    );

    assert!(container.has_definition("data_collector.messenger"));
}

#[test]
fn testTheWorkerRestartServicesAreRemovedWithoutACachePool() {
    let container = process(None, false);

    assert!(!container.has_definition(RESTART_LISTENER));
    assert!(!container.has_definition(STOP_WORKERS_COMMAND));

    let container = process(
        Some(|container| {
            container.register("cache.app", Some("stdClass"))?;
            container.register("cache.messenger.restart_workers_signal", Some("stdClass"))?;
            Ok(())
        }),
        false,
    );

    assert!(container.has_definition(RESTART_LISTENER));
    assert!(container.has_definition(STOP_WORKERS_COMMAND));
}

#[test]
fn testTheServicesResetListenerIsRemovedWithoutTheConsumeCommand() {
    let container = process(None, false);

    assert!(container.has_definition("messenger.listener.reset_services"));

    let container = process(
        Some(|container| {
            container.remove_definition("console.command.messenger_consume_messages");
            Ok(())
        }),
        false,
    );

    assert!(!container.has_definition("messenger.listener.reset_services"));
}
