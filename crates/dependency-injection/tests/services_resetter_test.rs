//! Port of Symfony\Component\DependencyInjection\Tests\ServicesResetterTest
//! from Tests/ServicesResetterTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's.
//!
//! The fixtures (`ResettableService`, `ClearableService`,
//! `MultiResettableService`, `LazyResettableService`) are
//! [`ServiceObject`]s; their static counters are per-test counters, since
//! Rust tests run in parallel. The `ProxyHelper` lazy proxy of
//! `testResetLazyServices` is [`ServiceObject::lazy_proxy`]. An
//! `\ArrayIterator` is [`RewindableGenerator::from_pairs`], a `\WeakMap`
//! a [`ResetMap`].
//!
//! Upstream: symfony/dependency-injection Tests/ServicesResetterTest.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::RewindableGenerator;
use php2rs_rustfony_dependency_injection::service_object::{
    RESET_INTERFACE, SHUTDOWN_INTERFACE, initialize_lazy_object, is_uninitialized_lazy_object,
};
use php2rs_rustfony_dependency_injection::{
    Error, ErrorKind, ResetMap, ResetMethod, ServiceObject, ServicesResetter,
    ServicesResetterInterface,
};
use rstest::rstest;

const FIXTURES: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";

type Counter = Arc<AtomicI64>;

fn counter() -> Counter {
    Arc::new(AtomicI64::new(0))
}

fn count(c: &Counter) -> i64 {
    c.load(Ordering::SeqCst)
}

fn bump(
    c: &Counter,
) -> impl Fn(&ServiceObject, &[Value]) -> php2rs_rustfony_dependency_injection::Result<Value>
+ Send
+ Sync
+ 'static {
    let c = c.clone();
    move |_, _| {
        c.fetch_add(1, Ordering::SeqCst);
        Ok(Value::Null)
    }
}

fn resettable_service(counter: &Counter) -> ServiceObject {
    ServiceObject::new(format!("{FIXTURES}ResettableService")).method("reset", bump(counter))
}

fn clearable_service(counter: &Counter) -> ServiceObject {
    ServiceObject::new(format!("{FIXTURES}ClearableService")).method("clear", bump(counter))
}

fn lazy_resettable_service(counter: &Counter) -> ServiceObject {
    ServiceObject::new(format!("{FIXTURES}LazyResettableService"))
        .implements("stdClass")
        .method("foo", |_, _| Ok(Value::Bool(true)))
        .method("reset", bump(counter))
}

fn services(pairs: Vec<(&str, Value)>) -> RewindableGenerator {
    RewindableGenerator::from_pairs(
        pairs
            .into_iter()
            .map(|(id, service)| (Value::from(id), service))
            .collect(),
    )
}

fn methods(pairs: &[(&str, &[&str])]) -> Vec<(String, Vec<ResetMethod>)> {
    pairs
        .iter()
        .map(|(id, methods)| {
            (
                (*id).to_owned(),
                methods.iter().map(|&m| m.into()).collect(),
            )
        })
        .collect()
}

fn runtime_exception(message: &str) -> Error {
    Error::new(ErrorKind::Other("RuntimeException".to_owned()), message)
}

#[test]
fn testResetServices() {
    let resettable = counter();
    let clearable = counter();
    let reset_first = counter();
    let reset_second = counter();
    let resetter = ServicesResetter::new(
        services(vec![
            ("id1", resettable_service(&resettable).into_value()),
            ("id2", clearable_service(&clearable).into_value()),
            (
                "id3",
                ServiceObject::new(format!("{FIXTURES}MultiResettableService"))
                    .method("resetFirst", bump(&reset_first))
                    .method("resetSecond", bump(&reset_second))
                    .into_value(),
            ),
        ]),
        methods(&[
            ("id1", &["reset"]),
            ("id2", &["clear"]),
            ("id3", &["resetFirst", "resetSecond"]),
        ]),
        None,
    );

    resetter.reset().unwrap();

    assert_eq!(1, count(&resettable));
    assert_eq!(1, count(&clearable));
    assert_eq!(1, count(&reset_first));
    assert_eq!(1, count(&reset_second));
}

/// The `$calls` array of a service.
#[derive(Clone, Default)]
struct Calls(Arc<Mutex<PhpArray>>);

impl Calls {
    fn push(&self, call: impl Into<Value>) {
        self.0.lock().unwrap().push(call.into()).unwrap();
    }

    #[track_caller]
    fn assert_same(&self, expected: PhpArray) {
        let actual = Value::Array(self.0.lock().unwrap().clone());
        assert!(Value::Array(expected).identical(&actual), "{actual:?}");
    }

    /// `reset(bool $shutdown = false)`: adds `[$shutdown, func_num_args()]`.
    fn flag(&self) -> impl Fn(&ServiceObject, &[Value]) -> Method + Send + Sync + 'static {
        let calls = self.clone();
        move |_, arguments| {
            calls.push(php_array![shutdown(arguments), count_of(arguments)]);
            Ok(Value::Null)
        }
    }

    /// A method without parameters: adds `[$name, func_num_args()]`.
    fn named(
        &self,
        name: &'static str,
    ) -> impl Fn(&ServiceObject, &[Value]) -> Method + Send + Sync + 'static {
        let calls = self.clone();
        move |_, arguments| {
            calls.push(php_array![name, count_of(arguments)]);
            Ok(Value::Null)
        }
    }
}

type Method = php2rs_rustfony_dependency_injection::Result<Value>;

/// `$shutdown` of `reset(bool $shutdown = false)`.
fn shutdown(arguments: &[Value]) -> Value {
    arguments.first().cloned().unwrap_or(Value::Bool(false))
}

/// `\func_num_args()`.
fn count_of(arguments: &[Value]) -> i64 {
    i64::try_from(arguments.len()).unwrap()
}

/// `ShutdownAwareService`, whose `$calls` are the flags it got.
fn shutdown_aware_service(calls: &Calls) -> ServiceObject {
    let calls = calls.clone();
    ServiceObject::new(format!("{FIXTURES}ShutdownAwareService"))
        .implements(RESET_INTERFACE)
        .implements(SHUTDOWN_INTERFACE)
        .method("reset", move |_, arguments| {
            calls.push(shutdown(arguments));
            Ok(Value::Null)
        })
}

/// The methods as a compiled container lists them.
fn reset_methods(methods: &PhpArray) -> Vec<ResetMethod> {
    methods.values().map(ResetMethod::from_value).collect()
}

/// A resetter of `service`, in the services or, if not shared, in the
/// reset map.
fn resetter_of(service: &Value, methods: &PhpArray, non_shared: bool) -> ServicesResetter {
    let methods = reset_methods(methods);
    if non_shared {
        let reset_map = ResetMap::new();
        reset_map.insert(service.as_object().unwrap(), methods);
        return ServicesResetter::new(services(Vec::new()), Vec::new(), Some(reset_map));
    }
    ServicesResetter::new(
        services(vec![("service", service.clone())]),
        vec![("service".to_owned(), methods)],
        None,
    )
}

#[test]
fn testResetPassesShutdownFlagOnlyToOptedInMethods() {
    for non_shared in [false, true] {
        let calls = Calls::default();
        let service = ServiceObject::new("class@anonymous")
            .method("reset", calls.flag())
            .method("clear", calls.named("clear"))
            .into_value();
        let methods = php_array![
            php_array!["reset", false, "flag"],
            "?missing",
            php_array!["missingWithFlag", true, "flag"],
            php_array!["clear", false, Value::Null],
            php_array!["reset", false, Value::Null],
            "clear",
        ];
        let resetter = resetter_of(&service, &methods, non_shared);

        resetter.reset().unwrap();
        resetter.shutdown().unwrap();
        resetter.reset().unwrap();

        calls.assert_same(php_array![
            php_array![false, 0],
            php_array!["clear", 0],
            php_array![false, 0],
            php_array!["clear", 0],
            php_array![true, 1],
            php_array!["clear", 0],
            php_array![false, 0],
            php_array!["clear", 0],
        ]);
    }
}

#[test]
fn testResetAcceptsTheMethodsOfContainersCompiledBeforeTheirNormalization() {
    let calls = Calls::default();
    let service = ServiceObject::new("class@anonymous")
        .method("reset", calls.flag())
        .method("close", calls.named("close"))
        .into_value();
    let methods = php_array![
        php_array!["reset" => "flag"],
        php_array!["?missing" => Value::Null],
        php_array!["close" => "only"],
    ];
    let resetter = resetter_of(&service, &methods, false);

    resetter.reset().unwrap();
    resetter.shutdown().unwrap();

    calls.assert_same(php_array![
        php_array![false, 0],
        php_array![true, 1],
        php_array!["close", 0],
    ]);
}

#[test]
fn testShutdownOnlyMethods() {
    for non_shared in [false, true] {
        let calls = Calls::default();
        let service = {
            let calls = calls.clone();
            ServiceObject::new("class@anonymous")
                .method("close", move |_, arguments| {
                    calls.push(count_of(arguments));
                    Ok(Value::Null)
                })
                .into_value()
        };
        let methods = php_array![
            php_array!["close", false, "only"],
            php_array!["missing", true, "only"],
        ];
        let resetter = resetter_of(&service, &methods, non_shared);

        resetter.reset().unwrap();
        resetter.reset().unwrap();
        calls.assert_same(PhpArray::new());

        resetter.shutdown().unwrap();
        resetter.shutdown().unwrap();
        calls.assert_same(php_array![0]);
    }
}

#[test]
fn testShutdownThroughContract() {
    let calls = Calls::default();
    let service = shutdown_aware_service(&calls).into_value();
    let methods = php_array![php_array!["reset", false, "flag"]];
    let resetter: &dyn ServicesResetterInterface = &resetter_of(&service, &methods, false);

    resetter.shutdown().unwrap();

    calls.assert_same(php_array![true]);
}

#[test]
fn testResetSameInstanceWithDifferentMethods() {
    for shutdown in [false, true] {
        let calls = Calls::default();
        let method = |name: &'static str| {
            let calls = calls.clone();
            move |_: &ServiceObject, _: &[Value]| -> Method {
                calls.push(name);
                Ok(Value::Null)
            }
        };
        let service = ServiceObject::new("class@anonymous")
            .method("reset", method("reset"))
            .method("clear", method("clear"))
            .into_value();
        let method = |name: &str| vec![ResetMethod::new(name, false, None)];
        let resetter = ServicesResetter::new(
            services(vec![("first", service.clone()), ("second", service)]),
            vec![
                ("first".to_owned(), method("reset")),
                ("second".to_owned(), method("clear")),
            ],
            None,
        );

        if shutdown {
            resetter.shutdown().unwrap();
        } else {
            resetter.reset().unwrap();
        }

        calls.assert_same(php_array!["reset", "clear"]);
    }
}

#[test]
fn testResetLazyServices() {
    let lazy_counter = counter();
    let lazy_service = {
        let lazy_counter = lazy_counter.clone();
        Arc::new(ServiceObject::lazy_proxy(
            "DI_LazyResettableServiceProxy",
            &[&format!("{FIXTURES}LazyResettableService"), "stdClass"],
            &["foo", "reset"],
            move || Ok(lazy_resettable_service(&lazy_counter)),
        ))
    };
    let lazy_value = Value::Object(lazy_service.clone());

    let resetter = ServicesResetter::new(
        services(vec![("lazy", lazy_value)]),
        methods(&[("lazy", &["reset"])]),
        None,
    );

    resetter.reset().unwrap();
    assert_eq!(0, count(&lazy_counter));

    resetter.reset().unwrap();
    assert_eq!(0, count(&lazy_counter));

    assert!(
        lazy_service
            .call("foo", &[])
            .unwrap()
            .identical(&Value::Bool(true))
    );

    resetter.reset().unwrap();
    assert_eq!(1, count(&lazy_counter));
}

#[test]
fn testResetNativeLazyObjects() {
    let resets = counter();
    let lazy_resets = counter();
    let new =
        |resets: &Counter| ServiceObject::new("class@anonymous").method("reset", bump(resets));
    let lazy_service = {
        let lazy_resets = lazy_resets.clone();
        ServiceObject::lazy_proxy("class@anonymous", &[], &["reset"], move || {
            Ok(new(&lazy_resets))
        })
        .into_value()
    };
    let resetter = ServicesResetter::new(
        services(vec![
            ("service", new(&resets).into_value()),
            ("lazy", lazy_service.clone()),
        ]),
        methods(&[("service", &["reset"]), ("lazy", &["reset"])]),
        None,
    );

    resetter.reset().unwrap();
    assert_eq!(1, count(&resets));
    assert!(is_uninitialized_lazy_object(&lazy_service));

    initialize_lazy_object(&lazy_service).unwrap();
    resetter.reset().unwrap();

    assert_eq!(2, count(&resets));
    assert_eq!(1, count(&lazy_resets));
}

#[test]
fn testResetNonSharedServices() {
    let resettable = counter();
    let reset_map = ResetMap::new();
    let non_shared_instance = resettable_service(&resettable).into_value();
    reset_map.insert(
        non_shared_instance.as_object().unwrap(),
        vec!["reset".into()],
    );

    let resetter = ServicesResetter::new(services(Vec::new()), Vec::new(), Some(reset_map));
    resetter.reset().unwrap();

    assert_eq!(1, count(&resettable));
}

#[test]
fn testResetMixedSharedAndNonSharedServices() {
    let resettable = counter();
    let clearable = counter();
    let reset_map = ResetMap::new();
    let non_shared_instance = clearable_service(&clearable).into_value();
    reset_map.insert(
        non_shared_instance.as_object().unwrap(),
        vec!["clear".into()],
    );

    let resetter = ServicesResetter::new(
        services(vec![("id1", resettable_service(&resettable).into_value())]),
        methods(&[("id1", &["reset"])]),
        Some(reset_map),
    );
    resetter.reset().unwrap();

    assert_eq!(1, count(&resettable));
    assert_eq!(1, count(&clearable));
}

#[test]
fn testResetNonSharedWithOptionalMethod() {
    let reset_map = ResetMap::new();
    let instance = ServiceObject::new("stdClass").into_value();
    reset_map.insert(
        instance.as_object().unwrap(),
        vec!["?nonExistentMethod".into()],
    );

    let resetter = ServicesResetter::new(services(Vec::new()), Vec::new(), Some(reset_map));

    // Should not throw - '?' prefix means the method is optional
    resetter.reset().unwrap();
}

#[test]
fn testNonSharedInstancesGarbageCollected() {
    let resettable = counter();
    let reset_map = ResetMap::new();
    let instance = resettable_service(&resettable).into_value();
    reset_map.insert(instance.as_object().unwrap(), vec!["reset".into()]);

    assert_eq!(1, reset_map.count());

    drop(instance);

    assert_eq!(0, reset_map.count());
}

#[test]
fn testResetThrowingServiceDoesNotPreventLaterServicesReset() {
    let resettable = counter();
    let throwing_service = ServiceObject::new("class@anonymous")
        .method("reset", |_, _| Err(runtime_exception("boom")))
        .into_value();

    let resetter = ServicesResetter::new(
        services(vec![
            ("id1", throwing_service),
            ("id2", resettable_service(&resettable).into_value()),
        ]),
        methods(&[("id1", &["reset"]), ("id2", &["reset"])]),
        None,
    );

    let thrown = resetter.reset().unwrap_err();

    assert!(thrown.instance_of("RuntimeException"));
    assert_eq!("boom", thrown.message());
    assert_eq!(1, count(&resettable));
}

#[test]
fn testFirstThrowableIsRethrownAfterAllMethodsRun() {
    let second_counter = counter();
    let service = {
        let second_counter = second_counter.clone();
        ServiceObject::new("class@anonymous")
            .method("resetFirst", |_, _| Err(runtime_exception("first")))
            .method("resetSecond", move |_, _| {
                second_counter.fetch_add(1, Ordering::SeqCst);
                Err(runtime_exception("second"))
            })
            .into_value()
    };

    let resetter = ServicesResetter::new(
        services(vec![("id1", service)]),
        methods(&[("id1", &["resetFirst", "resetSecond"])]),
        None,
    );

    let thrown = resetter.reset().unwrap_err();

    assert!(thrown.instance_of("RuntimeException"));
    assert_eq!("first", thrown.message());
    assert_eq!(1, count(&second_counter));
}

#[rstest]
#[case::method_of_the_service("reset", 1)]
#[case::missing_method_ignored("?missing", 0)]
fn testResetServicesProxiedByInterfaceWithoutResetMethod(
    #[case] reset_method: &str,
    #[case] expected_counter: i64,
) {
    let lazy_counter = counter();
    let lazy_service = {
        let lazy_counter = lazy_counter.clone();
        Arc::new(ServiceObject::lazy_proxy(
            format!("LazyResettableServiceInterfaceProxy{expected_counter}"),
            &[&format!("{FIXTURES}LazyResettableServiceInterface")],
            &["foo"],
            move || Ok(lazy_resettable_service(&lazy_counter)),
        ))
    };

    let resetter = ServicesResetter::new(
        services(vec![("lazy", Value::Object(lazy_service.clone()))]),
        methods(&[("lazy", &[reset_method])]),
        None,
    );

    resetter.reset().unwrap();
    assert_eq!(0, count(&lazy_counter));

    assert!(
        lazy_service
            .call("foo", &[])
            .unwrap()
            .identical(&Value::Bool(true))
    );

    resetter.reset().unwrap();
    assert_eq!(expected_counter, count(&lazy_counter));
}
