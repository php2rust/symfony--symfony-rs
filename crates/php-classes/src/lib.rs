//! A small PHP class runtime for the ports that work on objects of user
//! classes (symfony/object-mapper, symfony/json-streamer): the declared
//! classes (`class_exists()`, `is_a()`, `new \ReflectionClass($class)`),
//! `newInstanceWithoutConstructor()`, lazy ghosts and proxies, attributes
//! and callables.
//!
//! PHP creates an object of any declared class; Rust needs the code of
//! the class, so a program declares the classes it works with
//! ([`declare`]): their description as PHP reflects it, their attributes
//! and the bodies of their methods ([`UserClass`]).
//!
//! Upstream: none

pub mod callable;
pub mod gmp;
pub mod user_class;
pub mod user_object;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::types::{self, Scope};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, Visibility, display_class_name, engine,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};

pub use self::callable::{Callback, call, call_static, is_callable, register_function};
pub use self::user_class::{
    Attribute, Attributes, Body, CreateDefault, Expr, RustBody, Stmt, This, UserClass,
};
pub use self::user_object::{GhostInitializer, ProxyFactory, UserObject};

/// The declared classes, by lower-case name.
static CLASSES: LazyLock<RwLock<HashMap<String, Arc<UserClass>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn key(name: &str) -> String {
    name.trim_start_matches('\\').to_ascii_lowercase()
}

/// Declares `class` (it replaces a class of the same name).
pub fn declare(class: UserClass) -> Arc<UserClass> {
    let class = Arc::new(class);
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(class.name()), class.clone());
    class
}

/// The declared class `name`.
pub fn class(name: &str) -> Option<Arc<UserClass>> {
    CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(name))
        .cloned()
}

/// `stdClass` as PHP reflects it.
fn std_class() -> ClassInfo {
    let mut info = ClassInfo::new(StdClass::CLASS).internal();
    info.dynamic_properties =
        php2rs_compatibility_tools::value::reflection::DynamicProperties::Internal;
    info
}

fn is_std_class(name: &str) -> bool {
    name.trim_start_matches('\\')
        .eq_ignore_ascii_case(StdClass::CLASS)
}

/// `new \ReflectionClass($name)` of a declared class or `stdClass`.
pub fn class_info(name: &str) -> Option<ClassInfo> {
    if name
        .trim_start_matches('\\')
        .eq_ignore_ascii_case(StdClass::CLASS)
    {
        return Some(std_class());
    }
    class(name).map(|c| c.info.clone())
}

/// `new \ReflectionClass($object)`.
pub fn object_info(object: &Object) -> ClassInfo {
    object
        .class_info()
        .cloned()
        .or_else(|| class_info(object.class()))
        .unwrap_or_else(|| ClassInfo::new(object.class()))
}

/// `class_exists($name)`.
pub fn class_exists(name: &str) -> bool {
    class(name).is_some_and(|c| !c.is_interface)
        || name
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(StdClass::CLASS)
}

/// `is_a($class, $parent, true)` for class names.
pub fn is_a(class: &str, parent: &str) -> bool {
    let class = class.trim_start_matches('\\');
    let parent = parent.trim_start_matches('\\');
    class.eq_ignore_ascii_case(parent) || class_info(class).is_some_and(|info| info.is_a(parent))
}

/// `$object instanceof $class`.
pub fn instance_of(object: &Object, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    object.class().eq_ignore_ascii_case(class)
        || object.instance_of(class)
        || object.class_info().is_some_and(|info| info.is_a(class))
        || is_a(object.class(), class)
}

/// `get_debug_type($object)`.
pub fn debug_type(object: &Object) -> String {
    Value::Object(object.clone()).debug_type()
}

/// `(new \ReflectionClass($class))->newInstanceWithoutConstructor()`.
///
/// # Errors
///
/// `ReflectionException` for a class that is not declared, PHP's `Error`
/// for an abstract one.
pub fn new_instance_without_constructor(name: &str) -> Result<Object, Thrown> {
    if name
        .trim_start_matches('\\')
        .eq_ignore_ascii_case(StdClass::CLASS)
    {
        return Ok(php2rs_compatibility_tools::value::value::new_object(
            StdClass::from_array(PhpArray::new()),
        ));
    }
    let class = declared(name)?;
    Ok(UserObject::instantiate(&class))
}

/// `new $class(...$arguments)`: an object of a declared class, its
/// constructor (if any) run with the arguments.
///
/// # Errors
///
/// As [`new_instance_without_constructor`], and what the constructor
/// throws.
pub fn new_instance(name: &str, arguments: &[Value]) -> Result<Object, Thrown> {
    let object = new_instance_without_constructor(name)?;
    if object
        .class_info()
        .is_some_and(|info| info.constructor().is_some())
    {
        php2rs_compatibility_tools::value::reflection::engine::call(
            &object,
            "__construct",
            arguments,
        )?;
    }
    Ok(object)
}

fn declared(name: &str) -> Result<Arc<UserClass>, Thrown> {
    let Some(class) = class(name) else {
        return Err(Thrown::new(
            "ReflectionException",
            format!("Class \"{name}\" does not exist"),
            -1,
        ));
    };
    if class.is_abstract {
        return Err(Thrown::new(
            "Error",
            format!(
                "Cannot instantiate abstract class {}",
                display_class_name(class.name())
            ),
            0,
        ));
    }
    Ok(class)
}

/// `(new \ReflectionClass($class))->newLazyGhost($initializer)`.
///
/// # Errors
///
/// As [`new_instance_without_constructor`].
pub fn new_lazy_ghost(name: &str, initializer: GhostInitializer) -> Result<Object, Thrown> {
    if is_std_class(name) {
        // `stdClass` has no properties to initialize: it is not lazy.
        return new_instance_without_constructor(name);
    }
    Ok(UserObject::ghost(&declared(name)?, initializer))
}

/// `(new \ReflectionClass($class))->newLazyProxy($factory)`.
///
/// # Errors
///
/// As [`new_instance_without_constructor`].
pub fn new_lazy_proxy(name: &str, factory: ProxyFactory) -> Result<Object, Thrown> {
    Ok(UserObject::proxy(&declared(name)?, factory))
}

/// `(new \ReflectionClass($object))->isUninitializedLazyObject($object)`.
pub fn is_uninitialized_lazy_object(object: &Object) -> bool {
    object
        .downcast_ref::<UserObject>()
        .is_some_and(UserObject::is_uninitialized_lazy)
}

/// `(new \ReflectionClass($object))->initializeLazyObject($object)`.
///
/// # Errors
///
/// What the initializer throws.
pub fn initialize_lazy_object(object: &Object) -> Result<(), Thrown> {
    object
        .downcast_ref::<UserObject>()
        .map_or(Ok(()), UserObject::initialize)
}

/// `clone $object` for an object of a declared class or `stdClass`.
///
/// # Errors
///
/// PHP's `Error` for an object the runtime cannot copy.
pub fn clone_object(object: &Object) -> Result<Object, Thrown> {
    if let Some(user) = object.downcast_ref::<UserObject>() {
        return Ok(user.clone_object());
    }
    if let Some(std) = object.downcast_ref::<StdClass>() {
        return Ok(php2rs_compatibility_tools::value::value::new_object(
            std.clone(),
        ));
    }
    Err(Thrown::new(
        "Error",
        format!(
            "Trying to clone an uncloneable object of class {}",
            object.class()
        ),
        0,
    ))
}

/// Whether PHP can make objects of the class lazy: neither the class nor
/// one of its parents is internal, `stdClass` aside. A parent that is not
/// declared is taken as internal, as a program declares its own classes.
pub fn can_be_lazy(info: &ClassInfo) -> bool {
    std::iter::once(info.name.as_str())
        .chain(info.parents.iter().map(String::as_str))
        .all(|name| is_std_class(name) || class_info(name).is_some_and(|i| !i.internal))
}

/// `$property->isInitialized($object)`, without initializing a lazy
/// object. A virtual property always is.
pub fn is_initialized(object: &Object, property: &str) -> bool {
    if let Some(user) = object.downcast_ref::<UserObject>() {
        return user.raw_store().contains(property)
            || user
                .class()
                .info
                .get_property(property)
                .is_some_and(PropertyInfo::is_virtual);
    }
    object.property_store().map_or_else(
        || {
            object
                .properties()
                .contains_key(&php2rs_compatibility_tools::value::Key::from(property))
        },
        |s| s.contains(property),
    )
}

/// `get_mangled_object_vars($object)` for comparisons: the values of the
/// initialized properties of any visibility, without running hooks or
/// initializing a lazy object.
pub fn object_vars(object: &Object) -> PhpArray {
    if let Some(user) = object.downcast_ref::<UserObject>() {
        return in_declared_order(user, &user.raw_store().to_array());
    }
    object.property_store().map_or_else(
        || object.properties(),
        php2rs_compatibility_tools::value::reflection::PropertyStore::to_array,
    )
}

/// `values` in the order PHP keeps an object's properties: the declared
/// ones in the order of their declaration, a parent's before those a
/// child class adds, whenever they were written, then the dynamic ones.
pub(crate) fn in_declared_order(object: &UserObject, values: &PhpArray) -> PhpArray {
    let info = &object.class.info;
    let mut ordered = PhpArray::new();
    let declared: Vec<&PropertyInfo> = info
        .properties
        .iter()
        .chain(&info.parent_private_properties)
        .collect();
    let mut add = |name: &str| {
        let key = php2rs_compatibility_tools::value::Key::from(name);
        if !ordered.contains_key(&key)
            && let Some(value) = values.get(&key)
        {
            ordered.insert(key, value.clone());
        }
    };
    for ancestor in info.parents.iter().rev() {
        match class(ancestor) {
            Some(ancestor) => {
                for property in &ancestor.info.properties {
                    add(&property.name);
                }
            }
            None => {
                for property in declared.iter().filter(|p| p.class == *ancestor) {
                    add(&property.name);
                }
            }
        }
    }
    for property in declared {
        add(&property.name);
    }
    for (key, value) in values.iter() {
        if !ordered.contains_key(key) {
            ordered.insert(key.clone(), value.clone());
        }
    }
    ordered
}

/// `$object->$name = $value` from global scope. Two cases that the engine
/// does not tell apart are answered here: a declared property that
/// `unset()` took away is written through the class's `__set()`, and the
/// type `parent` of an inherited property is the parent of the class that
/// declares it.
///
/// # Errors
///
/// PHP's `TypeError` or `Error`, or what `__set()` or a hook throws.
pub fn write_property(object: &Object, name: &str, value: Value) -> Result<(), Thrown> {
    object.initialize_lazy()?;
    let Some(property) = object
        .class_info()
        .and_then(|info| info.get_property(name))
        .filter(|property| is_public(property))
    else {
        return engine::write_property(object, name, value);
    };
    if object
        .property_store()
        .is_some_and(|store| store.was_unset(name))
        && method_exists(object, "__set")
    {
        return engine::call(object, "__set", &[Value::string(name), value]).map(drop);
    }
    let resolved = property
        .ty
        .as_ref()
        .filter(|_| !property.class.eq_ignore_ascii_case(object.class()))
        .and_then(|ty| Some((ty, class(&property.class)?.info.parent()?.to_owned())))
        .and_then(|(ty, parent)| {
            let scope = Scope {
                declaring_class: &property.class,
                parent_class: Some(&parent),
                called_class: object.class(),
            };
            // only an object can be of the type `parent`
            matches!(value, Value::Object(_))
                .then(|| types::check_strict(ty, &value, scope).ok())
                .flatten()
        });
    match engine::write_property(object, name, value) {
        Err(thrown)
            if thrown.class == "TypeError"
                && thrown.message.as_bytes().starts_with(b"Cannot assign") =>
        {
            match (resolved, object.property_store()) {
                (Some(value), Some(store)) if !property.hooks.has_set() => {
                    store.set(name, value);
                    Ok(())
                }
                _ => Err(thrown),
            }
        }
        written => written,
    }
}

/// `ReflectionProperty::getRawValue()`: the stored value of a property of
/// any visibility, without running its hooks. `None` when it is not
/// initialized.
pub fn raw_value(object: &Object, property: &str) -> Option<Value> {
    if let Some(user) = object.downcast_ref::<UserObject>() {
        return user.raw_store().get(property);
    }
    object_vars(object)
        .get(&php2rs_compatibility_tools::value::Key::from(property))
        .cloned()
}

/// `ReflectionParameter::isPromoted()` for the parameter `name` of the
/// constructor that `class` declares.
pub fn is_promoted(class: &str, name: &str) -> bool {
    self::class(class).is_some_and(|c| c.promotes(name))
}

/// What makes the default of the parameter `name` of the constructor that
/// `class` declares, when the default holds a new object.
pub fn created_default(class: &str, name: &str) -> Option<CreateDefault> {
    self::class(class)?.creates_default(name).cloned()
}

/// `$object->$method(...$arguments, ...$named)` where a variadic parameter
/// collects the named arguments.
///
/// # Errors
///
/// What the method throws, and PHP's `Error` when the object's methods are
/// not of a declared class (its named arguments have no parameter).
pub fn call_with_names(
    object: &Object,
    method: &str,
    arguments: &[Value],
    named: &[(String, Value)],
) -> Result<Value, Thrown> {
    if let Some((name, _)) = named.first() {
        let Some(user) = object.downcast_ref::<UserObject>() else {
            return Err(Thrown::new(
                "Error",
                format!("Unknown named parameter ${name}"),
                0,
            ));
        };
        user.name_arguments(named.iter().map(|(n, _)| n.clone()).collect());
    }
    let arguments: Vec<Value> = arguments
        .iter()
        .chain(named.iter().map(|(_, value)| value))
        .cloned()
        .collect();
    let result =
        php2rs_compatibility_tools::value::reflection::engine::call(object, method, &arguments);
    if let Some(user) = object.downcast_ref::<UserObject>() {
        // The call can fail before the method takes the names.
        user.name_arguments(Vec::new());
    }
    result
}

/// `method_exists($object, $method)`.
pub fn method_exists(object: &Object, method: &str) -> bool {
    object.class_info().map_or_else(
        || {
            object
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case(method))
        },
        |info| info.has_method(method),
    )
}

/// `$refl->getParentClass()`.
pub fn parent_info(info: &ClassInfo) -> Option<ClassInfo> {
    let parent = info.parent()?;
    Some(class_info(parent).unwrap_or_else(|| ClassInfo::new(parent)))
}

/// `$refl->getProperties()` of `info`: its own properties (all
/// visibilities) and the non-private ones it inherits.
pub fn properties(info: &ClassInfo) -> Vec<PropertyInfo> {
    info.properties.clone()
}

/// `$refl->hasProperty($name)` then `$refl->getProperty($name)`.
pub fn property(info: &ClassInfo, name: &str) -> Option<PropertyInfo> {
    info.get_property(name).cloned()
}

/// `ReflectionProperty::getAttributes()`: the attributes of the property
/// as the class that declares it declares them.
pub fn property_attributes(property: &PropertyInfo) -> Vec<Attribute> {
    class(&property.class).map_or_else(Vec::new, |c| c.attributes.property(&property.name).to_vec())
}

/// `ReflectionClass::getAttributes()`.
pub fn class_attributes(name: &str) -> Vec<Attribute> {
    class(name).map_or_else(Vec::new, |c| c.attributes.class.clone())
}

/// `ReflectionMethod::getAttributes()` of `$class::$method`.
pub fn method_attributes(name: &str, method: &str) -> Vec<Attribute> {
    let Some(class) = class(name) else {
        return Vec::new();
    };
    let declaring = class
        .info
        .get_method(method)
        .map_or_else(|| class.name().to_owned(), |m| m.class.clone());
    self::class(&declaring).map_or_else(Vec::new, |c| c.attributes.method(method).to_vec())
}

/// Whether the property is public.
pub fn is_public(property: &PropertyInfo) -> bool {
    property.visibility == Visibility::Public
}

/// The cases of the declared enums, by lower-case class name.
static ENUMS: LazyLock<RwLock<HashMap<String, Vec<Object>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares the cases of `enum $class` in declaration order, each with its
/// backing value for a backed enum. Gives back the case objects (PHP's
/// singletons): [`enum_cases`] and [`enum_from`] answer these same
/// objects.
pub fn declare_enum(class: &str, cases: &[(String, Option<Value>)]) -> Vec<Object> {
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

/// `$class::cases()` of a declared enum.
pub fn enum_cases(class: &str) -> Option<Vec<Object>> {
    ENUMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key(class))
        .cloned()
}

/// `$class::from($value)` of a declared backed enum, in PHP's coercive
/// mode.
///
/// # Errors
///
/// PHP's `ValueError` for a value no case has, `TypeError` for a value of
/// the wrong type, `Error` for a class that is not a declared backed enum.
pub fn enum_from(class: &str, value: &Value) -> Result<Object, Thrown> {
    let not_enum = || {
        Thrown::new(
            "Error",
            format!(
                "Call to undefined method {}::from()",
                display_class_name(class)
            ),
            0,
        )
    };
    let cases = enum_cases(class).ok_or_else(not_enum)?;
    let name = cases
        .first()
        .map_or_else(|| class.to_owned(), |c| c.class().to_owned());
    match php2rs_compatibility_tools::value::object::backed_enum_from(&name, &cases, value) {
        Some(Ok(case)) => Ok(case),
        Some(Err(error)) => Err(match error {
            php2rs_compatibility_tools::value::object::EnumFromError::TypeError(message) => {
                Thrown::new("TypeError", message, 0)
            }
            php2rs_compatibility_tools::value::object::EnumFromError::ValueError(message) => {
                Thrown::new("ValueError", message, 0)
            }
        }),
        None => Err(not_enum()),
    }
}
