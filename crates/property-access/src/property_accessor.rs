//! Port of Symfony\Component\PropertyAccess\PropertyAccessor.php
//!
//! PHP walks a path with "zvals": arrays that hold a value and, when the
//! value is written back, a PHP reference to where it came from. Rust has
//! no references into PHP values, so a [`Zval`] keeps a [`Ref`] that names
//! the place instead: the root variable or an object's property, and the
//! array keys below it. Writing through a `Ref` changes that place, as
//! writing through the PHP reference does.
//!
//! Upstream's `IS_REF_CHAINED` flag is not kept: `setValue()` stops at the
//! first write through a reference (its `$overwrite` turns false) or at an
//! object, so the flag never changes what is written.
//!
//! PHP tells a `TypeError` raised where the accessor calls a method or
//! assigns a property from one raised deeper by the file in its trace.
//! Here the engine ([`php2rs_compatibility_tools::value::reflection::engine`]) marks the errors
//! it raises at a call boundary with the method's name, and an assignment
//! the accessor makes to a declared property is the accessor's own.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyAccessor.php PropertyAccessorInterface.php

use std::borrow::Cow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use indexmap::IndexMap;
use php2rs_compatibility_tools::date::object::{self, date_of};
use php2rs_compatibility_tools::value::datetime::{DateTime, DateTimeImmutable};
use php2rs_compatibility_tools::value::object::{ArrayObject, is_instance};
use php2rs_compatibility_tools::value::reflection::types::{Scope, coerce};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, DynamicProperties, MethodInfo, ParameterKind, PropertyInfo, Visibility,
    display_class_name, engine,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use symfony_cache::NullAdapter;
use symfony_property_info::extractor::reflection_extractor::{self, ReflectionExtractor};
use symfony_property_info::{
    Context, PropertyReadInfo, PropertyReadInfoExtractor, PropertyWriteInfo,
    PropertyWriteInfoExtractor, ReadType, WriteType,
};

use crate::cache::{self, CachePool};
use crate::exception::{Class, Error};
use crate::php;
use crate::property_path::{PropertyPath, PropertyPathInterface};
use crate::property_path_builder::PathArg;

/// `PropertyAccessor::DISALLOW_MAGIC_METHODS`: allow none of the magic
/// methods.
pub const DISALLOW_MAGIC_METHODS: i64 = reflection_extractor::DISALLOW_MAGIC_METHODS;
/// `PropertyAccessor::MAGIC_GET`: allow `__get`.
pub const MAGIC_GET: i64 = reflection_extractor::ALLOW_MAGIC_GET;
/// `PropertyAccessor::MAGIC_SET`: allow `__set`.
pub const MAGIC_SET: i64 = reflection_extractor::ALLOW_MAGIC_SET;
/// `PropertyAccessor::MAGIC_CALL`: allow `__call`.
pub const MAGIC_CALL: i64 = reflection_extractor::ALLOW_MAGIC_CALL;

/// `PropertyAccessor::DO_NOT_THROW`.
pub const DO_NOT_THROW: i64 = 0;
/// `PropertyAccessor::THROW_ON_INVALID_INDEX`.
pub const THROW_ON_INVALID_INDEX: i64 = 1;
/// `PropertyAccessor::THROW_ON_INVALID_PROPERTY_PATH`.
pub const THROW_ON_INVALID_PROPERTY_PATH: i64 = 2;

const CACHE_PREFIX_READ: &str = "r";
const CACHE_PREFIX_WRITE: &str = "w";

/// `PropertyAccessorInterface`: reads and writes values of an object
/// graph or array at a property path.
pub trait PropertyAccessorInterface {
    /// `setValue(&$objectOrArray, $propertyPath, $value)`.
    fn set_value(
        &self,
        object_or_array: &mut Value,
        property_path: PathArg<'_>,
        value: Value,
    ) -> Result<(), Error>;

    /// `getValue($objectOrArray, $propertyPath)`.
    fn get_value(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<Value, Error>;

    /// `isWritable($objectOrArray, $propertyPath)`.
    fn is_writable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, Error>;

    /// `isReadable($objectOrArray, $propertyPath)`.
    fn is_readable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, Error>;

    /// `PropertyAccessor::class === $this::class`: whether the accessor is
    /// the component's own, not a decorated or another one.
    fn is_property_accessor(&self) -> bool {
        false
    }
}

/// A shared accessor reads and writes as the accessor it holds.
impl<T: PropertyAccessorInterface + ?Sized> PropertyAccessorInterface for Arc<T> {
    fn set_value(
        &self,
        object_or_array: &mut Value,
        property_path: PathArg<'_>,
        value: Value,
    ) -> Result<(), Error> {
        (**self).set_value(object_or_array, property_path, value)
    }

    fn get_value(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<Value, Error> {
        (**self).get_value(object_or_array, property_path)
    }

    fn is_writable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, Error> {
        (**self).is_writable(object_or_array, property_path)
    }

    fn is_readable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, Error> {
        (**self).is_readable(object_or_array, property_path)
    }

    fn is_property_accessor(&self) -> bool {
        (**self).is_property_accessor()
    }
}

/// Where a value read along a path lives, for writing it back.
#[derive(Debug, Clone)]
enum Ref {
    /// The root variable (`&$objectOrArray`), at these array keys.
    Root(Vec<Key>),
    /// An object's property (`&$object->$name`), at these array keys.
    Property {
        object: Object,
        name: String,
        keys: Vec<Key>,
    },
    /// An object: objects are handles, so the value is its own reference.
    Object(Object),
}

impl Ref {
    /// `&$ref[$key]`.
    fn child(&self, key: Key) -> Option<Self> {
        match self {
            Self::Root(keys) => {
                let mut keys = keys.clone();
                keys.push(key);
                Some(Self::Root(keys))
            }
            Self::Property { object, name, keys } => {
                let mut keys = keys.clone();
                keys.push(key);
                Some(Self::Property {
                    object: object.clone(),
                    name: name.clone(),
                    keys,
                })
            }
            Self::Object(_) => None,
        }
    }
}

/// A value read along a path, with the place it came from when it is
/// read to be written back.
#[derive(Debug, Clone)]
struct Zval {
    value: Value,
    reference: Option<Ref>,
}

impl Zval {
    const fn new(value: Value) -> Self {
        Self {
            value,
            reference: None,
        }
    }

    /// `isset($zval[self::REF])`.
    const fn has_ref(&self) -> bool {
        self.reference.is_some()
    }
}

/// An error, or a `TypeError` the engine raised where the accessor called
/// a method or assigned a property (PHP: its trace starts in this file).
#[derive(Debug)]
enum Fail {
    Error(Error),
    Direct(Thrown),
}

impl From<Error> for Fail {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}

impl From<Thrown> for Fail {
    fn from(thrown: Thrown) -> Self {
        Self::Error(Error::php(thrown))
    }
}

impl Fail {
    fn into_error(self) -> Error {
        match self {
            Self::Error(error) => error,
            Self::Direct(thrown) => Error::php(thrown),
        }
    }

    /// `catch (\TypeError $e)`.
    fn is_type_error(&self) -> bool {
        match self {
            Self::Direct(_) => true,
            Self::Error(error) => {
                matches!(&error.class, Class::Php(thrown) if is_a_throwable(thrown, "TypeError"))
            }
        }
    }
}

fn is_a_throwable(thrown: &Thrown, class: &str) -> bool {
    php::throwable_ancestry(&thrown.class).contains(&class)
}

/// `$object instanceof \ArrayAccess`.
fn is_array_access(object: &Object) -> bool {
    is_instance(&**object, "ArrayAccess")
}

/// `$value instanceof \Traversable`.
fn is_traversable(value: &Value) -> bool {
    matches!(value, Value::Object(o) if is_instance(&**o, "Traversable"))
}

/// `$object instanceof \stdClass`.
fn is_std_class(object: &Object) -> bool {
    is_instance(&**object, "stdClass")
}

/// `is_iterable($value)`.
fn is_iterable(value: &Value) -> bool {
    matches!(value, Value::Array(_)) || is_traversable(value)
}

/// `iterator_to_array($object)`.
fn iterator_to_array(object: &Object) -> Result<PhpArray, Error> {
    let mut array = PhpArray::new();
    for (key, value) in traverse(object)? {
        array.insert(Key::from_value(&key).unwrap_or(Key::Int(0)), value);
    }
    Ok(array)
}

/// The key and value pairs of `foreach ($object as $key => $value)`.
fn traverse(object: &Object) -> Result<Vec<(Value, Value)>, Error> {
    match object.traverse() {
        Some(pairs) => Ok(pairs?),
        None => Ok(Vec::new()),
    }
}

/// The values of `foreach ($iterable as $value)`.
fn iterable_values(value: &Value) -> Result<Vec<Value>, Error> {
    match value {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Object(object) => Ok(traverse(object)?.into_iter().map(|(_, v)| v).collect()),
        _ => Ok(Vec::new()),
    }
}

/// `in_array($needle, $haystack, true)`.
fn in_array(needle: &Value, haystack: &PhpArray) -> bool {
    haystack.values().any(|v| v.identical(needle))
}

fn php_error(message: &str) -> Error {
    Error::php(Thrown::new("Error", message, 0))
}

/// `$container[$index] = $value`.
fn set_index(container: &mut Value, index: &str, value: Value) -> Result<(), Error> {
    match container {
        Value::Array(array) => {
            array.insert(Key::from(index), value);
            Ok(())
        }
        Value::Null => {
            let mut array = PhpArray::new();
            array.insert(Key::from(index), value);
            *container = Value::Array(array);
            Ok(())
        }
        Value::Object(object) => match object.offset_set(Some(&Value::string(index)), value) {
            Some(result) => Ok(result?),
            None => Err(php_error(&format!(
                "Cannot use object of type {} as array",
                container.debug_type()
            ))),
        },
        _ => Err(php_error("Cannot use a scalar value as an array")),
    }
}

/// The element of `value` at `keys`, made an array where it is not one
/// (the place a PHP reference into the array points at).
fn slot<'a>(mut slot: &'a mut Value, keys: &[Key]) -> Result<&'a mut Value, Error> {
    for key in keys {
        if !matches!(slot, Value::Array(_)) {
            *slot = Value::Array(PhpArray::new());
        }
        let next = match slot {
            Value::Array(array) => {
                if !array.contains_key(key) {
                    array.insert(key.clone(), Value::Null);
                }
                array.get_mut(key)
            }
            _ => None,
        };
        match next {
            Some(next) => slot = next,
            None => return Err(php_error("Cannot use a scalar value as an array")),
        }
    }
    Ok(slot)
}

/// Writes through a reference: `$ref[$index] = $value`, or `$ref =
/// $value` without an index.
fn assign(
    root: Option<&mut Value>,
    reference: &Ref,
    index: Option<&str>,
    value: Value,
) -> Result<(), Error> {
    let put = |target: &mut Value, value: Value| {
        if let Some(index) = index {
            return set_index(target, index, value);
        }
        *target = value;
        Ok(())
    };
    match reference {
        Ref::Root(keys) => match root {
            Some(root) => put(slot(root, keys)?, value),
            None => Ok(()),
        },
        Ref::Property { object, name, keys } => {
            let mut current = match object.property_store() {
                Some(store) => store.get(name).unwrap_or_default(),
                None => engine::read_property(object, name)?,
            };
            put(slot(&mut current, keys)?, value)?;
            match object.property_store() {
                Some(store) => store.set(name, current),
                None => symfony_php_classes::write_property(object, name, current)?,
            }
            Ok(())
        }
        Ref::Object(object) => match index {
            Some(index) => set_index(&mut Value::Object(object.clone()), index, value),
            None => Ok(()),
        },
    }
}

/// The object's class description: its own, or one made from its class
/// name and public methods for an object that has none.
fn class_of(object: &Object) -> Cow<'_, ClassInfo> {
    if let Some(info) = object.class_info() {
        return Cow::Borrowed(info);
    }
    // an object that does not carry its class (a Doctrine entity): the
    // class as declared
    if let Some(entry) = symfony_type_info::class_table::get(object.class()) {
        return Cow::Owned(entry.info.clone());
    }
    let mut info = ClassInfo::new(object.class()).internal();
    for method in object.methods() {
        info = info.method(MethodInfo::new(&method));
    }
    Cow::Owned(info)
}

/// `str_replace('\\', '.', $class)`.
fn cache_class(class: &str) -> String {
    class.replace('\\', ".")
}

/// The arguments of a call as PHP passes them to `method` of `class`:
/// coerced to the declared types, or the `TypeError` of the call's
/// boundary.
fn declared_arguments(
    class: &ClassInfo,
    method: &MethodInfo,
    arguments: &[Value],
) -> Result<Vec<Value>, Thrown> {
    let declaring_class = if method.class.is_empty() {
        class.name.as_str()
    } else {
        method.class.as_str()
    };
    let scope = Scope {
        declaring_class,
        parent_class: if declaring_class == class.name {
            class.parent()
        } else {
            None
        },
        called_class: &class.name,
    };
    let variadic = method
        .parameters
        .last()
        .filter(|parameter| parameter.kind == ParameterKind::Variadic);
    let mut passed = Vec::with_capacity(arguments.len());
    for (index, argument) in arguments.iter().enumerate() {
        let parameter = method.parameters.get(index).or(variadic);
        let Some((parameter, ty)) = parameter.and_then(|p| Some((p, p.ty.as_ref()?))) else {
            passed.push(argument.clone());
            continue;
        };
        passed.push(match coerce(ty, argument, scope) {
            Ok(value) => value,
            Err(Ok(thrown)) => return Err(thrown),
            Err(Err(_)) => {
                let mut frame = PhpArray::new();
                frame.insert("function", Value::from(method.name.as_str()));
                frame.insert("class", Value::from(declaring_class));
                frame.insert("type", Value::from("->"));
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::{}(): Argument #{} (${}) must be of type {}, {} given",
                        display_class_name(declaring_class),
                        method.name,
                        index + 1,
                        parameter.name,
                        ty.for_messages(scope),
                        argument.value_name()
                    ),
                    0,
                )
                .with_property("trace", Value::Array(PhpArray::list([Value::Array(frame)]))));
            }
        });
    }
    Ok(passed)
}

/// `$object->$name(...$arguments)`, with a `TypeError` at the call's
/// boundary marked as the accessor's own.
fn call(object: &Object, name: &str, arguments: &[Value]) -> Result<Value, Fail> {
    let result = if object.class_info().is_none()
        && let Some(entry) = symfony_type_info::class_table::get(object.class())
        && let Some(method) = entry.info.get_method(name)
    {
        // an object that does not carry its class (a Doctrine entity)
        // takes the arguments as its class declares them
        declared_arguments(&entry.info, method, arguments)
            .and_then(|arguments| engine::call(object, name, &arguments))
    } else {
        engine::call(object, name, arguments)
    };
    result.map_err(|thrown| {
        let own = is_a_throwable(&thrown, "TypeError")
            && engine::boundary_frame(&thrown).is_some_and(|(f, _)| f.eq_ignore_ascii_case(name));
        if own {
            Fail::Direct(thrown)
        } else {
            Fail::from(thrown)
        }
    })
}

/// `$object->$name = $value` for the objects of a crate that keep their
/// properties themselves (Doctrine's entities): `None` for an object
/// that is not one of them, or a property it does not declare. A
/// `TypeError` it gives is the assignment's own (a value the declared
/// type refuses).
pub type PropertyWriter = fn(&Object, &str, &Value) -> Option<Result<(), Thrown>>;

/// The writers [`register_property_writer`] registered.
static PROPERTY_WRITERS: std::sync::RwLock<Vec<PropertyWriter>> =
    std::sync::RwLock::new(Vec::new());

/// Registers a writer of public properties (once), for the objects that
/// neither describe their class nor keep a property store.
pub fn register_property_writer(writer: PropertyWriter) {
    let mut writers = PROPERTY_WRITERS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !writers
        .iter()
        .any(|known| std::ptr::fn_addr_eq(*known, writer))
    {
        writers.push(writer);
    }
}

/// `$object->$name = $value`, with the `TypeError` of an assignment to a
/// declared property marked as the accessor's own.
fn assign_property(object: &Object, name: &str, value: Value) -> Result<(), Fail> {
    if object.class_info().is_none() && object.property_store().is_none() {
        let writers = PROPERTY_WRITERS
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(result) = writers
            .iter()
            .find_map(|writer| writer(object, name, &value))
        {
            return result.map_err(|thrown| {
                if is_a_throwable(&thrown, "TypeError") {
                    Fail::Direct(thrown)
                } else {
                    Fail::from(thrown)
                }
            });
        }
    }
    symfony_php_classes::write_property(object, name, value).map_err(|thrown| {
        let own = is_a_throwable(&thrown, "TypeError")
            && object
                .class_info()
                .and_then(|class| class.get_property(name))
                .is_some_and(|p| p.visibility == Visibility::Public && !p.hooks.has_set());
        if own {
            Fail::Direct(thrown)
        } else {
            Fail::from(thrown)
        }
    })
}

/// A message without the end of the name of an anonymous class (a NUL
/// byte and where the class is declared): `(?:\0.*)?::`.
fn without_anonymous_path(message: &str) -> Cow<'_, str> {
    let path = message
        .find('\0')
        .and_then(|start| Some(start..start + message[start..].rfind("::")?));
    match path {
        Some(path) => {
            let mut message = message.to_owned();
            message.replace_range(path, "");
            Cow::Owned(message)
        }
        None => Cow::Borrowed(message),
    }
}

/// `preg_match('/^(?:\S+(?:\0.*)?::\S+|\S+@anonymous)\(\): Argument #\d+ \(\$\S+\) must be of type
/// (\S+), (\S+) given/', $message)`: (expected, actual).
fn argument_type_error(message: &str) -> Option<(&str, &str)> {
    let tokens: Vec<&str> = message.split(' ').collect();
    let [
        function,
        "Argument",
        number,
        parameter,
        "must",
        "be",
        "of",
        "type",
        expected,
        actual,
        given,
        ..,
    ] = tokens.as_slice()
    else {
        return None;
    };
    let function_ok = function.strip_suffix("():").is_some_and(|f| {
        f.split_once("::")
            .is_some_and(|(class, method)| !class.is_empty() && !method.is_empty())
            || f.strip_suffix("@anonymous").is_some_and(|f| !f.is_empty())
    }) && !function.contains(char::is_whitespace);
    let number_ok = number
        .strip_prefix('#')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let parameter_ok = parameter
        .strip_prefix("($")
        .and_then(|p| p.strip_suffix(')'))
        .is_some_and(|p| !p.is_empty());
    let expected = expected.strip_suffix(',').filter(|e| !e.is_empty())?;
    let given_ok = given.starts_with("given");
    (function_ok && number_ok && parameter_ok && given_ok && !actual.is_empty())
        .then_some((expected, *actual))
}

/// `preg_match('/^Cannot assign (\S+) to property \S+(?:\0.*)?::\$\S+ of type
/// (\S+)$/', $message)`: (expected, actual).
fn assignment_type_error(message: &str) -> Option<(&str, &str)> {
    let tokens: Vec<&str> = message.split(' ').collect();
    let [
        "Cannot",
        "assign",
        actual,
        "to",
        "property",
        property,
        "of",
        "type",
        expected,
    ] = tokens.as_slice()
    else {
        return None;
    };
    let property_ok = property
        .split_once("::$")
        .is_some_and(|(class, name)| !class.is_empty() && !name.is_empty());
    (property_ok && !actual.is_empty() && !expected.is_empty()).then_some((expected, *actual))
}

/// `throwInvalidArgumentException()`: the `InvalidTypeException` for a
/// `TypeError` the accessor's own call or assignment raised, or the error
/// as it was.
fn invalid_argument(fail: Fail, property_path: &str) -> Error {
    let thrown = match fail {
        Fail::Error(error) => return error,
        Fail::Direct(thrown) => thrown,
    };
    let message = thrown.message.to_string_lossy();
    let message = without_anonymous_path(&message);
    let types = argument_type_error(&message)
        .or_else(|| assignment_type_error(&message))
        .map(|(expected, actual)| (expected.to_owned(), actual.to_owned()));
    match types {
        Some((expected, actual)) => {
            Error::invalid_type(&expected, &actual, property_path, Some(Error::php(thrown)))
        }
        None => Error::php(thrown),
    }
}

/// `preg_match('/Return value (?:of .*::\w+\(\) )?must be of (?:the )?type
/// (\w+), null returned$/', $message)`: the type.
fn null_return_type(message: &str) -> Option<&str> {
    let start = message.find("Return value ")?;
    let rest = message[start..].strip_suffix(", null returned")?;
    let ty = rest.rsplit(' ').next()?;
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !word(ty) {
        return None;
    }
    let before = rest[..rest.len() - ty.len()].trim_end();
    let before = before.strip_suffix(" the").unwrap_or(before);
    before.ends_with("must be of type").then_some(ty)
}

/// `preg_match('/^Typed property ([\w\\\\@]+)(?:\0.*)?::\$(\w+) must not be
/// accessed before initialization$/', ...)` or the "by reference"
/// message: (class, property).
fn uninitialized_property(message: &str) -> Option<(&str, &str)> {
    let rest = message
        .strip_prefix("Typed property ")
        .and_then(|r| r.strip_suffix(" must not be accessed before initialization"))
        .or_else(|| {
            message
                .strip_prefix("Cannot access uninitialized non-nullable property ")
                .and_then(|r| r.strip_suffix(" by reference"))
        })?;
    let (class, property) = rest.split_once("::$")?;
    let class_ok = !class.is_empty()
        && class
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'\\' || b == b'@');
    let property_ok = !property.is_empty()
        && property
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    (class_ok && property_ok).then_some((class, property))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A path to walk: one the caller gave or one the accessor parsed.
enum PathRef<'a> {
    Given(&'a dyn PropertyPathInterface),
    Parsed(Arc<PropertyPath>),
}

impl PathRef<'_> {
    fn get(&self) -> &dyn PropertyPathInterface {
        match self {
            Self::Given(path) => *path,
            Self::Parsed(path) => &**path,
        }
    }
}

fn length_of(path: &dyn PropertyPathInterface) -> i64 {
    i64::try_from(path.get_length()).unwrap_or(i64::MAX)
}

/// A cache of the accessor. It keeps the newest entries, so that memory
/// does not leak if there are many keys.
#[derive(Debug)]
struct Cache<V>(IndexMap<String, V>);

impl<V> Default for Cache<V> {
    fn default() -> Self {
        Self(IndexMap::new())
    }
}

impl<V: Clone> Cache<V> {
    fn get(&self, key: &str) -> Option<V> {
        self.0.get(key).cloned()
    }

    fn insert(&mut self, key: String, value: V) {
        if self.0.len() > 1000 {
            self.0.drain(..500);
        }
        self.0.insert(key, value);
    }
}

/// `method_exists($object, $method)` for a magic method the flags allow:
/// whether PHP calls it for a static property used from an instance.
fn has_magic_method(flags: i64, flag: i64, class: &ClassInfo, method: &str) -> bool {
    flags & flag != 0 && class.has_method(method)
}

/// `hasArrayAsProps()`: whether properties are read and written as array
/// keys, so a static property doesn't get in the way.
fn has_array_as_props(object: &Object) -> bool {
    (is_instance(&**object, "ArrayObject") || is_instance(&**object, "ArrayIterator"))
        && matches!(
            engine::call(object, "getFlags", &[]),
            Ok(Value::Int(flags)) if flags & ArrayObject::ARRAY_AS_PROPS != 0
        )
}

/// `isInitializedReadonlyProperty()`: whether the property is readonly and
/// already initialized, so that it cannot be written anymore.
fn is_initialized_readonly_property(object: &Object, class: &ClassInfo, property: &str) -> bool {
    class
        .get_property(property)
        .is_some_and(PropertyInfo::is_readonly)
        && engine::in_array_cast(object, property)
}

/// `isReferenceable()`: whether an array held by a property can be modified
/// through a reference from outside the class. A `get` hook that returns by
/// reference (`&get`) has no counterpart in a [`PropertyInfo`], so a
/// property with hooks is never referenceable here.
fn is_referenceable(class: &ClassInfo, name: &str) -> bool {
    class.get_property(name).is_none_or(|property| {
        !property.hooks.has_get()
            && !property.hooks.has_set()
            && !property.is_readonly()
            && !property.is_private_set()
            && !property.is_protected_set()
    })
}

/// `isPersistable()`: whether the info found for a property, with the
/// methods it uses, can be persisted in the cache pool.
///
/// Magic methods accept any name, and a method can be found through many
/// spellings of its name. Persisting all of them would let the pool grow
/// with the input.
fn is_persistable(class: &ClassInfo, property: &str, methods: &[&str]) -> bool {
    if class.has_property(property) {
        return true;
    }
    // camelCase or snake_case only, since extractors also accept extra underscores and spaces
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || !b.is_ascii())
    };
    let snake_case =
        || !property.bytes().any(|b| b.is_ascii_uppercase()) && property.split('_').all(is_word);
    !methods.is_empty()
        && (is_word(property) || snake_case())
        && methods
            .iter()
            .all(|name| class.get_method(name).is_some_and(|m| m.name == *name))
}

/// The methods a write info uses, for [`is_persistable`].
fn mutator_methods(mutator: &PropertyWriteInfo) -> Result<Vec<&str>, Thrown> {
    Ok(match mutator.get_type() {
        WriteType::Method => vec![mutator.get_name()?],
        WriteType::AdderAndRemover => vec![
            mutator.get_adder_info()?.get_name()?,
            mutator.get_remover_info()?.get_name()?,
        ],
        _ => Vec::new(),
    })
}

/// Default implementation of [`PropertyAccessorInterface`].
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's flags, kept as its fields"
)]
pub struct PropertyAccessor {
    magic_methods_flags: i64,
    ignore_invalid_indices: bool,
    ignore_invalid_property: bool,
    cache_item_pool: Option<Arc<dyn CachePool>>,
    property_path_cache: Mutex<Cache<Arc<PropertyPath>>>,
    read_info_extractor: Arc<dyn PropertyReadInfoExtractor>,
    write_info_extractor: Arc<dyn PropertyWriteInfoExtractor>,
    read_property_cache: Mutex<Cache<Option<PropertyReadInfo>>>,
    write_property_cache: Mutex<Cache<PropertyWriteInfo>>,
    wildcard_reads: bool,
}

impl std::fmt::Debug for PropertyAccessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyAccessor")
            .field("magic_methods_flags", &self.magic_methods_flags)
            .field("ignore_invalid_indices", &self.ignore_invalid_indices)
            .field("ignore_invalid_property", &self.ignore_invalid_property)
            .finish_non_exhaustive()
    }
}

impl Default for PropertyAccessor {
    /// `new PropertyAccessor()`.
    fn default() -> Self {
        Self::new(
            MAGIC_GET | MAGIC_SET,
            THROW_ON_INVALID_PROPERTY_PATH,
            None,
            None,
            None,
        )
    }
}

impl PropertyAccessor {
    /// `new PropertyAccessor($magicMethodsFlags, $throw, $cacheItemPool,
    /// $readInfoExtractor, $writeInfoExtractor)`. Application code uses
    /// [`crate::PropertyAccess::create_property_accessor`] instead.
    pub fn new(
        magic_methods_flags: i64,
        throw: i64,
        cache_item_pool: Option<Arc<dyn CachePool>>,
        read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
        write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
    ) -> Self {
        let extractor = |mutator_prefixes: &[&str]| {
            ReflectionExtractor::new(
                Some(mutator_prefixes.iter().map(|p| (*p).to_owned()).collect()),
                None,
                None,
                false,
                reflection_extractor::ALLOW_PUBLIC,
                None,
                MAGIC_GET | MAGIC_SET,
            )
        };
        Self {
            magic_methods_flags,
            ignore_invalid_indices: throw & THROW_ON_INVALID_INDEX == 0,
            // Replace the NullAdapter by no pool.
            cache_item_pool: cache_item_pool.filter(|pool| !pool.is_null_adapter()),
            ignore_invalid_property: throw & THROW_ON_INVALID_PROPERTY_PATH == 0,
            property_path_cache: Mutex::default(),
            read_info_extractor: read_info_extractor.unwrap_or_else(|| Arc::new(extractor(&[]))),
            write_info_extractor: write_info_extractor
                .unwrap_or_else(|| Arc::new(extractor(&["set"]))),
            read_property_cache: Mutex::default(),
            write_property_cache: Mutex::default(),
            wildcard_reads: false,
        }
    }

    /// The `$wildcardReads` argument: whether `[*]` expands to every
    /// element of a collection when reading. With it, `[\*]` reads the
    /// literal `*` index, and writing through a wildcard throws.
    #[must_use]
    pub fn with_wildcard_reads(mut self, wildcard_reads: bool) -> Self {
        self.wildcard_reads = wildcard_reads;
        self
    }

    /// `$this->wildcardReads && $this->hasWildcard($propertyPath)`.
    fn has_wildcard(&self, path: &dyn PropertyPathInterface) -> Result<bool, Error> {
        if !self.wildcard_reads {
            return Ok(false);
        }
        for i in 0..length_of(path) {
            if path.is_index(i)? && path.get_element(i)? == "*" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `unescapeWildcard()`: an index of backslashes and a last `*` loses
    /// one backslash.
    fn unescape_wildcard(&self, index: String) -> String {
        if self.wildcard_reads
            && let Some(backslashes) = index.strip_suffix('*')
            && !backslashes.is_empty()
            && backslashes.bytes().all(|b| b == b'\\')
        {
            return index[1..].to_owned();
        }
        index
    }

    /// `expandWildcard()`: reads the rest of the path from every element of
    /// a collection.
    fn expand_wildcard(
        &self,
        collection: &Value,
        path: &dyn PropertyPathInterface,
        next_index: i64,
        last_index: i64,
        ignore_invalid_indices: bool,
    ) -> Result<Value, Error> {
        if !is_iterable(collection) {
            return Err(Error::new(
                Class::NoSuchIndex,
                format!(
                    "Cannot expand the wildcard in path \"{}\" because the value of type \"{}\" is not iterable.",
                    path.to_path_string(),
                    collection.debug_type()
                ),
            ));
        }
        let mut values = Vec::new();
        for value in iterable_values(collection)? {
            let goes_on = next_index < last_index
                && (!value.is_null() || !path.is_null_safe(next_index - 1)?);
            values.push(if goes_on {
                self.read_branch(
                    Zval::new(value),
                    path,
                    next_index..last_index,
                    ignore_invalid_indices,
                    true,
                    None,
                )?
                .pop()
                .map_or(Value::Null, |zval| zval.value)
            } else {
                value
            });
        }
        Ok(Value::Array(PhpArray::list(values)))
    }

    /// `PropertyAccessor::createCache($namespace, $defaultLifetime,
    /// $version, $logger)`: the `APCu` adapter when `APCu` is supported, else a
    /// `NullAdapter`. `APCu` is a PHP extension, so outside PHP it is never
    /// supported and the answer is always a `NullAdapter` (the logger,
    /// given only to the `APCu` adapter, is not taken).
    pub fn create_cache(namespace: &str, default_lifetime: i64, version: &str) -> NullAdapter {
        let _ = (namespace, default_lifetime, version);
        NullAdapter
    }

    /// The `object|array` parameter check of the public methods.
    fn check_root(value: &Value, method: &str) -> Result<(), Error> {
        if matches!(value, Value::Array(_) | Value::Object(_)) {
            return Ok(());
        }
        Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "Symfony\\Component\\PropertyAccess\\PropertyAccessor::{method}(): Argument #1 ($objectOrArray) must be of type object|array, {} given",
                value.value_name()
            ),
            0,
        )))
    }

    /// The fast path of `getValue()` and `setValue()`: a string or a
    /// `PropertyPath` read as one property name.
    fn single_property(object: &Object, path: PathArg<'_>, special: &[char]) -> Option<String> {
        let string = match path {
            PathArg::String(string) => string.to_owned(),
            PathArg::Path(path) => path.as_property_path()?.to_path_string(),
        };
        let plain = !string.contains(special);
        (plain || is_std_class(object) && engine::property_exists(object, &string))
            .then_some(string)
    }

    /// `readPropertiesUntil()`: reads the path from the root up to (not
    /// including) element `last_index`.
    fn read_properties_until(
        &self,
        zval: Zval,
        path: &dyn PropertyPathInterface,
        last_index: i64,
        ignore_invalid_indices: bool,
        root: Option<&mut Value>,
    ) -> Result<Vec<Zval>, Error> {
        self.read_branch(
            zval,
            path,
            0..last_index,
            ignore_invalid_indices,
            false,
            root,
        )
    }

    /// `readPropertiesUntil()` with its `$expandWildcards` and
    /// `$startIndex` arguments: reads these elements of the path.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's readPropertiesUntil() parameters"
    )]
    fn read_branch(
        &self,
        zval: Zval,
        path: &dyn PropertyPathInterface,
        elements: std::ops::Range<i64>,
        ignore_invalid_indices: bool,
        expand_wildcards: bool,
        mut root: Option<&mut Value>,
    ) -> Result<Vec<Zval>, Error> {
        if !matches!(zval.value, Value::Object(_) | Value::Array(_)) {
            return Err(Error::unexpected_type(&zval.value, path, elements.start)?);
        }

        let length = length_of(path);
        let mut zval = zval;
        let mut property_values = vec![zval.clone()];

        let last_index = elements.end;
        for i in elements {
            let mut property = path.get_element(i)?;
            let is_index = path.is_index(i)?;
            let is_null_safe = path.is_null_safe(i)?;

            if self.wildcard_reads && expand_wildcards && is_index && property == "*" {
                property_values.push(Zval::new(self.expand_wildcard(
                    &zval.value,
                    path,
                    i + 1,
                    last_index,
                    ignore_invalid_indices,
                )?));
                break;
            }

            if is_index {
                property = self.unescape_wildcard(property);

                // Create missing nested arrays on demand
                let missing = match &zval.value {
                    Value::Object(object) if is_array_access(object) => !object
                        .offset_exists(&Value::string(property.as_str()))
                        .transpose()?
                        .unwrap_or(false),
                    Value::Array(array) => !array.contains_key(&Key::from(property.as_str())),
                    _ => false,
                };
                if missing {
                    if !ignore_invalid_indices && !is_null_safe {
                        let available = match &zval.value {
                            Value::Array(array) => array.clone(),
                            Value::Object(object) if is_traversable(&zval.value) => {
                                iterator_to_array(object)?
                            }
                            _ => {
                                return Err(Error::new(
                                    Class::NoSuchIndex,
                                    format!(
                                        "Cannot read index \"{property}\" while trying to traverse path \"{}\".",
                                        path.to_path_string()
                                    ),
                                ));
                            }
                        };
                        return Err(Error::new(
                            Class::NoSuchIndex,
                            format!(
                                "Cannot read index \"{property}\" while trying to traverse path \"{}\". Available indices are \"{}\".",
                                path.to_path_string(),
                                php::print_r_keys(&available)
                            ),
                        ));
                    }

                    if i + 1 < length {
                        if let Some(reference) = zval.reference.clone() {
                            set_index(&mut zval.value, &property, Value::Array(PhpArray::new()))?;
                            assign(root.as_deref_mut(), &reference, None, zval.value.clone())?;
                        } else {
                            let mut array = PhpArray::new();
                            array.insert(
                                Key::from(property.as_str()),
                                Value::Array(PhpArray::new()),
                            );
                            zval.value = Value::Array(array);
                        }
                    }
                }

                zval = Self::read_index(&zval, &property)?;
            } else if is_null_safe && !matches!(zval.value, Value::Object(_)) {
                zval.value = Value::Null;
            } else {
                zval = self
                    .read_property(&zval, &property, self.ignore_invalid_property, is_null_safe)
                    .map_err(Fail::into_error)?;
            }

            // the final value of the path must not be validated
            if i + 1 < length
                && !matches!(zval.value, Value::Object(_) | Value::Array(_))
                && !is_null_safe
            {
                return Err(Error::unexpected_type(&zval.value, path, i + 1)?);
            }

            property_values.push(zval.clone());

            if is_null_safe && zval.value.is_null() {
                break;
            }
        }

        Ok(property_values)
    }

    /// `readIndex()`: reads a key from an array-like structure.
    fn read_index(zval: &Zval, index: &str) -> Result<Zval, Error> {
        let mut result = Zval::new(Value::Null);
        match &zval.value {
            Value::Array(array) => {
                let key = Key::from(index);
                if let Some(value) = array.get(&key).filter(|v| !v.is_null()) {
                    result.value = value.clone();
                    // Save creating references when doing read-only lookups
                    result.reference = zval.reference.as_ref().and_then(|r| r.child(key));
                }
            }
            Value::Object(object) if is_array_access(object) => {
                let offset = Value::string(index);
                if object.offset_exists(&offset).transpose()?.unwrap_or(false) {
                    result.value = object.offset_get(&offset).transpose()?.unwrap_or_default();
                    if zval.has_ref()
                        && let Value::Object(value) = &result.value
                    {
                        result.reference = Some(Ref::Object(value.clone()));
                    }
                }
            }
            other => {
                return Err(Error::new(
                    Class::NoSuchIndex,
                    format!(
                        "Cannot read index \"{index}\" from object of type \"{}\" because it doesn't implement \\ArrayAccess.",
                        other.debug_type()
                    ),
                ));
            }
        }
        Ok(result)
    }

    /// `readProperty()`: reads the value of a property from an object.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's readProperty() parameters"
    )]
    fn read_property(
        &self,
        zval: &Zval,
        property: &str,
        ignore_invalid_property: bool,
        is_null_safe: bool,
    ) -> Result<Zval, Fail> {
        let Value::Object(object) = &zval.value else {
            return Err(Error::new(
                Class::NoSuchProperty,
                format!(
                    "Cannot read property \"{property}\" from an array. Maybe you intended to write the property path as \"[{property}]\" instead."
                ),
            )
            .into());
        };

        let mut result = Zval::new(Value::Null);
        let class_info = class_of(object);
        let class = object.class();
        let access = self.get_read_info(&class_info, property)?;

        if let Some(access) = access {
            let name = access.get_name();
            let read = match access.get_type() {
                ReadType::Method => self.read_by_method(object, name),
                ReadType::Property => self.read_by_property(
                    object,
                    &class_info,
                    &access,
                    property,
                    ignore_invalid_property,
                    is_null_safe,
                ),
            };
            match read {
                Ok(value) => {
                    result.value = value;
                    if access.get_type() == ReadType::Property
                        && zval.has_ref()
                        && access.can_be_reference()
                        && !result.value.is_null()
                        && (matches!(result.value, Value::Object(_))
                            || is_referenceable(&class_info, name))
                    {
                        result.reference = Some(Ref::Property {
                            object: object.clone(),
                            name: name.to_owned(),
                            keys: Vec::new(),
                        });
                    }
                }
                Err(fail) => return Err(Self::uninitialized(fail, &class_info)),
            }
        } else if engine::property_exists(object, property)
            && engine::in_array_cast(object, property)
        {
            result.value = engine::read_property(object, property)?;
            if zval.has_ref() && !result.value.is_null() {
                result.reference = Some(Ref::Property {
                    object: object.clone(),
                    name: property.to_owned(),
                    keys: Vec::new(),
                });
            }
        } else if is_null_safe {
            result.value = Value::Null;
        } else if !ignore_invalid_property {
            return Err(Error::new(
                Class::NoSuchProperty,
                format!(
                    "Can't get a way to read the property \"{property}\" in class \"{class}\"."
                ),
            )
            .into());
        }

        // Objects are always passed around by reference
        if zval.has_ref()
            && let Value::Object(value) = &result.value
        {
            result.reference = Some(Ref::Object(value.clone()));
        }

        Ok(result)
    }

    /// `$object->$name()` for a read, with the `UninitializedPropertyException`
    /// for a getter that returned null against its return type.
    #[expect(
        clippy::unused_self,
        reason = "a method, as upstream's readProperty() code it splits out"
    )]
    fn read_by_method(&self, object: &Object, name: &str) -> Result<Value, Fail> {
        match call(object, name, &[]) {
            Err(Fail::Direct(thrown)) => {
                let returned = engine::boundary_frame(&thrown).is_some_and(|(function, class)| {
                    function == name && is_instance(&**object, &class)
                });
                let message = thrown.message.to_string_lossy().into_owned();
                if returned && let Some(ty) = null_return_type(&message) {
                    let mut error = Error::new(
                        Class::UninitializedProperty,
                        format!(
                            "The method \"{}::{name}()\" returned \"null\", but expected type \"{ty}\". Did you forget to initialize a property or to make the return type nullable using \"?{ty}\"?",
                            Value::Object(object.clone()).debug_type()
                        ),
                    );
                    error.previous = Some(Box::new(Error::php(thrown)));
                    return Err(error.into());
                }
                Err(Fail::Direct(thrown))
            }
            other => other,
        }
    }

    /// `$object->$name` for a read, with the checks upstream makes first.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's readProperty() parameters"
    )]
    fn read_by_property(
        &self,
        object: &Object,
        class_info: &ClassInfo,
        access: &PropertyReadInfo,
        property: &str,
        ignore_invalid_property: bool,
        is_null_safe: bool,
    ) -> Result<Value, Fail> {
        let name = access.get_name();
        let reflection = class_info.get_property(name);
        let unreadable = |problem: &str, previous: Option<Thrown>| {
            if is_null_safe || ignore_invalid_property {
                return Ok(Value::Null);
            }
            let class = Value::Object(object.clone()).debug_type();
            let mut error = Error::new(
                Class::NoSuchProperty,
                format!("The property \"{name}\" in class \"{class}\" is {problem}."),
            );
            error.previous = previous.map(|thrown| Box::new(Error::php(thrown)));
            Err(error.into())
        };
        if access.is_static() {
            if has_array_as_props(object) {
                let value = object.offset_get(&Value::string(name)).transpose()?;
                return Ok(value.unwrap_or_default());
            }
            if !has_magic_method(self.magic_methods_flags, MAGIC_GET, class_info, "__get") {
                return unreadable("static", None);
            }
        }
        if access.get_visibility() != Visibility::Public {
            return unreadable("not publicly readable", None);
        }
        if let Some(reflection) = reflection
            && reflection.is_virtual()
            && !reflection.hooks.has_get()
        {
            let message = format!(
                "Property {}::${name} is write-only",
                display_class_name(&reflection.class)
            );
            return unreadable(
                "not publicly readable",
                Some(Thrown::new("Error", message, 0)),
            );
        }

        if !engine::isset_property(object, name)? && !engine::in_array_cast(object, name) {
            match reflection {
                Some(reflection) => {
                    if reflection.is_public()
                        && !reflection.is_static()
                        && reflection.ty.is_none()
                        && !reflection.is_virtual()
                    {
                        return Err(Error::new(
                            Class::UninitializedProperty,
                            format!(
                                "The property \"{}::${name}\" is not initialized.",
                                object.class()
                            ),
                        )
                        .into());
                    }
                }
                None => {
                    if !ignore_invalid_property {
                        return Err(Error::new(
                            Class::NoSuchProperty,
                            format!(
                                "Can't get a way to read the property \"{property}\" in class \"{}\".",
                                object.class()
                            ),
                        )
                        .into());
                    }
                }
            }
        }
        Ok(engine::read_property(object, name)?)
    }

    /// `catch (\Error $e)` in `readProperty()`: an uninitialized typed
    /// property becomes an `UninitializedPropertyException`.
    fn uninitialized(fail: Fail, class_info: &ClassInfo) -> Fail {
        let thrown = match &fail {
            Fail::Direct(thrown)
            | Fail::Error(Error {
                class: Class::Php(thrown),
                ..
            }) => thrown,
            Fail::Error(_) => return fail,
        };
        if !is_a_throwable(thrown, "Error") {
            return fail;
        }
        let message = thrown.message.to_string_lossy();
        let message = without_anonymous_path(&message);
        let Some((class, property)) = uninitialized_property(&message) else {
            return fail;
        };
        let declaring = if class.contains("@anonymous") {
            class_info.name.as_str()
        } else {
            class
        };
        let Some(reflection) = class_info.declared_property(declaring, property) else {
            return Error::php(Thrown::new(
                "ReflectionException",
                format!("Property {class}::${property} does not exist"),
                0,
            ))
            .into();
        };
        let ty = reflection.ty.as_ref().map_or_else(String::new, |ty| {
            ty.name().map_or_else(|| ty.to_string(), str::to_owned)
        });
        let mut error = Error::new(
            Class::UninitializedProperty,
            format!(
                "The property \"{class}::${}\" is not readable because it is typed \"{ty}\". You should initialize it or declare a default value instead.",
                reflection.name
            ),
        );
        error.previous = Some(Box::new(Error::php(thrown.clone())));
        error.into()
    }

    /// `getReadInfo()`: how to read the property, cached.
    fn get_read_info(
        &self,
        class: &ClassInfo,
        property: &str,
    ) -> Result<Option<PropertyReadInfo>, Error> {
        let key = format!("{}..{property}", cache_class(&class.name));

        let cached = lock(&self.read_property_cache).get(&key);
        if let Some(info) = cached {
            return Ok(info);
        }

        let item_key = format!("{CACHE_PREFIX_READ}{}", php::rawurlencode(&key));
        if let Some(pool) = &self.cache_item_pool
            && let Some(cached) = pool.fetch(item_key.as_bytes())?
            && let Some(cache::CachedReadInfo(info)) = cache::decode_read_info(&cached)
        {
            lock(&self.read_property_cache).insert(key, info.clone());
            return Ok(info);
        }

        let accessor = self
            .read_info_extractor
            .get_read_info(
                class,
                property,
                &Context {
                    enable_getter_setter_extraction: Some(true),
                    enable_magic_methods_extraction: Some(self.magic_methods_flags),
                    enable_constructor_extraction: Some(false),
                    ..Context::default()
                },
            )
            .map_err(Thrown::from)?;

        let methods = match &accessor {
            Some(info) if info.get_type() == ReadType::Method => vec![info.get_name()],
            _ => Vec::new(),
        };
        if let Some(pool) = &self.cache_item_pool
            && is_persistable(class, property, &methods)
        {
            pool.store(
                item_key.as_bytes(),
                cache::encode_read_info(accessor.as_ref()),
            )?;
        }

        lock(&self.read_property_cache).insert(key, accessor.clone());
        Ok(accessor)
    }

    /// `writeIndex()` without a reference: sets the index in `zval`'s
    /// value.
    fn check_index_writable(zval: &Zval, index: &str) -> Result<(), Error> {
        match &zval.value {
            Value::Array(_) => Ok(()),
            Value::Object(object) if is_array_access(object) => Ok(()),
            other => Err(Error::new(
                Class::NoSuchIndex,
                format!(
                    "Cannot modify index \"{index}\" in object of type \"{}\" because it doesn't implement \\ArrayAccess.",
                    other.debug_type()
                ),
            )),
        }
    }

    /// `writeProperty()`: sets the value of a property in the object.
    fn write_property(
        &self,
        zval: &Zval,
        property: &str,
        value: &Value,
        recursive: bool,
    ) -> Result<(), Fail> {
        let Value::Object(object) = &zval.value else {
            return Err(Error::new(
                Class::NoSuchProperty,
                format!(
                    "Cannot write property \"{property}\" to an array. Maybe you should write the property path as \"[{property}]\" instead?"
                ),
            )
            .into());
        };

        let class_info = class_of(object);
        let mutator = self.get_write_info(&class_info, property, value)?;

        let written =
            self.apply_mutator(zval, object, &class_info, &mutator, property, value.clone());
        let Err(fail) = written else {
            return Ok(());
        };
        let date_class = match value {
            Value::Object(date) if matches!(date.class(), "DateTime" | "DateTimeImmutable") => {
                Some(date)
            }
            _ => None,
        };
        let (Fail::Direct(_), false, Some(date)) = (&fail, recursive, date_class) else {
            return Err(fail);
        };

        let converted = if let Some(immutable) = date.downcast_ref::<DateTimeImmutable>() {
            DateTime::object(immutable.clone())
        } else if let Some(mutable) = date.downcast_ref::<DateTime>() {
            mutable.get().object()
        } else {
            // The dates of `date::object`, which the forms make.
            match date_of(value) {
                Some(known) if date.class() == "DateTimeImmutable" => {
                    object::DateTime::object(known)
                }
                Some(known) => Value::new_object(known),
                None => return Err(fail),
            }
        };
        match self.write_property(zval, property, &converted, true) {
            Err(retry) if retry.is_type_error() => Err(fail), // throw the previous error
            other => other,
        }
    }

    /// The `try` block of `writeProperty()`.
    fn apply_mutator(
        &self,
        zval: &Zval,
        object: &Object,
        class_info: &ClassInfo,
        mutator: &PropertyWriteInfo,
        property: &str,
        value: Value,
    ) -> Result<(), Fail> {
        match mutator.get_type() {
            WriteType::Method => {
                call(object, mutator.get_name()?, &[value])?;
                Ok(())
            }
            WriteType::Property => {
                self.write_by_property(object, class_info, mutator.get_name()?, mutator, value)
            }
            WriteType::AdderAndRemover => self.write_collection(
                zval,
                property,
                &value,
                mutator.get_adder_info()?,
                mutator.get_remover_info()?,
            ),
            WriteType::Constructor => Ok(()),
            WriteType::None => {
                let writable = if is_std_class(object) {
                    engine::property_exists(object, property)
                } else {
                    Self::is_dynamic_property_writable(object, class_info, property)
                };
                if writable {
                    symfony_php_classes::write_property(object, property, value)?;
                    return Ok(());
                }
                if self.ignore_invalid_property {
                    return Ok(());
                }
                if mutator.has_errors() {
                    let errors: Vec<&str> = mutator
                        .get_errors()
                        .iter()
                        .map(|error| error.trim_end_matches('.'))
                        .collect();
                    return Err(Error::new(
                        Class::NoSuchProperty,
                        format!("{}.", errors.join(". ")),
                    )
                    .into());
                }
                Err(Error::new(
                    Class::NoSuchProperty,
                    format!(
                        "Could not determine access type for property \"{property}\" in class \"{}\".",
                        zval.value.debug_type()
                    ),
                )
                .into())
            }
        }
    }

    /// `$object->$name = $value`, with the checks upstream makes first.
    fn write_by_property(
        &self,
        object: &Object,
        class_info: &ClassInfo,
        name: &str,
        mutator: &PropertyWriteInfo,
        value: Value,
    ) -> Result<(), Fail> {
        let magic = || has_magic_method(self.magic_methods_flags, MAGIC_SET, class_info, "__set");
        let is_public = mutator.get_visibility()? == Visibility::Public;
        let problem = if mutator.is_static()? && has_array_as_props(object) {
            object
                .offset_set(Some(&Value::string(name)), value)
                .transpose()?;
            return Ok(());
        } else if mutator.is_static()? && !magic() {
            "static"
        } else if !is_public {
            "not publicly writable"
        } else if is_initialized_readonly_property(object, class_info, name) {
            "readonly and already initialized"
        } else {
            return assign_property(object, name, value);
        };
        if self.ignore_invalid_property {
            return Ok(());
        }
        let class = Value::Object(object.clone()).debug_type();
        Err(Error::new(
            Class::NoSuchProperty,
            format!("The property \"{name}\" in class \"{class}\" is {problem}."),
        )
        .into())
    }

    /// `writeCollection()`: adjusts a collection-valued property by calling
    /// the add and remove methods.
    fn write_collection(
        &self,
        zval: &Zval,
        property: &str,
        collection: &Value,
        add_method: &PropertyWriteInfo,
        remove_method: &PropertyWriteInfo,
    ) -> Result<(), Fail> {
        // At this point the add and remove methods have been found
        let previous_value = self.read_property(zval, property, false, false)?.value;
        let Value::Object(object) = &zval.value else {
            return Ok(());
        };

        let remove_method_name = remove_method.get_name()?;
        let add_method_name = add_method.get_name()?;

        let previous_value = match &previous_value {
            Value::Object(previous) if is_traversable(&previous_value) => {
                Value::Array(iterator_to_array(previous)?)
            }
            _ => previous_value,
        };
        let previous = match previous_value {
            Value::Array(previous) if !previous.is_empty() => {
                let collection = match collection {
                    Value::Object(items) => iterator_to_array(items)?,
                    Value::Array(items) => items.clone(),
                    _ => PhpArray::new(),
                };
                let entries: Vec<(Key, Value)> = previous
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                let mut previous = previous;
                for (key, item) in entries {
                    if !in_array(&item, &collection) {
                        previous.remove(&key);
                        call(object, remove_method_name, &[item])?;
                    }
                }
                Some(previous)
            }
            _ => None,
        };

        for item in iterable_values(collection)? {
            let known = previous
                .as_ref()
                .is_some_and(|p| !p.is_empty() && in_array(&item, p));
            if !known {
                call(object, add_method_name, &[item])?;
            }
        }
        Ok(())
    }

    /// `getWriteInfo()`: how to write the property, cached.
    fn get_write_info(
        &self,
        class: &ClassInfo,
        property: &str,
        value: &Value,
    ) -> Result<PropertyWriteInfo, Error> {
        let use_adder_and_remover = is_iterable(value);
        let key = format!(
            "{}..{property}..{}",
            cache_class(&class.name),
            i64::from(use_adder_and_remover)
        );

        let cached = lock(&self.write_property_cache).get(&key);
        if let Some(info) = cached {
            return Ok(info);
        }

        let item_key = format!("{CACHE_PREFIX_WRITE}{}", php::rawurlencode(&key));
        if let Some(pool) = &self.cache_item_pool
            && let Some(cached) = pool.fetch(item_key.as_bytes())?
            && let Some(info) = cache::decode_write_info(&cached)
        {
            lock(&self.write_property_cache).insert(key, info.clone());
            return Ok(info);
        }

        let mutator = self
            .write_info_extractor
            .get_write_info(
                class,
                property,
                &Context {
                    enable_getter_setter_extraction: Some(true),
                    enable_magic_methods_extraction: Some(self.magic_methods_flags),
                    enable_constructor_extraction: Some(false),
                    enable_adder_remover_extraction: Some(use_adder_and_remover),
                    ..Context::default()
                },
            )
            .map_err(Thrown::from)?
            .unwrap_or_default();

        if let Some(pool) = &self.cache_item_pool
            && is_persistable(class, property, &mutator_methods(&mutator)?)
        {
            pool.store(item_key.as_bytes(), cache::encode_write_info(&mutator))?;
        }

        lock(&self.write_property_cache).insert(key, mutator.clone());
        Ok(mutator)
    }

    /// `isPropertyWritable()`: whether the property of the object can be
    /// written.
    fn is_property_writable(&self, object: &Object, property: &str) -> Result<bool, Error> {
        if is_std_class(object) && engine::property_exists(object, property) {
            return Ok(true);
        }

        let class = class_of(object);
        let mutator_for_array =
            self.get_write_info(&class, property, &Value::Array(PhpArray::new()))?;
        if mutator_for_array.get_type() == WriteType::Property {
            let name = mutator_for_array.get_name()?;
            return Ok(mutator_for_array.get_visibility()? == Visibility::Public
                && !is_initialized_readonly_property(object, &class, name)
                && (!mutator_for_array.is_static()?
                    || has_magic_method(self.magic_methods_flags, MAGIC_SET, &class, "__set")
                    || has_array_as_props(object)));
        }

        if mutator_for_array.get_type() != WriteType::None {
            return Ok(true);
        }

        let mutator = self.get_write_info(&class, property, &Value::string(""))?;

        Ok(mutator.get_type() != WriteType::None
            || Self::is_dynamic_property_writable(object, &class, property))
    }

    /// `getPropertyPath()`: the path, parsed once and cached. Property
    /// paths are not persisted in the cache pool: they can come from the
    /// input and parsing them is as fast as fetching them.
    fn get_property_path<'a>(&self, property_path: PathArg<'a>) -> Result<PathRef<'a>, Error> {
        let string = match property_path {
            // Don't call the copy constructor has it is not needed here
            PathArg::Path(path) => return Ok(PathRef::Given(path)),
            PathArg::String(string) => string,
        };

        let cached = lock(&self.property_path_cache).get(string);
        if let Some(path) = cached {
            return Ok(PathRef::Parsed(path));
        }

        let path = Arc::new(PropertyPath::new(string)?);
        lock(&self.property_path_cache).insert(string.to_owned(), path.clone());
        Ok(PathRef::Parsed(path))
    }

    /// `isDynamicPropertyWritable()`: whether a property that the class
    /// doesn't declare can be written like a public one.
    fn is_dynamic_property_writable(object: &Object, class: &ClassInfo, property: &str) -> bool {
        Self::allows_dynamic_properties(class)
            && !class.has_property(property)
            && engine::property_exists(object, property)
    }

    /// `allowsDynamicProperties()`: whether the class or one of its user
    /// parents has the `#[AllowDynamicProperties]` attribute.
    fn allows_dynamic_properties(class: &ClassInfo) -> bool {
        class.dynamic_properties == DynamicProperties::Attribute
    }

    /// Whether the error is one `isReadable()` and `isWritable()` answer
    /// `false` for (`AccessException`, `UnexpectedTypeException`).
    const fn answers_false(error: &Error) -> bool {
        matches!(
            error.class,
            Class::Access
                | Class::NoSuchIndex
                | Class::NoSuchProperty
                | Class::UninitializedProperty
                | Class::UnexpectedType
        )
    }

    /// The stdClass-with-a-dot-in-the-name case of `isReadable()` and
    /// `isWritable()`.
    fn dotted_std_class_property(
        object_or_array: &Value,
        path: &dyn PropertyPathInterface,
    ) -> Option<String> {
        let Value::Object(object) = object_or_array else {
            return None;
        };
        let path = path.as_property_path()?.to_path_string();
        (is_std_class(object) && path.contains('.') && engine::property_exists(object, &path))
            .then_some(path)
    }
}

impl PropertyAccessorInterface for PropertyAccessor {
    fn is_property_accessor(&self) -> bool {
        true
    }

    fn get_value(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<Value, Error> {
        Self::check_root(object_or_array, "getValue")?;
        let zval = Zval::new(object_or_array.clone());

        if let Value::Object(object) = object_or_array
            && let Some(property) = Self::single_property(object, property_path, &['.', '[', '?'])
        {
            return self
                .read_property(&zval, &property, self.ignore_invalid_property, false)
                .map(|result| result.value)
                .map_err(Fail::into_error);
        }

        let path = self.get_property_path(property_path)?;
        let path = path.get();

        let property_values = self.read_branch(
            zval,
            path,
            0..length_of(path),
            self.ignore_invalid_indices,
            true,
            None,
        )?;

        Ok(property_values
            .last()
            .map_or(Value::Null, |zval| zval.value.clone()))
    }

    fn set_value(
        &self,
        object_or_array: &mut Value,
        property_path: PathArg<'_>,
        value: Value,
    ) -> Result<(), Error> {
        Self::check_root(object_or_array, "setValue")?;
        if let Value::Object(object) = &*object_or_array
            && let Some(property) = Self::single_property(object, property_path, &['.', '['])
        {
            let zval = Zval::new(object_or_array.clone());
            return self
                .write_property(&zval, &property, &value, false)
                .map_err(|fail| invalid_argument(fail, &property));
        }

        let path = self.get_property_path(property_path)?;
        let path = path.get();
        let path_string = path.to_path_string();

        if self.has_wildcard(path)? {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "Cannot write to the property path \"{path_string}\" because it contains a wildcard."
                ),
            ));
        }

        let zval = Zval {
            value: object_or_array.clone(),
            reference: Some(Ref::Root(Vec::new())),
        };
        let mut property_values = self.read_properties_until(
            zval,
            path,
            length_of(path) - 1,
            true,
            Some(object_or_array),
        )?;
        let mut value = value;

        let mut i = i64::try_from(property_values.len()).unwrap_or(i64::MAX);
        while let Some(mut zval) = property_values.pop() {
            i -= 1;
            let property = path.get_element(i)?;

            // `Ok(true)`: written through a reference, so nothing above
            // needs to change ($overwrite turns false).
            let written: Result<bool, Fail> = if path.is_index(i)? {
                let property = self.unescape_wildcard(property);
                match (
                    Self::check_index_writable(&zval, &property),
                    &zval.reference,
                ) {
                    (Err(error), _) => Err(error.into()),
                    (Ok(()), Some(reference)) => assign(
                        Some(&mut *object_or_array),
                        reference,
                        Some(&property),
                        value.clone(),
                    )
                    .map(|()| true)
                    .map_err(Fail::from),
                    (Ok(()), None) => set_index(&mut zval.value, &property, value.clone())
                        .map(|()| false)
                        .map_err(Fail::from),
                }
            } else {
                self.write_property(&zval, &property, &value, false)
                    .map(|()| false)
            };
            match written {
                Ok(true) => break,
                Ok(false) => {}
                Err(fail) => return Err(invalid_argument(fail, &path_string)),
            }

            if matches!(zval.value, Value::Object(_)) {
                break;
            }

            value = zval.value;
        }

        Ok(())
    }

    fn is_readable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, Error> {
        Self::check_root(object_or_array, "isReadable")?;
        let path = self.get_property_path(property_path)?;
        let path = path.get();

        let zval = Zval::new(object_or_array.clone());

        // handle stdClass with properties with a dot in the name
        let read = if let Some(property) = Self::dotted_std_class_property(object_or_array, path) {
            self.read_property(&zval, &property, self.ignore_invalid_property, false)
                .map(drop)
                .map_err(Fail::into_error)
        } else {
            self.read_branch(
                zval,
                path,
                0..length_of(path),
                self.ignore_invalid_indices,
                true,
                None,
            )
            .map(drop)
        };

        match read {
            Ok(()) => Ok(true),
            Err(error) if Self::answers_false(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn is_writable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, Error> {
        Self::check_root(object_or_array, "isWritable")?;
        let path = self.get_property_path(property_path)?;
        let path = path.get();

        if self.has_wildcard(path)? {
            return Ok(false);
        }

        let answer = (|| -> Result<bool, Error> {
            let zval = Zval::new(object_or_array.clone());

            // handle stdClass with properties with a dot in the name
            if let Some(property) = Self::dotted_std_class_property(object_or_array, path) {
                self.read_property(&zval, &property, self.ignore_invalid_property, false)
                    .map_err(Fail::into_error)?;
                return Ok(true);
            }

            let mut property_values =
                self.read_properties_until(zval, path, length_of(path) - 1, true, None)?;

            let mut i = i64::try_from(property_values.len()).unwrap_or(i64::MAX);
            while let Some(zval) = property_values.pop() {
                i -= 1;
                if path.is_index(i)? {
                    let array_like = match &zval.value {
                        Value::Array(_) => true,
                        Value::Object(object) => is_array_access(object),
                        _ => false,
                    };
                    if !array_like {
                        return Ok(false);
                    }
                } else {
                    let Value::Object(object) = &zval.value else {
                        return Ok(false);
                    };
                    if !self.is_property_writable(object, &path.get_element(i)?)? {
                        return Ok(false);
                    }
                }

                if matches!(zval.value, Value::Object(_)) {
                    return Ok(true);
                }
            }

            Ok(true)
        })();

        match answer {
            Err(error) if Self::answers_false(&error) => Ok(false),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Cache, DISALLOW_MAGIC_METHODS, PathArg, PhpArray, PropertyAccessor,
        PropertyAccessorInterface, PropertyPathInterface, THROW_ON_INVALID_PROPERTY_PATH, Value,
        argument_type_error, assignment_type_error, lock, without_anonymous_path,
    };

    /// Upstream's testCacheSizeLimit reads the three private caches.
    #[test]
    fn a_cache_keeps_the_newest_entries() {
        let mut cache = Cache::default();
        for i in 0..2000 {
            cache.insert(format!("property{i}"), i);
            assert!(cache.0.len() <= 1001);
            assert_eq!(Some(i), cache.get(&format!("property{i}")));
        }
        assert_eq!(None, cache.get("property0"));
    }

    #[test]
    #[expect(non_snake_case, reason = "the name of the PHPUnit test")]
    fn testIsReadableCachesPropertyPath() {
        let accessor = PropertyAccessor::new(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_PROPERTY_PATH,
            None,
            None,
            None,
        );
        let mut foo = PhpArray::new();
        foo.insert("bar", Value::from("baz"));
        let mut data = PhpArray::new();
        data.insert("foo", Value::Array(foo));

        let readable = accessor.is_readable(&Value::Array(data), PathArg::String("[foo][bar]"));
        assert!(readable.is_ok_and(|readable| readable));

        let cache = lock(&accessor.property_path_cache);
        let keys: Vec<&String> = cache.0.keys().collect();
        assert_eq!(vec!["[foo][bar]"], keys);
        assert_eq!("[foo][bar]", cache.0[0].to_path_string());
    }

    /// The messages of PHP 8.4 for an anonymous class, and one with the
    /// whole name of the class (code of `eval()` has spaces in it).
    #[test]
    fn type_errors_of_anonymous_classes_are_read() {
        let types = Some(("int", "string"));
        for message in [
            "class@anonymous(): Argument #1 ($foo) must be of type int, string given, called in /x.php on line 10",
            "class@anonymous\0/x.php(3) : eval()'d code:1$0::setFoo(): Argument #1 ($foo) must be of type int, string given",
        ] {
            assert_eq!(types, argument_type_error(&without_anonymous_path(message)));
        }
        for message in [
            "Cannot assign string to property class@anonymous::$foo of type int",
            "Cannot assign string to property class@anonymous\0/x.php(3) : eval()'d code:1$0::$foo of type int",
        ] {
            assert_eq!(
                types,
                assignment_type_error(&without_anonymous_path(message))
            );
        }
    }
}
