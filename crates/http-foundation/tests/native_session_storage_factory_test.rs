//! Session/Storage/NativeSessionStorageFactoryTest.php at symfony/http-foundation
//! v8.2.3. Names and assertions are PHPUnit's; each test runs on a thread
//! of its own, as PHPUnit runs it in a process of its own.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/NativeSessionStorageFactoryTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_http_foundation::php_session::{ini_get, ini_set};
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::request_stack::RequestHandle;
use php2rs_rustfony_http_foundation::session::storage::native_session_storage_factory::NativeSessionStorageFactory;
use php2rs_rustfony_http_foundation::session::storage::session_storage_factory_interface::SessionStorageFactoryInterface;

use crate::native_session::TestResult;

fn factory(secure: bool) -> NativeSessionStorageFactory {
    NativeSessionStorageFactory::new(PhpArray::new(), None, None, secure)
}

/// `Request::create($uri)`.
fn request(uri: &str) -> Result<RequestHandle, Box<dyn std::error::Error>> {
    Ok(RequestHandle::new(Request::create(uri)?))
}

/// `(bool) \ini_get('session.cookie_secure')`.
fn cookie_secure() -> bool {
    ini_get("cookie_secure").is_some_and(|value| !matches!(value.as_bytes(), b"" | b"0"))
}

#[test]
fn testAutoSecureFollowsEachRequest() -> TestResult {
    ini_set("cookie_secure", "");
    let factory = factory(true);

    factory.create_storage(Some(&request("https://example.com/")?))?;
    assert!(cookie_secure());

    // A long-running process (FrankenPHP worker mode, RoadRunner...) keeps ini settings between requests
    factory.create_storage(Some(&request("http://example.com/")?))?;
    assert!(!cookie_secure());
    Ok(())
}

#[test]
fn testAutoSecureKeepsTheIniSettingForNonSecureRequests() -> TestResult {
    // e.g. session.cookie_secure=1 in php.ini, .user.ini or a pool configuration
    ini_set("cookie_secure", "1");
    let factory = factory(true);

    factory.create_storage(Some(&request("http://example.com/")?))?;
    assert!(cookie_secure());

    factory.create_storage(Some(&request("https://example.com/")?))?;
    factory.create_storage(Some(&request("http://example.com/")?))?;
    assert!(cookie_secure());
    Ok(())
}

#[test]
fn testCookieSecureIsLeftAloneWithoutAuto() -> TestResult {
    ini_set("cookie_secure", "1");
    let factory = factory(false);

    factory.create_storage(Some(&request("http://example.com/")?))?;
    assert!(cookie_secure());
    Ok(())
}

#[test]
fn testCookieSecureIsLeftAloneWithoutRequest() -> TestResult {
    ini_set("cookie_secure", "1");
    let factory = factory(true);

    factory.create_storage(None)?;
    assert!(cookie_secure());
    Ok(())
}
