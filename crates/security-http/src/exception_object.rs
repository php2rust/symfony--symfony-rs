//! A security-core exception as the PHP object a request attribute holds
//! (`SecurityRequestAttributes::ACCESS_DENIED_ERROR`, ...).
//!
//! Upstream: none

use php_value::{PhpArray, PhpObject, PhpString, Value};
use symfony_security_core::Error;

/// The exception object: `getMessage()` and `getCode()` as methods,
/// `instanceof` as the exception's class chain.
#[derive(Debug, Clone)]
pub struct ExceptionObject {
    error: Error,
    class: String,
}

impl ExceptionObject {
    /// The exception as a PHP value.
    pub fn value(error: Error) -> Value {
        let class = error.class.name();
        Value::new_object(Self { error, class })
    }

    /// The exception a PHP value holds, when it is one.
    pub fn of(value: &Value) -> Option<&Error> {
        let Value::Object(object) = value else {
            return None;
        };
        (&**object as &dyn PhpObject)
            .downcast_ref::<Self>()
            .map(|object| &object.error)
    }
}

impl PhpObject for ExceptionObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.error.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getMessage".to_owned(), "getCode".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php_value::Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getmessage" => Some(Ok(Value::String(PhpString::from(
                self.error.message.as_str(),
            )))),
            "getcode" => Some(Ok(Value::Int(self.error.code))),
            _ => None,
        }
    }
}
