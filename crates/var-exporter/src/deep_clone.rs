//! Port of Symfony\Polyfill\DeepClone\DeepClone.php: `deepclone_to_array()`
//! and `deepclone_from_array()`, the payload `VarExporter::export()` writes
//! as `\deepclone_from_array([...], null, true)` for a value with objects.
//!
//! PHP reads an object's state by reflection. Here a class describes its
//! objects itself: [`register_class`] gives the [`State`] of an object
//! (what `__serialize()` returns for a class with `__unserialize()`, or
//! its properties by scope) and builds an object back from it. `stdClass`
//! is known. The payload is the polyfill's: object ids in their order of
//! discovery, the `__wakeup()` / `__unserialize()` order (`states`), the
//! properties grouped by scope, name and object (`properties`), and the
//! masks that mark object ids in the values (`mask`, `resolve`), and the
//! `allowed_classes` list of both functions ([`Options`]).
//!
//! A class registered with [`register_mutable_class`] (and `stdClass`) is
//! read as PHP reads it: every such object is first made empty
//! (`newInstanceWithoutConstructor()`), then its properties are written,
//! then `__wakeup()` and `__unserialize()` run in the payload's `states`
//! order, so these objects can form cycles. A class registered with
//! [`register_class`] is built in one step from its values, when an
//! object first needs it: its objects cannot be part of a cycle, and
//! their `__wakeup()` / `__unserialize()` is the builder.
//!
//! A `\Serializable` object without `__serialize()`, and an
//! `__PHP_Incomplete_Class` object, are written as their `serialize()`
//! text in place of a class name and read back with `unserialize()`
//! ([`register_serializable_class`]).
//!
//! Not ported: PHP references (`php-value` has none), closures (a
//! `php-value` closure has no function name, so it is refused as a class
//! that cannot be instantiated), lazy objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/polyfill-deepclone DeepClone.php

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::{EnumCase, GenericObject, StdClass};
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::stream::get_resource_type;
use php2rs_compatibility_tools::value::value::{Object, new_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};

use crate::internal_classes;
use crate::var_exporter::Error;

/// One property of an object, as `deepclone_to_array()` writes it: the
/// class that declares it (`stdClass` for a public property that anyone
/// may set, or a dynamic one), its name and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub scope: String,
    pub name: Key,
    pub value: Value,
}

impl Property {
    pub fn new(scope: impl Into<String>, name: impl Into<Key>, value: Value) -> Self {
        Self {
            scope: scope.into(),
            name: name.into(),
            value,
        }
    }
}

/// What `deepclone_to_array()` keeps of an object.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// What `__serialize()` returns, for a class with `__unserialize()`.
    Unserialize(PhpArray),
    /// The properties (the `(array)` cast, `__sleep()`'s selection, or
    /// `__serialize()` of a class without `__unserialize()`), in that
    /// order, without the ones that hold their default value; `wakeup`
    /// when the class has `__wakeup()`.
    Properties {
        properties: Vec<Property>,
        wakeup: bool,
    },
}

/// What `deepclone_from_array()` gives a class to build an object from.
#[derive(Debug, Clone, PartialEq)]
pub enum Restored {
    /// The `__unserialize()` argument.
    Unserialize(PhpArray),
    /// The properties, scope by scope.
    Properties(Vec<Property>),
}

/// Describes an object of the class, or `None` when this one cannot be
/// exported.
pub type Describe = Arc<dyn Fn(&Object) -> Option<State> + Send + Sync>;

/// Builds an object of the class from what a payload holds.
pub type Build = Arc<dyn Fn(Restored) -> Result<Object, Error> + Send + Sync>;

/// The objects a caller of [`from_array_with`] builds itself: `None` for
/// a class it leaves to the registry.
pub type BuildWith = dyn Fn(&[u8], Restored) -> Option<Result<Object, Error>>;

/// Makes an empty object of the class, as
/// `ReflectionClass::newInstanceWithoutConstructor()` does: its declared
/// properties hold their default values, the others are uninitialized.
pub type Instantiate = Arc<dyn Fn() -> Result<Object, Error> + Send + Sync>;

/// Writes the property `name` that the class `scope` declares (`stdClass`
/// for a public or dynamic one) on an object of the class, as PHP's
/// unserialization writes it: whatever its visibility. A `readonly` one
/// that holds the same value (`===`) is left as it is; another value
/// fails with PHP's `Cannot modify readonly property <Class>::$<name>`.
pub type Hydrate = Arc<dyn Fn(&Object, &str, &Key, Value) -> Result<(), Error> + Send + Sync>;

/// Runs `__wakeup()` on an object of the class.
pub type Wakeup = Arc<dyn Fn(&Object) -> Result<(), Error> + Send + Sync>;

/// Runs `__unserialize($data)` on an empty object of the class.
pub type Unserialize = Arc<dyn Fn(&Object, PhpArray) -> Result<(), Error> + Send + Sync>;

/// How a class whose objects can change after they are made is read and
/// written ([`register_mutable_class`]).
#[derive(Clone)]
pub struct MutableClass {
    pub describe: Describe,
    pub instantiate: Instantiate,
    pub hydrate: Hydrate,
    /// For a class with `__wakeup()`.
    pub wakeup: Option<Wakeup>,
    /// For a class with `__unserialize()`.
    pub unserialize: Option<Unserialize>,
}

#[derive(Clone)]
enum Hooks {
    Built { describe: Describe, build: Build },
    Mutable(MutableClass),
}

impl Hooks {
    fn describe(&self) -> &Describe {
        match self {
            Self::Built { describe, .. } => describe,
            Self::Mutable(class) => &class.describe,
        }
    }
}

static CLASSES: LazyLock<RwLock<HashMap<String, Hooks>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares how objects of `class` are exported and built back in one
/// step.
pub fn register_class(class: &str, describe: Describe, build: Build) {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), Hooks::Built { describe, build });
}

/// Builds an object of a `\Serializable` class from what its
/// `serialize()` returned: its `unserialize($data)`.
pub type Unserializable = Arc<dyn Fn(&[u8]) -> Result<Object, Error> + Send + Sync>;

static SERIALIZABLE: LazyLock<RwLock<HashMap<String, Unserializable>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares how an object of `class`, a `\Serializable` class without
/// `__unserialize()`, is built from its `C:` serialization. Its objects are
/// written with [`PhpObject::serializable`].
pub fn register_serializable_class(class: &str, unserialize: Unserializable) {
    SERIALIZABLE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), unserialize);
}

/// Declares how objects of `class` are exported, made empty and filled.
pub fn register_mutable_class(class: &str, hooks: MutableClass) {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), Hooks::Mutable(hooks));
}

/// Gives the hooks of a class that is not registered by name, for a
/// family of classes (a component's constraint classes): `None` for a
/// class it does not know.
pub type Resolve = Arc<dyn Fn(&str) -> Option<(Describe, Build)> + Send + Sync>;

static RESOLVERS: LazyLock<RwLock<Vec<Resolve>>> = LazyLock::new(|| RwLock::new(Vec::new()));

/// Declares how objects of the classes `resolve` knows are exported and
/// built back; a class registered by name with [`register_class`] comes
/// first.
pub fn register_resolver(resolve: Resolve) {
    RESOLVERS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(resolve);
}

/// Gives the cases of an enum: `None` for a name that is no case.
pub type EnumCases = Arc<dyn Fn(&str) -> Option<Value> + Send + Sync>;

static ENUMS: LazyLock<RwLock<HashMap<String, EnumCases>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares the cases of the enum `class`, so that a file of exported code
/// can name them (`\App\Suit::Hearts`).
pub fn register_enum(class: &str, cases: EnumCases) {
    ENUMS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), cases);
}

/// `$class::$name`, for a declared enum.
pub(crate) fn enum_case(class: &str, name: &str) -> Option<Value> {
    let cases = ENUMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.to_ascii_lowercase())
        .cloned()?;
    cases(name)
}

fn hooks(class: &[u8]) -> Option<Hooks> {
    let class = String::from_utf8_lossy(class);
    if class.eq_ignore_ascii_case(StdClass::CLASS) {
        return Some(Hooks::Mutable(std_class()));
    }
    if let Some(builtin) = internal_classes::hooks(&class) {
        return Some(match builtin {
            internal_classes::Hooks::Built(describe, build) => Hooks::Built { describe, build },
            internal_classes::Hooks::Mutable(class) => Hooks::Mutable(class),
        });
    }
    let registered = CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.to_ascii_lowercase())
        .cloned();
    registered.or_else(|| {
        let resolvers = RESOLVERS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        resolvers
            .iter()
            .find_map(|resolve| resolve(&class))
            .map(|(describe, build)| Hooks::Built { describe, build })
    })
}

/// The hooks of a class that can be made empty and filled, if it is one.
pub fn mutable_class(class: &str) -> Option<MutableClass> {
    match hooks(class.as_bytes())? {
        Hooks::Mutable(class) => Some(class),
        Hooks::Built { .. } => None,
    }
}

/// `stdClass`: its properties are all public.
fn std_class() -> MutableClass {
    static CLASS: LazyLock<MutableClass> = LazyLock::new(|| MutableClass {
        describe: Arc::new(|object: &Object| {
            let std = object.downcast_ref::<StdClass>()?;
            let properties = std
                .properties()
                .iter()
                .map(|(name, value)| Property::new(StdClass::CLASS, name.clone(), value.clone()))
                .collect();
            Some(State::Properties {
                properties,
                wakeup: false,
            })
        }),
        instantiate: Arc::new(|| Ok(new_object(StdClass::from_array(PhpArray::new())))),
        hydrate: Arc::new(|object: &Object, _scope: &str, name: &Key, value: Value| {
            let store = object
                .property_store()
                .ok_or_else(|| not_instantiable(object.class()))?;
            store.set_bytes(&name.bytes(), value);
            Ok(())
        }),
        wakeup: None,
        unserialize: None,
    });
    CLASS.clone()
}

/// `Type "<type>" is not instantiable.`, var-exporter's
/// `NotInstantiableTypeException`.
fn not_instantiable(type_name: &str) -> Error {
    Error(format!("Type \"{type_name}\" is not instantiable."))
}

/// `Class "<class>" not found.`, var-exporter's `ClassNotFoundException`.
fn class_not_found(class: &[u8]) -> Error {
    Error(format!(
        "Class \"{}\" not found.",
        String::from_utf8_lossy(class.split(|&b| b == 0).next().unwrap_or_default())
    ))
}

fn value_error(message: impl fmt::Display) -> Error {
    Error(format!("deepclone_from_array(): {message}"))
}

/// An object met by `prepare()`: its class, its state (properties by
/// scope, or the `__unserialize()` argument), the `__wakeup()` /
/// `__unserialize()` order (positive / negative) and the masks of the
/// object ids in its state.
struct Entry {
    class: PhpString,
    properties: PhpArray,
    wakeup: i64,
    mask: Option<PhpArray>,
}

#[derive(Default)]
struct Writer {
    pool: Vec<Option<Entry>>,
    seen: HashMap<*const (), usize>,
    /// The objects of `seen`: one that a class's description made for its
    /// properties must live as long as its address is in use there.
    kept: Vec<Object>,
    objects_count: i64,
    /// The classes that may be written, lowercased; `None` for all.
    allowed: Option<HashSet<String>>,
}

fn address(object: &Object) -> *const () {
    std::ptr::from_ref::<dyn PhpObject>(&**object).cast::<()>()
}

fn describe(object: &Object) -> Result<State, Error> {
    let class = object.class();
    hooks(class.as_bytes())
        .and_then(|hooks| (hooks.describe())(object))
        .ok_or_else(|| not_instantiable(class))
}

/// `serialize($object)` for the objects that only `unserialize()` builds
/// back: a `\Serializable` object without `__serialize()`, and
/// `__PHP_Incomplete_Class` (written with the name it was read with). Its
/// payload entry is this text in place of a class name.
fn serialized_form(object: &Object) -> Option<PhpString> {
    if object.class().eq_ignore_ascii_case(INCOMPLETE_CLASS) {
        let mut properties = object.properties();
        let name = properties.remove(&Key::from(INCOMPLETE_CLASS_NAME))?;
        let Value::String(name) = name else {
            return None;
        };
        let name = name.to_string_lossy().into_owned();
        return Some(serialize(&Value::Object(new_object(GenericObject::new(
            name, properties,
        )))));
    }
    if object.serializable().is_some() && object.magic_serialize().is_none() {
        return Some(serialize(&Value::Object(object.clone())));
    }
    None
}

const INCOMPLETE_CLASS: &str = "__PHP_Incomplete_Class";
const INCOMPLETE_CLASS_NAME: &str = "__PHP_Incomplete_Class_Name";

/// `unserialize($class)` for a payload class entry that is a
/// serialization (`C:...` or `O:...`), as `deepclone_from_array()` reads
/// it: a `C:` form of a class registered with
/// [`register_serializable_class`] is given to its `unserialize()`; any
/// other form to `unserialize()`, where a class that is not defined here
/// becomes `__PHP_Incomplete_Class`.
fn unserialize_entry(serialized: &[u8], id: i64) -> Result<Object, Error> {
    if let Some((class, payload)) = custom_form(serialized) {
        let hook = SERIALIZABLE
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&String::from_utf8_lossy(class).to_ascii_lowercase())
            .cloned();
        if let Some(unserialize) = hook {
            return unserialize(payload);
        }
    }
    let classes = Classes::new();
    let constants = Registry::empty();
    let failed = || {
        value_error(format!(
            "Argument #1 ($data) failed to unserialize object {id}"
        ))
    };
    match Unserializer::new(&classes, &constants)
        .allow_all()
        .unserialize(serialized)
    {
        Ok(Some(Value::Object(object))) => Ok(object),
        Ok(Some(other)) => Err(value_error(format!(
            "Argument #1 ($data) object {id} did not unserialize to an object, {} given",
            other.debug_type()
        ))),
        Ok(None) | Err(_) => Err(failed()),
    }
}

/// The class and payload of `C:<n>:"<class>":<l>:{<payload>}`.
fn custom_form(serialized: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = serialized.strip_prefix(b"C:")?;
    let colon = rest.iter().position(|&b| b == b':')?;
    let class_len: usize = std::str::from_utf8(&rest[..colon]).ok()?.parse().ok()?;
    let rest = rest[colon + 1..].strip_prefix(b"\"")?;
    let class = rest.get(..class_len)?;
    let rest = rest.get(class_len..)?.strip_prefix(b"\":")?;
    let colon = rest.iter().position(|&b| b == b':')?;
    let payload_len: usize = std::str::from_utf8(&rest[..colon]).ok()?.parse().ok()?;
    let rest = rest[colon + 1..].strip_prefix(b"{")?;
    let payload = rest.get(..payload_len)?;
    (rest.get(payload_len..)? == b"}").then_some((class, payload))
}

/// The properties grouped by scope, then name.
fn by_scope(properties: Vec<Property>) -> BTreeMap<usize, (String, PhpArray)> {
    let mut scopes: BTreeMap<usize, (String, PhpArray)> = BTreeMap::new();
    let mut order: HashMap<String, usize> = HashMap::new();
    for Property { scope, name, value } in properties {
        let next = order.len();
        let index = *order.entry(scope.clone()).or_insert(next);
        scopes
            .entry(index)
            .or_insert_with(|| (scope, PhpArray::new()))
            .1
            .insert(name, value);
    }
    scopes
}

impl Writer {
    /// `prepare()`: the values with each object replaced by its id, the
    /// mask that marks them, and whether the values hold no object.
    fn prepare(
        &mut self,
        values: &PhpArray,
        values_are_static: &mut bool,
    ) -> Result<(PhpArray, Option<PhpArray>), Error> {
        let mut out = values.clone();
        let mut mask: Option<PhpArray> = None;
        for (k, value) in values.iter() {
            let mut value_is_static = true;
            match value {
                Value::Array(array) if !array.is_empty() => {
                    let (prepared, m) = self.prepare(array, &mut value_is_static)?;
                    if let Some(m) = m {
                        mask.get_or_insert_with(PhpArray::new)
                            .insert(k.clone(), Value::Array(m));
                    }
                    if !value_is_static {
                        out.insert(k.clone(), Value::Array(prepared));
                    }
                }
                Value::Resource(resource) => {
                    return Err(not_instantiable(&format!(
                        "{} resource",
                        get_resource_type(resource)
                    )));
                }
                Value::Object(object) if object.downcast_ref::<EnumCase>().is_none() => {
                    value_is_static = false;
                    let id = self.object(object)?;
                    out.insert(k.clone(), Value::Int(id));
                    mask.get_or_insert_with(PhpArray::new)
                        .insert(k.clone(), Value::Bool(true));
                }
                _ => {}
            }
            *values_are_static = value_is_static && *values_are_static;
        }
        Ok((out, mask))
    }

    /// The id of an object, added to the pool the first time.
    fn object(&mut self, object: &Object) -> Result<i64, Error> {
        if let Some(&id) = self.seen.get(&address(object)) {
            self.objects_count += 1;
            return Ok(to_int(id));
        }
        self.kept.push(object.clone());
        if let Some(allowed) = &self.allowed
            && !allowed.contains(&object.class().to_ascii_lowercase())
        {
            return Err(Error(format!(
                "deepclone_to_array(): class \"{}\" is not allowed",
                object.class().split('\0').next().unwrap_or_default()
            )));
        }
        if let Some(serialized) = serialized_form(object) {
            let id = self.pool.len();
            self.seen.insert(address(object), id);
            self.objects_count += 1;
            self.pool.push(Some(Entry {
                class: serialized,
                properties: PhpArray::new(),
                wakeup: 0,
                mask: None,
            }));
            return Ok(to_int(id));
        }
        let state = describe(object)?;
        let class = PhpString::from(object.class());
        Ok(to_int(self.add(Some(address(object)), class, state)?))
    }

    /// Adds an object with its state; its id.
    fn add(
        &mut self,
        address: Option<*const ()>,
        class: PhpString,
        state: State,
    ) -> Result<usize, Error> {
        let id = self.pool.len();
        self.pool.push(None);
        if let Some(address) = address {
            self.seen.insert(address, id);
        }
        let mut is_static = true;
        let (properties, mask, unserialize, wakeup) = match state {
            State::Unserialize(state) => {
                let (prepared, mask) = self.prepare(&state, &mut is_static)?;
                (prepared, mask, true, false)
            }
            State::Properties { properties, wakeup } => {
                let mut prepared = PhpArray::new();
                let mut mask: Option<PhpArray> = None;
                for (_, (scope, scope_properties)) in by_scope(properties) {
                    let (values, scope_mask) = self.prepare(&scope_properties, &mut is_static)?;
                    if let Some(scope_mask) = scope_mask {
                        mask.get_or_insert_with(PhpArray::new)
                            .insert(scope.as_str(), Value::Array(scope_mask));
                    }
                    prepared.insert(scope.as_str(), Value::Array(values));
                }
                (prepared, mask, false, wakeup)
            }
        };
        self.objects_count += 1;
        let wakeup = if unserialize {
            -self.objects_count
        } else if wakeup {
            self.objects_count
        } else {
            0
        };
        self.pool[id] = Some(Entry {
            class,
            properties,
            wakeup,
            mask,
        });
        Ok(id)
    }

    /// The payload of the pool, with the value prepared and its mask.
    fn finish(self, prepared: Value, prepared_mask: Option<Value>) -> PhpArray {
        let mut classes: Vec<PhpString> = Vec::new();
        let mut class_map: HashMap<PhpString, i64> = HashMap::new();
        let mut object_meta = PhpArray::new();
        let mut meta_is_count = true;
        let mut properties = PhpArray::new();
        let mut resolve = PhpArray::new();
        let mut states: BTreeMap<i64, Value> = BTreeMap::new();
        let count = self.pool.len();

        for (id, entry) in self.pool.into_iter().enumerate() {
            let Some(entry) = entry else { continue };
            let id = to_int(id);
            let class_id = *class_map.entry(entry.class.clone()).or_insert_with(|| {
                classes.push(entry.class.clone());
                to_int(classes.len() - 1)
            });
            if entry.wakeup == 0 {
                object_meta.insert(id, Value::Int(class_id));
                meta_is_count = meta_is_count && class_id == 0;
            } else {
                object_meta.insert(
                    id,
                    Value::Array(PhpArray::list([
                        Value::Int(class_id),
                        Value::Int(entry.wakeup),
                    ])),
                );
                meta_is_count = false;
                if entry.wakeup > 0 {
                    states.insert(entry.wakeup, Value::Int(id));
                } else {
                    let mut state = vec![Value::Int(id), Value::Array(entry.properties)];
                    if let Some(mask) = entry.mask {
                        state.push(Value::Array(mask));
                    }
                    states.insert(-entry.wakeup, Value::Array(PhpArray::list(state)));
                    continue;
                }
            }
            for (scope, scope_properties) in entry.properties.iter() {
                let Value::Array(scope_properties) = scope_properties else {
                    continue;
                };
                let scope_mask = entry.mask.as_ref().and_then(|m| array_at(m, scope));
                for (name, value) in scope_properties.iter() {
                    insert_at(&mut properties, &[scope, name], id, value.clone());
                    if let Some(m) = scope_mask.and_then(|m| m.get(name)) {
                        insert_at(&mut resolve, &[scope, name], id, m.clone());
                    }
                }
            }
        }

        let mut data = PhpArray::new();
        data.insert(
            "classes",
            match classes.len() {
                0 => Value::from(""),
                1 => Value::String(classes.swap_remove(0)),
                _ => Value::Array(PhpArray::list(classes.into_iter().map(Value::String))),
            },
        );
        data.insert(
            "objectMeta",
            if meta_is_count {
                Value::Int(to_int(count))
            } else {
                Value::Array(object_meta)
            },
        );
        data.insert("prepared", prepared);
        if let Some(mask) = prepared_mask {
            data.insert("mask", mask);
        }
        if !properties.is_empty() {
            data.insert("properties", Value::Array(properties));
        }
        if !resolve.is_empty() {
            data.insert("resolve", Value::Array(resolve));
        }
        if !states.is_empty() {
            let mut array = PhpArray::new();
            for (k, v) in states {
                array.insert(k, v);
            }
            data.insert("states", Value::Array(array));
        }
        data
    }
}

fn to_int(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn array_at<'a>(array: &'a PhpArray, key: &Key) -> Option<&'a PhpArray> {
    match array.get(key) {
        Some(Value::Array(a)) => Some(a),
        _ => None,
    }
}

/// `$array[$path[0]][$path[1]][$id] = $value`.
fn insert_at(array: &mut PhpArray, path: &[&Key], id: i64, value: Value) {
    let Some((first, rest)) = path.split_first() else {
        array.insert(id, value);
        return;
    };
    if !matches!(array.get(first), Some(Value::Array(_))) {
        array.insert((*first).clone(), Value::Array(PhpArray::new()));
    }
    if let Some(Value::Array(inner)) = array.get_mut(first) {
        insert_at(inner, rest, id, value);
    }
}

/// `deepclone_to_array($value)`: `['value' => $value]` for a value
/// without objects, else the payload.
pub fn to_array(value: &Value) -> Result<PhpArray, Error> {
    to_array_with_options(value, &Options::default())
}

/// The `$allowed_classes` and `$allow_named_closures` arguments of
/// `deepclone_to_array()` and `deepclone_from_array()`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// The classes that may be written or made; `None` for all.
    pub allowed_classes: Option<Vec<String>>,
    /// Whether closures over named callables are allowed. `php-value`
    /// closures have no name, so this changes nothing here.
    pub allow_named_closures: bool,
}

impl Options {
    /// Options that allow only `classes` (none for an empty list).
    pub fn allowing(classes: Option<&[&str]>) -> Self {
        Self {
            allowed_classes: classes.map(|c| c.iter().map(|&c| c.to_owned()).collect()),
            allow_named_closures: false,
        }
    }

    /// `getAllowedSet()`: the classes, lowercased, after checking that each
    /// is a class name, as `unserialize()` checks them.
    fn allowed_set(&self, function: &str) -> Result<Option<HashSet<String>>, Error> {
        let Some(classes) = &self.allowed_classes else {
            return Ok(None);
        };
        let mut set = HashSet::new();
        for class in classes {
            if class
                .bytes()
                .any(|b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'\\' || b >= 0x80))
            {
                return Err(Error(format!(
                    "{function}(): Argument $allowed_classes must be an array of class names, \"{}\" given",
                    class.split('\0').next().unwrap_or_default()
                )));
            }
            set.insert(class.to_ascii_lowercase());
        }
        Ok(Some(set))
    }
}

/// `deepclone_to_array($value, $allowed_classes, $allow_named_closures)`.
pub fn to_array_with_options(value: &Value, options: &Options) -> Result<PhpArray, Error> {
    let static_value = || {
        let mut data = PhpArray::new();
        data.insert("value", value.clone());
        data
    };
    match value {
        Value::Array(a) if a.is_empty() => return Ok(static_value()),
        Value::Array(_) => {}
        Value::Object(o) if o.downcast_ref::<EnumCase>().is_none() => {}
        Value::Resource(resource) => {
            return Err(not_instantiable(&format!(
                "{} resource",
                get_resource_type(resource)
            )));
        }
        _ => return Ok(static_value()),
    }
    let mut writer = Writer {
        allowed: options.allowed_set("deepclone_to_array")?,
        ..Writer::default()
    };
    let mut is_static = true;
    let (prepared, top_mask) = writer.prepare(&PhpArray::list([value.clone()]), &mut is_static)?;
    if is_static {
        return Ok(static_value());
    }
    let prepared = prepared.get(&Key::Int(0)).cloned().unwrap_or(Value::Null);
    let prepared_mask = if matches!(prepared, Value::Int(_)) {
        None
    } else {
        top_mask.and_then(|m| m.get(&Key::Int(0)).cloned())
    };
    Ok(writer.finish(prepared, prepared_mask))
}

/// `deepclone_to_array($object)` for an object that is not a PHP value
/// here (cache's `ValueWrapper`, whose class name is not UTF-8): its class
/// and its state.
pub fn to_array_of(class: &[u8], state: State) -> Result<PhpArray, Error> {
    let mut writer = Writer::default();
    let id = writer.add(None, PhpString::from(class), state)?;
    Ok(writer.finish(Value::Int(to_int(id)), None))
}

/// Builds the objects of a payload.
struct Reader<'a> {
    classes: Vec<PhpString>,
    /// Class index and wakeup flag, by id.
    meta: Vec<(usize, i64)>,
    properties: &'a PhpArray,
    resolve: &'a PhpArray,
    /// The `__unserialize()` states, by object id.
    states: HashMap<i64, (Value, Option<Value>)>,
    objects: Vec<Option<Object>>,
    /// The hooks of the objects made empty first, by id.
    mutable: Vec<Option<MutableClass>>,
    building: Vec<bool>,
    build: &'a BuildWith,
}

impl Reader<'_> {
    /// The objects of mutable classes are made empty first, so that they
    /// can refer to each other.
    fn make_mutable(&mut self) -> Result<(), Error> {
        for index in 0..self.meta.len() {
            let class = self.classes[self.meta[index].0].clone();
            if let Some(Hooks::Mutable(hooks)) = hooks(class.as_bytes()) {
                self.objects[index] = Some((hooks.instantiate)()?);
                self.mutable[index] = Some(hooks);
            }
        }
        Ok(())
    }

    /// Then their properties are written.
    fn hydrate_mutable(&mut self) -> Result<(), Error> {
        for index in 0..self.meta.len() {
            let Some(hooks) = self.mutable[index].clone() else {
                continue;
            };
            if self.meta[index].1 < 0 {
                continue;
            }
            let id = to_int(index);
            let object = self.object(id)?;
            for property in self.properties_of(id)? {
                (hooks.hydrate)(&object, &property.scope, &property.name, property.value)?;
            }
        }
        Ok(())
    }

    /// Then `__wakeup()` and `__unserialize()` run in the payload's order.
    fn run_states(&mut self, order: Vec<(i64, bool)>) -> Result<(), Error> {
        for (id, unserialize) in order {
            let Some(hooks) = usize::try_from(id)
                .ok()
                .and_then(|index| self.mutable.get(index).cloned().flatten())
            else {
                continue;
            };
            let object = self.object(id)?;
            if !unserialize {
                if let Some(wakeup) = &hooks.wakeup {
                    wakeup(&object)?;
                }
                continue;
            }
            let Some(call) = &hooks.unserialize else {
                return Err(value_error(format!(
                    "Argument #1 ($data) \"states\" entry references object id {id} whose class {} has no __unserialize() method",
                    object.class()
                )));
            };
            let (state, mask) = self.states.get(&id).cloned().unwrap_or_default();
            let state = match mask {
                Some(mask) => self.resolve_mask(state, &mask)?,
                None => state,
            };
            let Value::Array(state) = state else {
                return Err(value_error(format!(
                    "{}::__unserialize(): Argument #1 ($data) must be of type array",
                    object.class()
                )));
            };
            call(&object, state)?;
        }
        Ok(())
    }

    fn object(&mut self, id: i64) -> Result<Object, Error> {
        let index = usize::try_from(id)
            .ok()
            .filter(|&i| i < self.meta.len())
            .ok_or_else(|| value_error(format!("malformed payload, unknown object id {id}")))?;
        if let Some(object) = &self.objects[index] {
            return Ok(object.clone());
        }
        if self.building[index] {
            return Err(value_error(
                "a cycle between objects cannot be built by this port",
            ));
        }
        self.building[index] = true;
        let (class_index, wakeup) = self.meta[index];
        let class = self.classes[class_index].clone();
        if class.as_bytes().get(1) == Some(&b':') {
            let object = unserialize_entry(class.as_bytes(), id)?;
            self.objects[index] = Some(object.clone());
            self.building[index] = false;
            return Ok(object);
        }
        let restored = if wakeup < 0 {
            let (state, mask) = self.states.get(&id).cloned().ok_or_else(|| {
                value_error(format!(
                    "Argument #1 ($data) \"objectMeta\" entry {id} flags object for state replay but no matching \"states\" entry was found"
                ))
            })?;
            let state = match mask {
                Some(mask) => self.resolve_mask(state, &mask)?,
                None => state,
            };
            let Value::Array(state) = state else {
                return Err(value_error(format!(
                    "{}::__unserialize(): Argument #1 ($data) must be of type array",
                    String::from_utf8_lossy(class.as_bytes())
                )));
            };
            Restored::Unserialize(state)
        } else {
            Restored::Properties(self.properties_of(id)?)
        };
        let object = self.make(class.as_bytes(), restored)?;
        self.objects[index] = Some(object.clone());
        self.building[index] = false;
        Ok(object)
    }

    /// The properties of the object `id`, their object ids resolved.
    fn properties_of(&mut self, id: i64) -> Result<Vec<Property>, Error> {
        let mut found = Vec::new();
        let key = Key::Int(id);
        for (scope, scope_properties) in self.properties.iter() {
            let Value::Array(scope_properties) = scope_properties else {
                return Err(value_error(
                    "Argument #1 ($data) \"properties\" entries must be of type array",
                ));
            };
            let scope_resolve = array_at(self.resolve, scope);
            for (name, values) in scope_properties.iter() {
                let Value::Array(values) = values else {
                    return Err(value_error(
                        "Argument #1 ($data) \"properties\" values must be of type array",
                    ));
                };
                let Some(value) = values.get(&key) else {
                    continue;
                };
                let mask = scope_resolve
                    .and_then(|r| array_at(r, name))
                    .and_then(|r| r.get(&key))
                    .cloned();
                let value = match mask {
                    Some(mask) => self.resolve_mask(value.clone(), &mask)?,
                    None => value.clone(),
                };
                found.push((scope.clone(), name.clone(), value));
            }
        }
        Ok(found
            .into_iter()
            .map(|(scope, name, value)| Property {
                scope: String::from_utf8_lossy(&scope.bytes()).into_owned(),
                name,
                value,
            })
            .collect())
    }

    fn make(&self, class: &[u8], restored: Restored) -> Result<Object, Error> {
        if let Some(object) = (self.build)(class, restored.clone()) {
            return object;
        }
        match hooks(class) {
            Some(Hooks::Built { build, .. }) => build(restored),
            // Made empty before any object is built
            Some(Hooks::Mutable(_)) => Err(not_instantiable(&String::from_utf8_lossy(class))),
            None => Err(class_not_found(class)),
        }
    }

    /// `resolveWithMask()`: the object ids the mask marks replaced by
    /// their objects.
    fn resolve_mask(&mut self, value: Value, mask: &Value) -> Result<Value, Error> {
        match mask {
            Value::Bool(true) => match value {
                Value::Int(id) if id >= 0 => Ok(Value::Object(self.object(id)?)),
                Value::Int(_) => Err(value_error(
                    "hard references are not ported (php-value has no references)",
                )),
                other => Err(value_error(format!(
                    "malformed payload, object reference value must be of type int, {} given",
                    other.debug_type()
                ))),
            },
            Value::Array(mask) => {
                let Value::Array(mut array) = value else {
                    return Err(value_error(format!(
                        "malformed payload, array-mask value must be of type array, {} given",
                        value.debug_type()
                    )));
                };
                for (k, m) in mask.iter() {
                    if let Some(v) = array.get(k).cloned() {
                        let resolved = self.resolve_mask(v, m)?;
                        array.insert(k.clone(), resolved);
                    }
                }
                Ok(Value::Array(array))
            }
            Value::Bool(false) | Value::Int(_) | Value::String(_) => Err(value_error(
                "hard references, closures and enum references are not ported",
            )),
            _ => Ok(value),
        }
    }
}

/// `deepclone_from_array($data)`.
pub fn from_array(data: &PhpArray) -> Result<Value, Error> {
    from_array_with(data, &|_, _| None)
}

/// `deepclone_from_array($data)`, where `build` makes the objects of the
/// classes it knows (`None` for the others).
pub fn from_array_with(data: &PhpArray, build: &BuildWith) -> Result<Value, Error> {
    from_array_with_options(data, &Options::default(), build)
}

/// `deepclone_from_array($data, $allowed_classes, $allow_named_closures)`,
/// where `build` makes the objects of the classes it knows (`None` for the
/// others).
pub fn from_array_with_options(
    data: &PhpArray,
    options: &Options,
    build: &BuildWith,
) -> Result<Value, Error> {
    if let Some(value) = data.get(&Key::from("value")) {
        return Ok(value.clone());
    }
    let required = |key: &str| {
        data.get(&Key::from(key)).ok_or_else(|| {
            value_error(format!(
                "Argument #1 ($data) is missing required \"{key}\" key"
            ))
        })
    };
    let classes = match required("classes")? {
        Value::String(s) if s.as_bytes().is_empty() => Vec::new(),
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .values()
            .map(|v| match v {
                Value::String(s) => Ok(s.clone()),
                other => Err(value_error(format!(
                    "Argument #1 ($data) \"classes\" entries must be of type string, {} given",
                    other.debug_type()
                ))),
            })
            .collect::<Result<_, _>>()?,
        other => {
            return Err(value_error(format!(
                "Argument #1 ($data) \"classes\" must be of type string|array, {} given",
                other.debug_type()
            )));
        }
    };
    check_allowed(&classes, options)?;
    let meta = object_meta(required("objectMeta")?, classes.len())?;
    if meta.iter().any(|&(c, _)| c >= classes.len()) {
        return Err(value_error(
            "Argument #1 ($data) \"objectMeta\" references class index 0 but \"classes\" is empty",
        ));
    }
    let empty = PhpArray::new();
    let optional = |key: &str| -> Result<&PhpArray, Error> {
        match data.get(&Key::from(key)) {
            None => Ok(&empty),
            Some(Value::Array(a)) => Ok(a),
            Some(other) => Err(value_error(format!(
                "Argument #1 ($data) \"{key}\" must be of type array, {} given",
                other.debug_type()
            ))),
        }
    };
    let properties = optional("properties")?;
    let resolve = optional("resolve")?;
    let (states, order) = states_of(optional("states")?)?;
    if let Some(refs) = data.get(&Key::from("refs"))
        && !matches!(refs, Value::Array(a) if a.is_empty())
    {
        return Err(value_error(
            "hard references are not ported (php-value has no references)",
        ));
    }

    let count = meta.len();
    let mut reader = Reader {
        classes,
        meta,
        properties,
        resolve,
        states,
        objects: vec![None; count],
        mutable: vec![None; count],
        building: vec![false; count],
        build,
    };
    reader.make_mutable()?;
    reader.hydrate_mutable()?;
    reader.run_states(order)?;
    // Every other object is built, as PHP builds them all.
    for id in 0..count {
        reader.object(to_int(id))?;
    }
    let prepared = required("prepared")?.clone();
    match (prepared, data.get(&Key::from("mask"))) {
        (Value::Int(id), _) if id >= 0 => Ok(Value::Object(reader.object(id)?)),
        (Value::Int(id), _) => Err(value_error(format!(
            "Argument #1 ($data) \"prepared\" references unknown ref id {}",
            id.unsigned_abs()
        ))),
        (prepared, Some(mask)) => reader.resolve_mask(prepared, mask),
        (prepared, None) => Ok(prepared),
    }
}

/// Refuses a payload naming a class that `options` does not allow.
fn check_allowed(classes: &[PhpString], options: &Options) -> Result<(), Error> {
    if let Some(allowed) = options.allowed_set("deepclone_from_array")? {
        for class in classes {
            if !allowed.contains(&String::from_utf8_lossy(class.as_bytes()).to_ascii_lowercase()) {
                return Err(value_error(format!(
                    "class \"{}\" is not allowed",
                    String::from_utf8_lossy(
                        class
                            .as_bytes()
                            .split(|&b| b == 0)
                            .next()
                            .unwrap_or_default()
                    )
                )));
            }
        }
    }
    Ok(())
}

/// The class index and wakeup flag of each object, from `objectMeta`.
fn object_meta(meta: &Value, class_count: usize) -> Result<Vec<(usize, i64)>, Error> {
    match meta {
        Value::Int(n) => {
            let n = usize::try_from(*n).map_err(|_| {
                value_error(format!(
                    "Argument #1 ($data) \"objectMeta\" count must be non-negative, {n} given"
                ))
            })?;
            if n > 0x10_0000 {
                return Err(value_error(format!(
                    "Argument #1 ($data) \"objectMeta\" count out of range: {n}"
                )));
            }
            Ok(vec![(0, 0); n])
        }
        Value::Array(a) => a
            .iter()
            .map(|(id, v)| {
                let (class, wakeup) = match v {
                    Value::Int(c) => (*c, 0),
                    Value::Array(pair) => match (pair.get(&Key::Int(0)), pair.get(&Key::Int(1))) {
                        (Some(Value::Int(c)), Some(Value::Int(w))) => (*c, *w),
                        _ => {
                            return Err(value_error(format!(
                                "Argument #1 ($data) \"objectMeta\" entry {} must be [int, int]",
                                String::from_utf8_lossy(&id.bytes())
                            )));
                        }
                    },
                    other => {
                        return Err(value_error(format!(
                            "Argument #1 ($data) \"objectMeta\" entry {} must be of type int|array, {} given",
                            String::from_utf8_lossy(&id.bytes()),
                            other.debug_type()
                        )));
                    }
                };
                let class = usize::try_from(class)
                    .ok()
                    .filter(|&c| c < class_count)
                    .ok_or_else(|| {
                        value_error(format!(
                            "Argument #1 ($data) \"objectMeta\" entry {} has out-of-range class index {class}",
                            String::from_utf8_lossy(&id.bytes())
                        ))
                    })?;
                Ok((class, wakeup))
            })
            .collect(),
        other => Err(value_error(format!(
                "Argument #1 ($data) \"objectMeta\" must be of type int|array, {} given",
                other.debug_type()
        ))),
    }
}

/// The `__unserialize()` states (their value and mask) by object id, and
/// the order of the `__wakeup()` (`false`) and `__unserialize()` (`true`)
/// calls.
type States = (HashMap<i64, (Value, Option<Value>)>, Vec<(i64, bool)>);

fn states_of(states: &PhpArray) -> Result<States, Error> {
    let mut found = HashMap::new();
    let mut order = Vec::new();
    for state in states.values() {
        match state {
            Value::Array(state) => {
                let Some(Value::Int(id)) = state.get(&Key::Int(0)) else {
                    return Err(value_error(
                        "Argument #1 ($data) malformed \"states\" entry: expected [int, mixed, mixed?]",
                    ));
                };
                let value = state.get(&Key::Int(1)).cloned().unwrap_or(Value::Null);
                found.insert(*id, (value, state.get(&Key::Int(2)).cloned()));
                order.push((*id, true));
            }
            Value::Int(id) => order.push((*id, false)),
            other => {
                return Err(value_error(format!(
                    "Argument #1 ($data) \"states\" entry must be of type int|array, {} given",
                    other.debug_type()
                )));
            }
        }
    }
    Ok((found, order))
}

/// PHP's own classes and interfaces that exist but that this port cannot
/// instantiate: `deepclone_hydrate()` refuses them as PHP refuses them
/// (`NotInstantiableException`), where a class that does not exist is
/// `ClassNotFoundException`.
const NOT_INSTANTIABLE: &[&str] = &[
    "Closure",
    "Generator",
    "IteratorIterator",
    "RecursiveIteratorIterator",
    "ReflectionClass",
    "ReflectionFunction",
    "ReflectionGenerator",
    "ReflectionMethod",
    "ReflectionNamedType",
    "ReflectionProperty",
    "SplFileInfo",
    "SplFileObject",
    "SplHeap",
    "SplMaxHeap",
    "SplMinHeap",
    "Throwable",
    "Traversable",
];

/// `deepclone_hydrate($class)`: a new object of `class` made without its
/// constructor.
///
/// # Errors
///
/// `Class "<class>" not found.` for a class that is not known,
/// `Type "<class>" is not instantiable.` for one that cannot be made empty.
pub fn instantiate(class: &str) -> Result<Object, Error> {
    match hooks(class.as_bytes()) {
        Some(Hooks::Mutable(hooks)) => (hooks.instantiate)(),
        Some(Hooks::Built { .. }) => Err(not_instantiable(class)),
        None if NOT_INSTANTIABLE
            .iter()
            .any(|known| known.eq_ignore_ascii_case(class)) =>
        {
            Err(not_instantiable(class))
        }
        None => Err(class_not_found(class.as_bytes())),
    }
}

/// `deepclone_hydrate($object, $vars)`: writes each property of `vars`,
/// whose keys are a property's name (the one the object's class sees),
/// `"\0*\0name"` (a protected one) or `"\0Class\0name"` (a private one of
/// the class or a parent).
///
/// # Errors
///
/// `\ValueError` for a malformed key or a scope that is not the class or
/// a parent; what the class's [`MutableClass::hydrate`] refuses.
pub fn hydrate(object: &Object, vars: &PhpArray) -> Result<(), Error> {
    if vars.is_empty() {
        return Ok(());
    }
    let class = object.class().to_owned();
    let Some(Hooks::Mutable(hooks)) = hooks(class.as_bytes()) else {
        return Err(not_instantiable(&class));
    };
    for (name, value) in vars.iter() {
        let bytes = name.bytes();
        let (scope, real) = if bytes.first() == Some(&0) {
            let rest = &bytes[1..];
            let Some(sep) = rest.iter().position(|&b| b == 0) else {
                return Err(hydrate_error("contains an invalid mangled key"));
            };
            let (scope, real) = (&rest[..sep], &rest[sep + 1..]);
            if scope.is_empty() || real.contains(&0) {
                return Err(hydrate_error("contains an invalid mangled key"));
            }
            let scope = String::from_utf8_lossy(scope).into_owned();
            if scope != "*" && !scope.eq_ignore_ascii_case(&class) && !object.instance_of(&scope) {
                return Err(hydrate_error(format!(
                    "key scope \"{scope}\" is not a parent of \"{class}\""
                )));
            }
            let scope = if scope == "*" { class.clone() } else { scope };
            (scope, Key::from_bytes(real))
        } else {
            (class.clone(), name.clone())
        };
        (hooks.hydrate)(object, &scope, &real, value.clone())?;
    }
    Ok(())
}

fn hydrate_error(message: impl fmt::Display) -> Error {
    Error(format!(
        "deepclone_hydrate(): Argument #2 ($vars) {message}"
    ))
}
