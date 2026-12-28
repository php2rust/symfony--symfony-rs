//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\RoutingConditionServiceTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `RoutingConditionService` test case (`functional_app`); the bundle,
//! its services and `DefaultController` are
//! `functional_routing_condition_bundle`. The responses are also compared
//! with PHP's (`data/functional/RoutingConditionService.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/RoutingConditionServiceTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use php2rs_rustfony_framework_bundle::moved_classes::trigger_class_deprecation;
use php2rs_rustfony_framework_bundle::test::SharedClient;
use rstest::rstest;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::program;
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;

use super::functional_app::{data, with_test_case};
use super::functional_client::client;
use super::functional_routing_condition_bundle::default_controller_program;

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\RoutingConditionServiceTest";

/// The status code of a `GET` of `path` by a client of the test case.
fn status(name: &str, path: &str) -> Option<i64> {
    program::declare(default_controller_program());
    with_test_case(CLASS, name, |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "RoutingConditionService"],
                &PhpArray::new(),
            )
            .expect("createClient");
        client.with_mut(|browser| {
            browser
                .request("GET", path, RequestOptions::default())
                .expect("request");
            let response = browser.get_response().expect("getResponse");
            response.with(Response::get_status_code)
        })
    })
}

#[rstest]
#[case::allowed_by_an_autoconfigured_service(200, "/allowed/manually-tagged")]
#[case::allowed_by_a_manually_tagged_service(200, "/allowed/auto-configured")]
#[case::allowed_by_a_manually_tagged_non_aliased_service(
    200,
    "/allowed/auto-configured-non-aliased"
)]
#[case::denied_by_an_autoconfigured_service(404, "/denied/manually-tagged")]
#[case::denied_by_a_manually_tagged_service(404, "/denied/auto-configured")]
#[case::denied_by_a_manually_tagged_non_aliased_service(404, "/denied/auto-configured-non-aliased")]
#[case::denied_by_an_overridden_service(404, "/denied/overridden")]
fn testCondition(#[case] code: i64, #[case] path: &str) {
    let Some(status) = status(&format!("condition{path}"), path) else {
        return;
    };
    assert_eq!(code, status, "{path}");
    // PHP's status for the same request.
    let recorded = &data("RoutingConditionService").expect("recorded")["kernels"]["config.yml"];
    assert_eq!(
        recorded["responses"][path][0].as_i64(),
        Some(status),
        "{path}"
    );
}

/// PHP's router context after the requests of the context tests.
fn recorded_context_reset() -> &'static serde_json::Value {
    &data("RoutingConditionService").expect("recorded")["kernels"]["config.yml"]["context_reset"]
}

/// The router's request context (`get('router')->getContext()`).
fn router_context(router: &Value) -> Arc<RequestContextObject> {
    let Value::Object(router) = router else {
        panic!("router: {router:?}");
    };
    let context = router
        .call_method("getContext", &[])
        .expect("getContext")
        .expect("a context");
    RequestContextObject::of(&context).expect("a RequestContext")
}

/// A `GET` of `uri` by `client`; its status code.
fn get(client: &SharedClient, uri: &str) -> i64 {
    client.with_mut(|browser| {
        browser
            .request("GET", uri, RequestOptions::default())
            .expect("request");
        let response = browser.get_response().expect("getResponse");
        response.with(Response::get_status_code)
    })
}

#[test]
fn testContextParametersAreResetBetweenRequests() {
    program::declare(default_controller_program());
    with_test_case(
        CLASS,
        "testContextParametersAreResetBetweenRequests",
        |case| {
            let client = case
                .create_client(
                    &php_array!["test_case" => "RoutingConditionService"],
                    &PhpArray::new(),
                )
                .expect("createClient");
            client.with_mut(KernelBrowserMethods::disable_reboot);

            get(&client, "/allowed/manually-tagged");
            let router = client
                .with(KernelBrowserMethods::get_container)
                .expect("getContainer")
                .get("router")
                .expect("router");
            let context = router_context(&router);
            context.with_mut(|c| {
                c.set_parameter(b"tenant", Value::from("acme"));
            });

            let status = get(&client, "/allowed/manually-tagged");

            assert_eq!(200, status);
            assert!(!context.with(|c| c.has_parameter(b"tenant")));
            assert_eq!(
                Some(Value::from("en")),
                context.with(|c| c.parameter(b"_locale").cloned())
            );
            // PHP's status and parameter names after the same requests.
            let recorded = &recorded_context_reset()["parameters"];
            assert_eq!(recorded[0].as_i64(), Some(status));
            let names: Vec<String> = context.with(|c| {
                c.parameters()
                    .keys()
                    .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
                    .collect()
            });
            let recorded_names: Vec<String> = recorded[1]
                .as_object()
                .expect("parameters")
                .keys()
                .cloned()
                .collect();
            assert_eq!(recorded_names, names);
        },
    );
}

#[test]
fn testContextPortsAreResetBetweenRequests() {
    program::declare(default_controller_program());
    with_test_case(CLASS, "testContextPortsAreResetBetweenRequests", |case| {
        let client = case
            .create_client(
                &php_array!["test_case" => "RoutingConditionService"],
                &PhpArray::new(),
            )
            .expect("createClient");
        client.with_mut(KernelBrowserMethods::disable_reboot);
        let router = client
            .with(KernelBrowserMethods::get_container)
            .expect("getContainer")
            .get("router")
            .expect("router");
        let context = router_context(&router);

        let recorded = &recorded_context_reset()["ports"];
        let ports = |base: &str, status: i64| {
            assert_eq!(
                vec![
                    Some(status),
                    Some(context.with(RequestContext::http_port)),
                    Some(context.with(RequestContext::https_port)),
                ],
                (0..3)
                    .map(|i| recorded[base][i].as_i64())
                    .collect::<Vec<_>>(),
                "PHP's status and ports after a request to {base}"
            );
        };

        let status = get(&client, "http://localhost:8080/allowed/manually-tagged");
        ports("http://localhost:8080", status);
        let status = get(&client, "https://localhost:8443/allowed/manually-tagged");
        ports("https://localhost:8443", status);

        assert_eq!(200, status);
        assert_eq!(80, context.with(RequestContext::http_port));
        assert_eq!(8443, context.with(RequestContext::https_port));

        let status = get(&client, "http://localhost/allowed/manually-tagged");
        ports("http://localhost", status);

        assert_eq!(200, status);
        assert_eq!(80, context.with(RequestContext::http_port));
        assert_eq!(443, context.with(RequestContext::https_port));
    });
}

#[test]
fn testContextIsResetOutsideOfRequests() {
    with_test_case(CLASS, "testContextIsResetOutsideOfRequests", |case| {
        case.boot_kernel(&php_array!["test_case" => "RoutingConditionService"])
            .expect("bootKernel");
        let container = case.get_container().expect("getContainer");
        let get = |id: &str| {
            let Value::Object(container) = &container else {
                panic!("container: {container:?}");
            };
            container
                .call_method("get", &[Value::from(id)])
                .expect("get")
                .expect(id)
        };
        let context = router_context(&get("router"));
        let initial_context = context.get();

        context.with_mut(|c| {
            c.set_base_url("/tenant");
            c.set_path_info("/foo");
            c.set_method("POST");
            c.set_host("tenant.example.com");
            c.set_scheme("https");
            c.set_http_port(8080);
            c.set_https_port(8443);
            c.set_query_string(Some("foo=bar"));
            c.set_parameter(b"tenant", Value::from("acme"));
        });

        let Value::Object(resetter) = get("services_resetter") else {
            panic!("services_resetter");
        };
        resetter
            .call_method("reset", &[])
            .expect("reset")
            .expect("no error");

        assert_eq!(initial_context, context.get());
    });
}

#[test]
fn testDeprecatedAttributeStillTagsTheService() {
    program::declare(default_controller_program());
    with_test_case(CLASS, "testDeprecatedAttributeStillTags", |case| {
        let (status, deprecations) = symfony_deprecation_contracts::collect(|| {
            let client = client(
                case,
                &php_array![
                    "test_case" => "RoutingConditionService",
                    "root_config" => "config_legacy.yml",
                    "environment" => "legacy",
                ],
            );
            // PHP loads the class of the service's attribute
            trigger_class_deprecation(
                "Symfony\\Bundle\\FrameworkBundle\\Routing\\Attribute\\AsRoutingConditionService",
            );
            get(&client, "/allowed/legacy-auto-configured")
        });

        assert_eq!(200, status);
        let expected = "Since symfony/framework-bundle 8.2: The \"Symfony\\Bundle\\FrameworkBundle\\Routing\\Attribute\\AsRoutingConditionService\" class is deprecated, use \"Symfony\\Component\\Routing\\Attribute\\AsRoutingConditionService\" instead.";
        assert!(
            deprecations
                .iter()
                .any(|d| d.message == expected.as_bytes()),
            "{deprecations:?}"
        );
    });
}
