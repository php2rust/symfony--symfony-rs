//! Tests/Loader/ContainerLoaderTest.php: `new Container()` is the
//! dependency-injection component's container.
//!
//! Upstream: symfony/routing Tests/Loader/ContainerLoaderTest.php

use php_value::Value;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::container::Container;
use symfony_routing::loader::container_loader::Services;

#[test]
fn testSupports() {
    for (expected, r#type) in [(true, Some("service")), (false, Some("bar")), (false, None)] {
        let loader = Services::loader(Container::new(None), None);

        assert_eq!(
            expected,
            loader.supports(&Value::from("foo"), r#type.map(str::as_bytes)),
            "{type:?}"
        );
    }
}
