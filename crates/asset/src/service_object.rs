//! The asset objects as PHP values, as a container gives them: the
//! packages, a package, a version strategy and a context, each the Rust
//! object of its class. PHP code calls their methods by name
//! (`getUrl()`, `getVersion()`, ...); Rust code takes the object back
//! with `of()`.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::context::ContextInterface;
use crate::exception::Error;
use crate::package::PackageInterface;
use crate::packages::Packages;
use crate::version_strategy::VersionStrategyInterface;

/// `Symfony\Component\Asset\Packages`.
pub const PACKAGES: &str = "Symfony\\Component\\Asset\\Packages";

/// `Symfony\Component\Asset\PackageInterface`.
pub const PACKAGE_INTERFACE: &str = "Symfony\\Component\\Asset\\PackageInterface";

/// `Symfony\Component\Asset\VersionStrategy\VersionStrategyInterface`.
pub const VERSION_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\Asset\\VersionStrategy\\VersionStrategyInterface";

/// `Symfony\Component\Asset\Context\ContextInterface`.
pub const CONTEXT_INTERFACE: &str = "Symfony\\Component\\Asset\\Context\\ContextInterface";

impl Error {
    /// The exception as PHP throws it (its class and message).
    pub fn to_thrown(&self) -> Thrown {
        Thrown::new(
            self.class().name(),
            PhpString::from(self.get_message().to_vec()),
            0,
        )
    }
}

/// The string argument `index` of a method call (`(string) $path`).
fn string(arguments: &[Value], index: usize) -> Vec<u8> {
    arguments
        .get(index)
        .and_then(Value::to_php_string)
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// The optional string argument `index` (`?string $packageName`).
fn optional_string(arguments: &[Value], index: usize) -> Option<Vec<u8>> {
    arguments
        .get(index)
        .filter(|v| !v.is_null())
        .map(|_| string(arguments, index))
}

/// A string result.
fn bytes(result: crate::Result<Vec<u8>>) -> Result<Value, Thrown> {
    result
        .map(|s| Value::String(PhpString::from(s)))
        .map_err(|e| e.to_thrown())
}

/// Whether `class` is one of `classes` (case-insensitive, without a
/// leading backslash).
fn is_one_of(class: &str, classes: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    classes.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// `Packages` as a PHP value.
pub struct PackagesObject(Arc<Packages>);

impl fmt::Debug for PackagesObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PackagesObject").field(&self.0).finish()
    }
}

impl PackagesObject {
    /// `packages` as a PHP value.
    pub fn value(packages: Packages) -> Value {
        Value::new_object(Self(Arc::new(packages)))
    }

    /// The packages a value holds, if it is a `PackagesObject`.
    pub fn of(value: &Value) -> Option<Arc<Packages>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for PackagesObject {
    fn class(&self) -> &str {
        PACKAGES
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[PACKAGES])
    }

    fn methods(&self) -> Vec<String> {
        ["getVersion", "getUrl"].map(str::to_owned).to_vec()
    }

    /// `getVersion($path, $packageName)`, `getUrl($path, $packageName)`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let path = string(arguments, 0);
        let package = optional_string(arguments, 1);
        match name.to_ascii_lowercase().as_str() {
            "getversion" => Some(bytes(self.0.get_version(&path, package.as_deref()))),
            "geturl" => Some(bytes(self.0.get_url(&path, package.as_deref()))),
            _ => None,
        }
    }
}

/// A package (`Package`, `PathPackage`, `UrlPackage`) as a PHP value of
/// its class.
pub struct PackageObject {
    class: &'static str,
    package: Arc<dyn PackageInterface>,
}

impl fmt::Debug for PackageObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PackageObject {
    /// `package`, of class `class`, as a PHP value.
    pub fn value(class: &'static str, package: Arc<dyn PackageInterface>) -> Value {
        Value::new_object(Self { class, package })
    }

    /// The package a value holds, if it is a `PackageObject`.
    pub fn of(value: &Value) -> Option<Arc<dyn PackageInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.package))
    }
}

impl PhpObject for PackageObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class, PACKAGE_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["getVersion", "getUrl"].map(str::to_owned).to_vec()
    }

    /// `getVersion($path)`, `getUrl($path)`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let path = string(arguments, 0);
        match name.to_ascii_lowercase().as_str() {
            "getversion" => Some(bytes(self.package.get_version(&path))),
            "geturl" => Some(bytes(self.package.get_url(&path))),
            _ => None,
        }
    }
}

/// A version strategy as a PHP value of its class.
pub struct VersionStrategyObject {
    class: &'static str,
    strategy: Arc<dyn VersionStrategyInterface>,
}

impl fmt::Debug for VersionStrategyObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VersionStrategyObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl VersionStrategyObject {
    /// `strategy`, of class `class`, as a PHP value.
    pub fn value(class: &'static str, strategy: Arc<dyn VersionStrategyInterface>) -> Value {
        Value::new_object(Self { class, strategy })
    }

    /// The version strategy a value holds, if it is a
    /// `VersionStrategyObject`.
    pub fn of(value: &Value) -> Option<Arc<dyn VersionStrategyInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.strategy))
    }
}

impl PhpObject for VersionStrategyObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class, VERSION_STRATEGY_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["getVersion", "applyVersion"].map(str::to_owned).to_vec()
    }

    /// `getVersion($path)`, `applyVersion($path)`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let path = string(arguments, 0);
        match name.to_ascii_lowercase().as_str() {
            "getversion" => Some(bytes(self.strategy.get_version(&path))),
            "applyversion" => Some(bytes(self.strategy.apply_version(&path))),
            _ => None,
        }
    }
}

/// A context as a PHP value of its class.
pub struct ContextObject {
    class: &'static str,
    context: Arc<dyn ContextInterface>,
}

impl fmt::Debug for ContextObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContextObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ContextObject {
    /// `context`, of class `class`, as a PHP value.
    pub fn value(class: &'static str, context: Arc<dyn ContextInterface>) -> Value {
        Value::new_object(Self { class, context })
    }

    /// The context a value holds, if it is a `ContextObject`.
    pub fn of(value: &Value) -> Option<Arc<dyn ContextInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.context))
    }
}

impl PhpObject for ContextObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class, CONTEXT_INTERFACE])
    }

    fn methods(&self) -> Vec<String> {
        ["getBasePath", "isSecure"].map(str::to_owned).to_vec()
    }

    /// `getBasePath()`, `isSecure()`.
    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getbasepath" => Some(bytes(self.context.get_base_path())),
            "issecure" => Some(
                self.context
                    .is_secure()
                    .map(Value::Bool)
                    .map_err(|e| e.to_thrown()),
            ),
            _ => None,
        }
    }
}
