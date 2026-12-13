//! Port of Symfony\Component\Console\Attribute\MapInput.php: maps a
//! command's input into an object (a DTO) whose properties carry
//! `#[Argument]`, `#[Option]` or a nested `#[MapInput]`.
//!
//! PHP reflects the class. Here the class is declared
//! ([`register_input_class`]): its `ClassInfo` (the properties' names,
//! types, defaults, visibility) and the attributes on its properties. An
//! instance ([`InputObject`]) keeps its property values in a
//! `PropertyStore`, as `newInstanceWithoutConstructor()` leaves typed
//! properties uninitialized. Not ported: the interactive attributes
//! (`#[Interact]`, `#[Ask]`; `getPropertyInteractions()`,
//! `getMethodInteractions()`) and what only they use (`setValue()`,
//! `createInstance()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/MapInput.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::reflection::{
    ClassInfo, ParameterInfo, PropertyInfo, PropertyKind, PropertyStore, Visibility,
};
use php_value::{PhpArray, PhpObject, Value};

use super::argument::Argument;
use super::option::Option as OptionAttribute;
use super::reflection::reflection_member::{
    AttributeKind, MemberAttribute, Parameter, ReflectionMember,
};
use crate::exception::{ConsoleError, Result};

/// A property of a declared input class, as a member.
#[derive(Debug, Clone)]
pub struct InputProperty {
    /// Its name, type, default value and attributes.
    pub parameter: Parameter,
    /// Its visibility (`isPublic()`).
    pub visibility: Visibility,
    /// Static or not (`isStatic()`).
    pub kind: PropertyKind,
}

/// A class `#[MapInput]` can map: what reflection reports of it.
#[derive(Debug)]
pub struct InputClass {
    /// Its name and properties.
    pub info: Arc<ClassInfo>,
    /// Its properties in declaration order, with their attributes.
    pub properties: Vec<InputProperty>,
}

impl InputClass {
    /// `$class->name`.
    pub fn name(&self) -> &str {
        &self.info.name
    }

    /// `newInstanceWithoutConstructor()`.
    pub fn new_instance_without_constructor(&self) -> InputObject {
        InputObject {
            store: PropertyStore::new(&self.info),
            info: Arc::clone(&self.info),
        }
    }
}

/// A property as the parameter reflection would report: its type, and
/// its default value (an untyped property defaults to null; a typed one
/// without a default has none).
fn property_parameter(property: &PropertyInfo, attributes: Vec<MemberAttribute>) -> Parameter {
    let mut info = ParameterInfo::new(&property.name);
    info.ty.clone_from(&property.ty);
    match (&property.default, &property.ty) {
        (Some(default), _) => info = info.optional(default.clone()),
        (None, None) => info = info.optional(Value::Null),
        (None, Some(_)) => {}
    }
    Parameter { info, attributes }
}

/// The declared input classes, by lowercase name.
static INPUT_CLASSES: Mutex<Vec<(String, Arc<InputClass>)>> = Mutex::new(Vec::new());

/// Declares the class `info` with the attributes on its properties (by
/// property name), replacing an earlier declaration of the same name.
pub fn register_input_class(info: ClassInfo, attributes: &[(String, Vec<MemberAttribute>)]) {
    let properties = info
        .properties
        .iter()
        .map(|property| {
            let on_property = attributes
                .iter()
                .find(|(name, _)| *name == property.name)
                .map_or_default(|(_, attributes)| attributes.clone());
            InputProperty {
                parameter: property_parameter(property, on_property),
                visibility: property.visibility,
                kind: property.kind,
            }
        })
        .collect();
    let class = Arc::new(InputClass {
        info: Arc::new(info),
        properties,
    });
    let key = class.name().trim_start_matches('\\').to_ascii_lowercase();
    let mut classes = INPUT_CLASSES.lock().unwrap_or_else(PoisonError::into_inner);
    classes.retain(|(name, _)| *name != key);
    classes.push((key, class));
}

/// The declared input class `name` (`class_exists()`).
pub fn input_class(name: &str) -> Option<Arc<InputClass>> {
    let key = name.trim_start_matches('\\').to_ascii_lowercase();
    INPUT_CLASSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(n, _)| *n == key)
        .map(|(_, class)| Arc::clone(class))
}

/// An object of a declared input class.
#[derive(Debug)]
pub struct InputObject {
    info: Arc<ClassInfo>,
    store: PropertyStore,
}

impl InputObject {
    /// `$object->$name = $value`.
    pub fn set(&self, name: &str, value: Value) {
        self.store.set(name, value);
    }

    /// The object as a PHP value.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for InputObject {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.store.get_bytes(name)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// What a property of the class maps: an argument, an option or a nested
/// input.
#[derive(Clone, Debug)]
pub enum Spec {
    Argument(Argument),
    Option(OptionAttribute),
    MapInput(Box<MapInput>),
}

/// `#[MapInput]`.
#[derive(Clone, Debug, Default)]
pub struct MapInput {
    /// `$validationGroups`.
    pub validation_groups: Option<Vec<String>>,
    /// `$definition`: the mapped properties by name, in declaration order.
    definition: Vec<(String, Spec)>,
    /// `$class`, once read from a member.
    class: Option<Arc<InputClass>>,
}

impl MapInput {
    /// `MapInput::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\MapInput";

    /// `new MapInput($validationGroups)`.
    pub fn new(validation_groups: Option<Vec<String>>) -> Self {
        Self {
            validation_groups,
            ..Self::default()
        }
    }

    /// `MapInput::tryFrom($member)`: the attribute on the member, with the
    /// definition read from its class, or `None`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a member without a named type, a class that
    /// is not declared, a mapped property that is not public or is
    /// static, or a class without arguments or options; what the
    /// properties' attributes throw.
    pub fn try_from(member: &ReflectionMember<'_>) -> Result<Option<Self>> {
        let Some(MemberAttribute::MapInput(mut this)) =
            member.get_attribute(AttributeKind::MapInput)
        else {
            return Ok(None);
        };

        let Some(type_name) = member.get_type_name() else {
            return Err(ConsoleError::Logic(format!(
                "The input {} \"{}\" must have a named type.",
                member.get_member_name(),
                member.get_name()
            )));
        };

        let Some(class) = input_class(type_name) else {
            return Err(ConsoleError::Logic(format!(
                "The input class \"{type_name}\" does not exist."
            )));
        };

        let mut definition = Vec::new();
        for property in &class.properties {
            let member = ReflectionMember::property(&property.parameter, class.name());
            let name = member.get_name().to_owned();
            let spec = if let Some(argument) = Argument::try_from(&member)? {
                Some(Spec::Argument(argument))
            } else if let Some(option) = OptionAttribute::try_from(&member)? {
                Some(Spec::Option(option))
            } else {
                Self::try_from(&member)?.map(|input| Spec::MapInput(Box::new(input)))
            };

            if let Some(spec) = spec {
                if property.visibility != Visibility::Public
                    || property.kind == PropertyKind::Static
                {
                    return Err(ConsoleError::Logic(format!(
                        "The input property \"{}::${name}\" must be public and non-static.",
                        class.name()
                    )));
                }
                definition.push((name, spec));
            }
        }

        if definition.is_empty() {
            return Err(ConsoleError::Logic(format!(
                "The input class \"{}\" must have at least one argument or option.",
                class.name()
            )));
        }

        this.definition = definition;
        this.class = Some(class);
        Ok(Some(this))
    }

    /// `getArguments()`: the arguments, nested inputs' included.
    pub fn get_arguments(&self) -> Vec<Argument> {
        self.definition
            .iter()
            .flat_map(|(_, spec)| match spec {
                Spec::Argument(argument) => vec![argument.clone()],
                Spec::MapInput(input) => input.get_arguments(),
                Spec::Option(_) => Vec::new(),
            })
            .collect()
    }

    /// `getOptions()`: the options, nested inputs' included.
    pub fn get_options(&self) -> Vec<OptionAttribute> {
        self.definition
            .iter()
            .flat_map(|(_, spec)| match spec {
                Spec::Option(option) => vec![option.clone()],
                Spec::MapInput(input) => input.get_options(),
                Spec::Argument(_) => Vec::new(),
            })
            .collect()
    }

    /// `getClass()`: set once read from a member.
    pub fn get_class(&self) -> Option<&Arc<InputClass>> {
        self.class.as_ref()
    }

    /// `getDefinition()`.
    pub fn get_definition(&self) -> &[(String, Spec)] {
        &self.definition
    }
}
