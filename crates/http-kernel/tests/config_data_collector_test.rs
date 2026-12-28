//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\ConfigDataCollectorTest.php.
//!
//! What PHP compares with its own runtime (`PHP_VERSION`, `PHP_INT_SIZE`,
//! the intl locale, the extensions) is compared with the [`Runtime`] the
//! collector reports. `KernelForTest` is the part of the kernel the
//! collector reads: environment `test`, debug, no bundles.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/ConfigDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_http_kernel::bundle::BundleAdapter;
use php2rs_rustfony_http_kernel::data_collector::config_data_collector::{KernelInfo, Runtime};
use php2rs_rustfony_http_kernel::data_collector::{
    ConfigDataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use php2rs_rustfony_http_kernel::kernel::{
    END_OF_LIFE, END_OF_MAINTENANCE, MAJOR_VERSION, MINOR_VERSION,
};
use php2rs_rustfony_http_kernel::profiler::ProfiledCollector as _;
use symfony_dependency_injection::kernel::services_bundle::{SERVICES_BUNDLE, ServicesBundle};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_var_dumper::Data;

/// `new KernelForTest('test', true)`.
struct KernelForTest;

impl KernelInfo for KernelForTest {
    fn environment(&self) -> String {
        "test".to_owned()
    }

    fn debug(&self) -> bool {
        true
    }

    fn bundles(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// `\DateTimeImmutable::createFromFormat('d/m/Y', '01/'.$date)->format('F Y')`.
fn month(date: &str) -> String {
    DateTimeImmutable::create_from_format("d/m/Y", &format!("01/{date}"), None)
        .expect("a date")
        .format("F Y")
}

/// The assertions both tests share.
fn assert_runtime(c: &ConfigDataCollector) {
    let runtime = Runtime::default();
    assert_eq!("config", c.get_name());
    assert!(runtime.php_version.starts_with(&c.get_php_version()));
    assert!(
        runtime
            .php_version
            .ends_with(&c.get_php_version_extra().unwrap_or_default())
    );
    assert_eq!(runtime.php_int_size * 8, c.get_php_architecture());
    assert_eq!(
        runtime.intl_locale.as_deref().unwrap_or("n/a"),
        c.get_php_intl_locale()
    );
    assert_eq!(
        php2rs_compatibility_tools::date::date_default_timezone_get().get_name(),
        c.get_php_timezone()
    );
    let version = ["symfony/http-kernel", "symfony/symfony"]
        .into_iter()
        .find_map(|p| {
            symfony_config::composer::get_pretty_version(p)
                .ok()
                .flatten()
        })
        .map_or(Value::Null, Value::from);
    assert_eq!(version, c.get_symfony_version());
    assert_eq!(4 == MINOR_VERSION, c.is_symfony_lts());
    assert_eq!(None, c.get_token());
    assert_eq!(runtime.xdebug_mode.is_some(), c.has_xdebug());
    assert_eq!(runtime.opcache_enabled == Some(true), c.has_zend_opcache());
    assert_eq!(runtime.apcu_enabled == Some(true), c.has_apcu());
    assert_eq!(
        format!("{MAJOR_VERSION}.{MINOR_VERSION}"),
        c.get_symfony_minor_version()
    );
    assert!(["eol", "eom", "dev", "stable"].contains(&c.get_symfony_state().as_str()));

    assert_eq!(month(END_OF_MAINTENANCE), c.get_symfony_eom());
    assert_eq!(month(END_OF_LIFE), c.get_symfony_eol());
}

#[test]
fn testCollect() {
    let mut c = ConfigDataCollector::new();
    c.set_kernel(Arc::new(KernelForTest));
    c.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut c);

    assert_eq!("test", c.get_env());
    assert_eq!(Value::Bool(true), c.is_debug());
    assert_runtime(&c);
}

#[test]
fn testCollectWithoutKernel() {
    let mut c = ConfigDataCollector::new();
    c.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut c);

    assert_eq!("n/a", c.get_env());
    assert_eq!(Value::from("n/a"), c.is_debug());
    assert_runtime(&c);
}

#[test]
fn testCollectListsTheInnerClassOfAdaptedBundles() {
    let adapter = BundleAdapter::new(Arc::new(ServicesBundle::bundle()));
    let kernel = crate::kernel_test::kernel_with_bundles(vec![(
        "ServicesBundle".to_owned(),
        Arc::new(adapter),
    )]);
    let mut c = ConfigDataCollector::new();
    c.set_kernel(kernel);
    c.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut c);

    let bundles = c.get_bundles();
    let class = Data::from_value(&bundles)
        .and_then(|bundles| bundles.seek(&Key::from("ServicesBundle")))
        .unwrap()
        .get_value(false);
    assert_eq!(Value::from(SERVICES_BUNDLE), class);
}

#[test]
fn testCollectKeepsRequestStateUntilLateCollect() {
    let mut response = Response::default();
    response
        .headers_mut()
        .set(b"X-Debug-Token", "abc123", true)
        .unwrap();
    let timezone = php2rs_compatibility_tools::date::date_default_timezone_get().get_name();

    let mut c = ConfigDataCollector::new();
    c.collect(&Request::default(), &response, None);

    php2rs_compatibility_tools::date::date_default_timezone_set(if timezone == "Asia/Tokyo" {
        "Europe/Paris"
    } else {
        "Asia/Tokyo"
    });
    LateDataCollectorInterface::late_collect(&mut c);
    php2rs_compatibility_tools::date::date_default_timezone_set(&timezone);

    assert_eq!(Some("abc123".to_owned()), c.get_token());
    assert_eq!(timezone, c.get_php_timezone());
}

#[test]
fn testLateCollectAfterUnserialize() {
    let mut c = ConfigDataCollector::new();
    c.set_kernel(Arc::new(KernelForTest));
    c.collect(&Request::default(), &Response::default(), None);
    LateDataCollectorInterface::late_collect(&mut c);

    let mut c = ConfigDataCollector::from_serialized(&c.serialize());
    LateDataCollectorInterface::late_collect(&mut c);

    assert_eq!("test", c.get_env());
    assert_eq!(
        Runtime::default().php_int_size * 8,
        c.get_php_architecture()
    );
}
