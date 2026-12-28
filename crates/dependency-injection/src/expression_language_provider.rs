//! Port of Symfony\Component\DependencyInjection\ExpressionLanguageProvider.php:
//! the `service()`, `parameter()`, `env()` and `arg()` functions of
//! the container's expressions.
//!
//! The evaluators call `get()`, `getParameter()` and `get()` on the
//! `container` and `args` variables, objects whose methods are called by
//! name. A component error thrown there comes back whole
//! ([`crate::exception::from_thrown`]).
//!
//! Upstream: symfony/dependency-injection ExpressionLanguageProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_expression_language::{
    Error as ExpressionError, ExpressionFunction, ExpressionFunctionProvider,
};

use crate::exception::{Error, Result, to_thrown};
use crate::service_object::call_method;

/// The compiler of `service()`: the compiled argument, the PHP source.
pub type ServiceCompiler =
    Arc<dyn Fn(&PhpString) -> std::result::Result<PhpString, ExpressionError> + Send + Sync>;

/// The `getEnv` closure: the variables and the env var name, its value.
pub type GetEnv = Arc<dyn Fn(&PhpArray, &Value) -> Result<Value> + Send + Sync>;

/// A component error as an expression error.
pub(crate) fn expression_error(error: Error) -> ExpressionError {
    ExpressionError::from(to_thrown(error))
}

/// An expression error as a component error: the component error it
/// carries, else an error of its class.
pub(crate) fn from_expression_error(error: &ExpressionError) -> Error {
    crate::exception::from_thrown(error.class().name(), &error.message().to_string_lossy())
}

fn argument(arguments: &[PhpString], i: usize) -> PhpString {
    arguments.get(i).cloned().unwrap_or_default()
}

fn sprintf(format: (&str, &str), argument: &PhpString) -> PhpString {
    let mut out = format.0.as_bytes().to_vec();
    out.extend_from_slice(argument.as_bytes());
    out.extend_from_slice(format.1.as_bytes());
    PhpString::from(out)
}

/// `$variables[$name]`.
fn variable(variables: &PhpArray, name: &str) -> Value {
    variables.get(&name.into()).cloned().unwrap_or_default()
}

/// `ExpressionLanguageProvider`.
#[derive(Clone, Default)]
pub struct ExpressionLanguageProvider {
    service_compiler: Option<ServiceCompiler>,
    get_env: Option<GetEnv>,
}

impl std::fmt::Debug for ExpressionLanguageProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpressionLanguageProvider")
            .finish_non_exhaustive()
    }
}

impl ExpressionLanguageProvider {
    /// `new ExpressionLanguageProvider($serviceCompiler, $getEnv)`.
    pub fn new(service_compiler: Option<ServiceCompiler>, get_env: Option<GetEnv>) -> Self {
        Self {
            service_compiler,
            get_env,
        }
    }
}

impl ExpressionFunctionProvider for ExpressionLanguageProvider {
    fn functions(&self) -> std::result::Result<Vec<ExpressionFunction>, ExpressionError> {
        let service_compiler = self.service_compiler.clone();
        let get_env = self.get_env.clone();
        Ok(vec![
            ExpressionFunction::new(
                "service",
                move |arguments: &[PhpString]| {
                    let arg = argument(arguments, 0);
                    match &service_compiler {
                        Some(compiler) => compiler(&arg),
                        None => Ok(sprintf(("$container->get(", ")"), &arg)),
                    }
                },
                |variables: &PhpArray, arguments: &[Value]| {
                    call_method(
                        &variable(variables, "container"),
                        "get",
                        &arguments[..arguments.len().min(1)],
                    )
                    .map_err(expression_error)
                },
            ),
            ExpressionFunction::new(
                "parameter",
                |arguments: &[PhpString]| {
                    Ok(sprintf(
                        ("$container->getParameter(", ")"),
                        &argument(arguments, 0),
                    ))
                },
                |variables: &PhpArray, arguments: &[Value]| {
                    call_method(
                        &variable(variables, "container"),
                        "getParameter",
                        &arguments[..arguments.len().min(1)],
                    )
                    .map_err(expression_error)
                },
            ),
            ExpressionFunction::new(
                "env",
                |arguments: &[PhpString]| {
                    Ok(sprintf(
                        ("$container->getEnv(", ")"),
                        &argument(arguments, 0),
                    ))
                },
                move |variables: &PhpArray, arguments: &[Value]| {
                    let Some(get_env) = &get_env else {
                        return Err(expression_error(Error::logic(
                            "You need to pass a getEnv closure to the expression language provider to use the \"env\" function.",
                        )));
                    };
                    get_env(variables, &arguments.first().cloned().unwrap_or_default())
                        .map_err(expression_error)
                },
            ),
            ExpressionFunction::new(
                "arg",
                |arguments: &[PhpString]| {
                    Ok(sprintf(("$args?->get(", ")"), &argument(arguments, 0)))
                },
                |variables: &PhpArray, arguments: &[Value]| {
                    let args = variable(variables, "args");
                    if args.is_null() {
                        return Ok(Value::Null);
                    }
                    call_method(&args, "get", &arguments[..arguments.len().min(1)])
                        .map_err(expression_error)
                },
            ),
        ])
    }
}
