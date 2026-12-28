//! Port of Symfony\Component\Form\DataClassType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form DataClassType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use crate::exception::Error;
use crate::extension::core::types::resolver_error;
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_type_interface::FormTypeInterface;

/// `DataClassType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\DataClassType";

/// A field of a [`DataClassType`].
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The name of the field.
    pub name: String,
    /// The form type, guessed when `None`.
    pub type_: Option<String>,
    /// The options.
    pub options: PhpArray,
}

/// `DataClassType`: a form type derived at compile time from a class
/// marked with the `AsFormType` attribute.
#[derive(Debug, Clone)]
pub struct DataClassType {
    data_class: String,
    parent: String,
    block_prefix: String,
    fields: Vec<Field>,
    options: PhpArray,
}

impl DataClassType {
    /// `new DataClassType($dataClass, $parent, $blockPrefix, $fields,
    /// $options)`.
    pub fn new(
        data_class: &str,
        parent: &str,
        block_prefix: &str,
        fields: Vec<Field>,
        options: PhpArray,
    ) -> Self {
        Self {
            data_class: data_class.to_owned(),
            parent: parent.to_owned(),
            block_prefix: block_prefix.to_owned(),
            fields,
            options,
        }
    }

    /// `$fields` (`array<string, array{class-string|null, array}>`) as the
    /// constructor takes it.
    pub fn fields_from_array(fields: &PhpArray) -> Vec<Field> {
        fields
            .iter()
            .map(|(name, field)| {
                let entry = |index: i64| match field {
                    Value::Array(field) => field.get(&Key::Int(index)).cloned(),
                    _ => None,
                };
                Field {
                    name: String::from_utf8_lossy(&name.bytes()).into_owned(),
                    type_: match entry(0) {
                        Some(Value::String(type_)) => Some(type_.to_string_lossy().into_owned()),
                        _ => None,
                    },
                    options: match entry(1) {
                        Some(Value::Array(options)) => options,
                        _ => PhpArray::new(),
                    },
                }
            })
            .collect()
    }

    /// `getDataClass()`.
    pub fn get_data_class(&self) -> &str {
        &self.data_class
    }
}

impl FormTypeInterface for DataClassType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_parent(&self) -> Option<String> {
        Some(self.parent.clone())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let mut defaults = self.options.clone();
        let data_class = Key::from("data_class");
        if !defaults.contains_key(&data_class) {
            defaults.insert(data_class, Value::from(self.data_class.as_str()));
        }
        resolver
            .set_defaults_array(&defaults)
            .map(|_| ())
            .map_err(|e| resolver_error(&e))
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        for field in &self.fields {
            builder.add(
                BuilderChild::from(field.name.as_str()),
                field.type_.as_deref(),
                field.options.clone(),
            )?;
        }
        Ok(())
    }

    fn get_block_prefix(&self) -> String {
        self.block_prefix.clone()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
