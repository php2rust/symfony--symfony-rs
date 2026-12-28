//! Port of Symfony\Component\Routing\Tests\CacheWarmer\RouterCacheWarmerTest.php.
//!
//! The router mocks are PHP objects that implement `RouterInterface`
//! (and `WarmableInterface` for the warmable one) and count their calls.
//!
//! Upstream: symfony/routing Tests/CacheWarmer/RouterCacheWarmerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::router_cache_warmer::RouterCacheWarmer;
use symfony_dependency_injection::container::Container;

const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";
const WARMABLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";

/// A mock of `testRouterInterfaceWithWarmableInterface` (`warmable`) or
/// a stub of `testRouterInterfaceWithoutWarmableInterface`.
#[derive(Debug)]
struct RouterMock {
    warmable: bool,
    warm_up_calls: Mutex<Vec<Vec<Value>>>,
}

impl RouterMock {
    fn new(warmable: bool) -> Arc<Self> {
        Arc::new(Self {
            warmable,
            warm_up_calls: Mutex::new(Vec::new()),
        })
    }

    fn warm_up_calls(&self) -> Vec<Vec<Value>> {
        self.warm_up_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PhpObject for RouterMock {
    fn class(&self) -> &str {
        if self.warmable {
            "MockObject_testRouterInterfaceWithWarmableInterface"
        } else {
            "MockObject_testRouterInterfaceWithoutWarmableInterface"
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(ROUTER_INTERFACE)
            || (self.warmable && class.eq_ignore_ascii_case(WARMABLE_INTERFACE))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name == "warmUp" && self.warmable {
            self.warm_up_calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(arguments.to_vec());
            return Some(Ok(Value::Array(PhpArray::new())));
        }
        None
    }
}

/// `new Container()` with the `router` service.
fn container(router: &Arc<RouterMock>) -> Value {
    let container = Container::new(None);
    container
        .set("router", Some(Value::Object(router.clone())))
        .unwrap();
    Value::Object(container)
}

#[test]
fn testWarmUpWithWarmableInterfaceWithBuildDir() {
    let router_mock = RouterMock::new(true);
    let router_cache_warmer = RouterCacheWarmer::new(container(&router_mock));

    router_cache_warmer
        .warm_up("/tmp/cache", Some("/tmp/build"))
        .unwrap();

    assert_eq!(
        vec![vec![Value::from("/tmp/cache"), Value::from("/tmp/build")]],
        router_mock.warm_up_calls()
    );
}

#[test]
fn testWarmUpWithoutWarmableInterfaceWithBuildDir() {
    let router_mock = RouterMock::new(false);
    let router_cache_warmer = RouterCacheWarmer::new(container(&router_mock));

    let error = router_cache_warmer
        .warm_up("/tmp/cache", Some("/tmp/build"))
        .unwrap_err();

    assert_eq!("LogicException", error.class);
    assert!(
        error
            .message
            .to_string_lossy()
            .contains("cannot be warmed up because it does not implement \"Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface\"")
    );
}

#[test]
fn testWarmUpWithWarmableInterfaceWithoutBuildDir() {
    let router_mock = RouterMock::new(true);
    let router_cache_warmer = RouterCacheWarmer::new(container(&router_mock));

    let preload = router_cache_warmer.warm_up("/tmp", None).unwrap();

    assert_eq!(0, router_mock.warm_up_calls().len());
    assert_eq!(Value::Array(PhpArray::new()), preload);
}

#[test]
fn testWarmUpWithoutWarmableInterfaceWithoutBuildDir() {
    let router_mock = RouterMock::new(false);
    let router_cache_warmer = RouterCacheWarmer::new(container(&router_mock));

    let preload = router_cache_warmer.warm_up("/tmp", None).unwrap();

    assert_eq!(Value::Array(PhpArray::new()), preload);
}
