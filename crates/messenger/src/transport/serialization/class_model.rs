//! PHP classes as symfony/serializer reads them: the serializer finds
//! the attributes of an object with reflection (its properties, getters
//! and constructor), so each class that the messenger [`Serializer`]
//! normalizes or denormalizes is described here: a [`ClassModel`] holds
//! its declaration ([`ClassInfo`]) and the bodies of its methods, and a
//! [`ModelObject`] is an object of it, with its property values in a
//! [`PropertyStore`].
//!
//! [`ClassModel::declare`] makes a class known to the serializer (the
//! class table of `symfony-type-info`, and how to create its objects)
//! and to messenger's `is_a()` ([`classes::register_class_info`]).
//!
//! [`Serializer`]: super::serializer::Serializer
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

use super::classes;
use crate::stamp::StampInterface;

/// The body of a method: `$this` and the arguments (already checked
/// against the declared types).
pub type MethodBody = Arc<dyn Fn(&ModelObject, &[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// A class: its declaration and the bodies of its methods.
#[derive(Clone)]
pub struct ClassModel {
    info: ClassInfo,
    promoted: Vec<String>,
    constructor: Vec<ParameterInfo>,
    bodies: HashMap<String, MethodBody>,
}

impl fmt::Debug for ClassModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClassModel")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

static MODELS: LazyLock<RwLock<HashMap<String, Arc<ClassModel>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

impl ClassModel {
    /// `class $class {}`.
    pub fn new(class: &str) -> Self {
        Self {
            info: ClassInfo::new(class),
            promoted: Vec::new(),
            constructor: Vec::new(),
            bodies: HashMap::new(),
        }
    }

    /// `implements $interface`.
    #[must_use]
    pub fn implements(mut self, interface: &str) -> Self {
        self.info = self.info.implements(interface);
        self
    }

    /// `extends $parent`: the parent's methods and properties are
    /// inherited.
    #[must_use]
    pub fn extends(mut self, parent: &Self) -> Self {
        self.info = self.info.extends(&parent.info);
        if self.constructor.is_empty() {
            self.constructor.clone_from(&parent.constructor);
        }
        for (name, body) in &parent.bodies {
            self.bodies
                .entry(name.clone())
                .or_insert_with(|| Arc::clone(body));
        }
        self
    }

    /// A property: `$visibility $ty $name` (`ty` empty for an untyped
    /// one).
    #[must_use]
    pub fn property(mut self, visibility: Visibility, ty: &str, name: &str) -> Self {
        let mut property = PropertyInfo::new(name).visibility(visibility);
        if !ty.is_empty() {
            property = property.typed(ty);
        }
        self.info = self.info.property(property);
        self
    }

    /// A promoted constructor parameter: `private $ty $name` (or another
    /// visibility), which the constructor assigns.
    #[must_use]
    pub fn promoted(mut self, visibility: Visibility, ty: &str, name: &str) -> Self {
        self = self.property(visibility, ty, name);
        self.promoted.push(name.to_owned());
        self.constructor.push(ParameterInfo::new(name).typed(ty));
        self.constructor_body()
    }

    /// A constructor parameter that is not promoted (`ty` empty for an
    /// untyped one): the body given with [`ClassModel::method`] for
    /// `__construct` assigns it, else the property of the same name.
    #[must_use]
    pub fn parameter(mut self, ty: &str, name: &str, default: Option<Value>) -> Self {
        let mut parameter = ParameterInfo::new(name);
        if !ty.is_empty() {
            parameter = parameter.typed(ty);
        }
        if let Some(default) = default {
            parameter = parameter.optional(default);
        }
        self.constructor.push(parameter);
        self.constructor_body()
    }

    /// The last constructor parameter as an optional one, with `default`.
    #[must_use]
    pub fn optional(mut self, default: Value) -> Self {
        if let Some(last) = self.constructor.pop() {
            self.constructor.push(last.optional(default));
        }
        self.constructor_body()
    }

    /// The constructor's declaration; unless [`ClassModel::method`] gave
    /// its body, it assigns each parameter (or its default) to the
    /// property of the same name.
    fn constructor_body(mut self) -> Self {
        let mut constructor = MethodInfo::new("__construct");
        for parameter in &self.constructor {
            constructor = constructor.parameter(parameter.clone());
        }
        self.info = self.info.method(constructor);
        self.bodies
            .entry("__construct".to_owned())
            .or_insert_with(|| {
                Arc::new(|this: &ModelObject, arguments: &[Value]| {
                    for (index, parameter) in this.model.constructor.iter().enumerate() {
                        let value = arguments
                            .get(index)
                            .cloned()
                            .or_else(|| parameter.default.clone());
                        if let Some(value) = value {
                            this.set(&parameter.name, value);
                        }
                    }
                    Ok(Value::Null)
                })
            });
        self
    }

    /// A method with its declaration and body (`__construct` included:
    /// its parameters stay those of [`ClassModel::promoted`] and
    /// [`ClassModel::parameter`]).
    #[must_use]
    pub fn method(
        mut self,
        method: MethodInfo,
        body: impl Fn(&ModelObject, &[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        let name = method.name.to_ascii_lowercase();
        if name == "__construct" {
            let mut constructor = method;
            constructor.parameters.clone_from(&self.constructor);
            self.info = self.info.method(constructor);
        } else {
            self.info = self.info.method(method);
        }
        self.bodies.insert(name, Arc::new(body));
        self
    }

    /// `public function $method(): $ty { return $this->$property; }`.
    #[must_use]
    pub fn getter(self, method: &str, ty: &str, property: &str) -> Self {
        let property = property.to_owned();
        let class = self.info.name.clone();
        self.method(MethodInfo::new(method).returns(ty), move |this, _| {
            this.store.get(&property).ok_or_else(|| {
                Thrown::new(
                    "Error",
                    format!(
                        "Typed property {class}::${property} must not be accessed before initialization"
                    ),
                    0,
                )
            })
        })
    }

    /// The class's declaration.
    pub const fn info(&self) -> &ClassInfo {
        &self.info
    }

    /// The names of the promoted constructor parameters.
    pub fn promoted_properties(&self) -> &[String] {
        &self.promoted
    }

    /// The class name.
    pub fn class(&self) -> &str {
        &self.info.name
    }

    /// Declares the class (once per name: a later model replaces it).
    pub fn declare(self) -> Arc<Self> {
        let model = Arc::new(self);
        let source = ClassSource {
            promoted_properties: model.promoted.clone(),
            ..ClassSource::default()
        };
        class_table::declare_with_source(model.info.clone(), ClassKind::Class, source);
        classes::register_class_info(&model.info);
        let make = Arc::clone(&model);
        symfony_serializer::php::register_class(
            &model.info.name,
            Arc::new(move || Arc::new(ModelObject::new(Arc::clone(&make))) as Object),
        );
        MODELS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(model.info.name.to_ascii_lowercase(), Arc::clone(&model));
        model
    }

    /// The declared model of `class`.
    pub fn of(class: &str) -> Option<Arc<Self>> {
        MODELS
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&class.trim_start_matches('\\').to_ascii_lowercase())
            .cloned()
    }
}

/// An object of a [`ClassModel`].
pub struct ModelObject {
    model: Arc<ClassModel>,
    store: PropertyStore,
}

impl fmt::Debug for ModelObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelObject")
            .field("class", &self.model.info.name)
            .field("properties", &self.store.to_array())
            .finish()
    }
}

impl ModelObject {
    /// `newInstanceWithoutConstructor()`: properties at their defaults.
    pub fn new(model: Arc<ClassModel>) -> Self {
        let store = PropertyStore::new(&model.info);
        Self { model, store }
    }

    /// An object whose properties are `properties` (by name, or by the
    /// names `serialize()` gives private and protected ones).
    pub fn with_properties(model: Arc<ClassModel>, properties: &PhpArray) -> Self {
        let object = Self::new(model);
        for (name, value) in classes::declared(properties, &object.model.info.name) {
            object.store.set(&name, value);
        }
        object
    }

    /// `$this->$name` (`null` when unset).
    pub fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or(Value::Null)
    }

    /// `$this->$name = $value`.
    pub fn set(&self, name: &str, value: Value) {
        self.store.set(name, value);
    }

    /// The property values by name.
    pub fn values(&self) -> PhpArray {
        self.store.to_array()
    }

    /// The object's class.
    pub fn model(&self) -> &Arc<ClassModel> {
        &self.model
    }
}

impl PhpObject for ModelObject {
    fn class(&self) -> &str {
        &self.model.info.name
    }

    /// The properties as `(array)` names them: `"\0Class\0name"` for a
    /// private one, `"\0*\0name"` for a protected one.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        for (key, value) in self.store.to_array().iter() {
            let name = String::from_utf8_lossy(&key.bytes()).into_owned();
            let declared = self.model.info.get_property(&name);
            let key = match declared.map(|p| (p.visibility, p.class.as_str())) {
                Some((Visibility::Private, class)) => format!("\0{class}\0{name}"),
                Some((Visibility::Protected, _)) => format!("\0*\0{name}"),
                _ => name,
            };
            properties.insert(key, value.clone());
        }
        properties
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.model.info)
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.model.info.name.eq_ignore_ascii_case(class)
            || self
                .model
                .info
                .parents
                .iter()
                .chain(&self.model.info.interfaces)
                .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.model
            .info
            .methods
            .iter()
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let body = self.model.bodies.get(&name.to_ascii_lowercase())?;
        Some(body(self, arguments))
    }
}

/// An object of a stamp class that has no Rust struct (a test's own
/// stamp) is a stamp itself.
impl StampInterface for ModelObject {}
