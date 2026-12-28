//! The providers of expression functions that components with no
//! dependency on symfony/http-kernel have, as services.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{add_class, argument, type_error};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_kernel::expression_services::{
    EXPRESSION_LANGUAGE, ExpressionLanguageObject, FunctionProviderObject,
};
use symfony_validator::constraint_validator::ConstraintValidatorInterface;
use symfony_validator::constraints::expression::{ExpressionLanguageProvider, ExpressionValidator};
use symfony_validator::constraints::when::WhenValidator;
use symfony_validator::dependency_injection::ConstraintValidatorObject;

const VALIDATOR_PROVIDER: &str =
    "Symfony\\Component\\Validator\\Constraints\\ExpressionLanguageProvider";

const EXPRESSION_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\ExpressionValidator";
const WHEN_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\WhenValidator";

/// `?ExpressionLanguage $expressionLanguage = null`.
fn language(arguments: &PhpArray, class: &str) -> Result<Option<Arc<ExpressionLanguage>>> {
    let given = argument(arguments, 0, "expressionLanguage");
    if given.is_null() {
        return Ok(None);
    }
    ExpressionLanguageObject::created(&given)?
        .map(Some)
        .ok_or_else(|| {
            type_error(
                class,
                0,
                "expressionLanguage",
                &format!("?{EXPRESSION_LANGUAGE}"),
                &given,
            )
        })
}

/// Declares the validator `class`, which `new` makes with the language it
/// is given.
fn add_validator<V: ConstraintValidatorInterface + Default + 'static>(
    registry: &mut ClassRegistry,
    class: &'static str,
    new: fn(Arc<ExpressionLanguage>) -> V,
) {
    let interface = "Symfony\\Component\\Validator\\ConstraintValidatorInterface";
    add_class(registry, class, &[interface], move |arguments| {
        let validator = language(arguments, class)?.map_or_else(V::default, new);
        Ok(ConstraintValidatorObject::value(class, Arc::new(validator)))
    });
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(
        registry,
        VALIDATOR_PROVIDER,
        &["Symfony\\Component\\ExpressionLanguage\\ExpressionFunctionProviderInterface"],
        |_| {
            Ok(FunctionProviderObject::value(
                VALIDATOR_PROVIDER,
                Arc::new(ExpressionLanguageProvider),
            ))
        },
    );
    add_validator(
        registry,
        EXPRESSION_VALIDATOR,
        ExpressionValidator::with_language,
    );
    add_validator(registry, WHEN_VALIDATOR, WhenValidator::with_language);
}
