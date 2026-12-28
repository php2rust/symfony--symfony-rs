//! Port of Symfony\Component\PropertyInfo\Extractor\ReflectionExtractor.php.
//! The read and write info (`getReadInfo()`, `getWriteInfo()`) take the
//! class as a [`ClassInfo`] (see [`php2rs_compatibility_tools::value::reflection`]), as
//! symfony/property-access has it from the object. The property lists,
//! types and access checks take a class name, as PHP does, and find the
//! class in [`symfony_type_info::class_table`] (PHP's loaded classes); see
//! `extraction.rs`. The `#[WithAccessors]` attributes are in the class
//! table too.
//!
//! PHP keeps the read info in a static cache, by class name, and the
//! attributes in the extractor. Here a [`ClassInfo`] is an argument and the
//! class table can change, so nothing is kept; symfony/property-access has
//! its own cache.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info Extractor/ReflectionExtractor.php

mod extraction;

use std::fmt;

use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, MethodInfo, PropertyInfo, Type, Visibility,
};
use symfony_string::{EnglishInflector, Inflector};
use symfony_type_info::type_resolver::TypeResolver;
use symfony_type_info::{Exception, class_table};

use crate::attribute::WithAccessors;
use crate::exception::mapping_exception;
use crate::{
    Context, PropertyReadInfo, PropertyReadInfoExtractor, PropertyWriteInfo,
    PropertyWriteInfoExtractor, ReadType, WriteType,
};

/// `ReflectionExtractor::ALLOW_PRIVATE`.
pub const ALLOW_PRIVATE: i64 = 1;
/// `ReflectionExtractor::ALLOW_PROTECTED`.
pub const ALLOW_PROTECTED: i64 = 2;
/// `ReflectionExtractor::ALLOW_PUBLIC`.
pub const ALLOW_PUBLIC: i64 = 4;

/// `ReflectionExtractor::DISALLOW_MAGIC_METHODS`.
pub const DISALLOW_MAGIC_METHODS: i64 = 0;
/// `ReflectionExtractor::ALLOW_MAGIC_GET`.
pub const ALLOW_MAGIC_GET: i64 = 1 << 0;
/// `ReflectionExtractor::ALLOW_MAGIC_SET`.
pub const ALLOW_MAGIC_SET: i64 = 1 << 1;
/// `ReflectionExtractor::ALLOW_MAGIC_CALL`.
pub const ALLOW_MAGIC_CALL: i64 = 1 << 2;

/// `ReflectionExtractor::$defaultMutatorPrefixes`.
pub const DEFAULT_MUTATOR_PREFIXES: [&str; 3] = ["add", "remove", "set"];
/// `ReflectionExtractor::$defaultAccessorPrefixes`.
pub const DEFAULT_ACCESSOR_PREFIXES: [&str; 4] = ["get", "is", "has", "can"];
/// `ReflectionExtractor::$defaultArrayMutatorPrefixes`.
pub const DEFAULT_ARRAY_MUTATOR_PREFIXES: [&str; 2] = ["add", "remove"];

/// `\ReflectionMethod::IS_PUBLIC` (and `\ReflectionProperty::IS_PUBLIC`).
const IS_PUBLIC: i64 = 1;
/// `IS_PROTECTED`.
const IS_PROTECTED: i64 = 2;
/// `IS_PRIVATE`.
const IS_PRIVATE: i64 = 4;

/// The visibility bit of `getModifiers()`.
const fn modifier(visibility: Visibility) -> i64 {
    match visibility {
        Visibility::Public => IS_PUBLIC,
        Visibility::Protected => IS_PROTECTED,
        Visibility::Private => IS_PRIVATE,
    }
}

/// Finds how to read and write properties from the class's methods and
/// properties.
pub struct ReflectionExtractor {
    mutator_prefixes: Vec<String>,
    accessor_prefixes: Vec<String>,
    array_mutator_prefixes: Vec<String>,
    enable_constructor_extraction: bool,
    method_reflection_flags: i64,
    property_reflection_flags: i64,
    inflector: Box<dyn Inflector + Send + Sync>,
    magic_methods_flags: i64,
    array_mutator_prefixes_first: Vec<String>,
    array_mutator_prefixes_last: Vec<String>,
    type_resolver: TypeResolver,
}

impl fmt::Debug for ReflectionExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReflectionExtractor")
            .field("mutator_prefixes", &self.mutator_prefixes)
            .field("accessor_prefixes", &self.accessor_prefixes)
            .field("array_mutator_prefixes", &self.array_mutator_prefixes)
            .finish_non_exhaustive()
    }
}

impl Default for ReflectionExtractor {
    fn default() -> Self {
        Self::new(
            None,
            None,
            None,
            true,
            ALLOW_PUBLIC,
            None,
            ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
        )
    }
}

fn owned(prefixes: &[&str]) -> Vec<String> {
    prefixes.iter().map(|&p| p.to_owned()).collect()
}

impl ReflectionExtractor {
    /// `new ReflectionExtractor($mutatorPrefixes, $accessorPrefixes,
    /// $arrayMutatorPrefixes, $enableConstructorExtraction, $accessFlags,
    /// $inflector, $magicMethodsFlags)`.
    pub fn new(
        mutator_prefixes: Option<Vec<String>>,
        accessor_prefixes: Option<Vec<String>>,
        array_mutator_prefixes: Option<Vec<String>>,
        enable_constructor_extraction: bool,
        access_flags: i64,
        inflector: Option<Box<dyn Inflector + Send + Sync>>,
        magic_methods_flags: i64,
    ) -> Self {
        let mutator_prefixes = mutator_prefixes.unwrap_or_else(|| owned(&DEFAULT_MUTATOR_PREFIXES));
        let accessor_prefixes =
            accessor_prefixes.unwrap_or_else(|| owned(&DEFAULT_ACCESSOR_PREFIXES));
        let array_mutator_prefixes =
            array_mutator_prefixes.unwrap_or_else(|| owned(&DEFAULT_ARRAY_MUTATOR_PREFIXES));
        let non_array_mutator_prefixes: Vec<String> = mutator_prefixes
            .iter()
            .filter(|p| !array_mutator_prefixes.contains(p))
            .cloned()
            .collect();
        let array_mutator_prefixes_first = array_mutator_prefixes
            .iter()
            .chain(&non_array_mutator_prefixes)
            .cloned()
            .collect();
        let array_mutator_prefixes_last = non_array_mutator_prefixes
            .iter()
            .chain(&array_mutator_prefixes)
            .cloned()
            .collect();
        Self {
            array_mutator_prefixes_first,
            array_mutator_prefixes_last,
            type_resolver: extraction::reflection_type_resolver(),
            mutator_prefixes,
            accessor_prefixes,
            array_mutator_prefixes,
            enable_constructor_extraction,
            method_reflection_flags: methods_flags(access_flags),
            property_reflection_flags: property_flags(access_flags),
            inflector: inflector.unwrap_or_else(|| Box::new(EnglishInflector::new())),
            magic_methods_flags,
        }
    }

    /// `getReadInfo()`.
    ///
    /// # Errors
    ///
    /// An invalid `#[WithAccessors]` attribute on the property.
    #[expect(
        clippy::too_many_lines,
        reason = "one function, as upstream's doGetReadInfo(), keeps the order of its checks easy to compare"
    )]
    pub fn read_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyReadInfo>, Exception> {
        if let Some(method_name) =
            accessors_attribute(class, property, 0)?.and_then(|accessors| accessors.getter)
            && let Some(method) = class.get_method(&method_name)
        {
            return Ok(Some(PropertyReadInfo::new(
                ReadType::Method,
                method_name.as_str(),
                method.visibility,
                method.binding,
                false,
            )));
        }

        let allow_getter_setter = context.enable_getter_setter_extraction.unwrap_or(false);
        let magic_methods = context
            .enable_magic_methods_extraction
            .unwrap_or(self.magic_methods_flags);
        let allow_magic_call = magic_methods & ALLOW_MAGIC_CALL != 0;
        let allow_magic_get = magic_methods & ALLOW_MAGIC_GET != 0;
        let has_property = class.has_property(property);
        let camel_prop = camelize(property);
        // jQuery style, e.g. read: last(), write: last($item)
        let getsetter = lcfirst(&camel_prop);

        let mut accessor_methods: Vec<String> = self
            .accessor_prefixes
            .iter()
            .map(|prefix| format!("{prefix}{camel_prop}"))
            .collect();

        if allow_getter_setter {
            let getter = format!("get{camel_prop}");
            let position = accessor_methods
                .iter()
                .position(|m| *m == getter)
                .map_or(accessor_methods.len(), |p| p + 1);
            accessor_methods.insert(position, getsetter.clone());
        }

        let mut deferred_getsetter = None;

        for method_name in &accessor_methods {
            let Some(m) = class.get_method(method_name) else {
                continue;
            };
            let return_type = m.return_type.as_ref().map(Type::to_string);
            if modifier(m.visibility) & self.method_reflection_flags != 0
                && m.number_of_required_parameters() == 0
                && !matches!(return_type.as_deref(), Some("void" | "never"))
            {
                if allow_getter_setter
                    && *method_name == getsetter
                    && (m.is_static() || is_declaring_class_type(m.return_type.as_ref(), class, m))
                {
                    // a method named after the property that hands back an object of the same class,
                    // e.g. a named constructor or a derived value, cannot report the state of the
                    // object being read; it must not win over any instance-based candidate; try it last
                    deferred_getsetter = Some(m);
                    continue;
                }

                return Ok(Some(PropertyReadInfo::new(
                    ReadType::Method,
                    method_name.as_str(),
                    m.visibility,
                    m.binding,
                    false,
                )));
            }
        }

        let magic_get = class.get_method("__get").filter(|r| {
            allow_magic_get && modifier(r.visibility) & self.method_reflection_flags != 0
        });

        // PHP calls __get() for non-public and static properties
        if has_property
            && let Some(r) = class.get_property(property)
            && modifier(r.visibility) & self.property_reflection_flags != 0
            && (magic_get.is_none() || r.visibility == Visibility::Public && !r.is_static())
        {
            return Ok(Some(
                PropertyReadInfo::new(
                    ReadType::Property,
                    property,
                    read_visibility_for_property(r),
                    property_binding(r),
                    true,
                )
                .with_hook(Some(r.hooks.has_get()), Some(r.is_virtual())),
            ));
        }

        if let Some(magic_get) = magic_get {
            return Ok(Some(
                PropertyReadInfo::new(
                    ReadType::Property,
                    property,
                    Visibility::Public,
                    Binding::Instance,
                    magic_get.returns_reference,
                )
                .with_hook(Some(false), Some(false)),
            ));
        }

        if allow_magic_call
            && let Some(r) = class.get_method("__call")
            && modifier(r.visibility) & self.method_reflection_flags != 0
        {
            return Ok(Some(PropertyReadInfo::new(
                ReadType::Method,
                format!("get{camel_prop}"),
                Visibility::Public,
                Binding::Instance,
                false,
            )));
        }

        Ok(deferred_getsetter.map(|m| {
            PropertyReadInfo::new(ReadType::Method, getsetter, m.visibility, m.binding, false)
        }))
    }

    /// `getWriteInfo()`.
    ///
    /// # Errors
    ///
    /// An invalid `#[WithAccessors]` attribute on the property.
    #[expect(
        clippy::too_many_lines,
        reason = "one function, as upstream's getWriteInfo(), keeps the order of its checks easy to compare"
    )]
    pub fn write_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<PropertyWriteInfo, Exception> {
        let allow_adder_remover = context.enable_adder_remover_extraction.unwrap_or(true);

        let accessors_attribute = accessors_attribute(class, property, 0)?;
        let mut adder_access_name = accessors_attribute.as_ref().and_then(|a| a.adder.clone());
        let mut remover_access_name = accessors_attribute.as_ref().and_then(|a| a.remover.clone());

        if allow_adder_remover
            && let (Some(adder), Some(remover)) = (&adder_access_name, &remover_access_name)
            && let (Some(adder_method), Some(remover_method)) =
                (class.get_method(adder), class.get_method(remover))
        {
            return Ok(adder_and_remover_info(
                (adder, adder_method),
                (remover, remover_method),
            ));
        }

        if let Some(method_name) = accessors_attribute.and_then(|a| a.setter)
            && let Some(method) = class.get_method(&method_name)
        {
            return Ok(method_info(&method_name, method));
        }

        let allow_getter_setter = context.enable_getter_setter_extraction.unwrap_or(false);
        let magic_methods = context
            .enable_magic_methods_extraction
            .unwrap_or(self.magic_methods_flags);
        let mut allow_magic_call = magic_methods & ALLOW_MAGIC_CALL != 0;
        let mut allow_magic_set = magic_methods & ALLOW_MAGIC_SET != 0;
        let allow_construct = context
            .enable_constructor_extraction
            .unwrap_or(self.enable_constructor_extraction);

        let mut errors: Vec<Vec<String>> = Vec::new();

        if let Some(constructor) = class.constructor()
            && allow_construct
            && constructor.parameters.iter().any(|p| p.name == property)
        {
            return Ok(PropertyWriteInfo::new(
                WriteType::Constructor,
                Some(property.to_owned()),
                None,
                None,
            ));
        }

        let camelized = camelize(property);
        let non_camelized = ucfirst(property);

        let mut search_adder_and_remover =
            adder_access_name.is_none() || remover_access_name.is_none();

        if search_adder_and_remover && allow_adder_remover {
            search_adder_and_remover = false;
            let (adder_method, remover_method, adder_and_remover_errors) =
                self.find_adder_and_remover(class, &camelized);
            adder_access_name = adder_method.map(|m| m.name.clone());
            remover_access_name = remover_method.map(|m| m.name.clone());

            if let (Some(adder), Some(remover)) = (adder_method, remover_method)
                && !self.is_singular_with_exact_mutator(class, &camelized)
            {
                return Ok(adder_and_remover_info(
                    (&adder.name, adder),
                    (&remover.name, remover),
                ));
            }

            errors.push(adder_and_remover_errors);
        }

        for mutator_prefix in &self.mutator_prefixes {
            let method_name = format!("{mutator_prefix}{camelized}");

            let (accessible, method_accessible_errors) =
                self.is_method_accessible(class, &method_name, 1);
            if !accessible {
                errors.push(method_accessible_errors);
                continue;
            }

            if let Some(method) = class.get_method(&method_name)
                && !self.array_mutator_prefixes.contains(mutator_prefix)
            {
                return Ok(method_info(&method_name, method));
            }
        }

        if camelized != non_camelized {
            for mutator_prefix in &self.mutator_prefixes {
                let method_name = format!("{mutator_prefix}{non_camelized}");

                let (accessible, method_accessible_errors) =
                    self.is_method_accessible(class, &method_name, 1);
                if !accessible {
                    errors.push(method_accessible_errors);
                    continue;
                }

                if let Some(method) = class.get_method(&method_name)
                    && !self.array_mutator_prefixes.contains(mutator_prefix)
                {
                    return Ok(method_info(&method_name, method));
                }
            }
        }

        let getsetter = lcfirst(&camelized);
        let getsetter_non_camelized = lcfirst(&non_camelized);

        let mut static_getsetter: Option<(String, &MethodInfo)> = None;

        if allow_getter_setter {
            let (accessible, method_accessible_errors) =
                self.is_method_accessible(class, &getsetter, 1);
            if accessible && let Some(method) = class.get_method(&getsetter) {
                if !method.is_static() {
                    return Ok(method_info(&getsetter, method));
                }

                // a static method named after the property, e.g. a named constructor, must not win over any instance-based candidate; try it last
                static_getsetter = Some((getsetter.clone(), method));
            }

            errors.push(method_accessible_errors);

            if getsetter != getsetter_non_camelized {
                let (accessible, method_accessible_errors) =
                    self.is_method_accessible(class, &getsetter_non_camelized, 1);
                if accessible && let Some(method) = class.get_method(&getsetter_non_camelized) {
                    if !method.is_static() {
                        return Ok(method_info(&getsetter_non_camelized, method));
                    }

                    static_getsetter
                        .get_or_insert_with(|| (getsetter_non_camelized.clone(), method));
                }
                errors.push(method_accessible_errors);
            }
        }

        if let Some(refl_property) = class.get_property(property)
            && modifier(refl_property.visibility) & self.property_reflection_flags != 0
        {
            let is_public = refl_property.visibility == Visibility::Public;
            // readonly properties are also protected(set), unless declared
            // public(set)
            if refl_property.is_readonly()
                && (!is_public
                    || refl_property.is_protected_set()
                    || refl_property.is_private_set())
            {
                errors.push(vec![format!(
                    "The property \"{property}\" in class \"{}\" is a promoted readonly property.",
                    class.name
                )]);
                allow_magic_set = false;
                allow_magic_call = false;
            } else if is_public
                || !allow_magic_set
                || !self.is_method_accessible(class, "__set", 2).0
            {
                // PHP calls __set() for non-public properties, but never for
                // public properties, even with private(set) or protected(set)
                return Ok(PropertyWriteInfo::named(
                    WriteType::Property,
                    property,
                    write_visibility_for_property(refl_property),
                    property_binding(refl_property),
                )
                .with_hook(Some(refl_property.hooks.has_set())));
            }
        }

        if allow_magic_set {
            let (accessible, method_accessible_errors) =
                self.is_method_accessible(class, "__set", 2);
            if accessible {
                return Ok(PropertyWriteInfo::named(
                    WriteType::Property,
                    property,
                    Visibility::Public,
                    Binding::Instance,
                )
                .with_hook(Some(false)));
            }

            errors.push(method_accessible_errors);
        }

        if allow_magic_call {
            let (accessible, method_accessible_errors) =
                self.is_method_accessible(class, "__call", 2);
            if accessible {
                return Ok(PropertyWriteInfo::named(
                    WriteType::Method,
                    &format!("set{camelized}"),
                    Visibility::Public,
                    Binding::Instance,
                ));
            }

            errors.push(method_accessible_errors);
        }

        if search_adder_and_remover {
            // the search is only needed for the errors it reports, which are read when nothing else is writable
            let (adder_method, remover_method, adder_and_remover_errors) =
                self.find_adder_and_remover(class, &camelized);
            adder_access_name = adder_method.map(|m| m.name.clone());
            remover_access_name = remover_method.map(|m| m.name.clone());
            errors.insert(0, adder_and_remover_errors);
        }

        if !allow_adder_remover
            && let (Some(adder), Some(remover)) = (&adder_access_name, &remover_access_name)
        {
            errors.push(vec![format!(
                "The property \"{property}\" in class \"{}\" can be defined with the methods \"{}()\" but the new value must be an array or an instance of \\Traversable",
                class.name,
                [adder.as_str(), remover.as_str()].join("()\", \"")
            )]);
        }

        if let Some((method_name, method)) = static_getsetter {
            return Ok(method_info(&method_name, method));
        }

        let mut none_property = PropertyWriteInfo::default();
        none_property.set_errors(errors.into_iter().flatten().collect());

        Ok(none_property)
    }

    /// `isSingularWithExactMutator()`: whether the property has its own
    /// mutator next to a property with its plural name, whose adder and
    /// remover these are.
    fn is_singular_with_exact_mutator(&self, class: &ClassInfo, camelized: &str) -> bool {
        self.mutator_prefixes
            .iter()
            .filter(|prefix| !self.array_mutator_prefixes.contains(prefix))
            .any(|prefix| {
                self.is_method_accessible(class, &format!("{prefix}{camelized}"), 1)
                    .0
            })
            && self.has_distinct_plural_property(class, camelized)
    }

    /// `hasDistinctPluralProperty()`.
    fn has_distinct_plural_property(&self, class: &ClassInfo, camelized: &str) -> bool {
        class.properties.iter().any(|property| {
            let name = camelize(&property.name);
            name != camelized && self.singularize(&name).iter().any(|s| s == camelized)
        })
    }

    /// The singular forms of a word; none when the inflector fails.
    fn singularize(&self, word: &str) -> Vec<String> {
        self.inflector
            .singularize(word.as_bytes())
            .unwrap_or_default()
            .into_iter()
            .map(|w| String::from_utf8_lossy(&w).into_owned())
            .collect()
    }

    /// `findAdderAndRemover()`: the adder, the remover, and the errors
    /// collected along the way.
    fn find_adder_and_remover<'a>(
        &self,
        class: &'a ClassInfo,
        property: &str,
    ) -> (Option<&'a MethodInfo>, Option<&'a MethodInfo>, Vec<String>) {
        let [add_prefix, remove_prefix] = self.array_mutator_prefixes.as_slice() else {
            return (None, None, Vec::new());
        };
        let mut errors: Vec<Vec<String>> = Vec::new();

        for singular in self.singularize(property) {
            let add_method = format!("{add_prefix}{singular}");
            let remove_method = format!("{remove_prefix}{singular}");

            let (add_method_found, add_method_accessible_errors) =
                self.is_method_accessible(class, &add_method, 1);
            let (remove_method_found, remove_method_accessible_errors) =
                self.is_method_accessible(class, &remove_method, 1);
            errors.push(add_method_accessible_errors);
            errors.push(remove_method_accessible_errors);

            if add_method_found && remove_method_found {
                return (
                    class.get_method(&add_method),
                    class.get_method(&remove_method),
                    Vec::new(),
                );
            }

            if add_method_found && !remove_method_found {
                errors.push(vec![format!(
                    "The add method \"{add_method}\" in class \"{}\" was found, but the corresponding remove method \"{remove_method}\" was not found",
                    class.name
                )]);
            } else if !add_method_found && remove_method_found {
                errors.push(vec![format!(
                    "The remove method \"{remove_method}\" in class \"{}\" was found, but the corresponding add method \"{add_method}\" was not found",
                    class.name
                )]);
            }
        }

        (None, None, errors.into_iter().flatten().collect())
    }

    /// `getAccessibleMethod()`: whether the method is public and takes
    /// `parameters` arguments, and the errors.
    fn is_method_accessible(
        &self,
        class: &ClassInfo,
        method_name: &str,
        parameters: usize,
    ) -> (bool, Vec<String>) {
        let mut errors = Vec::new();

        if let Some(method) = class.get_method(method_name) {
            if self.method_reflection_flags == IS_PUBLIC && !method.is_public() {
                errors.push(format!(
                    "The method \"{method_name}\" in class \"{}\" was found but does not have public access.",
                    class.name
                ));
            } else if method.number_of_required_parameters() > parameters
                || method.number_of_parameters() < parameters
            {
                errors.push(format!(
                    "The method \"{method_name}\" in class \"{}\" requires {} arguments, but should accept only {parameters}.",
                    class.name,
                    method.number_of_required_parameters()
                ));
            } else {
                return (true, errors);
            }
        }

        (false, errors)
    }
}

impl PropertyReadInfoExtractor for ReflectionExtractor {
    fn get_read_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyReadInfo>, Exception> {
        self.read_info(class, property, context)
    }
}

impl PropertyWriteInfoExtractor for ReflectionExtractor {
    fn get_write_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyWriteInfo>, Exception> {
        self.write_info(class, property, context).map(Some)
    }
}

/// `getAccessorsAttribute()`: the `#[WithAccessors]` attribute of the
/// property, of a parent class for a property that the class does not have.
///
/// # Errors
///
/// What the constructor of the attribute throws, and a `MappingException`
/// for a method that the class does not have.
fn accessors_attribute(
    ref_class: &ClassInfo,
    property: &str,
    depth: usize,
) -> Result<Option<WithAccessors>, Exception> {
    let Some(ref_property) = ref_class.get_property(property) else {
        // A class cannot extend itself; the depth guards against a broken
        // class table.
        return match ref_class.parent().and_then(class_table::get) {
            Some(parent) if depth < 64 => accessors_attribute(&parent.info, property, depth + 1),
            _ => Ok(None),
        };
    };

    let Some(declaring_class) = class_table::get(&ref_property.class) else {
        return Ok(None);
    };
    let Some(ref_attribute) = declaring_class
        .source
        .property_attribute(property, WithAccessors::CLASS)
    else {
        return Ok(None);
    };
    let accessors_attribute = WithAccessors::from_arguments(&ref_attribute.arguments)?;

    let invalid_accessors: Vec<String> = accessors_attribute
        .names()
        .filter(|accessor| !ref_class.has_method(accessor))
        .map(str::to_owned)
        .collect();
    if !invalid_accessors.is_empty() {
        return Err(Exception::Thrown(mapping_exception(
            format!(
                "Invalid #[WithAccessors] mapping on property \"{property}\" of class \"{}\". The following methods are missing: \"{}\".",
                ref_class.name,
                invalid_accessors.join("\", \"")
            ),
            &ref_class.name,
            &invalid_accessors,
        )));
    }

    Ok(Some(accessors_attribute))
}

/// A `TYPE_METHOD` write info.
fn method_info(name: &str, method: &MethodInfo) -> PropertyWriteInfo {
    PropertyWriteInfo::named(WriteType::Method, name, method.visibility, method.binding)
}

/// A `TYPE_ADDER_AND_REMOVER` write info.
fn adder_and_remover_info(
    (adder, adder_method): (&str, &MethodInfo),
    (remover, remover_method): (&str, &MethodInfo),
) -> PropertyWriteInfo {
    let mut mutator = PropertyWriteInfo::new(WriteType::AdderAndRemover, None, None, None);
    mutator.set_adder_info(method_info(adder, adder_method));
    mutator.set_remover_info(method_info(remover, remover_method));
    mutator
}

/// Whether the property is `static`.
fn property_binding(property: &PropertyInfo) -> Binding {
    if property.is_static() {
        Binding::Static
    } else {
        Binding::Instance
    }
}

/// `getMethodsFlags()`.
const fn methods_flags(access_flags: i64) -> i64 {
    let mut method_flags = 0;
    if access_flags & ALLOW_PUBLIC != 0 {
        method_flags |= IS_PUBLIC;
    }
    if access_flags & ALLOW_PRIVATE != 0 {
        method_flags |= IS_PRIVATE;
    }
    if access_flags & ALLOW_PROTECTED != 0 {
        method_flags |= IS_PROTECTED;
    }
    method_flags
}

/// `getPropertyFlags()`.
const fn property_flags(access_flags: i64) -> i64 {
    methods_flags(access_flags)
}

/// `getReadVisibilityForProperty()`.
fn read_visibility_for_property(property: &PropertyInfo) -> Visibility {
    if property.is_virtual() && !property.hooks.has_get() {
        return Visibility::Private;
    }
    property.visibility
}

/// `getWriteVisibilityForProperty()`.
fn write_visibility_for_property(property: &PropertyInfo) -> Visibility {
    if property.is_virtual() && !property.hooks.has_set() {
        return Visibility::Private;
    }
    if property.is_private_set() {
        return Visibility::Private;
    }
    if property.is_protected_set() {
        return Visibility::Protected;
    }
    property.visibility
}

/// `isDeclaringClassType()`: whether the return type names the class that
/// declares `method` (or `static`).
fn is_declaring_class_type(ty: Option<&Type>, class: &ClassInfo, method: &MethodInfo) -> bool {
    let Some(ty) = ty else {
        return false;
    };
    match ty {
        Type::Union(members) | Type::Intersection(members) => members
            .iter()
            .any(|member| is_declaring_class_type(Some(member), class, method)),
        Type::Named(_) if ty.is_builtin() => false,
        Type::Named(name) => {
            let name = resolve_type_name(name, class, method);
            name == "static" || declaring_is_a(class, &method.class, &name)
        }
    }
}

/// `resolveTypeName()`: `self` and `parent` as the class names they stand
/// for.
fn resolve_type_name(name: &str, class: &ClassInfo, method: &MethodInfo) -> String {
    let lower = name.to_ascii_lowercase();
    if lower == "self" {
        return method.class.clone();
    }
    if lower == "parent"
        && let Some(parent) = declaring_parent(class, &method.class)
    {
        return parent.to_owned();
    }
    name.to_owned()
}

/// The parent of `declaring`, which is `class` or one of its parents.
fn declaring_parent<'a>(class: &'a ClassInfo, declaring: &str) -> Option<&'a str> {
    if declaring.eq_ignore_ascii_case(&class.name) {
        return class.parent();
    }
    let position = class
        .parents
        .iter()
        .position(|p| p.eq_ignore_ascii_case(declaring))?;
    class.parents.get(position + 1).map(String::as_str)
}

/// `is_a($declaring, $name, true)` for `declaring`, which is `class` or
/// one of its parents.
fn declaring_is_a(class: &ClassInfo, declaring: &str, name: &str) -> bool {
    if declaring.eq_ignore_ascii_case(&class.name) {
        return class.is_a(name);
    }
    let name = name.trim_start_matches('\\');
    match class
        .parents
        .iter()
        .position(|p| p.eq_ignore_ascii_case(declaring))
    {
        Some(position) => {
            class.parents[position..]
                .iter()
                .any(|p| p.eq_ignore_ascii_case(name))
                || class
                    .interfaces
                    .iter()
                    .any(|i| i.eq_ignore_ascii_case(name))
        }
        None => declaring.eq_ignore_ascii_case(name),
    }
}

/// `camelize()`: `str_replace(' ', '', ucwords(str_replace('_', ' ',
/// $string)))`, or the string itself when it is only underscores.
pub fn camelize(string: &str) -> String {
    if string.trim_start_matches('_').is_empty() {
        return string.to_owned();
    }
    let spaced = string.replace('_', " ");
    ucwords(&spaced).replace(' ', "")
}

/// `ucwords()` with its default delimiters (space, tab, CR, LF, form
/// feed, vertical tab), ASCII letters only.
fn ucwords(string: &str) -> String {
    let mut out = String::with_capacity(string.len());
    let mut upper_next = true;
    for c in string.chars() {
        if upper_next {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
        upper_next = matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0c' | '\x0b');
    }
    out
}

/// `ucfirst()`, ASCII letters only.
pub fn ucfirst(string: &str) -> String {
    let mut chars = string.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// `lcfirst()`, ASCII letters only.
pub fn lcfirst(string: &str) -> String {
    let mut chars = string.chars();
    match chars.next() {
        Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}
