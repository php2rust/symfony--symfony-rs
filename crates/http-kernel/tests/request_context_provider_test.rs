//! Port of Symfony\Component\VarDumper\Tests\Dumper\ContextProvider\RequestContextProviderTest.php.
//!
//! `RequestContextProvider` lives in this crate (see its module), so its
//! test does too.
//!
//! Upstream: symfony/var-dumper Tests/Dumper/ContextProvider/RequestContextProviderTest.php

use php2rs_compatibility_tools::value::{Handle, Key, PhpString, Value};
use php2rs_rustfony_http_kernel::request_context_provider::RequestContextProvider;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_var_dumper::Data;
use symfony_var_dumper::dumper::context_provider::ContextProviderInterface as _;

#[test]
fn testGetContextOnNullRequest() {
    let provider = RequestContextProvider::new(RequestStack::default());
    assert!(provider.get_context().is_none());
}

#[test]
fn testGetContextOnRequest() {
    let request = Request::create_with(
        "https://example.org/",
        Create {
            method: Some(PhpString::from("POST")),
            ..Create::default()
        },
    )
    .unwrap();
    let request = Handle::new(request);
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_controller", Value::from("MyControllerClass"));
    });
    let request_stack = RequestStack::default();
    request_stack.push(request);

    let context = RequestContextProvider::new(request_stack)
        .get_context()
        .unwrap();
    assert!(
        context
            .get(&Key::from("uri"))
            .unwrap()
            .identical(&Value::from("https://example.org/"))
    );
    assert!(
        context
            .get(&Key::from("method"))
            .unwrap()
            .identical(&Value::from("POST"))
    );
    let controller = Data::from_value(context.get(&Key::from("controller")).unwrap()).unwrap();
    assert!(
        controller
            .get_value(false)
            .identical(&Value::from("MyControllerClass"))
    );
    assert!(context.get(&Key::from("identifier")).is_some());
}
