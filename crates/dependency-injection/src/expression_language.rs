//! Port of Symfony\Component\DependencyInjection\ExpressionLanguage.php:
//! the expression language with the container's functions.
//!
//! The class adds only a constructor to the component's
//! `ExpressionLanguage`, so [`new`] gives that class, with
//! [`ConstantFunctionProvider`] and [`ExpressionLanguageProvider`] first
//! among its providers.
//!
//! Upstream: symfony/dependency-injection ExpressionLanguage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use symfony_expression_language::constant_function_provider::ConstantFunctionProvider;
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
/// `constant()` and `enum()` know the constants of PHP's core only: see
/// [`with_constants`].
pub fn new(
    cache: Option<Arc<dyn CacheItemPool>>,
    providers: &[Provider],
    service_compiler: Option<ServiceCompiler>,
    get_env: Option<GetEnv>,
) -> Result<BaseExpressionLanguage> {
    let constants = Arc::new(Registry::with_core());
    with_constants(cache, providers, service_compiler, get_env, constants)
}

/// [`new`], whose `constant()` and `enum()` find the constants and enums of
/// `constants`.
pub fn with_constants(
    cache: Option<Arc<dyn CacheItemPool>>,
    providers: &[Provider],
    service_compiler: Option<ServiceCompiler>,
    get_env: Option<GetEnv>,
    constants: Arc<Registry>,
) -> Result<BaseExpressionLanguage> {
    // prepend the default providers to let users override them easily
    let default = ExpressionLanguageProvider::new(service_compiler, get_env);
    let constant = ConstantFunctionProvider::new(&["*", "*::*"], constants)
        .map_err(|e| from_expression_error(&e))?;
    let mut all: Vec<&dyn ExpressionFunctionProvider> = vec![&constant, &default];
    all.extend(
        providers
            .iter()
            .map(|p| &**p as &dyn ExpressionFunctionProvider),
    );
    BaseExpressionLanguage::with(cache, &all).map_err(|e| from_expression_error(&e))
}
