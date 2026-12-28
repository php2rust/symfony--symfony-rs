//! Port of Context/RequestStackContextTest.php.
//!
//! Upstream stubs `Request` (`getBasePath()` answers `test-path`,
//! `isSecure()` true). A request here is a real one, whose server
//! parameters give the base path `/test-path` and HTTPS: the context
//! passes on what the main request answers.
//!
//! Upstream: symfony/asset Tests/Context/RequestStackContextTest.php

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use php2rs_rustfony_asset::context::{ContextInterface, RequestStackContext};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;

use crate::common::TestResult;

fn request(server: &[(&str, &str)]) -> Result<Request, symfony_http_foundation::exception::Error> {
    let mut parameters = PhpArray::new();
    for (key, value) in server {
        parameters.insert(
            Key::from_bytes(key.as_bytes()),
            Value::from(PhpString::from(value.as_bytes().to_vec())),
        );
    }
    Request::new(Parameters {
        server: parameters,
        ..Parameters::default()
    })
}

#[test]
fn testGetBasePathEmpty() -> TestResult {
    let request_stack_context = RequestStackContext::new(RequestStack::default(), "", false);

    assert_eq!(request_stack_context.get_base_path()?, b"");
    Ok(())
}

#[test]
fn testGetBasePathSet() -> TestResult {
    let test_base_path = b"/test-path";

    let request = request(&[
        ("SCRIPT_FILENAME", "/var/www/test-path/index.php"),
        ("SCRIPT_NAME", "/test-path/index.php"),
        ("REQUEST_URI", "/test-path/index.php"),
    ])?;
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));

    let request_stack_context = RequestStackContext::new(request_stack, "", false);

    assert_eq!(request_stack_context.get_base_path()?, test_base_path);
    Ok(())
}

#[test]
fn testIsSecureFalse() -> TestResult {
    let request_stack_context = RequestStackContext::new(RequestStack::default(), "", false);

    assert!(!request_stack_context.is_secure()?);
    Ok(())
}

#[test]
fn testIsSecureTrue() -> TestResult {
    let request = request(&[("HTTPS", "on")])?;
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(request));

    let request_stack_context = RequestStackContext::new(request_stack, "", false);

    assert!(request_stack_context.is_secure()?);
    Ok(())
}

#[test]
fn testDefaultContext() -> TestResult {
    let request_stack_context =
        RequestStackContext::new(RequestStack::default(), "default-path", true);

    assert_eq!(request_stack_context.get_base_path()?, b"default-path");
    assert!(request_stack_context.is_secure()?);
    Ok(())
}
