//! Port of
//! Symfony\Component\Routing\Tests\DependencyInjection\RequestContextResetterTest.php.
//!
//! Upstream: symfony/routing Tests/DependencyInjection/RequestContextResetterTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_routing::dependency_injection::RequestContextResetter;
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::request_context_object::RequestContextObject;
use symfony_http_foundation::request::{Create, Request};

#[test]
fn testResetRestoresTheInitialState() {
    let context = RequestContext::new(
        "/app",
        "GET",
        "example.com",
        "https",
        8080,
        8443,
        "/",
        "a=1",
        Some(php_array!["_locale" => "en"]),
    );
    let initial_context = context.clone();
    let context = RequestContextObject::new(context);

    let resetter = RequestContextResetter::default();
    resetter.invoke(context.clone());

    context.with_mut(|context| {
        let changed = context.from_request(
            &mut Request::create_with(
                "http://localhost:81/index.php/foo?b=2",
                Create {
                    method: Some("POST".into()),
                    ..Create::default()
                },
            )
            .unwrap(),
        );
        assert!(changed.is_ok());
        context.set_parameter(b"_locale", Value::from("fr"));
        context.set_parameter(b"foo", Value::from("bar"));
    });
    assert_ne!(initial_context, context.get());

    resetter.reset().unwrap();

    assert_eq!(initial_context, context.get());
}
