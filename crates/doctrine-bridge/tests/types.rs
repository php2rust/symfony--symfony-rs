//! Tests/Types, and the `AbstractUid` mock they share.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_dbal::types::{ConversionError, ConversionExceptionKind};

mod ulid_type_test;
mod uuid_type_test;

/// `$this->createMock(AbstractUid::class)`: `method` returns `'foo'`;
/// `calls` counts the calls of it, other methods return `null`.
#[derive(Debug, Default)]
pub struct AbstractUidMock {
    method: &'static str,
    calls: AtomicUsize,
}

impl AbstractUidMock {
    /// A mock whose `method` returns `'foo'` (`willReturn('foo')`).
    pub fn new(method: &'static str) -> Self {
        Self {
            method,
            calls: AtomicUsize::new(0),
        }
    }

    /// How many times `method` was called.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl PhpObject for AbstractUidMock {
    fn class(&self) -> &'static str {
        "MockObject_AbstractUid"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Symfony\\Component\\Uid\\AbstractUid")
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case(self.method) {
            self.calls.fetch_add(1, Ordering::SeqCst);
            return Some(Ok(Value::from("foo")));
        }
        Some(Ok(Value::Null))
    }
}

/// `$this->expectException(ConversionException::class)`.
pub fn assert_conversion_exception(result: Result<Value, ConversionError>) {
    match result {
        Err(ConversionError::Conversion(e)) => assert!(matches!(
            e.kind(),
            ConversionExceptionKind::InvalidType | ConversionExceptionKind::ValueNotConvertible
        )),
        other => panic!("expected a ConversionException, got {other:?}"),
    }
}
