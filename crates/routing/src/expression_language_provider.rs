//! Port of Symfony\Component\Routing\Matcher\ExpressionLanguageProvider.php
//! (feature `dependency-injection`): the functions of a service locator,
//! exposed to route conditions. Each function's compiled source calls the
//! `_functions` parameter of the request context, as upstream; its
//! evaluator gets that parameter from `context`, gets the function from
//! it and calls it.
//!
//! The service provider is a [`ServiceLocator`] (upstream takes any
//! `ServiceProviderInterface`). A function is called when the locator
//! gives a `Closure` (php-value's, or a container's
//! `Closure::fromCallable()`); any other callable is refused as not
//! ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Matcher/ExpressionLanguageProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::closure::Closure as DiClosure;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_expression_language::php::var_export;
use symfony_expression_language::{Class, Error, ExpressionFunction, ExpressionFunctionProvider};

use crate::url_matcher::ExpressionLanguageProviderObject;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Matcher\\ExpressionLanguageProvider";

/// `ExpressionLanguageProvider`.
#[derive(Clone)]
pub struct ExpressionLanguageProvider {
    functions: Arc<ServiceLocator>,
}

impl std::fmt::Debug for ExpressionLanguageProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpressionLanguageProvider")
            .finish_non_exhaustive()
    }
}

impl ExpressionLanguageProvider {
    /// `new ExpressionLanguageProvider($functions)`.
    pub fn new(functions: Arc<ServiceLocator>) -> Self {
        Self { functions }
    }

    /// The provider as a PHP object value, for a router's
    /// `addExpressionLanguageProvider()`.
    pub fn into_value(self) -> Value {
        let functions = Arc::clone(&self.functions);
        ExpressionLanguageProviderObject::with_methods(
            CLASS,
            Arc::new(self),
            Arc::new(move |name, arguments| {
                if !name.eq_ignore_ascii_case("get") {
                    return None;
                }
                // `get(string $function): callable`.
                let function = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                Some(functions.get(&function).map_err(|e| {
                    php2rs_compatibility_tools::value::value::Thrown::new(e.class(), e.message(), 0)
                }))
            }),
        )
    }

    /// `get($function)`.
    pub fn get(&self, function: &str) -> Result<Value, Error> {
        self.functions.get(function).map_err(|e| di_error(&e))
    }
}

impl ExpressionFunctionProvider for ExpressionLanguageProvider {
    /// `getFunctions()`.
    fn functions(&self) -> Result<Vec<ExpressionFunction>, Error> {
        Ok(self
            .functions
            .get_provided_services()
            .into_iter()
            .map(|(function, _)| {
                let exported = var_export(&Value::from(function.as_str()));
                let name = function.clone();
                ExpressionFunction::new(
                    function.as_str(),
                    move |args: &[PhpString]| {
                        let args: Vec<&[u8]> = args.iter().map(PhpString::as_bytes).collect();
                        let mut source = b"($context->getParameter('_functions')->get(".to_vec();
                        source.extend_from_slice(&exported);
                        source.extend_from_slice(b")(");
                        source.extend(args.join(&b", "[..]));
                        source.extend_from_slice(b"))");
                        Ok(PhpString::from(source))
                    },
                    move |values: &PhpArray, args: &[Value]| evaluate(&name, values, args),
                )
            })
            .collect())
    }
}

/// `$values['context']->getParameter('_functions')->get($function)(...$args)`.
fn evaluate(function: &str, values: &PhpArray, args: &[Value]) -> Result<Value, Error> {
    let context = values
        .get(&"context".into())
        .cloned()
        .unwrap_or(Value::Null);
    let functions = call(&context, "getParameter", &[Value::from("_functions")])?;
    let callable = call(&functions, "get", &[Value::from(function)])?;
    if let Some(closure) = DiClosure::from_value(&callable) {
        return closure.invoke(args).map_err(|e| di_error(&e));
    }
    let Value::Object(object) = &callable else {
        return Err(not_ported(&callable));
    };
    match object.downcast_ref::<Closure>() {
        Some(closure) => closure.call(args).map_err(Error::from),
        None => Err(not_ported(&callable)),
    }
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Error> {
    let Value::Object(o) = object else {
        return Err(Error::new(
            Class::Error,
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
        ));
    };
    match o.call_method(method, arguments) {
        Some(result) => result.map_err(Error::from),
        None => Err(Error::new(
            Class::Error,
            format!("Call to undefined method {}::{method}()", o.class()),
        )),
    }
}

fn not_ported(callable: &Value) -> Error {
    Error::new(
        Class::Unsupported,
        format!(
            "a route condition function that is not a Closure ({})",
            callable.debug_type()
        ),
    )
}

fn di_error(error: &symfony_dependency_injection::exception::Error) -> Error {
    Error::new(Class::from_name(&error.class()), error.message())
}
