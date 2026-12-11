//! The tests of Response/HttplugPromiseTest.php at symfony/http-client
//! f892301df77ac25613b19fc2450139c950d1368a.
//!
//! `new Promise(static function () use (&$guzzlePromise, ...))` is
//! `Promise::with_self`, whose wait function gets the promise.
//!
//! Upstream: symfony/http-client Tests/Response/HttplugPromiseTest.php

use std::sync::Arc;

use guzzle_promises::Promise;
use guzzle_promises::promise_interface::PromiseInterface as _;
use php_http_promise::{Promise as _, callback};
use php_value::Value;
use symfony_http_client::response::httplug_promise::HttplugPromise;

/// `$mkPromise($result)`: an `HttplugPromise` over a Guzzle promise that
/// resolves with the result when waited on.
fn mk_promise(result: Value) -> Arc<HttplugPromise> {
    let no_cancel: Option<fn(&Promise) -> guzzle_promises::Throws<()>> = None;
    let guzzle_promise = Promise::with_self(
        Some(move |guzzle_promise: &Promise| guzzle_promise.resolve(result.clone())),
        no_cancel,
    );

    HttplugPromise::new(guzzle_promise)
}

#[test]
fn testComplexNesting() {
    let promise1 = mk_promise(Value::from("result"));
    let promise2 = promise1
        .then(
            Some(callback(|result| Ok(mk_promise(result).to_value()))),
            None,
        )
        .unwrap();
    let promise3 = promise2.then(Some(callback(Ok)), None).unwrap();

    assert_eq!(Value::from("result"), promise3.wait(true).unwrap());
}
