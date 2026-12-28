//! The pool mocks of the command tests ([`MockPool`]): an object of the
//! given interface whose methods return what the test configures and are
//! counted with their arguments.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// `$this->createMock($interface)` of a pool: each method returns the
/// value the test gives (`null` otherwise), and its calls are recorded.
#[derive(Debug)]
pub struct MockPool {
    interface: &'static str,
    returns: Vec<(&'static str, Value)>,
    calls: Mutex<Vec<(String, Vec<Value>)>>,
}

impl MockPool {
    pub fn new(interface: &'static str, returns: Vec<(&'static str, Value)>) -> Arc<Self> {
        Arc::new(Self {
            interface,
            returns,
            calls: Mutex::new(Vec::new()),
        })
    }

    /// The arguments of each call of `method`.
    pub fn calls(&self, method: &str) -> Vec<Vec<Value>> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, arguments)| arguments.clone())
            .collect()
    }

    pub fn value(self: &Arc<Self>) -> Value {
        Value::Object(Arc::clone(self) as Arc<dyn PhpObject>)
    }
}

impl PhpObject for MockPool {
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

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.calls
            .lock()
            .unwrap()
            .push((name.to_owned(), arguments.to_vec()));
        Some(Ok(self
            .returns
            .iter()
            .find(|(m, _)| m.eq_ignore_ascii_case(name))
            .map_or(Value::Null, |(_, v)| v.clone())))
    }
}
