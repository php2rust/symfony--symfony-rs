//! ProviderExceptionTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the response stub is an object whose
//! `getInfo()` returns the stubbed value.
//!
//! Upstream: symfony/translation Tests/Exception/ProviderExceptionTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_translation::exception::ProviderException;
use rstest::rstest;

/// `createStub(ResponseInterface::class)` with `getInfo()` returning
/// `$info`.
#[derive(Debug)]
struct ResponseStub {
    info: Value,
}

impl PhpObject for ResponseStub {
    fn class(&self) -> &'static str {
        "Stub_ResponseInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getInfo".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getInfo").then(|| Ok(self.info.clone()))
    }
}

fn exception(info: Value) -> ProviderException {
    ProviderException::new(
        "Exception message",
        std::sync::Arc::new(ResponseStub { info }),
        503,
    )
}

#[rstest]
fn testExceptionWithDebugMessage() {
    assert_eq!(exception(Value::from("debug")).get_debug(), b"debug");
}

#[rstest]
fn testExceptionWithNullAsDebugMessage() {
    assert_eq!(exception(Value::Null).get_debug(), b"");
}
