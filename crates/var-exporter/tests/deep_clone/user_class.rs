//! Objects of the PHP classes that upstream's tests declare, as PHP's
//! reflection and unserialization see them: each class's declared
//! properties (declaring class, visibility, `readonly`, default value),
//! and its `__sleep()`, `__wakeup()`, `__serialize()` and `__unserialize()`
//! methods. An object keeps one value per declared property (none while
//! it is uninitialized or unset) and its dynamic properties.
//! [`UserClass::register`] declares the class to
//! [`php2rs_rustfony_var_exporter::deep_clone`].
//!
//! Upstream: none

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::value::{Object, Thrown, new_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_var_exporter::Error;
use php2rs_rustfony_var_exporter::deep_clone::{self, MutableClass, Property, State};

/// The visibility of a declared property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Protected,
    Private,
}

/// A declared property.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's readonly and private(set) modifiers"
)]
pub struct Declared {
    pub class: String,
    pub name: String,
    pub visibility: Visibility,
    pub readonly: bool,
    /// `None` for a typed property without a default (uninitialized).
    pub default: Option<Value>,
    /// `public private(set)`: written in the class's scope, as a
    /// `readonly` one.
    pub private_set: bool,
}

/// A method of a fixture class, written in Rust.
pub type Method = Arc<dyn Fn(&UserObject) + Send + Sync>;
/// `__sleep()`: the names of the properties to keep (mangled for a
/// non-public one, as PHP's `__sleep()` may give them).
pub type Sleep = Arc<dyn Fn(&UserObject) -> Vec<String> + Send + Sync>;
/// `__serialize()`.
pub type Serialize = Arc<dyn Fn(&UserObject) -> PhpArray + Send + Sync>;
/// `__unserialize($data)`.
pub type UnserializeMethod = Arc<dyn Fn(&UserObject, &PhpArray) + Send + Sync>;
/// `Serializable::serialize()`.
pub type SerializableMethod = Arc<dyn Fn(&UserObject) -> PhpString + Send + Sync>;
/// `Serializable::unserialize($data)`.
pub type UnserializableMethod = Arc<dyn Fn(&UserObject, &[u8]) + Send + Sync>;

/// A class declared by a test.
#[derive(Clone)]
pub struct UserClass {
    pub name: String,
    /// The parent classes, nearest first.
    pub parents: Vec<String>,
    /// The declared properties, the class's own first, then its parents'.
    pub properties: Vec<Declared>,
    pub sleep: Option<Sleep>,
    pub wakeup: Option<Method>,
    pub serialize: Option<Serialize>,
    pub unserialize: Option<UnserializeMethod>,
    /// For a class that implements `\Serializable`.
    pub serializable: Option<(SerializableMethod, UnserializableMethod)>,
}

impl std::fmt::Debug for UserClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl UserClass {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            parents: Vec::new(),
            properties: Vec::new(),
            sleep: None,
            wakeup: None,
            serialize: None,
            unserialize: None,
            serializable: None,
        }
    }

    /// `class Name extends Parent`: the parent's properties are inherited.
    #[must_use]
    pub fn extends(mut self, parent: &Self) -> Self {
        self.parents.push(parent.name.clone());
        self.parents.extend(parent.parents.iter().cloned());
        self.properties.extend(parent.properties.iter().cloned());
        self
    }

    /// A declared property of this class.
    #[must_use]
    pub fn property(
        mut self,
        name: &str,
        visibility: Visibility,
        readonly: bool,
        default: Option<Value>,
    ) -> Self {
        let declared = Declared {
            class: self.name.clone(),
            name: name.to_owned(),
            visibility,
            readonly,
            default,
            private_set: false,
        };
        let own = self
            .properties
            .iter()
            .filter(|p| p.class == self.name)
            .count();
        self.properties.insert(own, declared);
        self
    }

    /// `public $name = $default` (null without one).
    #[must_use]
    pub fn public(self, name: &str, default: Value) -> Self {
        self.property(name, Visibility::Public, false, Some(default))
    }

    /// `public private(set) <type> $name` (uninitialized until set).
    #[must_use]
    pub fn public_private_set(mut self, name: &str) -> Self {
        self = self.property(name, Visibility::Public, false, None);
        if let Some(declared) = self
            .properties
            .iter_mut()
            .find(|p| p.class == self.name && p.name == name)
        {
            declared.private_set = true;
        }
        self
    }

    /// `public readonly <type> $name` (uninitialized until set).
    #[must_use]
    pub fn public_readonly(self, name: &str) -> Self {
        self.property(name, Visibility::Public, true, None)
    }

    /// The property that code in `scope` sees as `name`.
    fn declared(&self, scope: &str, name: &str) -> Option<&Declared> {
        let scope_is_own = scope == "stdClass" || scope.eq_ignore_ascii_case(&self.name);
        self.properties.iter().find(|p| {
            p.name == name
                && (match p.visibility {
                    Visibility::Private => {
                        p.class
                            .eq_ignore_ascii_case(if scope_is_own { &self.name } else { scope })
                    }
                    _ => true,
                })
        })
    }

    /// The scope a payload gives the property: the declaring class, or
    /// `stdClass` for a public one that is not `readonly`.
    fn scope_of(declared: &Declared) -> String {
        if declared.visibility == Visibility::Public && !declared.readonly && !declared.private_set
        {
            "stdClass".to_owned()
        } else {
            declared.class.clone()
        }
    }

    /// `ReflectionClass::newInstanceWithoutConstructor()`.
    pub fn instantiate(self: &Arc<Self>) -> UserObject {
        let slots = self
            .properties
            .iter()
            .map(|p| (p.class.clone(), p.name.clone(), p.default.clone()))
            .collect();
        UserObject {
            class: Arc::clone(self),
            slots: RwLock::new(slots),
            dynamic: RwLock::new(PhpArray::new()),
        }
    }

    /// Declares the class to [`deep_clone`].
    pub fn register(self: &Arc<Self>) {
        let class = Arc::clone(self);
        let instantiated = Arc::clone(self);
        let wakeup = self.wakeup.clone().map(|wakeup| {
            Arc::new(move |object: &Object| {
                if let Some(object) = object.downcast_ref::<UserObject>() {
                    wakeup(object);
                }
                Ok(())
            }) as deep_clone::Wakeup
        });
        let unserialize = self.unserialize.clone().map(|unserialize| {
            Arc::new(move |object: &Object, data: PhpArray| {
                if let Some(object) = object.downcast_ref::<UserObject>() {
                    unserialize(object, &data);
                }
                Ok(())
            }) as deep_clone::Unserialize
        });
        if let Some((_, unserialize)) = self.serializable.clone() {
            let class = Arc::clone(self);
            deep_clone::register_serializable_class(
                &self.name,
                Arc::new(move |payload: &[u8]| {
                    let object = class.instantiate();
                    unserialize(&object, payload);
                    Ok(new_object(object))
                }),
            );
        }
        deep_clone::register_mutable_class(
            &self.name,
            MutableClass {
                describe: Arc::new(move |object: &Object| {
                    object
                        .downcast_ref::<UserObject>()
                        .filter(|o| Arc::ptr_eq(&o.class, &class))
                        .map(UserObject::state)
                }),
                instantiate: Arc::new(move || Ok(new_object(instantiated.instantiate()))),
                hydrate: Arc::new(|object: &Object, scope: &str, name: &Key, value: Value| {
                    let object = object
                        .downcast_ref::<UserObject>()
                        .ok_or_else(|| Error("not a user object".to_owned()))?;
                    object.hydrate(scope, &String::from_utf8_lossy(&name.bytes()), value)
                }),
                wakeup,
                unserialize,
            },
        );
    }
}

/// An object of a [`UserClass`].
#[derive(Debug)]
pub struct UserObject {
    class: Arc<UserClass>,
    /// Declaring class, name and value of each declared property.
    slots: RwLock<Vec<(String, String, Option<Value>)>>,
    dynamic: RwLock<PhpArray>,
}

impl UserObject {
    /// `$this->name` as the class's own code reads it (`None` when it is
    /// uninitialized).
    pub fn get(&self, name: &str) -> Option<Value> {
        self.read(&self.class.name, name)
    }

    /// `$this->name = $value` from the class's own code.
    pub fn set(&self, name: &str, value: Value) {
        self.write(&self.class.name, name, value);
    }

    /// `unset($this->name)`.
    pub fn unset(&self, name: &str) {
        if let Some(declared) = self.class.declared(&self.class.name, name) {
            for slot in self
                .slots
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .iter_mut()
            {
                if slot.0 == declared.class && slot.1 == name {
                    slot.2 = None;
                }
            }
        }
    }

    /// `$this->name` as code of the class `scope` reads it.
    pub fn get_in(&self, scope: &str, name: &str) -> Option<Value> {
        self.read(scope, name)
    }

    fn read(&self, scope: &str, name: &str) -> Option<Value> {
        match self.class.declared(scope, name) {
            Some(declared) => self
                .slots
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .find(|s| s.0 == declared.class && s.1 == name)
                .and_then(|s| s.2.clone()),
            None => self
                .dynamic
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&Key::from(name))
                .cloned(),
        }
    }

    /// Writes the property `name` that `scope` sees.
    pub fn write(&self, scope: &str, name: &str, value: Value) {
        match self.class.declared(scope, name) {
            Some(declared) => {
                for slot in self
                    .slots
                    .write()
                    .unwrap_or_else(PoisonError::into_inner)
                    .iter_mut()
                {
                    if slot.0 == declared.class && slot.1 == name {
                        slot.2 = Some(value.clone());
                    }
                }
            }
            None => {
                self.dynamic
                    .write()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(name, value);
            }
        }
    }

    /// Writes the property as unserialization does: a `readonly` one
    /// that is initialized only to the value it holds.
    pub fn hydrate(&self, scope: &str, name: &str, value: Value) -> Result<(), Error> {
        if let Some(declared) = self.class.declared(scope, name)
            && declared.readonly
            && let Some(current) = self.read(scope, name)
        {
            if current.identical(&value) {
                return Ok(());
            }
            return Err(Error(format!(
                "Cannot modify readonly property {}::${name}",
                declared.class
            )));
        }
        self.write(scope, name, value);
        Ok(())
    }

    /// The mangled name of a declared property, as `(array)` gives it.
    fn mangled(declared: &Declared) -> String {
        match declared.visibility {
            Visibility::Public => declared.name.clone(),
            Visibility::Protected => format!("\0*\0{}", declared.name),
            Visibility::Private => format!("\0{}\0{}", declared.class, declared.name),
        }
    }

    /// What `deepclone_to_array()` keeps of the object.
    pub fn state(&self) -> State {
        let class = &self.class;
        if let Some(serialize) = &class.serialize {
            let data = serialize(self);
            if class.unserialize.is_some() {
                return State::Unserialize(data);
            }
            // The keys name the properties that unserialize() writes
            let data = data
                .iter()
                .map(|(key, value)| {
                    let name = String::from_utf8_lossy(&key.bytes()).into_owned();
                    let mangled = class
                        .properties
                        .iter()
                        .find(|p| p.name == name)
                        .map_or(name, Self::mangled);
                    (Key::from(mangled.as_str()), value.clone())
                })
                .collect::<PhpArray>();
            return State::Properties {
                properties: self.by_scope(&data),
                wakeup: class.wakeup.is_some(),
            };
        }
        if class.unserialize.is_some() {
            return State::Unserialize(self.properties());
        }
        let array = match &class.sleep {
            Some(sleep) => {
                let names = sleep(self);
                let all = self.properties();
                let mut kept = PhpArray::new();
                for name in names {
                    let key = class
                        .properties
                        .iter()
                        .find(|p| p.name == name && p.visibility == Visibility::Public)
                        .map_or_else(|| name.clone(), Self::mangled);
                    if let Some(value) = all.get(&Key::from(key.as_str())) {
                        kept.insert(key.as_str(), value.clone());
                    } else if let Some(value) = self
                        .dynamic
                        .read()
                        .unwrap_or_else(PoisonError::into_inner)
                        .get(&Key::from(name.as_str()))
                    {
                        kept.insert(name.as_str(), value.clone());
                    }
                }
                kept
            }
            None => self.properties(),
        };
        // Without the properties that hold their default value
        let properties = self
            .by_scope(&array)
            .into_iter()
            .filter(|p| {
                let name = String::from_utf8_lossy(&p.name.bytes()).into_owned();
                !class.properties.iter().any(|d| {
                    d.name == name
                        && UserClass::scope_of(d) == p.scope
                        && d.default.as_ref().is_some_and(|v| v.identical(&p.value))
                })
            })
            .collect();
        State::Properties {
            properties,
            wakeup: class.wakeup.is_some(),
        }
    }

    /// The properties of an array keyed by mangled names, by scope.
    fn by_scope(&self, array: &PhpArray) -> Vec<Property> {
        array
            .iter()
            .map(|(key, value)| {
                let bytes = key.bytes();
                let text = String::from_utf8_lossy(&bytes).into_owned();
                let (scope, name) = if let Some(rest) = text.strip_prefix('\0') {
                    let (class, name) = rest.split_once('\0').unwrap_or(("", rest));
                    if class == "*" {
                        let scope = self
                            .class
                            .properties
                            .iter()
                            .find(|p| p.name == name && p.visibility == Visibility::Protected)
                            .map_or_else(|| "stdClass".to_owned(), |p| p.class.clone());
                        (scope, name.to_owned())
                    } else {
                        (class.to_owned(), name.to_owned())
                    }
                } else {
                    let scope = self
                        .class
                        .properties
                        .iter()
                        .find(|p| p.name == text && p.visibility == Visibility::Public)
                        .map_or_else(|| "stdClass".to_owned(), UserClass::scope_of);
                    (scope, text)
                };
                Property::new(scope, name.as_str(), value.clone())
            })
            .collect()
    }
}

impl PhpObject for UserObject {
    fn class(&self) -> &str {
        &self.class.name
    }

    /// `(array) $object`: the initialized declared properties, then the
    /// dynamic ones.
    fn properties(&self) -> PhpArray {
        let mut array = PhpArray::new();
        let slots = self.slots.read().unwrap_or_else(PoisonError::into_inner);
        for declared in &self.class.properties {
            let value = slots
                .iter()
                .find(|s| s.0 == declared.class && s.1 == declared.name)
                .and_then(|s| s.2.clone());
            if let Some(value) = value {
                array.insert(Self::mangled(declared).as_str(), value);
            }
        }
        for (name, value) in self
            .dynamic
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            array.insert(name.clone(), value.clone());
        }
        array
    }

    /// A public property, as code outside the class reads it.
    fn property(&self, name: &[u8]) -> Option<Value> {
        let name = String::from_utf8_lossy(name);
        match self.class.declared("stdClass", &name) {
            Some(d) if d.visibility != Visibility::Public => None,
            _ => self.read("stdClass", &name),
        }
    }

    fn serializable(&self) -> Option<PhpString> {
        let (serialize, _) = self.class.serializable.as_ref()?;
        Some(serialize(self))
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class
            .parents
            .iter()
            .any(|p| p.eq_ignore_ascii_case(class))
    }

    fn call_method(&self, _name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        None
    }
}
