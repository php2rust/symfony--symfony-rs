//! The providers of expression functions that components with no
//! dependency on symfony/http-kernel have, as services.
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::bundle_support::service::add_class;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_kernel::expression_services::FunctionProviderObject;
use symfony_validator::constraints::expression::ExpressionLanguageProvider;

const VALIDATOR_PROVIDER: &str =
    "Symfony\\Component\\Validator\\Constraints\\ExpressionLanguageProvider";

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
}
