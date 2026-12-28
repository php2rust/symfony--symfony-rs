//! Port of Symfony\Component\Form\Console\Descriptor\JsonDescriptor.php:
//! the `json` format of `debug:form`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Console/Descriptor/JsonDescriptor.php

use php2rs_compatibility_tools::value::json::{
    self, EncodeFailure, JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::output::output::OUTPUT_RAW;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_options_resolver::OptionsResolver;

use super::descriptor::{
    Describable, DescribeOptions, DescriptorInterface, Grouped, allowed_values_value,
    collect_options, filter_options_by_deprecated, get_option_definition, key_string, keys_value,
    nested_resolver, sort_keys, strings_value,
};
use crate::resolved_form_type_interface::ResolvedFormTypeInterface;

/// `JsonDescriptor`.
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonDescriptor;

impl DescriptorInterface for JsonDescriptor {
    fn describe(
        &mut self,
        output: &mut SymfonyStyle<'_>,
        object: Describable<'_>,
        options: &DescribeOptions,
    ) -> Result<()> {
        match object {
            Describable::Defaults => describe_defaults(output, options),
            Describable::ResolvedFormType(type_) => {
                describe_resolved_form_type(output, type_, options)
            }
            Describable::OptionsResolver(resolver) => {
                let option = options.option.clone().unwrap_or_default();
                let data = get_option_description(resolver, &option)?;
                write_data(output, data, options)
            }
        }
    }
}

/// `describeDefaults($options)`.
fn describe_defaults(output: &mut SymfonyStyle<'_>, options: &DescribeOptions) -> Result<()> {
    let mut data = PhpArray::new();
    data.insert("builtin_form_types", strings_value(&options.core_types));
    data.insert("service_form_types", strings_value(&options.service_types));
    data.insert(
        "data_class_form_types",
        strings_value(&options.data_class_types),
    );
    if !options.show_deprecated {
        data.insert("type_extensions", strings_value(&options.extensions));
        data.insert("type_guessers", strings_value(&options.guessers));
    }

    write_data(output, data, options)
}

/// A sorted list of option names.
fn sorted(options: &[Key]) -> Value {
    let mut options = options.to_vec();
    sort_keys(&mut options);
    keys_value(&options)
}

/// `sortOptions()` of a group by class: each class's options sorted.
fn sorted_grouped(grouped: &Grouped) -> Value {
    let mut array = PhpArray::new();
    for (class, options) in grouped {
        array.insert(class.as_str(), sorted(options));
    }
    Value::Array(array)
}

/// `describeResolvedFormType($resolvedFormType, $options)`.
fn describe_resolved_form_type(
    output: &mut SymfonyStyle<'_>,
    resolved_form_type: &dyn ResolvedFormTypeInterface,
    options: &DescribeOptions,
) -> Result<()> {
    let mut collected = collect_options(resolved_form_type)?;

    if options.show_deprecated {
        filter_options_by_deprecated(&mut collected, resolved_form_type)?;
    }

    let mut form_options = PhpArray::new();
    form_options.insert("own", sorted(&collected.own_options));
    form_options.insert("overridden", sorted_grouped(&collected.overridden_options));
    form_options.insert("parent", sorted_grouped(&collected.parent_options));
    form_options.insert("extension", sorted_grouped(&collected.extension_options));
    form_options.insert("required", sorted(&collected.required_options));

    let inner_type = resolved_form_type.get_inner_type();
    let mut data = PhpArray::new();
    data.insert("class", Value::from(inner_type.class()));
    data.insert(
        "block_prefix",
        Value::from(inner_type.get_block_prefix().as_str()),
    );
    data.insert("options", Value::Array(form_options));
    data.insert("parent_types", strings_value(&collected.parents));
    data.insert("type_extensions", strings_value(&collected.extensions));

    write_data(output, data, options)
}

/// `getOptionDescription($optionsResolver, $options)`.
fn get_option_description(options_resolver: &OptionsResolver, option: &str) -> Result<PhpArray> {
    let definition = get_option_definition(options_resolver, option)?;

    let mut data = PhpArray::new();
    if definition.deprecated {
        data.insert("deprecated", Value::Bool(true));
        if let Some(message) = &definition.deprecation_message {
            data.insert("deprecation_message", Value::from(message.as_str()));
        }
    }
    if let Some(info) = &definition.info {
        data.insert("info", Value::from(info.as_str()));
    }
    data.insert("required", Value::Bool(definition.required));
    if let Some(default) = &definition.default {
        data.insert("default", default.clone());
        data.insert("is_lazy", Value::Bool(definition.lazy.is_some()));
    }
    if let Some(allowed_types) = &definition.allowed_types {
        data.insert("allowed_types", strings_value(allowed_types));
    }
    if let Some(allowed_values) = &definition.allowed_values {
        data.insert("allowed_values", allowed_values_value(allowed_values));
    }
    data.insert(
        "has_normalizer",
        Value::Bool(definition.normalizers.is_some()),
    );

    data.insert(
        "has_nested_options",
        Value::Bool(definition.nested_options.is_some()),
    );
    if let Some(nested_options) = &definition.nested_options {
        let nested_resolver = nested_resolver(nested_options, options_resolver)?;
        let mut nested = PhpArray::new();
        for option in nested_resolver.get_defined_options() {
            let description = get_option_description(&nested_resolver, &key_string(&option))?;
            nested.insert(option, Value::Array(description));
        }
        data.insert("nested_options", Value::Array(nested));
    }

    Ok(data)
}

/// `writeData($data, $options)`.
fn write_data(
    output: &mut SymfonyStyle<'_>,
    data: PhpArray,
    options: &DescribeOptions,
) -> Result<()> {
    let flags = options.json_encoding;

    // json_encode() returns false on failure, written as ""
    let json = match json::encode(
        &Value::Array(data),
        flags | JSON_PRETTY_PRINT | JSON_INVALID_UTF8_SUBSTITUTE,
        512,
    ) {
        Ok(encoded) => encoded.json.unwrap_or_default(),
        Err(EncodeFailure::Json { error, .. }) => {
            return Err(ConsoleError::thrown_at(
                "JsonException",
                error.message(),
                error.code(),
                None,
                None,
            ));
        }
        Err(EncodeFailure::Thrown(thrown)) => return Err(ConsoleError::Thrown(thrown)),
    };
    output.write_all(&[&format!("{json}\n")], false, OUTPUT_RAW)
}
