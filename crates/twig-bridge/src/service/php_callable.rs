//! The PHP callable of a `TwigFunction`, `TwigFilter` or `TwigTest` that an
//! application's own extension made: its parameters, and the call from a
//! template.
//!
//! PHP reads the parameters by reflection. Here they come from the classes
//! that the application declared for type-info, and from a closure that
//! knows them ([`Closure::with_reflection`]). A callable of which nothing is
//! known takes positional arguments only.
//!
//! Upstream: twig/twig src/Util/ReflectionCallable.php src/Util/CallableParameters.php src/Node/Expression/CallExpression.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::reflection::{
    MethodInfo, ParameterInfo, ParameterKind, Type,
};
use php2rs_compatibility_tools::value::{Key, Object, Thrown, Value};
use symfony_type_info::class_table;
use twig::node::Attr;
use twig::runtime::{Call, R, sandbox};
use twig::util::callable_arguments::Parameter;
use twig::{Error, TwigCallable};

use super::EnvironmentObject;
use super::runtime_object::runtime_value;

/// The Rust code of a static PHP method.
#[derive(Clone)]
pub struct StaticMethod(Arc<Code>);

type Code = dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync;

impl StaticMethod {
    /// A method that `code` runs.
    #[must_use]
    pub fn new(code: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static) -> Self {
        Self(Arc::new(code))
    }
}

/// What a template calls.
#[derive(Clone)]
enum Target {
    /// A closure, or a method of an object.
    Method(Object, String),
    /// `[Runtime::class, 'method']` or `'Class::method'`.
    Class(String, String),
    /// A static method whose Rust code is known.
    Static(StaticMethod),
}

impl Target {
    /// The target of a PHP callable; `None` for a function and for no
    /// callable.
    fn of(callable: &Value) -> Option<Self> {
        match callable {
            Value::Object(object) => Some(Self::Method(object.clone(), "__invoke".to_owned())),
            Value::Array(pair) if pair.len() == 2 => {
                let method = pair.get(&Key::Int(1))?.to_php_string()?;
                let method = method.to_string_lossy().into_owned();
                match pair.get(&Key::Int(0))? {
                    Value::Object(object) => Some(Self::Method(object.clone(), method)),
                    class => Some(Self::Class(
                        class.to_php_string()?.to_string_lossy().into_owned(),
                        method,
                    )),
                }
            }
            Value::String(name) => {
                let name = name.to_string_lossy();
                let (class, method) = name.split_once("::")?;
                Some(Self::Class(class.to_owned(), method.to_owned()))
            }
            _ => None,
        }
    }

    /// `new \ReflectionMethod(...)`, when the class or the closure is known.
    fn reflection(&self) -> Option<MethodInfo> {
        match self {
            Self::Method(object, method) => match object.downcast_ref::<Closure>() {
                Some(closure) => closure.reflection().cloned(),
                None => class_table::method(object.class(), method),
            },
            Self::Class(class, method) => class_table::method(class, method),
            Self::Static(_) => None,
        }
    }

    /// Calls the method. Twig calls a static method on its class, and
    /// another method on the runtime of the class.
    fn call(&self, call: &Call<'_>, extension: &Value, arguments: &[Value]) -> R {
        let (object, method) = match self {
            Self::Static(StaticMethod(code)) => return code(arguments).map_err(Error::from),
            Self::Class(class, method)
                if let Some(code) = class_table::static_method(class, method) =>
            {
                return code(arguments).map_err(Error::from);
            }
            Self::Method(object, method) => (object.clone(), method),
            Self::Class(class, method) => (
                owner(call, extension, class.trim_start_matches('\\'), method)?,
                method,
            ),
        };
        let answer = object.call_method(method, arguments).unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::{method}()", object.class()),
                0,
            ))
        });
        answer.map_err(Error::from)
    }
}

/// The object of `class`: the extension that declares the callable, or a
/// runtime.
fn owner(call: &Call<'_>, extension: &Value, class: &str, method: &str) -> Result<Object, Error> {
    if let Value::Object(extension) = extension
        && extension.class().eq_ignore_ascii_case(class)
    {
        return Ok(extension.clone());
    }
    match runtime_value(&call.env.runtime(class)?) {
        Some(Value::Object(runtime)) => Ok(runtime),
        _ => Err(Error::logic(format!(
            "The runtime \"{class}\" has no PHP method \"{method}\"."
        ))),
    }
}

fn twig_key(key: &Key) -> twig::Key {
    match key {
        Key::Int(index) => twig::Key::from(*index),
        Key::Str(name) => twig::Key::from(name.as_bytes()),
    }
}

/// A default value as Twig's compiler keeps it; `None` for an object.
fn default_value(value: &Value) -> Option<Attr> {
    Some(match value {
        Value::Null => Attr::Null,
        Value::Bool(value) => Attr::Bool(*value),
        Value::Int(value) => Attr::Int(*value),
        Value::Float(value) => Attr::Float(*value),
        Value::String(value) => Attr::Str(value.as_bytes().to_vec()),
        Value::Array(array) => Attr::Array(
            array
                .iter()
                .map(|(key, value)| Some((twig_key(key), default_value(value)?)))
                .collect::<Option<_>>()?,
        ),
        Value::Object(_) | Value::Resource(_) => return None,
    })
}

/// `CallableParameters::isStringCoercionSafe()`. The class table does not
/// say which classes are final, so a class counts as one whose subclasses
/// can have a text: the sandbox then checks the argument.
fn is_string_coercion_safe(kind: &Type) -> bool {
    match kind {
        Type::Union(kinds) => kinds.iter().all(is_string_coercion_safe),
        Type::Intersection(kinds) => kinds.iter().any(is_string_coercion_safe),
        Type::Named(name) => matches!(
            name.as_str(),
            "null" | "int" | "float" | "bool" | "true" | "false" | "void" | "never"
        ),
    }
}

fn parameter(info: &ParameterInfo) -> Parameter {
    let default = info.default.as_ref().and_then(default_value);
    let is_array = matches!(&info.ty, Some(Type::Named(name)) if name == "array");
    Parameter {
        array_default_empty: is_array
            && matches!(&default, Some(Attr::Array(items)) if items.is_empty()),
        optional_without_default: info.kind == ParameterKind::Optional && default.is_none(),
        variadic: info.kind == ParameterKind::Variadic,
        coercion_safe: info.ty.as_ref().is_some_and(is_string_coercion_safe),
        default,
        ..Parameter::required(&info.name)
    }
}

/// The arguments that Twig passes before those of the template
/// (`CallExpression::compileArguments()`).
fn own_arguments(twig: &TwigCallable, call: &Call<'_>) -> Result<Vec<Value>, Error> {
    let mut arguments = Vec::new();
    if twig.get_needs_charset() {
        arguments.push(twig::runtime::s(&call.charset()));
    }
    if twig.get_needs_environment() {
        let environment = EnvironmentObject::running(call.env).ok_or_else(|| {
            Error::logic("A function of a PHP class needs the \"twig\" service of a container.")
        })?;
        arguments.push(Value::Object(environment));
    }
    if twig.get_needs_context() {
        arguments.push(Value::Array(call.context.clone()));
    }
    if twig.get_needs_is_sandboxed() {
        arguments.push(Value::Bool(sandbox::is_sandboxed(call.env, call.source())));
    }
    Ok(arguments)
}

/// `twig`, a callable with all its options, which calls `callable` of
/// `extension`.
pub(super) fn with_callable(
    twig: TwigCallable,
    callable: &Value,
    extension: &Value,
) -> TwigCallable {
    let Some(target) = Target::of(callable) else {
        return twig;
    };
    let parameters = target.reflection().map_or_else(Vec::new, |function| {
        function.parameters.iter().map(parameter).collect()
    });
    bound(twig, parameters, target, extension.clone())
}

/// `twig`, a callable of an attribute, which calls the method that it names
/// ([`TwigCallable::callable`]). The method has these parameters, and the
/// code `static_method` if it is static.
#[must_use]
pub fn with_method(
    twig: TwigCallable,
    parameters: Vec<Parameter>,
    static_method: Option<StaticMethod>,
) -> TwigCallable {
    let named = || Target::of(&Value::from(twig.callable()?));
    match static_method.map(Target::Static).or_else(named) {
        Some(target) => bound(twig, parameters, target, Value::Null),
        None => twig,
    }
}

fn bound(
    twig: TwigCallable,
    parameters: Vec<Parameter>,
    target: Target,
    extension: Value,
) -> TwigCallable {
    let options = twig.clone();
    twig.by_name(parameters, move |call, given| {
        let mut arguments = own_arguments(&options, call)?;
        arguments.extend(given);
        target.call(call, &extension, &arguments)
    })
}
