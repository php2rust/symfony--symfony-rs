//! The classes that `unserialize()` creates when a session is read, as
//! PHP's autoloader finds a class: `stdClass`, and those that
//! [`register_classes`] adds. An object of another class comes back as
//! `__PHP_Incomplete_Class`.
//!
//! Upstream: none

use std::sync::{LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::serialize::Classes;

/// What adds classes to the table a session is unserialized with.
pub type AddClasses = fn(&mut Classes);

/// The classes of other crates that a session can hold.
static MORE_CLASSES: LazyLock<RwLock<Vec<AddClasses>>> = LazyLock::new(|| RwLock::new(Vec::new()));

/// Lets a session hold objects of the classes `add` adds (a security
/// exception that a login failure stores, for example).
pub fn register_classes(add: AddClasses) {
    let mut more = MORE_CLASSES.write().unwrap_or_else(PoisonError::into_inner);
    if !more.iter().any(|a| std::ptr::fn_addr_eq(*a, add)) {
        more.push(add);
    }
}

/// The classes that a session can hold.
pub(crate) fn classes() -> Classes {
    let mut classes = Classes::new();
    classes.allow("stdClass");
    for add in MORE_CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
    {
        add(&mut classes);
    }
    classes
}
