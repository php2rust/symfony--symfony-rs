//! Port of Symfony\Component\BrowserKit\Tests\RequestTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/RequestTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_browser_kit::Request;

use crate::{assert_equals, assert_same};

fn request(parameters: PhpArray, files: PhpArray, cookies: PhpArray, server: PhpArray) -> Request {
    Request::new(
        "http://www.example.com/",
        "get",
        parameters,
        files,
        cookies,
        server,
        None,
    )
}

#[test]
fn testGetUri() {
    let request = Request::get("http://www.example.com/", "get");
    assert_eq!(request.get_uri(), "http://www.example.com/");
}

#[test]
fn testGetMethod() {
    let request = Request::get("http://www.example.com/", "get");
    assert_eq!(request.get_method(), "get");
}

#[test]
fn testGetParameters() {
    let request = request(
        php_array!["foo" => "bar"],
        php_array![],
        php_array![],
        php_array![],
    );
    assert_equals(&php_array!["foo" => "bar"], request.get_parameters());
}

#[test]
fn testGetFiles() {
    let request = request(
        php_array![],
        php_array!["foo" => "bar"],
        php_array![],
        php_array![],
    );
    assert_equals(&php_array!["foo" => "bar"], request.get_files());
}

#[test]
fn testGetCookies() {
    let request = request(
        php_array![],
        php_array![],
        php_array!["foo" => "bar"],
        php_array![],
    );
    assert_equals(&php_array!["foo" => "bar"], request.get_cookies());
}

#[test]
fn testGetServer() {
    let request = request(
        php_array![],
        php_array![],
        php_array![],
        php_array!["foo" => "bar"],
    );
    assert_equals(&php_array!["foo" => "bar"], request.get_server());
}

#[test]
fn testAllParameterValuesAreConvertedToString() {
    let parameters = php_array!["foo" => 1_i64, "bar" => php_array!["baz" => 2_i64]];
    let expected = php_array!["foo" => "1", "bar" => php_array!["baz" => "2"]];
    let request = request(parameters, php_array![], php_array![], php_array![]);
    assert_same(&expected, request.get_parameters());
}
