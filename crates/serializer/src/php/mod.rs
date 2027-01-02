//! What the serializer asks of PHP at run time: `instanceof` and
//! `class_exists()` on the classes a program declares (the class table of
//! `symfony-type-info`), callables, `new $class(...$args)` and
//! `ReflectionClass::newInstanceWithoutConstructor()`, and the hashes of
//! the normalizers' caches.
//!
//! PHP creates an object of any declared class; Rust needs the code of
//! the class, so a program registers how to create each class that the
//! serializer denormalizes into ([`register_class`]). The constructor
//! itself runs as a method call (`__construct`) through
//! [`php2rs_compatibility_tools::value::reflection::engine`], with PHP's argument checks.
//!
//! Upstream: none

pub mod attribute;
pub mod csv;
pub mod date_child;
pub mod dom;
pub mod gmp;
mod xml_name;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::args::{self, Parameter};
use php2rs_compatibility_tools::value::reflection::types::{self, Scope};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, ParameterKind, Visibility, engine,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::class_table::{self, ClassKind};

/// `$object instanceof $class`.
pub fn instance_of(object: &Object, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    if object.class().eq_ignore_ascii_case(class) || object.instance_of(class) {
        return true;
    }
    if let Some(info) = object.class_info()
        && info.is_a(class)
    {
        return true;
    }
    class_table::is_a(object.class(), class)
}

/// `$value instanceof $class`.
pub fn value_instance_of(value: &Value, class: &str) -> bool {
    value.as_object().is_some_and(|o| instance_of(o, class))
}

/// `class_exists($class)`.
pub fn class_exists(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    class_table::class_exists(class) || is_registered(class)
}

/// `interface_exists($class, false)`.
pub fn interface_exists(class: &str) -> bool {
    class_table::interface_exists(class.trim_start_matches('\\'))
}

/// `is_subclass_of($class, $parent)` (class names).
pub fn is_subclass_of(class: &str, parent: &str) -> bool {
    class_table::is_subclass_of(
        class.trim_start_matches('\\'),
        parent.trim_start_matches('\\'),
    )
}

/// `is_a($class, $parent, true)` (class names, or an object's class).
pub fn is_a(class: &str, parent: &str) -> bool {
    let class = class.trim_start_matches('\\');
    let parent = parent.trim_start_matches('\\');
    class.eq_ignore_ascii_case(parent) || class_table::is_a(class, parent)
}

/// The class description of `class`, as `new \ReflectionClass($class)`
/// sees it.
pub fn class_info(class: &str) -> Option<ClassInfo> {
    let class = class.trim_start_matches('\\');
    let info = class_table::get(class).map(|entry| entry.info.clone())?;
    if class.eq_ignore_ascii_case("ArrayObject") && info.constructor().is_none() {
        return Some(info.method(array_object_constructor()));
    }
    Some(info)
}

/// `ArrayObject::__construct(array|object $array = [], int $flags = 0,
/// string $iteratorClass = ArrayIterator::class)`.
fn array_object_constructor() -> MethodInfo {
    let mut constructor = MethodInfo::new("__construct")
        .parameter(
            ParameterInfo::new("array")
                .typed("array|object")
                .optional(Value::Array(PhpArray::new())),
        )
        .parameter(
            ParameterInfo::new("flags")
                .typed("int")
                .optional(Value::Int(0)),
        )
        .parameter(
            ParameterInfo::new("iteratorClass")
                .typed("string")
                .optional(Value::from("ArrayIterator")),
        );
    "ArrayObject".clone_into(&mut constructor.class);
    constructor
}

/// A callable that may throw: `\Closure` in PHP. Cloning the value gives
/// the same closure.
#[derive(Clone)]
pub struct Callback(Arc<CallbackFn>);

/// The function of a [`Callback`].
pub type CallbackFn = dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync;

impl Callback {
    pub fn new(f: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// The closure as a value.
    pub fn object(f: impl Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync + 'static) -> Value {
        Value::new_object(Self::new(f))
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
}

/// `is_callable($value)`: a closure, an invokable object, the name of a
/// declared function, or `[$objectOrClass, 'method']`.
pub fn is_callable(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            object.downcast_ref::<Callback>().is_some()
                || object
                    .downcast_ref::<php2rs_compatibility_tools::value::object::Closure>()
                    .is_some()
                || object.class_info().is_some_and(|info| {
                    info.get_method("__invoke").is_some_and(
                        php2rs_compatibility_tools::value::reflection::MethodInfo::is_public,
                    )
                })
        }
        Value::String(name) => {
            let name = name.to_string_lossy();
            match name.split_once("::") {
                Some((class, method)) => class_info(class).is_some_and(|info| {
                    info.get_method(method)
                        .is_some_and(|m| m.is_public() && m.is_static())
                }),
                None => class_table::function_exists(&name),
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
                Value::Object(object) => object.class_info().map_or_else(
                    || {
                        object
                            .methods()
                            .iter()
                            .any(|m| m.eq_ignore_ascii_case(&method))
                    },
                    |info| {
                        info.get_method(&method).is_some_and(
                            php2rs_compatibility_tools::value::reflection::MethodInfo::is_public,
                        )
                    },
                ),
                Value::String(class) => class_info(&class.to_string_lossy()).is_some_and(|info| {
                    info.get_method(&method)
                        .is_some_and(|m| m.is_public() && m.is_static())
                }),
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
/// What the callable throws, and PHP's `Error` when the value is not
/// callable.
pub fn call(callable: &Value, arguments: &[Value]) -> Result<Value, Thrown> {
    if let Value::Object(object) = callable {
        if let Some(callback) = object.downcast_ref::<Callback>() {
            return (callback.0)(arguments);
        }
        if let Some(closure) =
            object.downcast_ref::<php2rs_compatibility_tools::value::object::Closure>()
        {
            return closure.call(arguments);
        }
        return engine::call(object, "__invoke", arguments);
    }
    if let Value::Array(array) = callable
        && let (Some(Value::Object(object)), Some(Value::String(method))) =
            (array.get(&Key::Int(0)), array.get(&Key::Int(1)))
    {
        return engine::call(object, &method.to_string_lossy(), arguments);
    }
    Err(Thrown::new("Error", "Value not callable", 0))
}

/// How to create an object of a registered class without running its
/// constructor (`ReflectionClass::newInstanceWithoutConstructor()`).
pub type Instantiator = Arc<dyn Fn() -> Object + Send + Sync>;

static CLASSES: LazyLock<RwLock<HashMap<String, Instantiator>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Registers how to create objects of `class` (its description is in the
/// class table): `instantiate` makes one without running the
/// constructor; `new` then calls `__construct` on it.
pub fn register_class(class: &str, instantiate: Instantiator) {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), instantiate);
}

/// `class_alias($original, $alias)`: `alias` names the class (its
/// declaration and how to create its objects) of `original` too. Gives
/// false when `original` is not declared or `alias` is.
pub fn class_alias(original: &str, alias: &str) -> bool {
    if !class_table::class_alias(original, alias) {
        return false;
    }
    let mut classes = CLASSES.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(instantiate) = classes.get(&key(original)).cloned() {
        classes.insert(key(alias), instantiate);
    }
    true
}

/// The cases of the registered enums, by class name.
static ENUMS: LazyLock<RwLock<HashMap<String, Vec<Object>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares `enum $class` (in the class table, with `interfaces`) and its
/// cases in declaration order, each with its backing value for a backed
/// enum; the serializer then finds them for `$class::from()` and
/// `$class::cases()`. Gives back the case objects (PHP's singletons): the
/// serializer answers these same objects.
pub fn register_enum(
    class: &str,
    cases: &[(String, Option<Value>)],
    interfaces: &[&str],
) -> Vec<Object> {
    let backing =
        cases
            .iter()
            .find_map(|(_, value)| value.as_ref())
            .and_then(|value| match value {
                Value::Int(_) => Some(symfony_type_info::TypeIdentifier::Int),
                Value::String(_) => Some(symfony_type_info::TypeIdentifier::String),
                _ => None,
            });
    class_table::declare_enum(class, backing, interfaces);
    let objects: Vec<Object> =
        php2rs_compatibility_tools::value::object::EnumCase::declare(class, cases)
            .into_iter()
            .map(php2rs_compatibility_tools::value::object::EnumCase::object)
            .collect();
    ENUMS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class), objects.clone());
    objects
}

/// `$class::cases()` of an enum given to [`register_enum`].
pub fn enum_cases(class: &str) -> Option<Vec<Object>> {
    ENUMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class))
        .cloned()
}

fn is_registered(class: &str) -> bool {
    CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains_key(&key(class))
}

fn instantiator(class: &str) -> Option<Instantiator> {
    CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class))
        .cloned()
}

fn not_found(class: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!("Class \"{}\" not found", class.trim_start_matches('\\')),
        0,
    )
}

/// `ReflectionClass::isInstantiable()`: a class (not an interface, trait,
/// enum or abstract class) whose constructor, if any, is public.
pub fn is_instantiable(class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    if class.eq_ignore_ascii_case("stdClass") || class.eq_ignore_ascii_case("ArrayObject") {
        return true;
    }
    match class_table::get(class) {
        Some(entry) => {
            entry.kind == ClassKind::Class
                && !entry.source.is_abstract
                && entry
                    .info
                    .constructor()
                    .is_none_or(|c| c.visibility == Visibility::Public)
        }
        None => is_registered(class),
    }
}

/// `(new \ReflectionClass($class))->newInstanceWithoutConstructor()`.
///
/// # Errors
///
/// PHP's `Error` for a class that is not registered.
pub fn new_instance_without_constructor(class: &str) -> Result<Object, Thrown> {
    let class = class.trim_start_matches('\\');
    if class.eq_ignore_ascii_case("stdClass") {
        return Ok(php2rs_compatibility_tools::value::value::new_object(
            php2rs_compatibility_tools::value::object::StdClass::from_array(PhpArray::new()),
        ));
    }
    if class.eq_ignore_ascii_case("ArrayObject") {
        return Ok(php2rs_compatibility_tools::value::value::new_object(
            php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
        ));
    }
    instantiator(class)
        .map(|f| f())
        .ok_or_else(|| not_found(class))
}

/// `(new \ReflectionClass($class))->newInstanceArgs($arguments)`: string
/// keys are named arguments.
///
/// # Errors
///
/// What the constructor throws, PHP's argument errors (`TypeError`,
/// `ArgumentCountError`, `Error` for unknown named parameters), and
/// PHP's `Error` for a class that is not registered.
pub fn new_instance_args(class: &str, arguments: &PhpArray) -> Result<Object, Thrown> {
    if class
        .trim_start_matches('\\')
        .eq_ignore_ascii_case("ArrayObject")
    {
        // `new \ArrayObject($array)`: the storage is the array, or the
        // properties of the object.
        let array = arguments
            .get(&Key::Int(0))
            .or_else(|| arguments.get(&Key::from("array")));
        let storage = match array {
            Some(Value::Array(array)) => array.clone(),
            Some(Value::Object(object)) => object.properties(),
            _ => PhpArray::new(),
        };
        return Ok(php2rs_compatibility_tools::value::value::new_object(
            php2rs_compatibility_tools::value::object::ArrayObject::new(storage),
        ));
    }
    let object = new_instance_without_constructor(class)?;
    let constructor = object
        .class_info()
        .and_then(ClassInfo::constructor)
        .cloned();
    let Some(constructor) = constructor else {
        return Ok(object);
    };
    let positional = arguments.iter().all(|(k, _)| matches!(k, Key::Int(_)));
    let values: Vec<Value> = if positional {
        arguments.values().cloned().collect()
    } else {
        let (fixed, variadic): (Vec<_>, Vec<_>) = constructor
            .parameters
            .iter()
            .partition(|p| p.kind != ParameterKind::Variadic);
        let parameters: Vec<Parameter> = fixed
            .iter()
            .map(|p| Parameter {
                name: p.name.clone(),
                default: match p.kind {
                    ParameterKind::Optional => Some(p.default.clone().unwrap_or(Value::Null)),
                    _ => None,
                },
            })
            .collect();
        let function = format!(
            "{}::__construct",
            php2rs_compatibility_tools::value::reflection::display_class_name(&constructor.class)
        );
        if variadic.is_empty() {
            args::bind(&function, &parameters, arguments)?
        } else {
            // Named arguments past the declared ones go to the variadic
            // parameter: bind the declared ones, keep the rest in order.
            let mut known = PhpArray::new();
            let mut rest = Vec::new();
            for (k, v) in arguments.iter() {
                match k {
                    Key::Str(name)
                        if !parameters
                            .iter()
                            .any(|p| p.name.as_bytes() == name.as_bytes()) =>
                    {
                        rest.push((k.clone(), v.clone()));
                    }
                    _ => known.insert(k.clone(), v.clone()),
                }
            }
            let rest_names: Vec<Key> = rest.iter().map(|(k, _)| k.clone()).collect();
            let mut values = args::bind(&function, &parameters, &known)?;
            values.extend(rest.into_iter().map(|(_, v)| v));
            if !rest_names.is_empty() {
                VARIADIC_NAMES.with(|names| *names.borrow_mut() = Some(rest_names));
            }
            values
        }
    };
    let constructed = construct(&object, &values);
    VARIADIC_NAMES.with(|names| names.borrow_mut().take());
    constructed?;
    Ok(object)
}

thread_local! {
    /// The names of the named arguments a variadic constructor parameter
    /// collects, for [`take_variadic_names`].
    static VARIADIC_NAMES: std::cell::RefCell<Option<Vec<Key>>> =
        const { std::cell::RefCell::new(None) };
}

/// `$object->__construct(...$arguments)` from global scope.
///
/// # Errors
///
/// What the constructor or the check of its arguments throws.
pub fn construct(object: &Object, arguments: &[Value]) -> Result<(), Thrown> {
    if let Some(arguments) = inherited_arguments(object, arguments)
        && let Some(result) = object.call_method("__construct", &arguments)
    {
        return result.map(|_| ());
    }
    engine::call(object, "__construct", arguments).map(|_| ())
}

/// The arguments through the types of a constructor that the object's
/// class inherits: php-value's engine does not know the `parent` of a class
/// that is not the object's own. `None` when the class has its own
/// constructor, or for arguments that do not fit (the engine has the
/// messages).
fn inherited_arguments(object: &Object, arguments: &[Value]) -> Option<Vec<Value>> {
    let class = object.class_info()?;
    let constructor = class.constructor()?;
    if constructor.visibility != Visibility::Public
        || arguments.len() < constructor.number_of_required_parameters()
        || arguments.len() > constructor.parameters.len()
        || constructor
            .parameters
            .iter()
            .any(|p| p.kind == ParameterKind::Variadic)
    {
        return None;
    }
    let depth = class
        .parents
        .iter()
        .position(|parent| parent.eq_ignore_ascii_case(&constructor.class))?;
    let scope = Scope {
        declaring_class: &constructor.class,
        parent_class: class.parents.get(depth + 1).map(String::as_str),
        called_class: &class.name,
    };
    arguments
        .iter()
        .zip(&constructor.parameters)
        .map(|(argument, parameter)| match &parameter.ty {
            Some(ty) => types::coerce(ty, argument, scope).ok(),
            None => Some(argument.clone()),
        })
        .collect()
}

/// The keys PHP gives the last arguments of the constructor that
/// [`new_instance_args`] calls now: named arguments that a variadic
/// parameter collects keep their names (`new C(...['a' => $x])` gives
/// `$args === ['a' => $x]`), and the argument list of a Rust
/// `__construct` has no keys. `None` when no named argument goes to a
/// variadic parameter; the names are for the last arguments, in order.
pub fn take_variadic_names() -> Option<Vec<Key>> {
    VARIADIC_NAMES.with(|names| names.borrow_mut().take())
}

/// `new $class()`.
///
/// # Errors
///
/// What the constructor throws, and PHP's `Error` for a class that is not
/// registered.
pub fn new_instance(class: &str) -> Result<Object, Thrown> {
    new_instance_args(class, &PhpArray::new())
}

/// Whether `value` holds a closure anywhere: PHP's `serialize()` throws
/// on closures ("Serialization of 'Closure' is not allowed").
fn holds_closure(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            object.class() == "Closure" || object.properties().values().any(holds_closure)
        }
        Value::Array(array) => array.values().any(holds_closure),
        _ => false,
    }
}

/// `hash('xxh128', $prefix.serialize($value))`, or `None` where PHP's
/// `serialize()` throws (a closure in the value).
pub fn serialized_hash(prefix: &[u8], value: &Value) -> Option<String> {
    if holds_closure(value) {
        return None;
    }
    let mut data = prefix.to_vec();
    data.extend_from_slice(
        php2rs_compatibility_tools::value::serialize::serialize(value).as_bytes(),
    );
    Some(format!("{:032x}", twox_hash::XxHash3_128::oneshot(&data)))
}

/// `filter_var($value, \FILTER_VALIDATE_BOOL, \FILTER_NULL_ON_FAILURE)`:
/// `None` where PHP gives `null`.
pub fn filter_bool(value: &Value) -> Option<bool> {
    match php2rs_compatibility_tools::value::filter::filter_var(
        value,
        php2rs_compatibility_tools::value::filter::FILTER_VALIDATE_BOOL,
        &Value::Int(php2rs_compatibility_tools::value::filter::FILTER_NULL_ON_FAILURE),
    ) {
        Ok(Value::Bool(b)) => Some(b),
        _ => None,
    }
}

/// `is_numeric($value)`.
pub fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `is_iterable($value)`: an array or a `\Traversable` object.
pub fn is_iterable(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(object) => instance_of(object, "Traversable"),
        _ => false,
    }
}

/// `foreach ($value as $key => $item)` over an array or a `\Traversable`.
///
/// # Errors
///
/// What the iterator throws.
pub fn iterate(value: &Value) -> Result<Vec<(Value, Value)>, Thrown> {
    match value {
        Value::Array(array) => Ok(array
            .iter()
            .map(|(k, v)| (Value::from(k.clone()), v.clone()))
            .collect()),
        Value::Object(object) => object.traverse().unwrap_or_else(|| Ok(Vec::new())),
        _ => Ok(Vec::new()),
    }
}

/// `$array[$key] = $value` for an item of an iterator: "yield from" can
/// restart the numbering of the items, so an integer key that a list
/// already has adds to the list.
pub fn insert_item(array: &mut PhpArray, key: Key, value: Value) {
    if matches!(key, Key::Int(_)) && array.contains_key(&key) && array.is_list() {
        // A list can always take one more item.
        let _ = array.push(value);
    } else {
        array.insert(key, value);
    }
}

/// Reading a PHP array by string key, as `$array['key']` does.
pub trait ArrayExt {
    /// `$array[$key] ?? null`, `None` when the key is missing.
    fn get_str(&self, key: &str) -> Option<&Value>;

    /// `isset($array[$key])`: the key exists and is not null.
    fn isset(&self, key: &str) -> bool;

    /// `unset($array[$key])`.
    fn unset(&mut self, key: &str);
}

impl ArrayExt for PhpArray {
    fn get_str(&self, key: &str) -> Option<&Value> {
        self.get(&Key::from(key))
    }

    fn isset(&self, key: &str) -> bool {
        self.get_str(key).is_some_and(|v| !matches!(v, Value::Null))
    }

    fn unset(&mut self, key: &str) {
        self.remove(&Key::from(key));
    }
}

/// `$context[$key] ?? null` as an option that is not null.
pub fn non_null<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get_str(key).filter(|v| !matches!(v, Value::Null))
}

/// `$context[$key] ?? $default[$key] ?? null`, `None` when both are
/// unset.
pub fn option<'a>(context: &'a PhpArray, default: &'a PhpArray, key: &str) -> Option<&'a Value> {
    non_null(context, key).or_else(|| non_null(default, key))
}

/// `(bool) ($context[$key] ?? $default[$key] ?? $fallback)`.
pub fn flag(context: &PhpArray, default: &PhpArray, key: &str, fallback: bool) -> bool {
    option(context, default, key).map_or(fallback, Value::is_truthy)
}

/// The strings of a PHP array value (`in_array($x, $array, true)` on
/// strings).
pub fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(array) => array
            .values()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `in_array($needle, $array, true)` for a string needle.
pub fn in_array(needle: &str, array: &Value) -> bool {
    match array {
        Value::Array(array) => array
            .values()
            .any(|v| matches!(v, Value::String(s) if s.as_bytes() == needle.as_bytes())),
        _ => false,
    }
}

/// The name of a type that PHP reflects as `ReflectionNamedType`: a
/// named type, or `?T` / `T|null` (which PHP reflects as `T` allowing
/// null); `None` for a union or an intersection.
pub fn named_type(ty: &php2rs_compatibility_tools::value::reflection::Type) -> Option<&str> {
    use php2rs_compatibility_tools::value::reflection::Type;
    match ty {
        Type::Named(name) => Some(name),
        Type::Union(members) if members.len() == 2 => {
            let mut names = members.iter().filter_map(|m| match m {
                Type::Named(n) if n != "null" => Some(n.as_str()),
                _ => None,
            });
            let name = names.next()?;
            members
                .iter()
                .any(|m| matches!(m, Type::Named(n) if n == "null"))
                .then_some(name)
        }
        _ => None,
    }
}

/// A static method's body: the bound arguments.
pub type StaticMethod = Arc<dyn Fn(&[Value]) -> Result<Value, Thrown> + Send + Sync>;

static STATIC_METHODS: LazyLock<RwLock<HashMap<String, StaticMethod>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Registers the body of the static method `class::method` (described in
/// the class table), for [`call_static`].
pub fn register_static_method(class: &str, method: &str, body: StaticMethod) {
    STATIC_METHODS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            format!("{}::{}", key(class), method.to_ascii_lowercase()),
            body,
        );
}

/// `$class::$method(...$arguments)` (`ReflectionMethod::invokeArgs(null,
/// $arguments)`): string keys are named arguments.
///
/// # Errors
///
/// What the method throws, PHP's argument errors, and PHP's `Error` for
/// a method that is not registered.
pub fn call_static(class: &str, method: &str, arguments: &PhpArray) -> Result<Value, Thrown> {
    let body = STATIC_METHODS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&format!("{}::{}", key(class), method.to_ascii_lowercase()))
        .cloned()
        .ok_or_else(|| {
            Thrown::new(
                "Error",
                format!("Call to undefined method {class}::{method}()"),
                0,
            )
        })?;
    let info = class_info(class).and_then(|info| info.get_method(method).cloned());
    let values: Vec<Value> = match info {
        Some(info) if !arguments.iter().all(|(k, _)| matches!(k, Key::Int(_))) => {
            let parameters: Vec<Parameter> = info
                .parameters
                .iter()
                .map(|p| Parameter {
                    name: p.name.clone(),
                    default: (p.kind == ParameterKind::Optional)
                        .then(|| p.default.clone().unwrap_or(Value::Null)),
                })
                .collect();
            args::bind(&format!("{class}::{method}"), &parameters, arguments)?
        }
        _ => arguments.values().cloned().collect(),
    };
    body(&values)
}
