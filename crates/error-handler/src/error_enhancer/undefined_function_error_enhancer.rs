//! Port of Symfony\Component\ErrorHandler\ErrorEnhancer\UndefinedFunctionErrorEnhancer.php.
//!
//! The candidates come from the user functions declared in
//! [`crate::engine`] (`get_defined_functions()`); PHP's internal
//! functions are not listed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorEnhancer/UndefinedFunctionErrorEnhancer.php

use php2rs_compatibility_tools::value::Thrown;

use super::{ErrorEnhancerInterface, candidates_tail};
use crate::engine;
use crate::error::{self, FATAL_ERROR, UNDEFINED_FUNCTION_ERROR};

/// `UndefinedFunctionErrorEnhancer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UndefinedFunctionErrorEnhancer;

impl ErrorEnhancerInterface for UndefinedFunctionErrorEnhancer {
    fn enhance(&self, error: &Thrown) -> Option<Thrown> {
        if error::instance_of(error, FATAL_ERROR) {
            return None;
        }
        let message = error.message.as_bytes();
        let name = message
            .strip_suffix(b"()")?
            .strip_prefix(b"Call to undefined function ")?;
        let name = String::from_utf8_lossy(name).into_owned();
        let (function_name, mut message) = match name.rfind('\\') {
            Some(i) => (
                name[i + 1..].to_owned(),
                format!(
                    "Attempted to call undefined function \"{}\" from namespace \"{}\".",
                    &name[i + 1..],
                    &name[..i]
                ),
            ),
            None => (
                name.clone(),
                format!(
                    "Attempted to call undefined function \"{name}\" from the global namespace."
                ),
            ),
        };

        let mut candidates: Vec<String> = engine::get_defined_functions()
            .into_iter()
            .filter(|defined| {
                let basename = defined
                    .rfind('\\')
                    .map_or(defined.as_str(), |i| &defined[i + 1..]);
                basename == function_name
            })
            .map(|defined| format!("\\{defined}"))
            .collect();
        candidates.sort();
        if let Some(tail) = candidates_tail(candidates) {
            message.push_str("\nDid you mean to call ");
            message.push_str(&tail);
        }

        Some(error::enhanced_error(
            UNDEFINED_FUNCTION_ERROR,
            message.as_bytes(),
            error,
        ))
    }
}
