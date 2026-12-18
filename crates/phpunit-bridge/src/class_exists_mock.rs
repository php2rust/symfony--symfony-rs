//! `ClassExistsMock`: `class_exists()`, `interface_exists()`,
//! `trait_exists()` and `enum_exists()` with mocked answers.
//!
//! [`with_mocked_classes`] and [`with_mocked_enums`] set, for the current
//! thread, the answer for some names (case-sensitive, without a leading
//! `\`); any other name gets the real answer, from the classes and enums
//! declared in `symfony-php-classes`
//! ([`symfony_php_classes::declare`], [`symfony_php_classes::declare_enum`]).
//! That runtime marks interfaces and traits alike (`UserClass::interface()`),
//! so the real `interface_exists()` and `trait_exists()` are both true for
//! either. There is no autoloader: `$autoload` changes nothing.
//!
//! PHP's `ClassExistsMock::register($class)` declares the functions in the
//! test class's namespace; Rust has no namespaced function fallback, so
//! callers call this module's functions and `register()` is not ported.
//!
//! Upstream: symfony/phpunit-bridge ClassExistsMock.php

use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// `ClassExistsMock::$classes`.
    static CLASSES: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    /// `ClassExistsMock::$enums`.
    static ENUMS: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

fn collect<N: Into<String>>(names: impl IntoIterator<Item = (N, bool)>) -> HashMap<String, bool> {
    names
        .into_iter()
        .map(|(name, exists)| (name.into(), exists))
        .collect()
}

/// `ClassExistsMock::withMockedClasses($classes)`: the answer of the four
/// functions for these class names.
pub fn with_mocked_classes<N: Into<String>>(classes: impl IntoIterator<Item = (N, bool)>) {
    let classes = collect(classes);
    CLASSES.with(|mocked| *mocked.borrow_mut() = classes);
}

/// `ClassExistsMock::withMockedEnums($enums)`: the answer of
/// `enum_exists()` for these names; the names not yet among the mocked
/// classes become mocked classes too (`self::$classes += $enums`).
pub fn with_mocked_enums<N: Into<String>>(enums: impl IntoIterator<Item = (N, bool)>) {
    let enums = collect(enums);
    CLASSES.with(|classes| {
        let mut classes = classes.borrow_mut();
        for (name, exists) in &enums {
            classes.entry(name.clone()).or_insert(*exists);
        }
    });
    ENUMS.with(|mocked| *mocked.borrow_mut() = enums);
}

fn mocked_class(name: &str) -> Option<bool> {
    CLASSES.with(|classes| classes.borrow().get(name).copied())
}

/// `ltrim($name, '\\')`.
fn name(name: &str) -> &str {
    name.trim_start_matches('\\')
}

fn is_enum(name: &str) -> bool {
    symfony_php_classes::enum_cases(name).is_some()
}

fn is_interface_or_trait(name: &str) -> bool {
    symfony_php_classes::class(name).is_some_and(|class| class.is_interface)
}

/// `class_exists($name, $autoload)`.
pub fn class_exists(name: &str, autoload: bool) -> bool {
    let _ = autoload;
    let name = self::name(name);
    mocked_class(name).unwrap_or_else(|| symfony_php_classes::class_exists(name) || is_enum(name))
}

/// `interface_exists($name, $autoload)`.
pub fn interface_exists(name: &str, autoload: bool) -> bool {
    let _ = autoload;
    let name = self::name(name);
    mocked_class(name).unwrap_or_else(|| is_interface_or_trait(name))
}

/// `trait_exists($name, $autoload)`.
pub fn trait_exists(name: &str, autoload: bool) -> bool {
    let _ = autoload;
    let name = self::name(name);
    mocked_class(name).unwrap_or_else(|| is_interface_or_trait(name))
}

/// `enum_exists($name, $autoload)`.
pub fn enum_exists(name: &str, autoload: bool) -> bool {
    let _ = autoload;
    let name = self::name(name);
    ENUMS
        .with(|enums| enums.borrow().get(name).copied())
        .unwrap_or_else(|| is_enum(name))
}
