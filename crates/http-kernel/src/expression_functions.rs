//! The functions of the expression language that PHP-style code of an
//! application gives: `ExpressionFunction` as an object, and the provider
//! objects that list them.
//!
//! `ExpressionFunction::fromPhp()` finds the functions of
//! [`PhpFunctions::builtin`] only.
//!
//! Upstream: symfony/expression-language ExpressionFunction.php ExpressionFunctionProviderInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{Closure, is_instance};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::{Error, Result};
use symfony_expression_language::application_constants;
use symfony_expression_language::expression_function::{
    ExpressionFunction, ExpressionFunctionProvider, PhpFunctions,
};
use symfony_expression_language::syntax_error::Error as ExpressionError;

use crate::services::{add, add_static, argument, type_error};

/// `ExpressionFunction::class`.
pub const EXPRESSION_FUNCTION: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionFunction";

type Outcome<T> = std::result::Result<T, Thrown>;

/// An `ExpressionFunction` as a PHP value.
#[derive(Debug)]
struct FunctionObject(ExpressionFunction);

impl FunctionObject {
    /// `getCompiler()`: the compiled arguments, the PHP source.
    fn compiler(&self) -> Value {
        let function = self.0.clone();
        Closure::throwing_object(move |arguments| {
            let arguments: Vec<PhpString> = arguments.iter().map(text).collect();
            function
                .compile(&arguments)
                .map(Value::from)
                .map_err(|e| e.to_thrown())
        })
    }

    /// `getEvaluator()`: the variables, then the arguments.
    fn evaluator(&self) -> Value {
        let function = self.0.clone();
        Closure::throwing_object(move |arguments| {
            let (values, arguments) = arguments.split_first().unwrap_or((&Value::Null, &[]));
            let none = PhpArray::new();
            function
                .evaluate(values.as_array().unwrap_or(&none), arguments)
                .map_err(|e| e.to_thrown())
        })
    }
}

impl PhpObject for FunctionObject {
    fn class(&self) -> &str {
        EXPRESSION_FUNCTION
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getCompiler", "getEvaluator", "getName"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Outcome<Value>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.0.name().clone()),
            "getcompiler" => self.compiler(),
            "getevaluator" => self.evaluator(),
            _ => return None,
        }))
    }
}

/// The text of a value.
fn text(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `$object->$method(...$arguments)`.
fn call(object: &Object, method: &str, arguments: &[Value]) -> Outcome<Value> {
    object.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))
    })
}

/// The closure that a getter of a function gives.
fn callable(function: &Object, getter: &str) -> Outcome<Object> {
    let value = call(function, getter, &[])?;
    value.as_object().cloned().ok_or_else(|| {
        Thrown::new(
            "TypeError",
            format!(
                "{}::{getter}(): Return value must be of type Closure, {} returned",
                function.class(),
                value.debug_type()
            ),
            0,
        )
    })
}

/// A function whose compiler and evaluator are PHP closures.
fn function(name: PhpString, compiler: Object, evaluator: Object) -> ExpressionFunction {
    ExpressionFunction::new(
        name,
        move |arguments| {
            let arguments: Vec<Value> = arguments.iter().cloned().map(Value::from).collect();
            let source = call(&compiler, "__invoke", &arguments)?;
            Ok(text(&source))
        },
        move |values, arguments| {
            let mut given = vec![Value::Array(values.clone())];
            given.extend_from_slice(arguments);
            Ok(call(&evaluator, "__invoke", &given)?)
        },
    )
}

/// The function that `value` holds, or the object of an application's own
/// subclass.
pub(crate) fn function_of(value: &Value) -> Outcome<ExpressionFunction> {
    let object = value
        .as_object()
        .filter(|object| is_instance(&***object, EXPRESSION_FUNCTION));
    let Some(object) = object else {
        return Err(Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage::addFunction(): Argument #1 ($function) must be of type {EXPRESSION_FUNCTION}, {} given",
                value.debug_type()
            ),
            0,
        ));
    };
    if let Some(FunctionObject(function)) = object.downcast_ref::<FunctionObject>() {
        return Ok(function.clone());
    }
    Ok(function(
        text(&call(object, "getName", &[])?),
        callable(object, "getCompiler")?,
        callable(object, "getEvaluator")?,
    ))
}

/// An object of an application's class that implements
/// `ExpressionFunctionProviderInterface`.
pub(crate) struct ObjectProvider(Object);

impl ObjectProvider {
    pub(crate) const fn new(object: Object) -> Self {
        Self(object)
    }
}

impl fmt::Debug for ObjectProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ObjectProvider")
            .field(&self.0.class())
            .finish()
    }
}

impl ExpressionFunctionProvider for ObjectProvider {
    fn functions(&self) -> std::result::Result<Vec<ExpressionFunction>, ExpressionError> {
        let functions = call(&self.0, "getFunctions", &[])?;
        let functions = functions
            .as_array()
            .into_iter()
            .flat_map(PhpArray::values)
            .map(function_of)
            .collect::<Outcome<Vec<_>>>()?;
        Ok(functions)
    }
}

/// `new ExpressionFunction($name, $compiler, $evaluator)`.
fn expression_function(arguments: &PhpArray) -> Result<Value> {
    let closure = |position, name| {
        let value = argument(arguments, position, name);
        value
            .as_object()
            .cloned()
            .ok_or_else(|| type_error(EXPRESSION_FUNCTION, position, name, "callable", &value))
    };
    let function = function(
        text(&argument(arguments, 0, "name")),
        closure(1, "compiler")?,
        closure(2, "evaluator")?,
    );
    Ok(Value::new_object(FunctionObject(function)))
}

/// `ExpressionFunction::fromPhp($phpFunctionName, $expressionFunctionName)`.
fn from_php(arguments: &PhpArray) -> Result<Value> {
    let php_name = text(&argument(arguments, 0, "phpFunctionName"));
    let name = argument(arguments, 1, "expressionFunctionName");
    let name = name.to_php_string();
    let name = name.as_ref().map(PhpString::to_string_lossy);
    let functions = PhpFunctions::builtin(Arc::new(application_constants::current()));
    ExpressionFunction::from_php(&php_name.to_string_lossy(), name.as_deref(), &functions)
        .map(|function| Value::new_object(FunctionObject(function)))
        .map_err(|e| Error::from_thrown(&e.to_thrown()))
}

/// The function of `register($name, $compiler, $evaluator)`.
pub(crate) fn registered(arguments: &[Value]) -> Outcome<ExpressionFunction> {
    let arguments = PhpArray::list(arguments.iter().cloned());
    let function = expression_function(&arguments)
        .map_err(symfony_dependency_injection::exception::to_thrown)?;
    function_of(&function)
}

/// Declares `ExpressionFunction` to `registry`.
pub(crate) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, EXPRESSION_FUNCTION, expression_function);
    add_static(registry, EXPRESSION_FUNCTION, "fromPhp", from_php);
}
