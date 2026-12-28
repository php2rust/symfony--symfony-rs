//! Port of Symfony\Component\ErrorHandler\ErrorEnhancer\UndefinedMethodErrorEnhancer.php.
//!
//! `class_exists()` and `get_class_methods()` read the classes declared
//! in [`crate::engine`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorEnhancer/UndefinedMethodErrorEnhancer.php

use php2rs_compatibility_tools::value::Thrown;

use super::{ErrorEnhancerInterface, candidates_tail};
use crate::engine::{self, ClassKind};
use crate::error::{self, FATAL_ERROR, UNDEFINED_METHOD_ERROR};

/// `UndefinedMethodErrorEnhancer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UndefinedMethodErrorEnhancer;

impl ErrorEnhancerInterface for UndefinedMethodErrorEnhancer {
    fn enhance(&self, error: &Thrown) -> Option<Thrown> {
        if error::instance_of(error, FATAL_ERROR) {
            return None;
        }
        // '/^Call to undefined method (.*)::(.*)\(\)$/': the greedy first
        // group ends at the last "::"
        let message = error.message.as_bytes();
        let rest = message.strip_prefix(b"Call to undefined method ")?;
        let rest = rest.strip_suffix(b"()")?;
        if rest.contains(&b'\n') {
            return None;
        }
        let rest = String::from_utf8_lossy(rest).into_owned();
        let separator = rest.rfind("::")?;
        let class_name = &rest[..separator];
        let method_name = &rest[separator + 2..];

        let mut message = format!(
            "Attempted to call an undefined method named \"{method_name}\" of class \"{class_name}\"."
        );

        let methods =
            if method_name.is_empty() || !engine::class_exists(class_name, ClassKind::Class) {
                None
            } else {
                engine::get_class_methods(class_name)
            };
        let Some(methods) = methods else {
            return Some(error::enhanced_error(
                UNDEFINED_METHOD_ERROR,
                message.as_bytes(),
                error,
            ));
        };

        let mut candidates: Vec<String> = methods
            .into_iter()
            .filter(|defined| {
                let lev = php2rs_compatibility_tools::value::string::levenshtein(
                    method_name.as_bytes(),
                    defined.as_bytes(),
                );
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "PHP compares as floats: strlen() / 3"
                )]
                let close = lev as f64 <= method_name.len() as f64 / 3.0;
                close || defined.contains(method_name)
            })
            .collect();
        candidates.sort();
        if let Some(tail) = candidates_tail(candidates) {
            message.push_str("\nDid you mean to call ");
            message.push_str(&tail);
        }

        Some(error::enhanced_error(
            UNDEFINED_METHOD_ERROR,
            message.as_bytes(),
            error,
        ))
    }
}
