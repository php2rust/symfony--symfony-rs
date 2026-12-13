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
//! masks that mark object ids in the values (`mask`, `resolve`).
//!
//! Not ported: PHP references (`php-value` has none), closures,
//! `Serializable`, internal classes with their own state (dates,
//! `ArrayObject`, `SplObjectStorage`, ...), lazy objects, the
//! `allowed_classes` list. Reading builds each object once its values are
//! built (children first), so a cycle between objects is refused, and
//! `__wakeup()` / `__unserialize()` are the class's builder, called in
//! that order rather than in the payload's `states` order.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/polyfill-deepclone DeepClone.php

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php_value::object::{EnumCase, StdClass};
use php_value::stream::get_resource_type;
use php_value::value::Object;
use php_value::{Key, PhpArray, PhpObject, PhpString, Value};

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

#[derive(Clone)]
struct Hooks {
    describe: Describe,
    build: Build,
}

static CLASSES: LazyLock<RwLock<HashMap<String, Hooks>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// Declares how objects of `class` are exported and built back.
pub fn register_class(class: &str, describe: Describe, build: Build) {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_ascii_lowercase(), Hooks { describe, build });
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

fn hooks(class: &[u8]) -> Option<Hooks> {
    let class = String::from_utf8_lossy(class);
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
            .map(|(describe, build)| Hooks { describe, build })
    })
}

/// `Type "<type>" is not instantiable.`, var-exporter's
/// `NotInstantiableTypeException`.
fn not_instantiable(type_name: &str) -> Error {
    Error(format!("Type \"{type_name}\" is not instantiable."))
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
    objects_count: i64,
}

fn address(object: &Object) -> *const () {
    std::ptr::from_ref::<dyn PhpObject>(&**object).cast::<()>()
}

fn describe(object: &Object) -> Result<State, Error> {
    if let Some(std) = object.downcast_ref::<StdClass>() {
        let properties = std
            .properties()
            .iter()
            .map(|(name, value)| Property::new(StdClass::CLASS, name.clone(), value.clone()))
            .collect();
        return Ok(State::Properties {
            properties,
            wakeup: false,
        });
    }
    let class = object.class();
    hooks(class.as_bytes())
        .and_then(|hooks| (hooks.describe)(object))
        .ok_or_else(|| not_instantiable(class))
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
    let mut writer = Writer::default();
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
    building: Vec<bool>,
    build: &'a BuildWith,
}

impl Reader<'_> {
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
        if class.eq_ignore_ascii_case(StdClass::CLASS.as_bytes()) {
            let Restored::Properties(properties) = restored else {
                return Err(value_error(
                    "Argument #1 ($data) \"states\" entry references an object whose class stdClass has no __unserialize() method",
                ));
            };
            let mut array = PhpArray::new();
            for property in properties {
                array.insert(property.name, property.value);
            }
            let Value::Object(object) = StdClass::object(array) else {
                return Err(not_instantiable(StdClass::CLASS));
            };
            return Ok(object);
        }
        match hooks(class) {
            Some(hooks) => (hooks.build)(restored),
            None => Err(Error(format!(
                "Class \"{}\" not found.",
                String::from_utf8_lossy(class.split(|&b| b == 0).next().unwrap_or_default())
            ))),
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
    let states = states_of(optional("states")?)?;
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
        building: vec![false; count],
        build,
    };
    // Every object is built, as PHP builds them all.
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

/// The `__unserialize()` states (their value and mask) by object id.
fn states_of(states: &PhpArray) -> Result<HashMap<i64, (Value, Option<Value>)>, Error> {
    let mut found = HashMap::new();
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
            }
            Value::Int(_) => {}
            other => {
                return Err(value_error(format!(
                    "Argument #1 ($data) \"states\" entry must be of type int|array, {} given",
                    other.debug_type()
                )));
            }
        }
    }
    Ok(found)
}
