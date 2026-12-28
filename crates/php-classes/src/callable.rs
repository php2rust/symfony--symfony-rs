//! PHP callables as attributes give them (`#[Map(if: ..., transform:
//! ...)]`, `#[ValueTransformer(...)]`): a closure, an invokable object, the name of a function, a
//! `Class::method` string, or `[$objectOrClass, 'method']`. Functions are
//! the ones a program registers ([`register_function`]) and the few PHP
//! functions upstream's tests name.
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::types::{self, Mismatch, Scope};
use php2rs_compatibility_tools::value::reflection::{MethodInfo, ParameterKind, engine};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};

use crate::user_class::{run_body, undefined};

/// A function: the arguments as passed.
pub type Function = Arc<dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// A closure (`\Closure`) that may throw. Copies of the value share the
/// closure.
#[derive(Clone)]
pub struct Callback(Function);

impl Callback {
    pub fn new(f: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// The closure as a value.
    pub fn value(f: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static) -> Value {
        Value::new_object(Self::new(f))
    }

    /// `$closure(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the closure throws.
    pub fn call(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        (self.0)(arguments)
    }
}

impl fmt::Debug for Callback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for Callback {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke")
            .then(|| self.call(arguments))
    }
}

fn string_argument(arguments: &[Value]) -> Vec<u8> {
    arguments
        .first()
        .and_then(Value::to_php_string)
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// The functions by lower-case name.
static FUNCTIONS: LazyLock<RwLock<HashMap<String, Function>>> = LazyLock::new(|| {
    let mut functions: HashMap<String, Function> = HashMap::new();
    functions.insert(
        "strtoupper".to_owned(),
        Arc::new(|arguments| {
            Ok(Value::string(
                string_argument(arguments).to_ascii_uppercase(),
            ))
        }),
    );
    functions.insert(
        "strtolower".to_owned(),
        Arc::new(|arguments| {
            Ok(Value::string(
                string_argument(arguments).to_ascii_lowercase(),
            ))
        }),
    );
    functions.insert(
        "boolval".to_owned(),
        Arc::new(|arguments| Ok(Value::Bool(arguments.first().is_some_and(Value::is_truthy)))),
    );
    RwLock::new(functions)
});

/// Declares the function `name`.
pub fn register_function(
    name: &str,
    f: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
) {
    FUNCTIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            name.trim_start_matches('\\').to_ascii_lowercase(),
            Arc::new(f),
        );
}

fn function(name: &str) -> Option<Function> {
    FUNCTIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&name.trim_start_matches('\\').to_ascii_lowercase())
        .cloned()
}

/// `function_exists($name)`.
pub fn function_exists(name: &str) -> bool {
    function(name).is_some()
}

/// The public static method `method` of the declared class `class`.
fn static_method(class: &str, method: &str) -> Option<MethodInfo> {
    crate::class(class)?
        .info
        .get_method(method)
        .filter(|m| m.is_public() && m.is_static())
        .cloned()
}

fn has_public_method(object: &Object, method: &str) -> bool {
    object.class_info().map_or_else(
        || {
            object
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case(method))
        },
        |info| info.get_method(method).is_some_and(MethodInfo::is_public),
    )
}

/// `is_callable($value)`.
pub fn is_callable(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            object.downcast_ref::<Callback>().is_some()
                || object
                    .downcast_ref::<php2rs_compatibility_tools::value::object::Closure>()
                    .is_some()
                || has_public_method(object, "__invoke")
        }
        Value::String(name) => {
            let name = name.to_string_lossy();
            match name.split_once("::") {
                Some((class, method)) => static_method(class, method).is_some(),
                None => function_exists(&name),
            }
        }
        Value::Array(array) if array.len() == 2 => {
            let (Some(target), Some(Value::String(method))) =
                (array.get(&Key::Int(0)), array.get(&Key::Int(1)))
            else {
                return false;
            };
            let method = method.to_string_lossy();
            match target {
                Value::Object(object) => has_public_method(object, &method),
                Value::String(class) => static_method(&class.to_string_lossy(), &method).is_some(),
                _ => false,
            }
        }
        _ => false,
    }
}

/// `$callable(...$arguments)`.
///
/// # Errors
///
/// What the callable throws; PHP's `Error` when the value is not callable.
pub fn call(callable: &Value, arguments: &[Value]) -> Result<Value, Thrown> {
    match callable {
        Value::Object(object) => {
            if let Some(callback) = object.downcast_ref::<Callback>() {
                return callback.call(arguments);
            }
            if let Some(closure) =
                object.downcast_ref::<php2rs_compatibility_tools::value::object::Closure>()
            {
                return closure.call(arguments);
            }
            engine::call(object, "__invoke", arguments)
        }
        Value::String(name) => {
            let name = name.to_string_lossy();
            if let Some((class, method)) = name.split_once("::") {
                return call_static(class, method, arguments);
            }
            match function(&name) {
                Some(f) => f(arguments),
                None => Err(Thrown::new(
                    "Error",
                    format!("Call to undefined function {name}()"),
                    0,
                )),
            }
        }
        Value::Array(array) if array.len() == 2 => {
            match (array.get(&Key::Int(0)), array.get(&Key::Int(1))) {
                (Some(Value::Object(object)), Some(Value::String(method))) => {
                    engine::call(object, &method.to_string_lossy(), arguments)
                }
                (Some(Value::String(class)), Some(Value::String(method))) => call_static(
                    &class.to_string_lossy(),
                    &method.to_string_lossy(),
                    arguments,
                ),
                _ => Err(Thrown::new(
                    "Error",
                    "Array callback must have exactly two elements",
                    0,
                )),
            }
        }
        other => Err(Thrown::new(
            "Error",
            format!("Value of type {} is not callable", other.debug_type()),
            0,
        )),
    }
}

/// `$class::$method(...$arguments)` for a static method of a declared
/// class, with PHP's argument and return type checks.
///
/// # Errors
///
/// What the method throws; PHP's `TypeError`, `ArgumentCountError` and
/// `Error` for an undefined method.
pub fn call_static(class: &str, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Some(user) = crate::class(class) else {
        return Err(Thrown::new(
            "Error",
            format!("Class \"{class}\" not found"),
            0,
        ));
    };
    let Some(info) = user
        .info
        .get_method(method)
        .filter(|m| m.is_static())
        .cloned()
    else {
        return Err(undefined(class, method));
    };
    let Some((declaring, body)) = user.find_body(method) else {
        return Err(undefined(class, method));
    };
    let label = format!(
        "{}::{}",
        php2rs_compatibility_tools::value::reflection::display_class_name(&info.class),
        info.name
    );
    let required = info.number_of_required_parameters();
    if arguments.len() < required {
        return Err(Thrown::new(
            "ArgumentCountError",
            format!(
                "Too few arguments to function {label}(), {} passed and {} {required} expected",
                arguments.len(),
                if required == info.parameters.len() {
                    "exactly"
                } else {
                    "at least"
                }
            ),
            0,
        ));
    }
    let parent = declaring.info.parent().map(str::to_owned);
    let scope = Scope {
        declaring_class: &info.class,
        parent_class: parent.as_deref(),
        called_class: &user.info.name,
    };
    let mut passed = Vec::with_capacity(arguments.len());
    for (index, argument) in arguments.iter().enumerate() {
        let parameter = info.parameters.get(index).or_else(|| {
            info.parameters
                .last()
                .filter(|p| p.kind == ParameterKind::Variadic)
        });
        match parameter.and_then(|p| p.ty.as_ref().map(|ty| (p, ty))) {
            None => passed.push(argument.clone()),
            Some((parameter, ty)) => match types::coerce(ty, argument, scope) {
                Ok(value) => passed.push(value),
                Err(Ok(thrown)) => return Err(thrown),
                Err(Err(Mismatch)) => {
                    return Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{label}(): Argument #{} (${}) must be of type {}, {} given",
                            index + 1,
                            parameter.name,
                            ty.for_messages(scope),
                            argument.value_name()
                        ),
                        0,
                    ));
                }
            },
        }
    }
    let result = run_body(None, &declaring, &body, &info, &passed, &[])?;
    match &info.return_type {
        None => Ok(result),
        Some(php2rs_compatibility_tools::value::reflection::Type::Named(n)) if n == "void" => {
            Ok(Value::Null)
        }
        Some(ty) => match types::coerce(ty, &result, scope) {
            Ok(value) => Ok(value),
            Err(Ok(thrown)) => Err(thrown),
            Err(Err(Mismatch)) => Err(Thrown::new(
                "TypeError",
                format!(
                    "{label}(): Return value must be of type {}, {} returned",
                    ty.for_messages(scope),
                    result.value_name()
                ),
                0,
            )),
        },
    }
}
