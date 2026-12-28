//! Port of Symfony\Component\ErrorHandler\ErrorEnhancer\ErrorEnhancerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorEnhancer/ErrorEnhancerInterface.php

pub mod class_not_found_error_enhancer;
pub mod undefined_function_error_enhancer;
pub mod undefined_method_error_enhancer;

pub use class_not_found_error_enhancer::ClassNotFoundErrorEnhancer;
use php2rs_compatibility_tools::value::Thrown;
pub use undefined_function_error_enhancer::UndefinedFunctionErrorEnhancer;
pub use undefined_method_error_enhancer::UndefinedMethodErrorEnhancer;

/// `ErrorEnhancerInterface`.
pub trait ErrorEnhancerInterface {
    /// `enhance($error)`: a better error, or `None`.
    fn enhance(&self, error: &Thrown) -> Option<Thrown>;
}

/// The end of a "Did you mean" list: `"a"?`, or `e.g. "a", "b" or "c"?`.
fn candidates_tail(mut candidates: Vec<String>) -> Option<String> {
    let last = candidates.pop()?;
    let last = format!("{last}\"?");
    Some(if candidates.is_empty() {
        format!("\"{last}")
    } else {
        format!("e.g. \"{}\" or \"{last}", candidates.join("\", \""))
    })
}
