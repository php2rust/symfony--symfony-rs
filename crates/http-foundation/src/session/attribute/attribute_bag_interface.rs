//! Port of Symfony\Component\HttpFoundation\Session\Attribute\AttributeBagInterface.php:
//! the attributes a session keeps.
//!
//! A bag that isolates its values copies them, which fails for a value that
//! cannot be copied.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Attribute/AttributeBagInterface.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::Result;
use crate::session::session_bag_interface::SessionBagInterface;

/// `AttributeBagInterface`.
pub trait AttributeBagInterface: SessionBagInterface {
    /// `has($name)`.
    fn has(&self, name: &str) -> bool;

    /// `get($name, $default)`.
    fn get(&self, name: &str, default: Value) -> Result<Value>;

    /// `set($name, $value)`.
    fn set(&self, name: &str, value: Value) -> Result<()>;

    /// `all()`.
    fn all(&self) -> Result<PhpArray>;

    /// `replace($attributes)`.
    fn replace(&self, attributes: &PhpArray) -> Result<()>;

    /// `remove($name)`: the removed value, or null.
    fn remove(&self, name: &str) -> Value;
}
