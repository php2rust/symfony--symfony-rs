//! Port of SchedulerBundleTest.php.
//!
//! Upstream: symfony/scheduler Tests/SchedulerBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_scheduler::Schedule;
use php2rs_rustfony_scheduler::attribute::{AsCronTask, AsPeriodicTask, AsSchedule};
use php2rs_rustfony_scheduler::bundle::SchedulerBundle;
use php2rs_rustfony_scheduler::command::DebugCommand;
use php2rs_rustfony_scheduler::dependency_injection::services::{
    SCHEDULE_PROVIDER_INTERFACE, ScheduleProviderObject, provider_of,
};
use php2rs_rustfony_scheduler::generator::{MessageContext, StateCache};
use php2rs_rustfony_scheduler::messenger::{SchedulerTransport, ServiceCallMessage};
use symfony_bundle_test::{
    TestKernel, assert_instance_of, get, load, public_aliases, registry as bundle_registry,
};
use symfony_cache::adapter::AdapterInterface;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::bundle_support::service::add_class;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass,
};
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface as _};
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, inline_service};
use symfony_dependency_injection::object::arc_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};
use symfony_lock::LockInterface as _;
use symfony_lock::dependency_injection::{LOCK_FACTORY, lock_factory_of};
use symfony_messenger::Envelope;
use symfony_messenger::bundle::MessengerBundle;
use symfony_messenger::redispatch_message::{RedispatchMessage, TransportNames};
use symfony_messenger::stamp::{DelayStamp, DispatchAfterCurrentBusStamp};

use crate::support::date;

const ATTRIBUTE_SCHEDULE_PROVIDER: &str =
    "Symfony\\Component\\Scheduler\\Tests\\Fixtures\\AttributeScheduleProvider";
const ATTRIBUTE_TASK: &str = "Symfony\\Component\\Scheduler\\Tests\\Fixtures\\AttributeTask";
const ATTRIBUTE_TASK_WITH_STAMPS: &str =
    "Symfony\\Component\\Scheduler\\Tests\\Fixtures\\AttributeTaskWithStamps";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const IN_MEMORY_STORE: &str = "Symfony\\Component\\Lock\\Store\\InMemoryStore";
const TRANSPORT_FACTORY: &str = "Symfony\\Component\\Messenger\\Transport\\TransportFactory";
const PHP_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\PhpSerializer";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

type Kernel = Arc<AbstractKernel<TestKernel>>;

fn attribute(class: &str, arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_owned(),
        arguments,
    }
}

/// Declares the fixture class `class` with these attributes.
fn add_task(registry: &mut ClassRegistry, class: &'static str, attributes: Vec<AttributeMetadata>) {
    let mut metadata = ClassMetadata::class(class)
        .with_method(MethodMetadata::public("__invoke").with_return_type("void"))
        .with_constructor(move |_| {
            Ok(Value::new_object(GenericObject::new(
                class,
                PhpArray::new(),
            )))
        });
    metadata.attributes = attributes;
    registry.add_class(metadata);
}

/// The classes of the kernels.
fn registry() -> Arc<ClassRegistry> {
    bundle_registry(|registry| {
        symfony_cache::dependency_injection::register_classes(registry);
        symfony_lock::dependency_injection::register_classes(registry);
        symfony_messenger::dependency_injection::services::register_classes(registry);
        php2rs_rustfony_scheduler::dependency_injection::services::register_classes(registry);
        registry.add_class(ClassMetadata::class(
            "Symfony\\Component\\Console\\Command\\Command",
        ));

        add_class(
            registry,
            ATTRIBUTE_SCHEDULE_PROVIDER,
            &[SCHEDULE_PROVIDER_INTERFACE],
            |_| {
                Ok(ScheduleProviderObject::value(
                    ATTRIBUTE_SCHEDULE_PROVIDER,
                    Schedule::new(None),
                ))
            },
        );
        let mut provider = (*registry.class(ATTRIBUTE_SCHEDULE_PROVIDER).unwrap()).clone();
        provider.attributes = vec![attribute(AsSchedule::CLASS, php_array!["attributes"])];
        registry.add_class(provider);

        add_task(
            registry,
            ATTRIBUTE_TASK,
            vec![attribute(
                AsPeriodicTask::CLASS,
                php_array!["frequency" => "1 hour"],
            )],
        );
        add_task(
            registry,
            ATTRIBUTE_TASK_WITH_STAMPS,
            vec![
                attribute(
                    AsPeriodicTask::CLASS,
                    php_array![
                        "frequency" => "1 hour",
                        "schedule" => "stamped",
                        "stamps" => PhpArray::from_iter([
                            (Key::Int(0), DispatchAfterCurrentBusStamp::CLASS.into()),
                            (DelayStamp::CLASS.into(), Value::Int(5000)),
                        ]),
                    ],
                ),
                attribute(
                    AsCronTask::CLASS,
                    php_array![
                        "expression" => "0 2 * * *",
                        "schedule" => "stamped",
                        "transports" => "async",
                        "stamps" => php_array![DelayStamp::CLASS => php_array!["delay" => 7000]],
                    ],
                ),
            ],
        );
    })
}

/// `$services->set($class)->autoconfigure()` for each class.
fn autoconfigured(container: &ContainerConfigurator, classes: &[&str]) -> Result<()> {
    let services = container.services()?;
    for class in classes {
        let _ = services.set(Some(class), None)?.autoconfigure(true)?;
    }
    Ok(())
}

/// `new TestSchedulerKernel('test', true, $this->varDir, $config)`,
/// booted.
fn scheduler_kernel(config: PhpArray) -> Kernel {
    TestKernel::new(
        "Symfony\\Component\\Scheduler\\Tests\\TestSchedulerKernel",
        &registry(),
        || [Arc::new(SchedulerBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        if !config.is_empty() {
            container.extension("scheduler", config.clone(), false)?;
        }

        {
            let services = container.services()?;
            let _ = services
                .set(Some("lock.factory"), Some(LOCK_FACTORY))?
                .args(php_array![inline_service(Some(IN_MEMORY_STORE))])?;
            let _ = services
                .set(Some("messenger.transport_factory"), Some(TRANSPORT_FACTORY))?
                .args(php_array![php_array![Reference::new(
                    "scheduler.messenger_transport_factory"
                )]])?;
            let _ = services.set(Some("messenger.default_serializer"), Some(PHP_SERIALIZER))?;
            let _ = services
                .set(Some("messenger.receiver_locator"), Some(SERVICE_LOCATOR))?
                .args(php_array![PhpArray::new()])?;
            let _ = services.set(Some("cache.app"), Some(ARRAY_ADAPTER))?;
        }
        autoconfigured(
            container,
            &[
                ATTRIBUTE_SCHEDULE_PROVIDER,
                ATTRIBUTE_TASK,
                ATTRIBUTE_TASK_WITH_STAMPS,
            ],
        )?;
        public_aliases(
            container,
            &[
                (
                    "test.attributes_transport",
                    "messenger.transport.scheduler_attributes",
                ),
                (
                    "test.default_transport",
                    "messenger.transport.scheduler_default",
                ),
                ("test.debug_command", "console.command.scheduler_debug"),
                ("test.cache", "cache.scheduler"),
                ("test.lock_factory", "lock.factory"),
                ("test.default_schedule", "scheduler.provider.default"),
                ("test.attributes_schedule", ATTRIBUTE_SCHEDULE_PROVIDER),
                ("test.stamped_schedule", "scheduler.provider.stamped"),
            ],
        )
    })
    .boot()
}

/// `new TestSchedulerWithoutMessengerKernel($env, true, $this->varDir,
/// $withSchedule)`.
fn kernel_without_messenger(with_schedule: bool) -> TestKernel {
    TestKernel::new(
        "Symfony\\Component\\Scheduler\\Tests\\TestSchedulerWithoutMessengerKernel",
        &registry(),
        || [Arc::new(SchedulerBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        if with_schedule {
            autoconfigured(container, &[ATTRIBUTE_SCHEDULE_PROVIDER])?;
        }
        Ok(())
    })
}

/// `$container->get($id)->getSchedule()`.
#[track_caller]
fn schedule(kernel: &Kernel, id: &str) -> Arc<Schedule> {
    provider_of(&get(kernel, id)).unwrap().get_schedule()
}

/// `$schedule->getState()`, a cache pool.
#[track_caller]
fn state(schedule: &Schedule) -> Arc<dyn AdapterInterface> {
    match schedule.get_state() {
        Some(StateCache::Pool(pool)) => pool,
        other => panic!("{other:?} is not a pool"),
    }
}

/// `$this->assertSame($container->get('test.cache'),
/// $schedule->getState())`: each value of an `ArrayAdapter` service is a
/// new handle on the same pool, so this looks for an item of the first in
/// the second.
#[track_caller]
fn assert_state_is_the_scheduler_pool(kernel: &Kernel, schedule: &Schedule) {
    let cache = pool_of(&get(kernel, "test.cache")).unwrap();
    let state = state(schedule);
    assert!(!state.has_item(b"same_pool").unwrap());
    let item = cache.get_item(b"same_pool").unwrap();
    assert!(cache.save(&item));
    assert!(state.has_item(b"same_pool").unwrap());
    assert!(cache.delete_item(b"same_pool").unwrap());
}

/// The schedule's lock is the one of `test.lock_factory` for
/// `scheduler_default`.
#[track_caller]
fn assert_locked_by_the_factory(kernel: &Kernel, schedule: &Schedule) {
    let factory = lock_factory_of(&get(kernel, "test.lock_factory")).unwrap();
    let lock = factory.create_lock("scheduler_default", Some(300.0), true);
    assert!(lock.acquire(false).unwrap());
    assert!(!schedule.get_lock().unwrap().acquire(false).unwrap());
    lock.release().unwrap();
}

#[test]
fn testSchedulesAreExposedAsMessengerTransports() {
    let kernel = scheduler_kernel(PhpArray::new());

    assert_instance_of(
        SchedulerTransport::CLASS,
        &get(&kernel, "test.attributes_transport"),
    );
    assert_instance_of(
        SchedulerTransport::CLASS,
        &get(&kernel, "test.default_transport"),
    );
    assert_instance_of(DebugCommand::CLASS, &get(&kernel, "test.debug_command"));
    assert_instance_of(ARRAY_ADAPTER, &get(&kernel, "test.cache"));
}

#[test]
fn testScheduledTransportsAreRegisteredWhenMessengerBundleComesFirst() {
    let kernel = TestKernel::new(
        "Symfony\\Component\\Scheduler\\Tests\\TestSchedulerWithMessengerBundleKernel",
        &registry(),
        || {
            [
                Arc::new(MessengerBundle::bundle()) as _,
                Arc::new(SchedulerBundle::bundle()) as _,
            ]
        },
    )
    .with_configuration(|container| {
        autoconfigured(container, &[ATTRIBUTE_SCHEDULE_PROVIDER, ATTRIBUTE_TASK])?;
        public_aliases(
            container,
            &[("test.receiver_locator", "messenger.receiver_locator")],
        )
    })
    .boot();

    let receivers = arc_of::<ServiceLocator>(&get(&kernel, "test.receiver_locator")).unwrap();
    for transport in ["scheduler_default", "scheduler_attributes"] {
        assert!(receivers.has(transport), "{transport}");
        assert_instance_of(
            SchedulerTransport::CLASS,
            &receivers.get(transport).unwrap(),
        );
    }
}

#[test]
fn testSchedulesAreStatelessByDefault() {
    let kernel = scheduler_kernel(PhpArray::new());

    for id in ["test.default_schedule", "test.attributes_schedule"] {
        let schedule = schedule(&kernel, id);

        assert!(schedule.get_state().is_none());
        assert!(schedule.get_lock().is_none());
        assert!(!schedule.should_process_only_last_missed_run());
    }
}

#[test]
fn testConfiguredScheduleIsStatefulAndLocked() {
    let kernel = scheduler_kernel(php_array![
        "schedules" => php_array![
            "default" => php_array![
                "cache_pool" => "cache.scheduler",
                "lock_factory" => "lock.factory",
                "process_only_last_missed_run" => true,
            ],
            "attributes" => php_array!["cache_pool" => "cache.scheduler"],
        ],
    ]);

    let default = schedule(&kernel, "test.default_schedule");
    assert_eq!(1, default.get_recurring_messages().len());
    assert_state_is_the_scheduler_pool(&kernel, &default);
    assert!(default.should_process_only_last_missed_run());
    assert_locked_by_the_factory(&kernel, &default);

    let attributes = schedule(&kernel, "test.attributes_schedule");
    assert_state_is_the_scheduler_pool(&kernel, &attributes);
    assert!(attributes.get_lock().is_none());
    assert!(!attributes.should_process_only_last_missed_run());
}

#[test]
fn testStatefulScheduleUsesTheSchedulerCachePoolAndTheLockFactory() {
    let kernel = scheduler_kernel(php_array![
        "schedules" => php_array!["default" => php_array!["stateful" => true]],
    ]);

    let schedule = schedule(&kernel, "test.default_schedule");
    assert_state_is_the_scheduler_pool(&kernel, &schedule);
    assert!(!schedule.should_process_only_last_missed_run());
    assert_locked_by_the_factory(&kernel, &schedule);
}

#[test]
fn testTaskStampsAreDumpedWithTheContainer() {
    let kernel = scheduler_kernel(PhpArray::new());

    let mut messages = Vec::new();
    for recurring_message in schedule(&kernel, "test.stamped_schedule").get_recurring_messages() {
        let context = MessageContext::new(
            "stamped",
            recurring_message.get_id(),
            Arc::clone(recurring_message.get_trigger()),
            date("now"),
            None,
        );
        messages.extend(recurring_message.get_messages(&context));
    }

    let [envelope, redispatch_message] = messages.as_slice() else {
        panic!("{} messages", messages.len());
    };
    let envelope = envelope.downcast_ref::<Envelope>().unwrap();
    assert_eq!(ServiceCallMessage::CLASS, envelope.message_class());
    assert!(envelope.last(DispatchAfterCurrentBusStamp::CLASS).is_some());
    let delay = |envelope: &Envelope| {
        envelope
            .last_of::<DelayStamp>(DelayStamp::CLASS)
            .unwrap()
            .get_delay()
    };
    assert_eq!(5000, delay(envelope));

    let redispatch_message = RedispatchMessage::of(redispatch_message).unwrap();
    assert_eq!(
        TransportNames::Name("async".to_owned()),
        redispatch_message.transport_names
    );
    let envelope = redispatch_message
        .envelope
        .downcast_ref::<Envelope>()
        .unwrap();
    assert_eq!(ServiceCallMessage::CLASS, envelope.message_class());
    assert_eq!(7000, delay(envelope));
}

#[test]
fn testServicesAreDroppedWhenMessengerIsNotAvailable() {
    let kernel = kernel_without_messenger(false).boot();
    let container = kernel.container().unwrap();

    for id in [
        "scheduler.messenger_transport_factory",
        "scheduler.event_listener",
        "console.command.scheduler_debug",
        "cache.scheduler",
    ] {
        assert!(!container.has(id), "{id}");
    }
}

#[test]
fn testMessengerIsRequiredWhenASchedulerIsDeclared() {
    let error = kernel_without_messenger(true)
        .try_boot()
        .map(drop)
        .expect_err("a LogicException");

    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\LogicException",
        error.class()
    );
    assert!(error.message().contains(
        "Scheduler support cannot be enabled as the Messenger component is not enabled."
    ));
}

/// `new SchedulerBundle()->getContainerExtension()->load([$config], new
/// ContainerBuilder())`.
fn loaded(config: PhpArray) -> ContainerBuilder {
    let container = symfony_bundle_test::container(&registry(), &PhpArray::new()).unwrap();
    load(
        &SchedulerBundle::bundle(),
        &[Value::Array(config)],
        container,
    )
    .unwrap()
}

#[test]
fn testNothingIsRegisteredWhenDisabled() {
    let container = loaded(php_array!["enabled" => false]);

    assert!(!container.has_definition("scheduler.messenger_transport_factory"));
    assert!(!container.has_definition("serializer.normalizer.scheduler_trigger"));
}

#[test]
fn testServiceCallMessageHandlerRequiresSignature() {
    let container = loaded(php_array!["enabled" => true]);

    assert_eq!(
        php_array![php_array!["sign" => true]],
        container
            .get_definition("scheduler.messenger.service_call_message_handler")
            .unwrap()
            .tag("messenger.message_handler")
    );
}

#[test]
fn testDebugCommandUsesTheClockService() {
    let container = loaded(php_array!["enabled" => true]);

    let clock = container
        .get_definition("console.command.scheduler_debug")
        .unwrap()
        .argument(1)
        .unwrap();
    assert_eq!("clock", symfony_bundle_test::reference_id(&clock));
}

#[test]
fn testUseMessengerRoutingNotSetKeepsTheParameterNull() {
    // no deprecation is expected here: it is only triggered lazily by
    // SchedulerTransport, when a scheduled message is actually redispatched,
    // not on every container build
    let container = loaded(php_array!["enabled" => true]);

    assert_eq!(
        Value::Null,
        container
            .get_parameter(".scheduler.use_messenger_routing")
            .unwrap()
    );
}

#[test]
fn testUseMessengerRoutingResolvesEnvVars() {
    let parameters = php_array!["env(SCHEDULER_USE_MESSENGER_ROUTING)" => "0"];
    let mut container = symfony_bundle_test::container(&registry(), &parameters).unwrap();
    container.register_extension(
        SchedulerBundle::bundle()
            .get_container_extension()
            .unwrap()
            .unwrap(),
    );
    container
        .load_from_extension(
            "scheduler",
            Some(php_array![
                "use_messenger_routing" => "%env(bool:SCHEDULER_USE_MESSENGER_ROUTING)%",
            ]),
        )
        .unwrap();

    MergeExtensionConfigurationPass::default()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        Value::Bool(false),
        container
            .get_parameter(".scheduler.use_messenger_routing")
            .unwrap()
    );
}

#[test]
fn testScheduleNamesWithDashesAreNotNormalized() {
    let container = loaded(php_array![
        "schedules" => php_array!["my-schedule" => php_array!["stateful" => true]],
    ]);

    let schedules = container.get_parameter(".scheduler.schedules").unwrap();
    let names: Vec<_> = schedules.as_array().unwrap().keys().cloned().collect();
    assert_eq!(vec![Key::from("my-schedule")], names);
}
