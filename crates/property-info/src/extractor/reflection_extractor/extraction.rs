//! The part of `ReflectionExtractor` that takes a class name: the
//! property list, the types, `isReadable()`, `isWritable()` and
//! `isInitializable()`. PHP's `new \ReflectionClass($class)` is a lookup
//! in [`class_table`]; a class that is not declared there is one PHP
//! cannot load (`ReflectionException`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/ReflectionExtractor.php

use std::sync::Arc;

use php_value::Value;
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, Visibility};
use symfony_type_info::class_table::{self, ClassEntry, ClassKind};
use symfony_type_info::reflection::{Function, Subject};
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::{
    REFLECTION_FUNCTION_ABSTRACT, REFLECTION_PARAMETER, REFLECTION_PROPERTY, REFLECTION_TYPE,
    ReflectionParameterTypeResolver, ReflectionPropertyTypeResolver, ReflectionReturnTypeResolver,
    ReflectionTypeResolver, TypeResolver, TypeResolverInterface,
};
use symfony_type_info::{Exception, IsList, Type, TypeIdentifier};

use super::{IS_PRIVATE, IS_PROTECTED, ReflectionExtractor, camelize, lcfirst, modifier, ucfirst};
use crate::{
    ConstructorArgumentTypeExtractor, Context, PropertyAccessExtractor,
    PropertyInitializableExtractor, PropertyListExtractor, PropertyTypeExtractor,
};

/// The type resolver the constructor builds: the four reflection
/// resolvers, without a string resolver.
pub(super) fn reflection_type_resolver() -> TypeResolver {
    let type_context_factory = Arc::new(TypeContextFactory::new());
    let reflection_type_resolver = Arc::new(ReflectionTypeResolver);
    TypeResolver::create(Some(vec![
        (
            REFLECTION_TYPE.to_owned(),
            Arc::clone(&reflection_type_resolver) as Arc<dyn TypeResolverInterface>,
        ),
        (
            REFLECTION_PARAMETER.to_owned(),
            Arc::new(ReflectionParameterTypeResolver::new(
                Arc::clone(&reflection_type_resolver),
                Arc::clone(&type_context_factory),
            )),
        ),
        (
            REFLECTION_PROPERTY.to_owned(),
            Arc::new(ReflectionPropertyTypeResolver::new(
                Arc::clone(&reflection_type_resolver),
                Arc::clone(&type_context_factory),
            )),
        ),
        (
            REFLECTION_FUNCTION_ABSTRACT.to_owned(),
            Arc::new(ReflectionReturnTypeResolver::new(
                reflection_type_resolver,
                type_context_factory,
            )),
        ),
    ]))
}

/// `$this->typeResolver->resolve($subject)` in a `try` that catches
/// `UnsupportedException`: `Ok(None)` when the type is not supported.
fn try_resolve(resolver: &TypeResolver, subject: &Subject<'_>) -> Result<Option<Type>, Exception> {
    match resolver.resolve(subject, None) {
        Ok(ty) => Ok(Some(ty)),
        Err(Exception::Unsupported(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The first parameter of `method` as a resolver subject.
fn first_parameter(method: &MethodInfo) -> Option<Subject<'_>> {
    method
        .parameters
        .first()
        .map(|parameter| Subject::Parameter {
            function: Function::Method(method),
            parameter,
        })
}

/// `new \ReflectionClass($class)`.
fn reflection_class(class: &str) -> Option<Arc<ClassEntry>> {
    class_table::get(class)
}

/// `isInstantiable()`: a class that is not abstract, with no
/// constructor or a public one.
fn is_instantiable(entry: &ClassEntry) -> bool {
    entry.kind == ClassKind::Class
        && !entry.source.is_abstract
        && entry
            .info
            .constructor()
            .is_none_or(|constructor| constructor.visibility == Visibility::Public)
}

/// `ctype_lower()` of the first character of a non-empty string.
fn starts_lowercase(string: &str) -> bool {
    string
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_lowercase())
}

/// `preg_match('/^[A-Z]{2,}/', $string)`.
fn starts_with_two_capitals(string: &str) -> bool {
    string.len() >= 2 && string.bytes().take(2).all(|b| b.is_ascii_uppercase())
}

/// `\gettype()` of a default value, mapped by `MAP_TYPES`, as the
/// identifier `TypeIdentifier::from()` gives (`None` for a value whose
/// type is not an identifier, which PHP rejects with a `ValueError`).
fn default_value_identifier(value: &Value) -> Option<TypeIdentifier> {
    match value {
        Value::Null => None,
        Value::Bool(_) => Some(TypeIdentifier::Bool),
        Value::Int(_) => Some(TypeIdentifier::Int),
        Value::Float(_) => Some(TypeIdentifier::Float),
        Value::String(_) => Some(TypeIdentifier::String),
        Value::Array(_) => Some(TypeIdentifier::Array),
        _ => Some(TypeIdentifier::Object),
    }
}

impl ReflectionExtractor {
    /// `getProperties()`: the properties of `class`, from its properties
    /// and accessor and mutator methods; `None` when there are none or the
    /// class does not exist.
    pub fn properties(&self, class: &str, _context: &Context) -> Option<Vec<String>> {
        let entry = reflection_class(class)?;
        let reflection_class = &entry.info;
        let reflection_properties = &reflection_class.properties;

        let mut properties: Vec<String> = Vec::new();
        for reflection_property in reflection_properties {
            if modifier(reflection_property.visibility) & self.property_reflection_flags != 0
                && !properties.contains(&reflection_property.name)
            {
                properties.push(reflection_property.name.clone());
            }
        }

        for reflection_method in &reflection_class.methods {
            if modifier(reflection_method.visibility) & self.method_reflection_flags == 0
                || reflection_method.is_static()
            {
                continue;
            }

            let Some(mut property_name) =
                self.property_name(&reflection_method.name, reflection_properties)
            else {
                continue;
            };
            if property_name.is_empty() || properties.contains(&property_name) {
                continue;
            }
            let lower_cased_property_name = lcfirst(&property_name);
            if reflection_class.has_property(&lower_cased_property_name)
                || (!reflection_class.has_property(&property_name)
                    && !starts_with_two_capitals(&property_name))
            {
                property_name = lower_cased_property_name;
            }
            if !properties.contains(&property_name) {
                properties.push(property_name);
            }
        }

        if properties.is_empty() {
            None
        } else {
            Some(properties)
        }
    }

    /// `getType()`: the type of `property`, from its mutator, accessor,
    /// constructor parameter, declaration or default value.
    ///
    /// # Errors
    ///
    /// What the type resolvers and the type factory throw, other than an
    /// `UnsupportedException` (that makes the extractor try the next
    /// source).
    pub fn type_of(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, Exception> {
        let Some(entry) = reflection_class(class) else {
            return Ok(None);
        };
        let ref_class = &entry.info;

        if let Some((mutator_reflection, prefix)) = self.mutator_method(ref_class, property)
            && let Some(subject) = first_parameter(mutator_reflection)
            && let Some(mut ty) = try_resolve(&self.type_resolver, &subject)?
        {
            if ty.as_collection().is_none() && self.array_mutator_prefixes.contains(&prefix) {
                ty = if is_nullable_property(ref_class, property) {
                    Type::nullable(Type::list(Some(ty))?)?
                } else {
                    Type::list(Some(ty))?
                };
            }
            return Ok(Some(ty));
        }

        let allowed_prefixes: Vec<&String> = self
            .accessor_prefixes
            .iter()
            .filter(|p| !["is", "can", "has"].contains(&p.as_str()))
            .collect();
        if let Some((accessor_reflection, prefix)) = self.accessor_method(ref_class, property)
            && (allowed_prefixes.contains(&&prefix) || !property_exists(ref_class, property))
            && let Some(ty) = try_resolve(
                &self.type_resolver,
                &Subject::Function(Function::Method(accessor_reflection)),
            )?
        {
            return Ok(Some(ty));
        }

        if context
            .enable_constructor_extraction
            .unwrap_or(self.enable_constructor_extraction)
            && let Some(ty) = self.extract_type_from_constructor(ref_class, property, 0)?
        {
            return Ok(Some(ty));
        }

        let Some(reflection_property) = ref_class.get_property(property) else {
            return Ok(None);
        };

        if let Some(declaring) = class_table::get(&reflection_property.class)
            && let Some(set_hook) = declaring.source.set_hook(property)
            && let Some(subject) = first_parameter(set_hook)
            && let Some(ty) = try_resolve(&self.type_resolver, &subject)?
        {
            return Ok(Some(ty));
        }

        if let Some(ty) = try_resolve(&self.type_resolver, &Subject::Property(reflection_property))?
        {
            return Ok(Some(ty));
        }

        // `array_diff($this->accessorPrefixes, $allowedPrefixes)`.
        if let Some((accessor_reflection, prefix)) = self.accessor_method(ref_class, property)
            && self
                .accessor_prefixes
                .iter()
                .any(|p| *p == prefix && !allowed_prefixes.contains(&p))
            && let Some(ty) = try_resolve(
                &self.type_resolver,
                &Subject::Function(Function::Method(accessor_reflection)),
            )?
        {
            return Ok(Some(ty));
        }

        let default_value = ref_class
            .properties
            .iter()
            .find(|p| p.name == property)
            .and_then(|p| p.default.as_ref());
        let Some(identifier) = default_value.and_then(default_value_identifier) else {
            return Ok(None);
        };
        let mut ty = if identifier == TypeIdentifier::Array {
            Type::array(None, None, IsList::No)?
        } else {
            Type::builtin(identifier)
        };

        if is_nullable_property(ref_class, property) {
            ty = Type::nullable(ty)?;
        }

        Ok(Some(ty))
    }

    /// `getTypeFromConstructor()`: the type of the constructor parameter
    /// named `property`.
    ///
    /// # Errors
    ///
    /// What the type resolvers throw, other than an
    /// `UnsupportedException`.
    pub fn type_from_constructor(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Type>, Exception> {
        let Some(entry) = reflection_class(class) else {
            return Ok(None);
        };
        let Some(reflection_constructor) = entry.info.constructor() else {
            return Ok(None);
        };
        let Some(reflection_parameter) = reflection_constructor
            .parameters
            .iter()
            .find(|p| p.name == property)
        else {
            return Ok(None);
        };

        try_resolve(
            &self.type_resolver,
            &Subject::Parameter {
                function: Function::Method(reflection_constructor),
                parameter: reflection_parameter,
            },
        )
    }

    /// `isReadable()` (PHP's `?bool` is never `null` here).
    pub fn is_readable(&self, class: &str, property: &str, context: &Context) -> bool {
        if self.is_allowed_property(class, property, false) {
            return true;
        }

        reflection_class(class)
            .and_then(|entry| self.read_info(&entry.info, property, context))
            .is_some_and(|read_info| {
                read_info.get_type() != crate::ReadType::Property
                    || read_info.get_visibility() == Visibility::Public
            })
    }

    /// `isWritable()`.
    pub fn is_writable(&self, class: &str, property: &str, _context: &Context) -> Option<bool> {
        if self.is_allowed_property(class, property, true) {
            return Some(true);
        }

        let entry = reflection_class(class)?;

        // First test with the camelized property name
        if self
            .mutator_method(&entry.info, &camelize(property))
            .is_some()
        {
            return Some(true);
        }

        // Otherwise check for the old way
        Some(self.mutator_method(&entry.info, property).is_some())
    }

    /// `extractTypeFromConstructor()`: the parent classes' constructors
    /// too, when the class's own has no such parameter.
    fn extract_type_from_constructor(
        &self,
        reflection_class: &ClassInfo,
        property: &str,
        depth: usize,
    ) -> Result<Option<Type>, Exception> {
        let Some(constructor) = reflection_class.constructor() else {
            return Ok(None);
        };

        for parameter in &constructor.parameters {
            if property != parameter.name {
                continue;
            }

            if let Some(ty) = try_resolve(
                &self.type_resolver,
                &Subject::Parameter {
                    function: Function::Method(constructor),
                    parameter,
                },
            )? {
                return Ok(Some(ty));
            }
        }

        // A class cannot extend itself; the depth guards against a broken
        // class table.
        if depth < 64
            && let Some(parent_class) = reflection_class.parent()
            && let Some(parent) = class_table::get(parent_class)
        {
            return self.extract_type_from_constructor(&parent.info, property, depth + 1);
        }

        Ok(None)
    }

    /// `isAllowedProperty()`: whether `property` is declared with an
    /// allowed visibility (and, for a write, can be written).
    fn is_allowed_property(
        &self,
        class: &str,
        property: &str,
        write_access_required: bool,
    ) -> bool {
        let Some(entry) = reflection_class(class) else {
            return false;
        };
        let Some(reflection_property) = entry.info.get_property(property) else {
            return false;
        };

        if write_access_required {
            if reflection_property.is_readonly() {
                return false;
            }

            if reflection_property.is_protected_set() {
                return self.property_reflection_flags & IS_PROTECTED != 0;
            }

            if reflection_property.is_private_set() {
                return self.property_reflection_flags & IS_PRIVATE != 0;
            }

            if reflection_property.is_virtual() && !reflection_property.hooks.has_set() {
                return false;
            }
        } else if reflection_property.is_virtual() && !reflection_property.hooks.has_get() {
            return false;
        }

        modifier(reflection_property.visibility) & self.property_reflection_flags != 0
    }

    /// `getAccessorMethod()`: the first non-static accessor without
    /// required parameters, and its prefix.
    fn accessor_method<'a>(
        &self,
        ref_class: &'a ClassInfo,
        property: &str,
    ) -> Option<(&'a MethodInfo, String)> {
        let uc_property = ucfirst(property);

        for prefix in &self.accessor_prefixes {
            let Some(reflection_method) = ref_class.get_method(&format!("{prefix}{uc_property}"))
            else {
                continue;
            };
            if reflection_method.is_static() {
                continue;
            }

            if reflection_method.number_of_required_parameters() == 0 {
                return Some((reflection_method, prefix.clone()));
            }
        }

        None
    }

    /// `getMutatorMethod()`: the first allowed non-static mutator that
    /// takes one argument, and its prefix.
    fn mutator_method<'a>(
        &self,
        ref_class: &'a ClassInfo,
        property: &str,
    ) -> Option<(&'a MethodInfo, String)> {
        let uc_property = ucfirst(property);
        let uc_singulars = self.singularize(&uc_property);

        let mutator_prefixes = if uc_singulars.contains(&uc_property) {
            &self.array_mutator_prefixes_last
        } else {
            &self.array_mutator_prefixes_first
        };

        for prefix in mutator_prefixes {
            let mut names = vec![uc_property.clone()];
            if self.array_mutator_prefixes.contains(prefix) {
                names.extend(uc_singulars.iter().cloned());
            }

            for name in names {
                let Some(reflection_method) = ref_class.get_method(&format!("{prefix}{name}"))
                else {
                    continue;
                };
                if reflection_method.is_static()
                    || modifier(reflection_method.visibility) & self.method_reflection_flags == 0
                {
                    continue;
                }

                // Parameter can be optional to allow things like: method(?array $foo = null),
                // but at most one parameter may be required, matching the write-access rules
                if reflection_method.number_of_parameters() >= 1
                    && reflection_method.number_of_required_parameters() <= 1
                {
                    return Some((reflection_method, prefix.clone()));
                }
            }
        }

        None
    }

    /// `getPropertyName()`: the property an accessor or a mutator method
    /// stands for.
    fn property_name(
        &self,
        method_name: &str,
        reflection_properties: &[PropertyInfo],
    ) -> Option<String> {
        // `preg_match('/^(get|is|...)(.+)$/i')`: the first prefix, in
        // order, that starts the name and leaves at least one character.
        let (prefix, rest) = self
            .accessor_prefixes
            .iter()
            .chain(&self.mutator_prefixes)
            .find_map(|prefix| {
                let head = method_name.get(..prefix.len())?;
                let rest = method_name.get(prefix.len()..)?;
                (head.eq_ignore_ascii_case(prefix) && !rest.is_empty()).then_some((head, rest))
            })?;

        // a lowercase first letter means the prefix is part of a longer word rather than a
        // prefix, e.g. "hash" or "cancel", so the method is not an accessor at all
        if starts_lowercase(rest) {
            return None;
        }

        if !self.array_mutator_prefixes.iter().any(|p| p == prefix) {
            return Some(rest.to_owned());
        }

        for reflection_property in reflection_properties {
            for name in self.singularize(&reflection_property.name) {
                if name.eq_ignore_ascii_case(rest) {
                    return Some(reflection_property.name.clone());
                }
            }
        }

        Some(rest.to_owned())
    }
}

impl PropertyListExtractor for ReflectionExtractor {
    fn get_properties(&self, class: &str, context: &Context) -> Option<Vec<String>> {
        self.properties(class, context)
    }
}

impl PropertyTypeExtractor for ReflectionExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        context: &Context,
    ) -> Result<Option<Type>, Exception> {
        self.type_of(class, property, context)
    }
}

impl PropertyAccessExtractor for ReflectionExtractor {
    fn is_readable(&self, class: &str, property: &str, context: &Context) -> Option<bool> {
        Some(Self::is_readable(self, class, property, context))
    }

    fn is_writable(&self, class: &str, property: &str, context: &Context) -> Option<bool> {
        Self::is_writable(self, class, property, context)
    }
}

impl PropertyInitializableExtractor for ReflectionExtractor {
    /// `isInitializable()`: whether `property` is a constructor parameter
    /// of an instantiable class.
    fn is_initializable(&self, class: &str, property: &str, _context: &Context) -> Option<bool> {
        is_initializable(class, property, 0)
    }
}

impl ConstructorArgumentTypeExtractor for ReflectionExtractor {
    fn get_type_from_constructor(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Type>, Exception> {
        self.type_from_constructor(class, property)
    }
}

/// `isInitializable()`, which does not depend on the extractor's
/// options.
fn is_initializable(class: &str, property: &str, depth: usize) -> Option<bool> {
    let entry = reflection_class(class)?;

    if !is_instantiable(&entry) {
        return Some(false);
    }

    if let Some(constructor) = entry.info.constructor() {
        if constructor.parameters.iter().any(|p| p.name == property) {
            return Some(true);
        }
    } else if depth < 64
        && let Some(parent_class) = entry.info.parent()
    {
        return is_initializable(parent_class, property, depth + 1);
    }

    Some(false)
}

/// `property_exists($class, $property)`.
fn property_exists(class: &ClassInfo, property: &str) -> bool {
    class.has_property(property)
}

/// `isNullableProperty()`: whether the declared type of `property`
/// allows `null`.
fn is_nullable_property(class: &ClassInfo, property: &str) -> bool {
    class
        .get_property(property)
        .and_then(|p| p.ty.as_ref())
        .is_some_and(php_value::reflection::Type::allows_null)
}
