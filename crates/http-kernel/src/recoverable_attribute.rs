//! Port of Symfony\Component\HttpKernel\Attribute\RecoverableAttribute.php:
//! the exceptions of a controller attribute that the controller can take
//! as an argument instead of failing.
//!
//! PHP declares it on the attribute's class; a Rust attribute object has no
//! class attributes, so an application declares them with
//! [`declare_recoverable`]. They count for the subclasses too.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/RecoverableAttribute.php

use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::Value;

/// `RecoverableAttribute::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Attribute\\RecoverableAttribute";

/// `#[RecoverableAttribute(...$exceptions)]` of this component's classes.
const DECLARED: &[(&str, &[&str])] = &[
    (
        crate::lock_attribute::Lock::CLASS,
        &[crate::request_lock::LOCK_CONFLICTED_EXCEPTION],
    ),
    (
        crate::rate_limit_attribute_listener::RateLimit::CLASS,
        &["Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException"],
    ),
    (
        crate::is_signature_valid_attribute_listener::IsSignatureValid::CLASS,
        &["Symfony\\Component\\HttpFoundation\\Exception\\SignedUriException"],
    ),
];

/// The attribute classes [`declare_recoverable`] declared.
static MORE: RwLock<Vec<(String, Vec<String>)>> = RwLock::new(Vec::new());

/// Declares `#[RecoverableAttribute(...$exceptions)]` on the attribute
/// class `class`.
pub fn declare_recoverable(class: &str, exceptions: &[&str]) {
    let class = class.trim_start_matches('\\');
    let exceptions: Vec<String> = exceptions
        .iter()
        .map(|e| e.trim_start_matches('\\').to_owned())
        .collect();
    let mut more = MORE.write().unwrap_or_else(PoisonError::into_inner);
    match more.iter_mut().find(|(known, _)| known == class) {
        Some((_, known)) => *known = exceptions,
        None => more.push((class.to_owned(), exceptions)),
    }
}

/// The exceptions that the class of `attribute`, or a parent of it,
/// declares.
pub(crate) fn recoverable_exceptions(attribute: &Value) -> Vec<String> {
    let Some(object) = attribute.as_object() else {
        return Vec::new();
    };
    let is_a =
        |class: &str| object.class().eq_ignore_ascii_case(class) || object.instance_of(class);
    let mut exceptions: Vec<String> = DECLARED
        .iter()
        .filter(|(class, _)| is_a(class))
        .flat_map(|(_, exceptions)| exceptions.iter().map(|e| (*e).to_owned()))
        .collect();
    let more = MORE.read().unwrap_or_else(PoisonError::into_inner);
    for (class, declared) in more.iter() {
        if is_a(class) {
            exceptions.extend(declared.iter().cloned());
        }
    }
    exceptions
}
