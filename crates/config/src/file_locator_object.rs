//! A file locator as a PHP object: the `file_locator` service a container
//! creates and passes to the loaders it constructs. Not upstream's: PHP
//! objects are their own handles.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::file_locator::FileLocatorInterface;

/// `Symfony\Component\Config\FileLocatorInterface`.
pub const FILE_LOCATOR_INTERFACE: &str = "Symfony\\Component\\Config\\FileLocatorInterface";

/// A locator in a PHP value, with the class it stands for.
pub struct FileLocatorObject {
    class: String,
    locator: Arc<dyn FileLocatorInterface>,
}

impl fmt::Debug for FileLocatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileLocatorObject({})", self.class)
    }
}

impl FileLocatorObject {
    /// The locator, of the class `class`, as a PHP value.
    pub fn value(class: &str, locator: Arc<dyn FileLocatorInterface>) -> Value {
        Value::new_object(Self {
            class: class.to_owned(),
            locator,
        })
    }

    /// `$value instanceof FileLocatorInterface`: the locator.
    pub fn of(value: &Value) -> Option<Arc<dyn FileLocatorInterface>> {
        let Value::Object(object) = value else {
            return None;
        };
        object
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.locator))
    }
}

impl PhpObject for FileLocatorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(FILE_LOCATOR_INTERFACE)
            || class.eq_ignore_ascii_case("Symfony\\Component\\Config\\FileLocator")
    }

    fn methods(&self) -> Vec<String> {
        vec!["locate".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("locate") {
            return None;
        }
        let file = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let current_path = arguments
            .get(1)
            .filter(|v| !v.is_null())
            .and_then(Value::to_php_string);
        let first = arguments.get(2).is_none_or(Value::is_truthy);
        Some(
            self.locator
                .locate(
                    file.as_bytes(),
                    current_path
                        .as_ref()
                        .map(php2rs_compatibility_tools::value::PhpString::as_bytes),
                    first,
                )
                .map(|located| located.to_value())
                .map_err(|e| {
                    Thrown::new(
                        e.class().name(),
                        String::from_utf8_lossy(e.get_message()).into_owned(),
                        e.get_code(),
                    )
                }),
        )
    }
}
