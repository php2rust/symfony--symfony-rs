//! A PHPUnit mock with one method: `createMock($interface)` with
//! `->expects(...)->method($name)->willReturn($value)`. It counts the
//! calls, which the test then checks as PHPUnit's `expects()` does.
//!
//! Upstream: none

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

/// A mock of `interface` whose `method` returns `returns`.
#[derive(Debug)]
pub struct MethodMock {
    interface: &'static str,
    method: &'static str,
    returns: Value,
    calls: Arc<AtomicUsize>,
}

impl MethodMock {
    /// The mock as a PHP object value, and its call counter.
    pub fn create(
        interface: &'static str,
        method: &'static str,
        returns: Value,
    ) -> (Value, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let mock = Self {
            interface,
            method,
            returns,
            calls: calls.clone(),
        };
        (Value::new_object(mock), calls)
    }
}

impl PhpObject for MethodMock {
    fn class(&self) -> &'static str {
        "MockObject"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(self.interface)
    }

    fn methods(&self) -> Vec<String> {
        vec![self.method.to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case(self.method) {
            return None;
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        Some(Ok(self.returns.clone()))
    }
}

/// `$this->once()`.
pub fn once(calls: &AtomicUsize) -> bool {
    calls.load(Ordering::SeqCst) == 1
}
