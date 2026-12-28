//! `createMock(AbstractUid::class)` and `createStub(AbstractUid::class)`:
//! an `AbstractUid` object whose `toRfc4122()` or `toBinary()` returns
//! its text and counts its calls.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// The mocked uid: `expects($this->once())->method($method)->willReturn($text)`.
#[derive(Debug, Default)]
pub struct MockUid {
    pub method: &'static str,
    pub text: Vec<u8>,
    pub calls: AtomicUsize,
}

impl MockUid {
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl PhpObject for MockUid {
    fn class(&self) -> &'static str {
        "Mock_AbstractUid"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Symfony\\Component\\Uid\\AbstractUid")
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case(self.method) {
            return Some(Ok(Value::Null));
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        Some(Ok(Value::string(self.text.clone())))
    }
}
