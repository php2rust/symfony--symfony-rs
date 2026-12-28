//! Port of Symfony\Component\Form\Console\Descriptor\Descriptor.php: the
//! options of a form type (own, overridden, of its parents and of its
//! type extensions) and the definition of one option.
//!
//! The descriptors write to a `SymfonyStyle`; the object to describe is a
//! [`Describable`]. The closures of an option are dumped as
//! symfony-var-dumper's `ClosureObject`s, with the PHP declaration the
//! program gave them (`OptionClosure::declared()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Console/Descriptor/Descriptor.php

use php2rs_compatibility_tools::value::reflection::MethodInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_options_resolver::exception::{Class as ResolverClass, Error as ResolverError};
use symfony_options_resolver::{
    AllowedValue, AllowedValues, Deprecation, DeprecationMessage, NestedClosure, OptionClosure,
    OptionsResolver, OptionsResolverIntrospector,
};
use symfony_var_dumper::reflection::{ClassLocation, ClosureObject, FunctionInfo};

use crate::exception::Error;
use crate::form_type_interface::FormTypeRef;
use crate::resolved_form_type_interface::ResolvedFormTypeInterface;
use crate::util::OptionsResolverWrapper;

/// The `$options` of `describe()`.
#[derive(Clone, Default)]
pub struct DescribeOptions {
    /// `core_types`.
    pub core_types: Vec<String>,
    /// `service_types`.
    pub service_types: Vec<String>,
    /// `data_class_types`.
    pub data_class_types: Vec<String>,
    /// `extensions`.
    pub extensions: Vec<String>,
    /// `guessers`.
    pub guessers: Vec<String>,
    /// `show_deprecated`.
    pub show_deprecated: bool,
    /// `type`: the type whose option is described.
    pub type_: Option<FormTypeRef>,
    /// `option`.
    pub option: Option<String>,
    /// `format`.
    pub format: Option<String>,
    /// `json_encoding`.
    pub json_encoding: i64,
}

impl std::fmt::Debug for DescribeOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DescribeOptions")
            .field("type", &self.type_.as_ref().map(|t| t.class()))
            .field("option", &self.option)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

/// The `?object $object` of `describe()`.
#[derive(Clone, Copy)]
pub enum Describable<'a> {
    /// `null`: the defaults.
    Defaults,
    /// A `ResolvedFormTypeInterface`.
    ResolvedFormType(&'a dyn ResolvedFormTypeInterface),
    /// An `OptionsResolver`: one of its options.
    OptionsResolver(&'a OptionsResolver),
}

/// `DescriptorInterface` of the form descriptors.
pub trait DescriptorInterface: Send {
    /// `describe($output, $object, $options)`.
    ///
    /// # Errors
    ///
    /// What the types and the output throw.
    fn describe(
        &mut self,
        output: &mut SymfonyStyle<'_>,
        object: Describable<'_>,
        options: &DescribeOptions,
    ) -> Result<()>;
}

/// Option names by class, in the order the classes were met.
pub type Grouped = Vec<(String, Vec<Key>)>;

/// The properties `collectOptions()` sets.
#[derive(Debug, Clone, Default)]
pub struct CollectedOptions {
    /// `$ownOptions`.
    pub own_options: Vec<Key>,
    /// `$overriddenOptions`.
    pub overridden_options: Grouped,
    /// `$parentOptions`.
    pub parent_options: Grouped,
    /// `$extensionOptions`.
    pub extension_options: Grouped,
    /// `$requiredOptions`.
    pub required_options: Vec<Key>,
    /// `$parents`.
    pub parents: Vec<String>,
    /// `$extensions`.
    pub extensions: Vec<String>,
}

/// What `getOptionDefinition()` returns: each entry is `None` when the
/// array has no such key.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys of upstream's definition array"
)]
pub struct OptionDefinition {
    pub info: Option<String>,
    pub required: bool,
    pub deprecated: bool,
    pub default: Option<Value>,
    pub lazy: Option<Vec<OptionClosure>>,
    pub allowed_types: Option<Vec<String>>,
    pub allowed_values: Option<AllowedValues>,
    pub normalizers: Option<Vec<OptionClosure>>,
    pub deprecation: Option<Deprecation>,
    pub nested_options: Option<Vec<NestedClosure>>,
    pub deprecation_message: Option<String>,
    pub deprecation_package: Option<String>,
    pub deprecation_version: Option<String>,
}

/// A form error as the exception the command lets through.
pub(crate) fn form_error(error: &Error) -> ConsoleError {
    ConsoleError::Thrown(error.to_thrown())
}

/// An options resolver error as the exception the command lets through.
pub(crate) fn resolver_error(error: &ResolverError) -> ConsoleError {
    form_error(&crate::extension::core::types::resolver_error(error))
}

/// `array_diff($a, $b)` (keys renumbered: only the values are used).
fn array_diff(a: &[Key], b: &[Key]) -> Vec<Key> {
    a.iter().filter(|k| !b.contains(k)).cloned().collect()
}

/// `array_intersect($a, $b)` (keys renumbered).
fn array_intersect(a: &[Key], b: &[Key]) -> Vec<Key> {
    a.iter().filter(|k| b.contains(k)).cloned().collect()
}

/// `$this->name[$class] = $value`: replaced in place, else appended.
fn set_grouped(grouped: &mut Grouped, class: &str, value: Vec<Key>) {
    match grouped.iter_mut().find(|(c, _)| c == class) {
        Some(slot) => slot.1 = value,
        None => grouped.push((class.to_owned(), value)),
    }
}

/// `sort($list)`.
pub(crate) fn sort_keys(list: &mut [Key]) {
    list.sort_by(|a, b| ops::compare(&a.to_value(), &b.to_value()));
}

/// The option name as a string.
pub(crate) fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// `collectOptions($type)`.
///
/// # Errors
///
/// What the types' `configureOptions()` throw.
pub fn collect_options(type_: &dyn ResolvedFormTypeInterface) -> Result<CollectedOptions> {
    let mut parents: Grouped = Vec::new();
    let mut extensions: Grouped = Vec::new();

    let options_resolver = match type_.get_parent() {
        Some(parent) => {
            get_parent_options_resolver(&*parent, &mut parents, &mut extensions)?.php_clone()
        }
        None => OptionsResolver::new(),
    };

    let own_options_resolver = OptionsResolverWrapper::new();
    type_
        .get_inner_type()
        .configure_options(own_options_resolver.resolver())
        .map_err(|e| form_error(&e))?;
    let own_defined = own_options_resolver.resolver().get_defined_options();
    let defined = options_resolver.get_defined_options();
    let own_options = array_diff(&own_defined, &defined);
    let mut own_and_undefined = own_defined;
    for option in own_options_resolver.get_undefined_options() {
        if !own_and_undefined.contains(&option) {
            own_and_undefined.push(option);
        }
    }
    let overridden = array_intersect(&own_and_undefined, &defined);

    let mut overridden_options: Grouped = Vec::new();
    let mut parent_options: Grouped = Vec::new();
    for (class, options) in &parents {
        set_grouped(
            &mut overridden_options,
            class,
            array_intersect(&overridden, options),
        );
        set_grouped(&mut parent_options, class, array_diff(options, &overridden));
    }

    type_
        .get_inner_type()
        .configure_options(&options_resolver)
        .map_err(|e| form_error(&e))?;
    collect_type_extensions_options(type_, &options_resolver, &mut extensions)?;
    let mut extension_options: Grouped = Vec::new();
    for (class, options) in &extensions {
        set_grouped(
            &mut overridden_options,
            class,
            array_intersect(&overridden, options),
        );
        set_grouped(
            &mut extension_options,
            class,
            array_diff(options, &overridden),
        );
    }

    let non_empty = |grouped: Grouped| -> Grouped {
        grouped
            .into_iter()
            .filter(|(_, options)| !options.is_empty())
            .collect()
    };

    Ok(CollectedOptions {
        own_options,
        overridden_options: non_empty(overridden_options),
        parent_options: non_empty(parent_options),
        extension_options: non_empty(extension_options),
        required_options: options_resolver.get_required_options(),
        parents: parents.into_iter().map(|(class, _)| class).collect(),
        extensions: extensions.into_iter().map(|(class, _)| class).collect(),
    })
}

/// `getParentOptionsResolver($type)`.
fn get_parent_options_resolver(
    type_: &dyn ResolvedFormTypeInterface,
    parents: &mut Grouped,
    extensions: &mut Grouped,
) -> Result<OptionsResolver> {
    let class = type_.get_inner_type().class().to_owned();
    set_grouped(parents, &class, Vec::new());

    let options_resolver = match type_.get_parent() {
        Some(parent) => get_parent_options_resolver(&*parent, parents, extensions)?.php_clone(),
        None => OptionsResolver::new(),
    };

    let inherited_options = options_resolver.get_defined_options();
    type_
        .get_inner_type()
        .configure_options(&options_resolver)
        .map_err(|e| form_error(&e))?;
    set_grouped(
        parents,
        &class,
        array_diff(&options_resolver.get_defined_options(), &inherited_options),
    );

    collect_type_extensions_options(type_, &options_resolver, extensions)?;

    Ok(options_resolver)
}

/// `collectTypeExtensionsOptions($type, $optionsResolver)`.
fn collect_type_extensions_options(
    type_: &dyn ResolvedFormTypeInterface,
    options_resolver: &OptionsResolver,
    extensions: &mut Grouped,
) -> Result<()> {
    for extension in type_.get_type_extensions() {
        let inherited_options = options_resolver.get_defined_options();
        extension
            .configure_options(options_resolver)
            .map_err(|e| form_error(&e))?;
        // an extension of both a type and one of its parents defines its options at the highest level only
        let added = array_diff(&options_resolver.get_defined_options(), &inherited_options);
        match extensions.iter_mut().find(|(c, _)| c == extension.class()) {
            Some(slot) => slot.1.extend(added),
            None => extensions.push((extension.class().to_owned(), added)),
        }
    }
    Ok(())
}

/// One introspector read: `None` for a `NoConfigurationException`.
fn configured<T>(result: std::result::Result<T, ResolverError>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if *error.class() == ResolverClass::NoConfiguration => Ok(None),
        Err(error) => Err(resolver_error(&error)),
    }
}

/// `getOptionDefinition($optionsResolver, $option)`.
///
/// # Errors
///
/// What the introspector throws, but `NoConfigurationException`.
pub fn get_option_definition(
    options_resolver: &OptionsResolver,
    option: &str,
) -> Result<OptionDefinition> {
    let info = options_resolver
        .get_info(option)
        .map_err(|e| resolver_error(&e))?
        .filter(|info| !info.is_empty() && info != "0");

    let introspector = OptionsResolverIntrospector::new(options_resolver);
    let mut definition = OptionDefinition {
        info,
        required: options_resolver.is_required(option),
        deprecated: options_resolver.is_deprecated(option),
        default: configured(introspector.get_default(option))?,
        lazy: configured(introspector.get_lazy_closures(option))?,
        allowed_types: configured(introspector.get_allowed_types(option))?,
        allowed_values: configured(introspector.get_allowed_values(option))?,
        normalizers: configured(introspector.get_normalizers(option))?,
        deprecation: configured(introspector.get_deprecation(option))?,
        nested_options: configured(introspector.get_nested_options(option))?,
        ..OptionDefinition::default()
    };

    if let Some(deprecation) = &definition.deprecation
        && let DeprecationMessage::Text(message) = &deprecation.message
    {
        definition.deprecation_message =
            Some(String::from_utf8_lossy(message.as_bytes()).replace("%name%", option));
        definition.deprecation_package = Some(deprecation.package.clone());
        definition.deprecation_version = Some(deprecation.version.clone());
    }

    Ok(definition)
}

/// `filterOptionsByDeprecated($type)`.
///
/// # Errors
///
/// What the type's options resolver throws.
pub fn filter_options_by_deprecated(
    collected: &mut CollectedOptions,
    type_: &dyn ResolvedFormTypeInterface,
) -> Result<()> {
    let resolver = type_.get_options_resolver().map_err(|e| form_error(&e))?;
    let deprecated_options: Vec<Key> = resolver
        .get_defined_options()
        .into_iter()
        .filter(|option| resolver.is_deprecated(option.clone()))
        .collect();

    let filter_by_deprecated = |options: &mut Grouped| {
        options.retain_mut(|(_, opts)| {
            let deprecated = array_intersect(&deprecated_options, opts);
            if deprecated.is_empty() {
                false
            } else {
                *opts = deprecated;
                true
            }
        });
    };

    collected.own_options = array_intersect(&deprecated_options, &collected.own_options);
    filter_by_deprecated(&mut collected.overridden_options);
    filter_by_deprecated(&mut collected.parent_options);
    filter_by_deprecated(&mut collected.extension_options);
    Ok(())
}

/// The nested resolver of `nestedOptions`: each closure called with a
/// new resolver and the option's resolver.
///
/// # Errors
///
/// What a closure throws.
pub fn nested_resolver(
    nested_options: &[NestedClosure],
    options_resolver: &OptionsResolver,
) -> Result<OptionsResolver> {
    let nested_resolver = OptionsResolver::new();
    for nested_option in nested_options {
        nested_option
            .call(&nested_resolver, options_resolver)
            .map_err(|e| resolver_error(&e))?;
    }
    Ok(nested_resolver)
}

/// A closure as the `\Closure` object PHP dumps: with the declaration the
/// program gave it, else as an anonymous closure without one.
pub fn closure_value(closure: &OptionClosure) -> Value {
    let object = match closure.declaration() {
        Some(declaration) => ClosureObject::new(
            FunctionInfo {
                info: declaration.function.clone(),
                by_reference: Vec::new(),
                location: Some(ClassLocation {
                    file: declaration.file.as_bytes().to_vec(),
                    line: declaration.start_line,
                }),
            },
            declaration.end_line,
            declaration.called_class.clone(),
        ),
        None => ClosureObject::new(FunctionInfo::new(MethodInfo::new("{closure}")), 0, None),
    };
    Value::new_object(object)
}

/// A list of closures as an array of `\Closure` objects.
pub fn closures_value(closures: &[OptionClosure]) -> Value {
    Value::Array(PhpArray::list(closures.iter().map(closure_value)))
}

/// The allowed values as PHP's array: the closures as `\Closure` objects.
pub fn allowed_values_value(allowed_values: &AllowedValues) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in &allowed_values.0 {
        let value = match value {
            AllowedValue::Value(value) => value.clone(),
            AllowedValue::Closure(_) => Value::new_object(ClosureObject::new(
                FunctionInfo::new(MethodInfo::new("{closure}")),
                0,
                None,
            )),
        };
        array.insert(key.clone(), value);
    }
    Value::Array(array)
}

/// A list of strings as a PHP list.
pub fn strings_value<S: AsRef<str>>(strings: &[S]) -> Value {
    Value::Array(PhpArray::list(
        strings.iter().map(|s| Value::from(s.as_ref())),
    ))
}

/// A list of option names as a PHP list.
pub fn keys_value(keys: &[Key]) -> Value {
    Value::Array(PhpArray::list(keys.iter().map(Key::to_value)))
}
