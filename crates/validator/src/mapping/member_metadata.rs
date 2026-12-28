//! Port of Symfony\Component\Validator\Mapping\MemberMetadata.php,
//! PropertyMetadata.php and GetterMetadata.php: the constraints of a
//! property, or of a getter's value.
//!
//! Classes are looked up in the class table of symfony-type-info, where a
//! program declares them (PHP's reflection). The value is read from the
//! object without the visibility checks, as `ReflectionProperty` and
//! `ReflectionMethod` read it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/MemberMetadata.php Mapping/PropertyMetadata.php Mapping/GetterMetadata.php Mapping/PropertyMetadataInterface.php

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_type_info::class_table;

use crate::constraint::{Constraint, ConstraintRef, Target};
use crate::exception::{Class, Error};
use crate::mapping::generic_metadata::{AutoMappingStrategy, GenericMetadata};
use crate::mapping::{CascadingStrategy, MetadataInterface, TraversalStrategy};

/// Which member the metadata reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberKind {
    /// `PropertyMetadata`.
    Property,
    /// `GetterMetadata`.
    Getter,
}

/// `MemberMetadata` (a `PropertyMetadata` or a `GetterMetadata`).
#[derive(Debug, Clone)]
pub struct MemberMetadata {
    pub(crate) generic: GenericMetadata,
    pub(crate) class: String,
    /// The property or the method name.
    pub(crate) name: String,
    pub(crate) property: String,
    pub(crate) kind: MemberKind,
}

/// The declaration of `class`, as `new \ReflectionClass($class)` finds it.
pub fn class_info(class: &str) -> Option<ClassInfo> {
    class_table::get(class).map(|entry| entry.info.clone())
}

/// `property_exists($class, $name)`: a property the class declares or
/// inherits (a parent's private property does not count), whatever its
/// visibility.
pub fn property_exists(class: &str, name: &str) -> bool {
    class_info(class).is_some_and(|info| info.properties.iter().any(|p| p.name == name))
}

/// The property `name` as `new \ReflectionProperty($class, $name)` sees it.
fn reflection_property(class: &str, name: &str) -> Option<PropertyInfo> {
    class_info(class).and_then(|info| info.properties.into_iter().find(|p| p.name == name))
}

/// Whether `class` is `\Error` or one of PHP's own subclasses of it, the
/// throwables that `catch (\Error)` takes.
fn is_error(class: &str) -> bool {
    matches!(
        class,
        "Error"
            | "TypeError"
            | "ValueError"
            | "ArithmeticError"
            | "DivisionByZeroError"
            | "ArgumentCountError"
            | "AssertionError"
            | "CompileError"
            | "ParseError"
            | "UnhandledMatchError"
            | "FiberError"
    )
}

/// `method_exists($class, $name)`.
pub fn method_exists(class: &str, name: &str) -> bool {
    class_info(class).is_some_and(|info| info.has_method(name))
}

/// `ucfirst()`.
fn ucfirst(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

impl MemberMetadata {
    /// `new PropertyMetadata($class, $name)`.
    pub fn property(class: &str, name: &str) -> Result<Self, Error> {
        if !property_exists(class, name) {
            return Err(Error::new(
                Class::Validator,
                format!("Property \"{name}\" does not exist in class \"{class}\"."),
            ));
        }
        Ok(Self::new(class, name, name, MemberKind::Property))
    }

    /// `new GetterMetadata($class, $property, $method)`.
    pub fn getter(class: &str, property: &str, method: Option<&str>) -> Result<Self, Error> {
        let method = match method {
            None => {
                let get = format!("get{}", ucfirst(property));
                let is = format!("is{}", ucfirst(property));
                let has = format!("has{}", ucfirst(property));
                if method_exists(class, &get) {
                    get
                } else if method_exists(class, &is) {
                    is
                } else if method_exists(class, &has) {
                    has
                } else {
                    return Err(Error::new(
                        Class::Validator,
                        format!(
                            "Neither of these methods exist in class \"{class}\": \"{get}\", \"{is}\", \"{has}\"."
                        ),
                    ));
                }
            }
            Some(method) if !method_exists(class, method) => {
                return Err(Error::new(
                    Class::Validator,
                    format!("The \"{method}()\" method does not exist in class \"{class}\"."),
                ));
            }
            Some(method) => method.to_owned(),
        };
        Ok(Self::new(class, &method, property, MemberKind::Getter))
    }

    fn new(class: &str, name: &str, property: &str, kind: MemberKind) -> Self {
        Self {
            generic: GenericMetadata::new(),
            class: class.to_owned(),
            name: name.to_owned(),
            property: property.to_owned(),
            kind,
        }
    }

    /// Whether this is a `PropertyMetadata` or a `GetterMetadata`.
    pub const fn kind(&self) -> &MemberKind {
        &self.kind
    }

    /// `addConstraint($constraint)`: only property constraints.
    pub fn add_constraint(&mut self, constraint: ConstraintRef) -> Result<(), Error> {
        check_constraint(&*constraint)?;
        self.generic.add_constraint(constraint)
    }

    /// `addConstraints($constraints)`.
    pub fn add_constraints(&mut self, constraints: Vec<ConstraintRef>) -> Result<(), Error> {
        for constraint in constraints {
            self.add_constraint(constraint)?;
        }
        Ok(())
    }

    /// Puts `new` where `old` is ([`GenericMetadata::replace_constraint`]).
    pub fn replace_constraint(&mut self, old: &ConstraintRef, new: &ConstraintRef) {
        self.generic.replace_constraint(old, new);
    }

    /// `getName()`: the property or the method.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getClassName()`.
    pub fn get_class_name(&self) -> &str {
        &self.class
    }

    /// `getPropertyName()`.
    pub fn get_property_name(&self) -> &str {
        &self.property
    }

    /// `hasConstraints()`.
    pub const fn has_constraints(&self) -> bool {
        self.generic.has_constraints()
    }

    /// `getAutoMappingStrategy()`.
    pub const fn get_auto_mapping_strategy(&self) -> AutoMappingStrategy {
        self.generic.get_auto_mapping_strategy()
    }

    /// `clone $member`: its constraints are cloned too.
    #[must_use]
    pub fn deep_clone(&self) -> Self {
        Self {
            generic: self.generic.deep_clone(),
            ..self.clone()
        }
    }

    /// `newReflectionMember($objectOrClassName)` of a property: the
    /// declaration in `class` or in the closest parent that has it.
    fn reflection_member_property(&self, class: &str) -> Result<PropertyInfo, Error> {
        let mut current = Some(class.to_owned());
        while let Some(name) = current {
            if let Some(property) = reflection_property(&name, &self.name) {
                return Ok(property);
            }
            current = class_table::get_parent_class(&name);
        }
        Err(Error::new(
            Class::Validator,
            format!(
                "Property \"{}\" does not exist in class \"{class}\".",
                self.name
            ),
        ))
    }

    /// The visibility of the member in `class` (`getReflectionMember()`).
    fn visibility(&self, class: &str) -> Result<Visibility, Error> {
        match self.kind {
            MemberKind::Property => Ok(self.reflection_member_property(class)?.visibility),
            MemberKind::Getter => class_info(class)
                .and_then(|info| info.get_method(&self.name).map(|m| m.visibility))
                .ok_or_else(|| {
                    Error::php(Thrown::new(
                        "ReflectionException",
                        format!("Method {class}::{}() does not exist", self.name),
                        0,
                    ))
                }),
        }
    }

    /// `isPublic($objectOrClassName)`.
    pub fn is_public(&self, class: &str) -> Result<bool, Error> {
        Ok(self.visibility(class)? == Visibility::Public)
    }

    /// `isProtected($objectOrClassName)`.
    pub fn is_protected(&self, class: &str) -> Result<bool, Error> {
        Ok(self.visibility(class)? == Visibility::Protected)
    }

    /// `isPrivate($objectOrClassName)`.
    pub fn is_private(&self, class: &str) -> Result<bool, Error> {
        Ok(self.visibility(class)? == Visibility::Private)
    }

    /// `getPropertyValue($object)`: the property's value (`null` for an
    /// uninitialized typed property without `__get()` or a get hook), or
    /// what the getter returns.
    pub fn get_property_value(&self, object: &Value) -> Result<Value, Error> {
        let Value::Object(object) = object else {
            return Err(Error::php(Thrown::new(
                "TypeError",
                format!(
                    "ReflectionProperty::getValue(): Argument #1 ($object) must be provided for instance properties, {} given",
                    object.debug_type()
                ),
                0,
            )));
        };
        match self.kind {
            MemberKind::Getter => object
                .call_method(&self.name, &[])
                .unwrap_or_else(|| {
                    Err(Thrown::new(
                        "ReflectionException",
                        format!("Method {}::{}() does not exist", object.class(), self.name),
                        0,
                    ))
                })
                .map_err(Error::php),
            MemberKind::Property => {
                let property = self.reflection_member_property(object.class())?;
                if property.kind == PropertyKind::Static {
                    // The value assigned, else the default; an uninitialized
                    // typed static property reads as null, as above.
                    return Ok(class_table::static_property(&property.class, &self.name)
                        .or(property.default)
                        .unwrap_or(Value::Null));
                }
                let has_get_hook = property.hooks.has_get();
                // An object without a store (a Doctrine entity) keeps its
                // properties itself.
                let initialized = object.property_store().map_or_else(
                    || object.property(self.name.as_bytes()).is_some(),
                    |store| store.contains(&self.name),
                );
                if property.ty.is_some() && !initialized {
                    // There is no way to check if a property has been unset
                    // or if it is uninitialized. Without `__get()` or a get
                    // hook, no fallback is possible; otherwise an `\Error`
                    // means null. (An unset() property is not told apart
                    // here: it reads as never initialized.)
                    let has_magic_get = object
                        .class_info()
                        .is_some_and(|info| info.has_method("__get"));
                    if !has_magic_get && !has_get_hook {
                        return Ok(Value::Null);
                    }
                    return match self.reflection_value(object) {
                        Err(Error {
                            class: Class::Php(thrown),
                            ..
                        }) if is_error(&thrown.class) => Ok(Value::Null),
                        other => other,
                    };
                }
                self.reflection_value(object)
            }
        }
    }

    /// `ReflectionProperty::getValue($object)`.
    fn reflection_value(
        &self,
        object: &php2rs_compatibility_tools::value::Object,
    ) -> Result<Value, Error> {
        let property = self.reflection_member_property(object.class())?;
        let has_get_hook = property.hooks.has_get();
        let initialized = object
            .property_store()
            .is_some_and(|store| store.contains(&self.name));
        if has_get_hook && let Some(result) = object.hook(&self.name, None) {
            return result.map_err(Error::php);
        }
        if initialized {
            return Ok(object
                .property_store()
                .and_then(|store| store.get(&self.name))
                .unwrap_or(Value::Null));
        }
        // An unset() property reads through `__get()`.
        if let Some(result) =
            php2rs_compatibility_tools::value::reflection::engine::get_unset(object, &self.name)
        {
            return result.map_err(Error::php);
        }
        match object.property_store() {
            Some(_) => {
                if property.ty.is_some() {
                    return Err(Error::php(Thrown::new(
                        "Error",
                        format!(
                            "Typed property {}::${} must not be accessed before initialization",
                            php2rs_compatibility_tools::value::reflection::display_class_name(
                                &property.class
                            ),
                            self.name
                        ),
                        0,
                    )));
                }
                Ok(Value::Null)
            }
            None => Ok(object.property(self.name.as_bytes()).unwrap_or(Value::Null)),
        }
    }
}

/// `checkConstraint()`: a member takes only property constraints, nested
/// ones included.
fn check_constraint(constraint: &dyn Constraint) -> Result<(), Error> {
    if !constraint.get_targets().contains(Target::Property) {
        return Err(Error::new(
            Class::ConstraintDefinition,
            format!(
                "The constraint \"{}\" cannot be put on properties or getters.",
                php2rs_compatibility_tools::value::value::debug_class_name(constraint.class())
            ),
        ));
    }
    for nested in constraint.nested_constraints() {
        check_constraint(&*nested)?;
    }
    Ok(())
}

impl MetadataInterface for MemberMetadata {
    fn get_cascading_strategy(&self) -> CascadingStrategy {
        self.generic.get_cascading_strategy()
    }

    fn get_traversal_strategy(&self) -> TraversalStrategy {
        self.generic.get_traversal_strategy()
    }

    fn get_cascade_groups(&self) -> Option<&[String]> {
        self.generic.get_cascade_groups()
    }

    fn get_constraints(&self) -> Vec<ConstraintRef> {
        self.generic.get_constraints()
    }

    fn find_constraints(&self, group: &str) -> Vec<ConstraintRef> {
        self.generic.find_constraints(group)
    }

    fn class_name(&self) -> Option<&str> {
        Some(&self.class)
    }

    fn property_name(&self) -> Option<&str> {
        Some(&self.property)
    }
}

/// `$a == $b`: the same member of the same class with the same
/// constraints and strategies.
impl PartialEq for MemberMetadata {
    fn eq(&self, other: &Self) -> bool {
        self.generic == other.generic
            && self.class == other.class
            && self.name == other.name
            && self.property == other.property
            && self.kind == other.kind
    }
}
