//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\ServiceValueResolverTest.php.
//!
//! The tests' `ServiceLocator` is a small PSR-11 container of factories
//! here, which answers `has()` and `get()` as an object too: console does
//! not depend on symfony/dependency-injection.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/ServiceValueResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_console::argument_resolver::argument_resolver::NEAR_MISS_CLASS;
use php2rs_rustfony_console::argument_resolver::value_resolver::service_value_resolver::ServiceValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    Parameter, ReflectionMember,
};
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::InputArgument;
use psr_container::{CONTAINER_INTERFACE, ContainerInterface, Throwable};
use rstest::rstest;

use crate::resolver_support::{closure, input};

/// `DummyService::class`.
const DUMMY_SERVICE: &str =
    "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\DummyService";

/// `class DummyService {}`.
#[derive(Debug)]
struct DummyService;

impl PhpObject for DummyService {
    fn class(&self) -> &str {
        DUMMY_SERVICE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new stdClass()`.
#[derive(Debug)]
pub struct StdClass;

impl PhpObject for StdClass {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// A service factory (`static fn () => ...`).
pub type Factory = Arc<dyn Fn() -> std::result::Result<Value, Thrown> + Send + Sync>;

/// `new ServiceLocator($factories)`.
#[derive(Clone, Default)]
pub struct ServiceLocator(BTreeMap<String, Factory>);

impl std::fmt::Debug for ServiceLocator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

impl ServiceLocator {
    pub fn with(mut self, id: &str, factory: Factory) -> Self {
        self.0.insert(id.to_owned(), factory);
        self
    }

    fn entry(&self, id: &str) -> std::result::Result<Value, Thrown> {
        match self.0.get(id) {
            Some(factory) => factory(),
            None => Err(Thrown::new(
                "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                format!("You have requested a non-existent service \"{id}\"."),
                0,
            )),
        }
    }
}

impl ContainerInterface for ServiceLocator {
    fn get(&self, id: &[u8]) -> std::result::Result<Value, Throwable> {
        self.entry(&String::from_utf8_lossy(id))
            .map_err(|e| Arc::new(e) as Throwable)
    }

    fn has(&self, id: &[u8]) -> bool {
        self.0.contains_key(String::from_utf8_lossy(id).as_ref())
    }
}

impl PhpObject for ServiceLocator {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\ServiceLocator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(CONTAINER_INTERFACE)
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let id = arguments
            .first()
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        match name {
            "has" => Some(Ok(Value::Bool(self.0.contains_key(&id)))),
            "get" => Some(self.entry(&id)),
            _ => None,
        }
    }
}

/// `static fn () => $value`.
pub fn returns(value: Value) -> Factory {
    Arc::new(move || Ok(value.clone()))
}

/// `static fn () => new DummyService()`.
fn new_dummy() -> Factory {
    Arc::new(|| Ok(Value::new_object(DummyService)))
}

/// The `app:test` command's locator, with `dummy`.
fn command_locator(dummy: Factory) -> Factory {
    let locator = ServiceLocator::default().with("dummy", dummy);
    Arc::new(move || Ok(Value::new_object(locator.clone())))
}

/// `new ArrayInput(['app:test'], new InputDefinition([new InputArgument('command')]))`.
fn app_test() -> Input {
    input(
        php_array!["app:test"],
        vec![
            InputArgument::simple("command", None, "")
                .expect("argument")
                .into(),
        ],
    )
}

/// `$resolver->resolve($name, $input, new ReflectionMember($parameter))`
/// for `static fn ($type $name) => null`.
fn resolve(locator: ServiceLocator, name: &str, ty: &str, input: &Input) -> Result<Vec<Value>> {
    let parameter = Parameter::new(name).typed(ty);
    ServiceValueResolver::new(Arc::new(locator)).resolve(
        name,
        input,
        &ReflectionMember::new(&parameter, &closure()),
    )
}

/// `true` when both are the same object.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

#[rstest]
fn testDoNotSupportWhenCommandDoesNotExist() {
    let result = resolve(
        ServiceLocator::default(),
        "dummy",
        DUMMY_SERVICE,
        &app_test(),
    )
    .expect("resolve");
    assert_eq!(result.len(), 0);
}

#[rstest]
fn testExistingCommand() {
    let locator = ServiceLocator::default().with("app:test", command_locator(new_dummy()));
    let result = resolve(locator, "dummy", DUMMY_SERVICE, &app_test()).expect("resolve");
    assert_eq!(
        result
            .iter()
            .map(|v| v.as_object().map(|o| o.class().to_owned()))
            .collect::<Vec<_>>(),
        vec![Some(DUMMY_SERVICE.to_owned())]
    );
}

#[rstest]
fn testServiceLocatorPatternTakesPriorityOverTypeResolution() {
    let service_a = Value::new_object(DummyService);
    let service_b = Value::new_object(DummyService);
    let locator = ServiceLocator::default()
        .with("app:test", command_locator(returns(service_a.clone())))
        .with(DUMMY_SERVICE, returns(service_b));
    let result = resolve(locator, "dummy", DUMMY_SERVICE, &app_test()).expect("resolve");
    assert_eq!(
        (
            result.len(),
            result.first().is_some_and(|r| same(r, &service_a))
        ),
        (1, true)
    );
}

#[rstest]
fn testFallbackToTypeBasedResolution() {
    let service = Value::new_object(DummyService);
    let locator = ServiceLocator::default().with(DUMMY_SERVICE, returns(service.clone()));
    let result = resolve(locator, "dummy", DUMMY_SERVICE, &app_test()).expect("resolve");
    assert_eq!(
        (
            result.len(),
            result.first().is_some_and(|r| same(r, &service))
        ),
        (1, true)
    );
}

#[rstest]
fn testTypeResolutionReturnsEmptyForBuiltinTypes() {
    let result =
        resolve(ServiceLocator::default(), "name", "string", &app_test()).expect("resolve");
    assert_eq!(result.len(), 0);
}

#[rstest]
fn testTypeResolutionReturnsEmptyWhenServiceDoesNotExist() {
    let result = resolve(
        ServiceLocator::default(),
        "dummy",
        DUMMY_SERVICE,
        &app_test(),
    )
    .expect("resolve");
    assert_eq!(result.len(), 0);
}

#[rstest]
fn testThrowsNearMissExceptionWhenServiceExistsButWrongType() {
    let locator =
        ServiceLocator::default().with(DUMMY_SERVICE, Arc::new(|| Ok(Value::new_object(StdClass))));
    let error = resolve(locator, "dummy", DUMMY_SERVICE, &app_test())
        .expect_err("NearMissValueResolverException");
    let expected = format!(
        "Service \"{DUMMY_SERVICE}\" exists in the container but is not an instance of \"{DUMMY_SERVICE}\"."
    );
    // expectExceptionMessage() checks that the message contains the text.
    assert_eq!(
        (error.class(), error.message().contains(&expected)),
        (NEAR_MISS_CLASS, true)
    );
}

#[rstest]
fn testThrowsNearMissExceptionOnServiceLocatorError() {
    let locator = ServiceLocator::default().with(
        "app:test",
        command_locator(Arc::new(|| {
            Err(Thrown::new(
                "RuntimeException",
                "Service initialization failed",
                0,
            ))
        })),
    );
    let error = resolve(locator, "dummy", DUMMY_SERVICE, &app_test())
        .expect_err("NearMissValueResolverException");
    assert_eq!(error.class(), NEAR_MISS_CLASS);
}

/// `DummyServiceInterfaceA&DummyServiceInterfaceB`.
const COMPOSITE: &str = "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\DummyServiceInterfaceA&Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\DummyServiceInterfaceB";

/// `class DummyCompositeService implements DummyServiceInterfaceA,
/// DummyServiceInterfaceB {}`.
#[derive(Debug)]
struct DummyCompositeService;

impl PhpObject for DummyCompositeService {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\DummyCompositeService"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == self.class() || COMPOSITE.split('&').any(|interface| interface == class)
    }
}

#[rstest]
fn testCompositeTypeIsResolvedThroughServiceLocator() {
    let service = Value::new_object(DummyCompositeService);
    let returned = service.clone();
    let locator = ServiceLocator::default().with(
        "app:test",
        command_locator(Arc::new(move || Ok(returned.clone()))),
    );

    let result = resolve(locator, "dummy", COMPOSITE, &app_test()).expect("resolve");
    assert_eq!(vec![service], result);
}

#[rstest]
fn testDoesNotFallBackToTypeNameForCompositeTypes() {
    let mut locator = ServiceLocator::default();
    for interface in COMPOSITE.split('&') {
        locator = locator.with(
            interface,
            Arc::new(|| Ok(Value::new_object(DummyCompositeService))),
        );
    }

    let result = resolve(locator, "dummy", COMPOSITE, &app_test()).expect("resolve");
    assert_eq!(Vec::<Value>::new(), result);
}

#[rstest]
fn testDoesNotResolveWhenNoCommandArgument() {
    let locator = ServiceLocator::default().with("app:test", command_locator(new_dummy()));
    let result = resolve(
        locator,
        "dummy",
        DUMMY_SERVICE,
        &input(PhpArray::new(), Vec::new()),
    )
    .expect("resolve");
    assert_eq!(result.len(), 0);
}
