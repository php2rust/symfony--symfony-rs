//! Port of ServerParamsTest.php. `DummyServerParams` is
//! [`ServerParams::with_normalized_ini_post_max_size`].
//!
//! Upstream: symfony/form Tests/Util/ServerParamsTest.php

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Value};
use php2rs_rustfony_form::util::ServerParams;
use symfony_http_foundation::php::with_globals;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestStack;

#[test]
fn testGetContentLengthFromSuperglobals() {
    let server_params = ServerParams::new(None);
    assert_eq!(Value::Null, server_params.get_content_length());

    with_globals(|g| g.server.insert("CONTENT_LENGTH", Value::Int(1024)));
    assert_eq!(Value::Int(1024), server_params.get_content_length());
    with_globals(|g| g.server.remove(&Key::from("CONTENT_LENGTH")));
}

#[test]
fn testGetContentLengthFromRequest() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = PhpArray::new();
    server.insert("CONTENT_LENGTH", Value::Int(1024));
    let request = Request::create_with(
        "http://foo",
        Create {
            server,
            ..Create::default()
        },
    )?;
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));
    let server_params = ServerParams::new(Some(request_stack));

    assert_eq!(Value::Int(1024), server_params.get_content_length());
    Ok(())
}

/// `getGetPostMaxSizeTestData()`.
const GET_POST_MAX_SIZE: [(&str, i64); 13] = [
    ("2k", 2048),
    ("2 k", 2048),
    ("8m", 8 * 1024 * 1024),
    ("+2 k", 2048),
    ("+2???k", 2048),
    ("0x10", 16),
    ("0xf", 15),
    ("010", 8),
    ("+0x10 k", 16 * 1024),
    ("1g", 1024 * 1024 * 1024),
    ("-1", -1),
    ("0", 0),
    ("2mk", 2048), // the unit must be the last char, so in this case 'k', not 'm'
];

#[test]
fn testGetPostMaxSize() {
    for (size, bytes) in GET_POST_MAX_SIZE {
        let server_params =
            ServerParams::new(None).with_normalized_ini_post_max_size(size.as_bytes());
        assert_eq!(
            Some(Number::Int(bytes)),
            server_params.get_post_max_size(),
            "{size}"
        );
    }
}
