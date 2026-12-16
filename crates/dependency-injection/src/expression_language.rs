//! Port of Symfony\Component\DependencyInjection\ExpressionLanguage.php:
//! the expression language with the container's functions.
//!
//! The class adds only a constructor to the component's
//! `ExpressionLanguage`, so [`new`] gives that class, with
//! [`ExpressionLanguageProvider`] first among its providers.
//!
//! Upstream: symfony/dependency-injection ExpressionLanguage.php

use std::sync::Arc;

use symfony_expression_language::{
    CacheItemPool, ExpressionFunctionProvider, ExpressionLanguage as BaseExpressionLanguage,
};

use crate::exception::Result;
use crate::expression_language_provider::{
    ExpressionLanguageProvider, GetEnv, ServiceCompiler, from_expression_error,
};

/// A provider of expression functions that a container keeps.
pub type Provider = Arc<dyn ExpressionFunctionProvider + Send + Sync>;

/// `new ExpressionLanguage($cache, $providers, $serviceCompiler, $getEnv)`.
pub fn new(
    cache: Option<Arc<dyn CacheItemPool>>,
    providers: &[Provider],
    service_compiler: Option<ServiceCompiler>,
    get_env: Option<GetEnv>,
) -> Result<BaseExpressionLanguage> {
    // prepend the default provider to let users override it easily
    let default = ExpressionLanguageProvider::new(service_compiler, get_env);
    let mut all: Vec<&dyn ExpressionFunctionProvider> = vec![&default];
    all.extend(
        providers
            .iter()
            .map(|p| &**p as &dyn ExpressionFunctionProvider),
    );
    BaseExpressionLanguage::with(cache, &all).map_err(|e| from_expression_error(&e))
}
