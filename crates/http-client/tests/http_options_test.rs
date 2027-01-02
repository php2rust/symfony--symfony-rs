//! HttpOptionsTest.php at symfony/http-client
//! 020afd9d29ab335de99ba997346a900f8f983d5f. Names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/http-client Tests/HttpOptionsTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_http_client::HttpOptions;

use crate::http_client_test_case::closure;
use crate::php::{assoc, at, php_temp, s};

#[test]
fn testSetAuthBasic() {
    // provideSetAuthBasic()
    let cases: &[(&str, &str, &str)] = &[
        ("user:password", "user", "password"),
        ("user:password", "user:password", ""),
        ("user", "user", ""),
        ("user:0", "user", "0"),
    ];
    for (expected, user, password) in cases {
        let mut options = HttpOptions::new();
        options.set_auth_basic(user.as_bytes(), password.as_bytes());
        assert!(
            s(expected).identical(at(&options.to_array(), "auth_basic")),
            "{user} {password}"
        );
    }
}

#[test]
fn testSetAuthBearer() {
    let mut options = HttpOptions::new();
    options.set_auth_bearer(b"foobar");
    assert!(s("foobar").identical(at(&options.to_array(), "auth_bearer")));
}

#[test]
fn testSetHeader() {
    let mut options = HttpOptions::new();
    options.set_header(b"Accept", b"application/json");
    assert!(
        Value::Array(assoc([("Accept", s("application/json"))]))
            .identical(at(&options.to_array(), "headers"))
    );
    options.set_header(b"Accept-Language", b"en-US,en;q=0.5");
    assert!(
        Value::Array(assoc([
            ("Accept", s("application/json")),
            ("Accept-Language", s("en-US,en;q=0.5"))
        ]))
        .identical(at(&options.to_array(), "headers"))
    );
    options.set_header(b"Accept", b"application/html");
    assert!(
        Value::Array(assoc([
            ("Accept", s("application/html")),
            ("Accept-Language", s("en-US,en;q=0.5"))
        ]))
        .identical(at(&options.to_array(), "headers"))
    );
}

#[test]
fn testSetMaxConnectDuration() {
    let mut options = HttpOptions::new();
    options.set_max_connect_duration(5.0);
    assert!(Value::Float(5.0).identical(at(&options.to_array(), "max_connect_duration")));
}

#[test]
fn testBufferAcceptsEveryFormOfTheOption() {
    let stream = Value::Resource(php_temp("", 0));
    let closure = closure(|_| Ok(Value::Bool(true)));

    for buffer in [Value::Bool(false), stream, closure] {
        let mut options = HttpOptions::new();
        options.buffer(buffer.clone());
        let options = options.to_array();
        assert_eq!(1, options.len());
        assert!(buffer.identical(at(&options, "buffer")), "{buffer:?}");
    }
}
