//! Port of Symfony\Component\Form\Extension\Core\Type\PolymorphicCollectionType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/PolymorphicCollectionType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::exception::{Class as ResolverClass, Error as ResolverError};
use symfony_options_resolver::{OptionClosure, OptionsResolver};

use super::collection_type::{
    ENTRY_NAME_TYPES, insert_collection_entry, prefix_offset, string_option,
};
use super::{array_option, option, resolver_error};
use crate::entry_type_provider_interface::{self, entry_type_provider_of};
use crate::exception::{Class, Error};
use crate::extension::core::event_listener::{DeleteEmpty, EntryName, ResizeFormListener};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::{FormRef, form_object, form_of};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::{FormViewRef, view_of};
use crate::php;

/// `PolymorphicCollectionType::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\PolymorphicCollectionType";

/// `PolymorphicCollectionType`: a collection whose entries do not all
/// share the same type.
///
/// The type of each entry is decided by the `entry_type_provider` from
/// the entry's data, and `entry_options`, `prototype_options` and
/// `prototype_data` are keyed by the names declared in `entry_types`. Use
/// `CollectionType` when every entry has the same type.
#[derive(Debug, Default, Clone, Copy)]
pub struct PolymorphicCollectionType;

/// `keyByEntryType($options, $value, $option, $default)`.
fn key_by_entry_type(
    options: &OptionsResolver,
    value: Value,
    option: &str,
    default: &Value,
) -> Result<Value, ResolverError> {
    let Value::Array(mut value) = value else {
        return Ok(value);
    };
    let entry_types = match options.offset_get("entry_types")? {
        Value::Array(entry_types) => entry_types,
        _ => PhpArray::new(),
    };
    let unknown: Vec<Key> = value
        .keys()
        .filter(|key| !entry_types.contains_key(key))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        let allowed: Vec<Key> = entry_types.keys().cloned().collect();
        return Err(ResolverError::new(
            ResolverClass::InvalidOptions,
            format!(
                "The \"{option}\" option can only use keys of the \"entry_types\" option. Allowed keys are \"{}\", but got \"{}\".",
                php::implode_keys(&allowed),
                php::implode_keys(&unknown)
            ),
        ));
    }

    for name in entry_types.keys() {
        if value.get(name).is_none_or(Value::is_null) {
            value.insert(name.clone(), default.clone());
        }
    }

    Ok(Value::Array(value))
}

/// `$array[$name]` as an array, or `[]`.
fn array_entry(array: &PhpArray, name: &Key) -> PhpArray {
    match array.get(name) {
        Some(Value::Array(entry)) => entry.clone(),
        _ => PhpArray::new(),
    }
}

/// The prototypes of a collection: name and form.
fn prototypes(form: &FormRef) -> Vec<(Key, FormRef)> {
    match form.get_config().get_attribute("prototypes", Value::Null) {
        Value::Array(prototypes) => prototypes
            .iter()
            .filter_map(|(name, prototype)| Some((name.clone(), form_of(prototype)?)))
            .collect(),
        _ => Vec::new(),
    }
}

impl FormTypeInterface for PolymorphicCollectionType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let entry_types = array_option(options, "entry_types");
        let entry_options = array_option(options, "entry_options");
        let allow_add = option(options, "allow_add").is_truthy();

        let resize_prototype_options = if allow_add && option(options, "prototype").is_truthy() {
            let given_options = array_option(options, "prototype_options");
            let prototype_data = array_option(options, "prototype_data");
            let prototype_name = string_option(options, "prototype_name")?;
            let mut prototypes = PhpArray::new();
            let mut resize_options = PhpArray::new();
            for (name, entry_type) in entry_types.iter() {
                let entry = php::array_replace(
                    &array_entry(&entry_options, name),
                    &[&array_entry(&given_options, name)],
                );
                let mut defaults = PhpArray::new();
                defaults.insert("required", option(options, "required"));
                defaults.insert("label", Value::from(format!("{prototype_name}label__")));
                let mut prototype_options = php::array_replace(&defaults, &[&entry]);
                resize_options.insert(name.clone(), Value::Array(entry));

                if let Some(data) = prototype_data.get(name).filter(|data| !data.is_null()) {
                    prototype_options.insert("data", data.clone());
                }

                let entry_type = php::string_cast(entry_type)?.to_string_lossy().into_owned();
                let prototype =
                    builder.create(&prototype_name, Some(&entry_type), prototype_options)?;
                prototypes.insert(name.clone(), form_object(&prototype.get_form()?));
            }

            builder.set_attribute("prototypes", Value::Array(prototypes))?;
            Some(resize_options)
        } else {
            None
        };

        let provider =
            entry_type_provider_of(&option(options, "entry_type_provider")).ok_or_else(|| {
                Error::new(
                    Class::Logic,
                    "The \"entry_type_provider\" option is an object this port cannot call.",
                )
            })?;
        let resize_listener = ResizeFormListener::new(
            "",
            entry_options,
            allow_add,
            option(options, "allow_delete").is_truthy(),
            DeleteEmpty::from_value(&option(options, "delete_empty")),
            resize_prototype_options,
            option(options, "keep_as_list").is_truthy(),
        )
        .with_entry_types(entry_types, provider)
        .with_entry_name(EntryName::from_value(&option(options, "entry_name"))?);

        builder.add_event_subscriber(Arc::new(resize_listener))
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        view.set_var("allow_add", option(options, "allow_add"));
        view.set_var("allow_delete", option(options, "allow_delete"));

        if form.get_config().has_attribute("prototypes") {
            let mut views = Vec::new();
            for (name, prototype) in prototypes(form) {
                prototype.set_parent(Some(form))?;
                views.push((name, prototype.create_view(Some(view))?));
            }
            view.set_views_var("prototypes", &views);
        }
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        // entries do not share a type, so the offset is computed for each of them
        for (name, entry_view) in view.children() {
            if form.has(&name) {
                insert_collection_entry(&entry_view, prefix_offset(&form.get(&name)?));
            }
        }

        let Value::Array(views) = view.var("prototypes") else {
            return Ok(());
        };
        for (name, prototype) in prototypes(form) {
            let Some(prototype_view) = views.get(&name).and_then(view_of) else {
                continue;
            };
            if prototype_view.var("multipart").is_truthy() {
                view.set_var("multipart", Value::Bool(true));
            }

            insert_collection_entry(&prototype_view, prefix_offset(&prototype));
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("allow_add", Value::Bool(false)),
                ("allow_delete", Value::Bool(false)),
                ("prototype", Value::Bool(true)),
                ("prototype_name", Value::from("__name__")),
                ("entry_options", Value::Array(PhpArray::new())),
                ("entry_name", Value::Null),
                ("prototype_options", Value::Array(PhpArray::new())),
                ("prototype_data", Value::Array(PhpArray::new())),
                ("delete_empty", Value::Bool(false)),
                ("invalid_message", Value::from("The collection is invalid.")),
                ("keep_as_list", Value::Bool(false)),
            ])?;

            resolver.set_required(["entry_types", "entry_type_provider"])?;

            let empty = Value::Array(PhpArray::new());
            let default = empty.clone();
            resolver.set_normalizer(
                "entry_options",
                OptionClosure::new(move |options, value| {
                    let value = key_by_entry_type(options, value, "entry_options", &default)?;
                    let Value::Array(entries) = value else {
                        return Ok(value);
                    };
                    let mut named = PhpArray::new();
                    for (name, entry) in entries.iter() {
                        let mut entry = match entry {
                            Value::Array(entry) => entry.clone(),
                            _ => PhpArray::new(),
                        };
                        entry.insert("block_name", Value::from("entry"));
                        named.insert(name.clone(), Value::Array(entry));
                    }
                    Ok(Value::Array(named))
                }),
            )?;
            resolver.set_normalizer(
                "prototype_options",
                OptionClosure::new(move |options, value| {
                    key_by_entry_type(options, value, "prototype_options", &empty)
                }),
            )?;
            resolver.set_normalizer(
                "prototype_data",
                OptionClosure::new(|options, value| {
                    key_by_entry_type(options, value, "prototype_data", &Value::Null)
                }),
            )?;

            resolver.set_allowed_types("entry_types", "string[]")?;
            resolver
                .set_allowed_types("entry_type_provider", entry_type_provider_interface::CLASS)?;
            resolver.set_allowed_types("entry_options", "array")?;
            resolver.set_allowed_types("entry_name", ENTRY_NAME_TYPES)?;
            resolver.set_allowed_types("prototype_options", "array")?;
            resolver.set_allowed_types("prototype_data", "array")?;
            resolver.set_allowed_types("delete_empty", ["bool", "callable"])?;
            resolver.set_allowed_types("keep_as_list", ["bool"])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "polymorphic_collection".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
