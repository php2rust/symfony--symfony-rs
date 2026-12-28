//! The classes and enums that `unserialize()` finds in messenger, and its
//! autoloaders: PHP's class table as [`PhpSerializer`] reads envelopes.
//!
//! Messenger registers `Envelope`, its stamps, `MessageDecodingFailedException`
//! and `\DateTimeImmutable`; an application (or a test) registers its
//! message classes with [`register_class`], its stamps with
//! [`register_stamp`] and its enums with [`register_enum`], as PHP would
//! load them. A class that is not registered is not defined: `unserialize()`
//! makes it an incomplete object. [`spl_autoload_register`] adds an
//! autoloader for the current thread, which runs for a class that is not
//! defined; an autoloader here cannot define one, only throw.
//!
//! [`register_class_info`] gives a class's parents and interfaces, which
//! [`is_a`] reads, as `is_a($class, $parent, true)` would.
//!
//! The helpers give PHP's rules for the properties an object is rebuilt
//! from: which names reach a declared property, and the `TypeError` of a
//! typed property.
//!
//! [`PhpSerializer`]: super::php_serializer::PhpSerializer
//!
//! Upstream: none

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::{EnumCase, GenericObject};
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor, Unserializer};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown, Value};
use symfony_clock::php::{DateTimeImmutable, DateTimeZone};

use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException};
use crate::redispatch_message::RedispatchMessage;
use crate::stamp::{self, Stamp, StampInterface};

/// Rebuilds an object of a class from its unserialized properties, or
/// throws as PHP would (a typed property, `__wakeup()`).
pub type Build = Arc<dyn Fn(&PhpArray) -> Result<Object, Thrown> + Send + Sync>;

/// The stamp an object of a stamp class is.
type ToStamp = Arc<dyn Fn(&Object) -> Option<Stamp> + Send + Sync>;

#[derive(Clone)]
struct Entry {
    class: String,
    build: Build,
    stamp: Option<ToStamp>,
}

static CLASSES: LazyLock<RwLock<HashMap<String, Entry>>> = LazyLock::new(|| {
    let mut classes = HashMap::new();
    builtins(&mut classes);
    RwLock::new(classes)
});

/// The parents and interfaces of each class (lowercase names), from
/// [`register_class_info`].
static ANCESTORS: LazyLock<RwLock<HashMap<String, Vec<String>>>> = LazyLock::new(|| {
    let mut ancestors = HashMap::new();
    ancestors.insert("stdclass".to_owned(), Vec::new());
    RwLock::new(ancestors)
});

static ENUMS: LazyLock<RwLock<Registry>> = LazyLock::new(|| RwLock::new(Registry::with_core()));

fn insert(classes: &mut HashMap<String, Entry>, class: &str, build: Build, stamp: Option<ToStamp>) {
    classes.insert(
        class.to_ascii_lowercase(),
        Entry {
            class: class.to_owned(),
            build,
            stamp,
        },
    );
}

/// Messenger's own classes.
fn builtins(classes: &mut HashMap<String, Entry>) {
    insert(
        classes,
        Envelope::CLASS,
        Arc::new(|properties| Ok(Arc::new(Envelope::unserialize(properties)?) as Object)),
        None,
    );
    insert(
        classes,
        RedispatchMessage::CLASS,
        Arc::new(|properties| Ok(RedispatchMessage::from_properties(properties)?.into_object())),
        None,
    );
    insert(
        classes,
        ExceptionClass::MessageDecodingFailed(PhpArray::new()).fqcn(),
        Arc::new(|properties| Ok(Arc::new(decoding_failed_exception(properties)?) as Object)),
        None,
    );
    insert(
        classes,
        "DateTimeImmutable",
        Arc::new(|properties| {
            Ok(php2rs_compatibility_tools::value::value::new_object(
                date_time_immutable(properties)?,
            ))
        }),
        None,
    );
    insert(
        classes,
        symfony_error_handler::FlattenException::CLASS,
        Arc::new(|properties| {
            Ok(Arc::new(stamp::FlattenExceptionObject::from_properties(properties)?) as Object)
        }),
        None,
    );
    #[cfg(feature = "validator")]
    insert(
        classes,
        symfony_validator::constraints::group_sequence::GroupSequence::CLASS,
        Arc::new(group_sequence),
        None,
    );
    #[cfg(feature = "lock")]
    insert(
        classes,
        symfony_lock::key::CLASS,
        Arc::new(|properties| {
            symfony_lock::Key::unserialize_data(properties)
                .map(|key| key.to_object())
                .map_err(|e| e.to_thrown())
        }),
        None,
    );
    stamp::register_builtin_stamps(&mut |class, StampBuild(build, stamp)| {
        insert(classes, class, build, Some(stamp));
    });
}

/// A stamp class's constructor and its downcast, for
/// [`stamp::register_builtin_stamps`].
pub(crate) struct StampBuild(Build, ToStamp);

impl StampBuild {
    pub(crate) fn of<T: StampInterface + Clone>(
        build: impl Fn(&PhpArray) -> Result<T, Thrown> + Send + Sync + 'static,
    ) -> Self {
        Self(
            Arc::new(move |properties| Ok(Arc::new(build(properties)?) as Object)),
            Arc::new(|object: &Object| {
                object
                    .downcast_ref::<T>()
                    .map(|stamp| Arc::new(stamp.clone()) as Stamp)
            }),
        )
    }
}

/// `MessageDecodingFailedException`: `__serialize()` wrote `message`,
/// `code` and `encodedEnvelope`, which PHP assigns by name.
fn decoding_failed_exception(properties: &PhpArray) -> Result<MessengerException, Thrown> {
    let class = ExceptionClass::MessageDecodingFailed(PhpArray::new());
    let fqcn = class.fqcn();
    let mut message = PhpString::from("");
    let mut code = 0;
    let mut encoded = PhpArray::new();
    for (name, value) in declared(properties, fqcn) {
        match (name.as_str(), value) {
            ("message", Value::String(s)) => message = s,
            ("code", Value::Int(i)) => code = i,
            ("encodedEnvelope", Value::Array(a)) => encoded = a,
            ("encodedEnvelope", other) => {
                return Err(type_error(fqcn, "encodedEnvelope", "array", &other));
            }
            _ => {}
        }
    }
    Ok(
        MessengerException::new(ExceptionClass::MessageDecodingFailed(encoded), message)
            .with_code(code),
    )
}

/// `\DateTimeImmutable::__unserialize()`: `date`, `timezone_type`,
/// `timezone`.
fn date_time_immutable(properties: &PhpArray) -> Result<DateTimeImmutable, Thrown> {
    let invalid = || {
        Thrown::new(
            "Error",
            "Invalid serialization data for DateTimeImmutable object",
            0,
        )
    };
    let text = |name: &str| match properties.get(&name.into()) {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    };
    let (Some(date), Some(zone)) = (text("date"), text("timezone")) else {
        return Err(invalid());
    };
    let zone = DateTimeZone::new(&zone).map_err(|_| invalid())?;
    DateTimeImmutable::new(&date, Some(&zone)).map_err(|_| invalid())
}

/// Registers a class: `unserialize()` rebuilds its objects with `build`.
pub fn register_class(
    class: &str,
    build: impl Fn(&PhpArray) -> Result<Object, Thrown> + Send + Sync + 'static,
) {
    let mut classes = CLASSES.write().unwrap_or_else(PoisonError::into_inner);
    insert(&mut classes, class, Arc::new(build), None);
}

/// Registers a stamp class: `unserialize()` rebuilds its objects with
/// `build`, and an envelope takes them as stamps.
pub fn register_stamp<T: StampInterface + Clone>(
    class: &str,
    build: impl Fn(&PhpArray) -> Result<T, Thrown> + Send + Sync + 'static,
) {
    let mut classes = CLASSES.write().unwrap_or_else(PoisonError::into_inner);
    let StampBuild(build, stamp) = StampBuild::of(build);
    insert(&mut classes, class, build, Some(stamp));
}

/// Registers an enum and its cases.
pub fn register_enum(class: &str, cases: Vec<EnumCase>) {
    let mut enums = ENUMS.write().unwrap_or_else(PoisonError::into_inner);
    if !enums.enum_exists(class) {
        enums.define_enum(class, cases);
    }
}

/// `enum_exists($class, false)`.
pub fn enum_exists(class: &str) -> bool {
    ENUMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .enum_exists(class)
}

/// The case `$class::$case` of a registered enum.
pub fn enum_case(class: &str, case: &str) -> Option<Object> {
    match ENUMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .constant(&format!("{class}::{case}"))
    {
        Some(Value::Object(object)) => Some(object.clone()),
        _ => None,
    }
}

/// Registers the parents and interfaces of a class, which [`is_a`]
/// reads. The parents and interfaces are defined too.
pub fn register_class_info(info: &ClassInfo) {
    let mut ancestors = ANCESTORS.write().unwrap_or_else(PoisonError::into_inner);
    let names: Vec<String> = info
        .parents
        .iter()
        .chain(&info.interfaces)
        .map(|name| name.trim_start_matches('\\').to_ascii_lowercase())
        .collect();
    for name in &names {
        ancestors.entry(name.clone()).or_default();
    }
    ancestors.insert(
        info.name.trim_start_matches('\\').to_ascii_lowercase(),
        names,
    );
}

/// `class_alias($original, $alias)`: `unserialize()` rebuilds an object
/// of `alias` as one of `original`, and `alias` has the parents and
/// interfaces of `original`. With the `serializer` feature, the alias
/// reaches symfony/serializer's class table too. Gives false, as PHP
/// warns, when `original` is not defined or `alias` is.
pub fn class_alias(original: &str, alias: &str) -> bool {
    let original = original.trim_start_matches('\\');
    let alias = alias.trim_start_matches('\\');
    if !defined(original) || defined(alias) {
        return false;
    }
    let (original_key, alias_key) = (original.to_ascii_lowercase(), alias.to_ascii_lowercase());
    {
        let mut classes = CLASSES.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = classes.get(&original_key).cloned() {
            classes.insert(
                alias_key.clone(),
                Entry {
                    class: alias.to_owned(),
                    ..entry
                },
            );
        }
    }
    {
        let mut ancestors = ANCESTORS.write().unwrap_or_else(PoisonError::into_inner);
        let mut names = ancestors.get(&original_key).cloned().unwrap_or_default();
        names.push(original_key);
        ancestors.insert(alias_key, names);
    }
    #[cfg(feature = "serializer")]
    symfony_serializer::php::class_alias(original, alias);
    true
}

/// The class, interface or enum is defined (without autoloading).
fn defined(class: &str) -> bool {
    let lower = class.to_ascii_lowercase();
    CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains_key(&lower)
        || ANCESTORS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&lower)
        || enum_exists(class)
}

/// `is_a($class, $parent, true)`: `$class` is autoloaded when it is not
/// defined; a class that stays undefined is nothing. Names are compared
/// without case, as PHP compares them.
///
/// # Errors
///
/// What an autoloader throws.
pub fn is_a(class: &str, parent: &str) -> Result<bool, Thrown> {
    let class = class.trim_start_matches('\\');
    let parent = parent.trim_start_matches('\\');
    if !defined(class) {
        autoload(class)?;
        if !defined(class) {
            return Ok(false);
        }
    }
    if class.eq_ignore_ascii_case(parent) {
        return Ok(true);
    }
    let decoding_failed = ExceptionClass::MessageDecodingFailed(PhpArray::new());
    if class.eq_ignore_ascii_case(decoding_failed.fqcn()) {
        return Ok(decoding_failed.is_a(parent));
    }
    let parent = parent.to_ascii_lowercase();
    Ok(ANCESTORS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.to_ascii_lowercase())
        .is_some_and(|ancestors| ancestors.contains(&parent)))
}

/// The class table for `unserialize()`: every registered class, or only
/// those of `only` (`allowed_classes` as a list).
pub(crate) fn table(only: Option<&[&str]>) -> Classes {
    let classes = CLASSES.read().unwrap_or_else(PoisonError::into_inner);
    let mut table = Classes::new();
    for (lower, entry) in classes.iter() {
        if only.is_some_and(|only| !only.iter().any(|c| c.eq_ignore_ascii_case(lower))) {
            continue;
        }
        let build = Arc::clone(&entry.build);
        let constructor: TryConstructor = Arc::new(move |properties: PhpArray| build(&properties));
        table.allow_with_try(&entry.class, constructor);
    }
    // PHP defines this class itself: no autoloader runs for it
    let incomplete = "__PHP_Incomplete_Class";
    if only.is_none_or(|only| only.iter().any(|c| c.eq_ignore_ascii_case(incomplete))) {
        table.allow_with(
            incomplete,
            Arc::new(move |properties| {
                Arc::new(GenericObject::new(incomplete, properties)) as Object
            }),
        );
    }
    table
}

/// `unserialize($data)`: PHP's plain `unserialize()` with the defined
/// classes and enums and this thread's autoloaders. `None` where PHP
/// gives false.
///
/// # Errors
///
/// What an object's `__unserialize()` or `__wakeup()` throws (an
/// envelope that files a stamp under another class), or an autoloader.
pub fn unserialize(data: &[u8]) -> Result<Option<Value>, Thrown> {
    let table = table(None);
    let enums = enums();
    Unserializer::new(&table, &enums)
        .allow_all()
        .autoload(&autoload)
        .unserialize(data)
}

/// The defined enums.
pub(crate) fn enums() -> Registry {
    ENUMS.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// An unserialized object as a stamp, if its class is a registered stamp
/// class.
pub(crate) fn to_stamp(object: &Object) -> Option<Stamp> {
    let classes = CLASSES.read().unwrap_or_else(PoisonError::into_inner);
    let entry = classes.get(&object.class().to_ascii_lowercase())?;
    entry.stamp.as_ref().and_then(|to_stamp| to_stamp(object))
}

/// An object of the registered `class` rebuilt from `properties`: `None`
/// when `class` is not registered.
#[cfg(feature = "serializer")]
pub(crate) fn build_object(class: &str, properties: &PhpArray) -> Option<Result<Object, Thrown>> {
    let entry = CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())
        .cloned()?;
    Some((entry.build)(properties))
}

/// The registered stamp `class` rebuilt from `properties` (by name, or
/// by the names `serialize()` gives them): `None` when `class` is not a
/// registered stamp class.
#[cfg(feature = "serializer")]
pub(crate) fn build_stamp(class: &str, properties: &PhpArray) -> Option<Result<Stamp, Thrown>> {
    let entry = CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())
        .cloned()?;
    let to_stamp = entry.stamp?;
    Some((entry.build)(properties).and_then(|object| {
        to_stamp(&object).ok_or_else(|| Thrown::new("Error", format!("{class} is not a stamp"), 0))
    }))
}

type Autoloader = Arc<dyn Fn(&str) -> Result<(), Thrown> + Send + Sync>;

thread_local! {
    static AUTOLOADERS: RefCell<Vec<(usize, Autoloader)>> = const { RefCell::new(Vec::new()) };
    static NEXT_AUTOLOADER: RefCell<usize> = const { RefCell::new(0) };
}

/// An autoloader registered with [`spl_autoload_register`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoloaderId(usize);

/// `spl_autoload_register($autoloader, true, $prepend)` for this thread.
pub fn spl_autoload_register(
    autoloader: impl Fn(&str) -> Result<(), Thrown> + Send + Sync + 'static,
    prepend: bool,
) -> AutoloaderId {
    let id = NEXT_AUTOLOADER.with(|next| {
        let mut next = next.borrow_mut();
        *next += 1;
        *next
    });
    AUTOLOADERS.with(|autoloaders| {
        let mut autoloaders = autoloaders.borrow_mut();
        let entry = (id, Arc::new(autoloader) as Autoloader);
        if prepend {
            autoloaders.insert(0, entry);
        } else {
            autoloaders.push(entry);
        }
    });
    AutoloaderId(id)
}

/// `spl_autoload_unregister($autoloader)`.
pub fn spl_autoload_unregister(id: AutoloaderId) {
    AUTOLOADERS.with(|autoloaders| autoloaders.borrow_mut().retain(|(i, _)| *i != id.0));
}

/// Autoloads `class`: each autoloader in turn, as none can define it;
/// what one throws ends the lookup.
pub(crate) fn autoload(class: &str) -> Result<(), Thrown> {
    let autoloaders: Vec<Autoloader> = AUTOLOADERS.with(|autoloaders| {
        autoloaders
            .borrow()
            .iter()
            .map(|(_, a)| Arc::clone(a))
            .collect()
    });
    for autoloader in autoloaders {
        autoloader(class)?;
    }
    Ok(())
}

/// The declared property a serialized name reaches in an object of
/// `class`: `"\0Class\0name"` (private), `"\0*\0name"` (protected) or
/// `"name"`. A private name of another class reaches none.
fn property_name<'a>(name: &'a [u8], class: &str) -> Option<&'a [u8]> {
    let Some(rest) = name.strip_prefix(b"\0") else {
        return Some(name);
    };
    let end = rest.iter().position(|&b| b == 0)?;
    let (scope, property) = (&rest[..end], &rest[end + 1..]);
    (scope == b"*" || scope == class.as_bytes()).then_some(property)
}

/// The properties of an object of `class` as `unserialize()` assigns them:
/// each by its declared name, in the order of the data.
pub fn declared(properties: &PhpArray, class: &str) -> Vec<(String, Value)> {
    properties
        .iter()
        .filter_map(|(key, value)| {
            let bytes = key_bytes(key);
            let name = property_name(&bytes, class)?;
            Some((String::from_utf8_lossy(name).into_owned(), value.clone()))
        })
        .collect()
}

fn key_bytes(key: &php2rs_compatibility_tools::value::array::Key) -> Vec<u8> {
    match key {
        php2rs_compatibility_tools::value::array::Key::Int(i) => i.to_string().into_bytes(),
        php2rs_compatibility_tools::value::array::Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// How PHP names a value in a `TypeError` (`zend_zval_value_name()`).
pub fn value_name(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(o) => o.class().to_owned(),
        Value::Resource(_) => "resource".to_owned(),
    }
}

/// The `TypeError` of a typed property that refuses `value`.
pub fn type_error(class: &str, property: &str, declared_type: &str, value: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "Cannot assign {} to property {class}::${property} of type {declared_type}",
            value_name(value)
        ),
        0,
    )
}

/// The `Error` of a typed property the data did not set: PHP throws it
/// when the property is read; the object is refused here, as it cannot
/// be made without it.
pub fn uninitialized(class: &str, property: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!("Typed property {class}::${property} must not be accessed before initialization"),
        0,
    )
}

/// A `GroupSequence` from `unserialize()` data: `public array $groups`
/// and `public bool $cascadeCurrentGroup = false`.
#[cfg(feature = "validator")]
fn group_sequence(properties: &PhpArray) -> Result<Object, Thrown> {
    use symfony_validator::constraints::group_sequence::GroupSequence;

    let class = GroupSequence::CLASS;
    let mut sequence = None;
    let mut cascade_current_group = false;
    for (name, value) in declared(properties, class) {
        match name.as_str() {
            "groups" => {
                sequence = Some(
                    GroupSequence::from_value(&value)
                        .ok_or_else(|| type_error(class, "groups", "array", &value))?,
                );
            }
            "cascadeCurrentGroup" => match &value {
                Value::Bool(flag) => cascade_current_group = *flag,
                other => {
                    return Err(type_error(class, "cascadeCurrentGroup", "bool", other));
                }
            },
            _ => {}
        }
    }
    let sequence: GroupSequence = sequence.ok_or_else(|| uninitialized(class, "groups"))?;
    Ok(Arc::new(
        sequence.with_cascade_current_group(cascade_current_group),
    ))
}

/// `unserialize($serialized, ['allowed_classes' => [$class]])`: `None`
/// for invalid data.
///
/// # Errors
///
/// What building an object throws.
pub(crate) fn unserialize_only(serialized: &[u8], class: &str) -> Result<Option<Value>, Thrown> {
    let table = table(Some(&[class]));
    let enums = enums();
    php2rs_compatibility_tools::value::error_handler::collect(|| {
        Unserializer::new(&table, &enums).unserialize(serialized)
    })
    .0
}
