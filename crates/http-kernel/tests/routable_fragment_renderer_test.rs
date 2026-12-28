//! RoutableFragmentRendererTest.php at symfony/http-kernel v8.2.2, on
//! `RoutableFragmentRenderer::generate_fragment_uri`. Names and assertions
//! are PHPUnit's; a data provider's sets run in one test, and `new Foo()`
//! is an object of that class.
//!
//! Upstream: symfony/http-kernel Tests/Fragment/RoutableFragmentRendererTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller_reference::ControllerReference;
use php2rs_rustfony_http_kernel::exception::instance_of;
use php2rs_rustfony_http_kernel::fragment::RoutableFragmentRenderer;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

fn create() -> RequestHandle {
    Handle::new(Request::create("/").unwrap())
}

fn reference(attributes: PhpArray, query: PhpArray) -> ControllerReference {
    ControllerReference::new("controller", attributes, query)
}

fn get_generate_fragment_uri_data() -> Vec<(&'static str, ControllerReference)> {
    vec![
        (
            "/_fragment?_path=_format%3Dhtml%26_locale%3Den%26_controller%3Dcontroller",
            reference(PhpArray::new(), PhpArray::new()),
        ),
        (
            "/_fragment?_path=_format%3Dxml%26_locale%3Den%26_controller%3Dcontroller",
            reference(php_array! { "_format" => "xml" }, PhpArray::new()),
        ),
        (
            "/_fragment?_path=foo%3Dfoo%26_format%3Djson%26_locale%3Den%26_controller%3Dcontroller",
            reference(
                php_array! { "foo" => "foo", "_format" => "json" },
                PhpArray::new(),
            ),
        ),
        (
            "/_fragment?bar=bar&_path=foo%3Dfoo%26_format%3Dhtml%26_locale%3Den%26_controller%3Dcontroller",
            reference(php_array! { "foo" => "foo" }, php_array! { "bar" => "bar" }),
        ),
        (
            "/_fragment?foo=foo&_path=_format%3Dhtml%26_locale%3Den%26_controller%3Dcontroller",
            reference(PhpArray::new(), php_array! { "foo" => "foo" }),
        ),
        (
            "/_fragment?_path=foo%255B0%255D%3Dfoo%26foo%255B1%255D%3Dbar%26_format%3Dhtml%26_locale%3Den%26_controller%3Dcontroller",
            reference(
                php_array! { "foo" => php_array!["foo", "bar"] },
                PhpArray::new(),
            ),
        ),
    ]
}

fn call_generate_fragment_uri_method(
    mut reference: ControllerReference,
    request: &RequestHandle,
    absolute: bool,
) -> Result<String, php2rs_rustfony_http_kernel::exception::Throwable> {
    RoutableFragmentRenderer::default()
        .generate_fragment_uri(&mut reference, request, absolute, true)
        .map(|uri| uri.to_string_lossy().into_owned())
}

#[test]
fn testGenerateFragmentUri() {
    for (uri, controller) in get_generate_fragment_uri_data() {
        assert_eq!(
            uri,
            call_generate_fragment_uri_method(controller, &create(), false).unwrap()
        );
    }
}

#[test]
fn testGenerateAbsoluteFragmentUri() {
    for (uri, controller) in get_generate_fragment_uri_data() {
        assert_eq!(
            format!("http://localhost{uri}"),
            call_generate_fragment_uri_method(controller, &create(), true).unwrap()
        );
    }
}

#[test]
fn testGenerateFragmentUriWithARequest() {
    let request = create();
    request.with_mut(|r| {
        r.attributes_mut().set("_format", Value::string("json"));
        r.set_locale("fr");
    });
    let controller = reference(PhpArray::new(), PhpArray::new());

    assert_eq!(
        "/_fragment?_path=_format%3Djson%26_locale%3Dfr%26_controller%3Dcontroller",
        call_generate_fragment_uri_method(controller, &request, false).unwrap()
    );
}

fn foo() -> Value {
    Value::Object(Arc::new(GenericObject::new(
        "Symfony\\Component\\HttpKernel\\Tests\\Fragment\\Foo",
        php_array! { "foo" => Value::Null },
    )))
}

fn get_generate_fragment_uri_data_with_non_scalar() -> Vec<ControllerReference> {
    vec![
        reference(
            php_array! { "foo" => foo(), "bar" => "bar" },
            PhpArray::new(),
        ),
        reference(
            php_array! { "foo" => php_array! { "foo" => "foo" }, "bar" => php_array! { "bar" => foo() } },
            PhpArray::new(),
        ),
    ]
}

#[test]
fn testGenerateFragmentUriWithNonScalar() {
    for controller in get_generate_fragment_uri_data_with_non_scalar() {
        let e = call_generate_fragment_uri_method(controller, &create(), false).unwrap_err();
        assert!(instance_of(e.as_ref(), "LogicException"));
    }
}
