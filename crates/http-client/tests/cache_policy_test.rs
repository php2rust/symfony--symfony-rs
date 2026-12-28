//! Port of Symfony\Component\HttpClient\Tests\CachePolicyTest.php.
//!
//! Upstream: symfony/http-client Tests/CachePolicyTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_http_client::CachePolicy;

use crate::http_client_test_case::expect_exception;

const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException";

#[test]
fn testTagsMustNotHoldReservedCharacters() {
    let e = expect_exception(
        CachePolicy::new().tag("foo{bar}").map(|_| ()),
        INVALID_ARGUMENT,
    );
    assert!(
        e.message()
            .to_string()
            .contains("contains one of the reserved characters"),
        "{e}"
    );
}

#[test]
fn testTagsMustBeNonEmptyStrings() {
    let e = expect_exception(
        CachePolicy::new().tag(php_array![42]).map(|_| ()),
        INVALID_ARGUMENT,
    );
    assert_eq!(
        "Cache tags must be non-empty strings, \"int\" given.",
        e.message().to_string()
    );
}
