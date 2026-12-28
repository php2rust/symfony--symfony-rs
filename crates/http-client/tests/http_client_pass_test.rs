//! Port of Symfony\Component\HttpClient\Tests\DependencyInjection\HttpClientPassTest.php.
//!
//! Upstream: symfony/http-client Tests/DependencyInjection/HttpClientPassTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_client::dependency_injection::HttpClientPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};

const HTTP_CLIENT_DATA_COLLECTOR: &str =
    "Symfony\\Component\\HttpClient\\DataCollector\\HttpClientDataCollector";

/// `buildContainerBuilder($clientId)`.
fn build_container_builder(client_id: &str) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.debug", Value::Bool(true))
        .unwrap();
    let client = container
        .register(
            client_id,
            Some("Symfony\\Contracts\\HttpClient\\HttpClientInterface"),
        )
        .unwrap();
    client.add_tag("http_client.client", PhpArray::new());
    client.set_argument(0, Value::Array(PhpArray::new()));
    container
}

/// A container whose `client_id` client the pass has processed, with the
/// data collector registered.
fn processed_with_collector(client_id: &str) -> ContainerBuilder {
    let mut container = build_container_builder(client_id);
    container
        .register(
            "data_collector.http_client",
            Some(HTTP_CLIENT_DATA_COLLECTOR),
        )
        .unwrap();
    HttpClientPass::new().process(&mut container).unwrap();
    container
}

#[test]
fn testItRequiresDataCollector() {
    let mut container = build_container_builder("http_client");
    HttpClientPass::new().process(&mut container).unwrap();

    assert!(!container.has_definition(".debug.http_client"));
}

#[test]
fn testItDecoratesHttpClientWithTraceableHttpClient() {
    let foo = processed_with_collector("foo");
    assert!(foo.has_definition(".debug.foo"));
    let debug = foo.get_definition(".debug.foo").unwrap();
    assert_eq!(
        debug.class().as_deref(),
        Some("Symfony\\Component\\HttpClient\\TraceableHttpClient")
    );
    assert_eq!(
        debug.decorated_service().map(|d| d.to_array()),
        Some(php_array!["foo", Value::Null, 100])
    );
}

#[test]
fn testItRegistersDebugHttpClientToCollector() {
    let container = processed_with_collector("foo_client");
    let calls = container
        .get_definition("data_collector.http_client")
        .unwrap()
        .method_calls();
    let expected = php_array![php_array![
        "registerClient",
        php_array![
            "foo_client",
            Value::from(Reference::new(".debug.foo_client"))
        ],
    ]];
    assert!(
        phpunit_equals(&Value::Array(expected), &Value::Array(calls.clone())),
        "{calls:?}"
    );
}
