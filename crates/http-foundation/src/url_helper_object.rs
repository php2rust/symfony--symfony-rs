//! A `UrlHelper` as a PHP object: the `url_helper` service a container
//! creates. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::url_helper::UrlHelper;

/// `Symfony\Component\HttpFoundation\UrlHelper`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\UrlHelper";

/// The `url_helper` service: `getAbsoluteUrl()` and `getRelativePath()`.
#[derive(Debug)]
pub struct UrlHelperObject(UrlHelper);

impl UrlHelperObject {
    /// The object of `helper`, as a value.
    #[must_use]
    pub fn value(helper: UrlHelper) -> Value {
        Value::Object(Arc::new(Self(helper)))
    }

    /// The helper of a value that holds a `UrlHelperObject`.
    #[must_use]
    pub fn helper(value: &Value) -> Option<UrlHelper> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok().map(|object| object.0.clone())
    }
}

impl PhpObject for UrlHelperObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getAbsoluteUrl".to_owned(), "getRelativePath".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let path = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let result = match name.to_ascii_lowercase().as_str() {
            "getabsoluteurl" => self.0.get_absolute_url(path.as_bytes()),
            "getrelativepath" => self.0.get_relative_path(path.as_bytes()),
            _ => return None,
        };
        Some(
            result
                .map(Value::String)
                .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0)),
        )
    }
}
