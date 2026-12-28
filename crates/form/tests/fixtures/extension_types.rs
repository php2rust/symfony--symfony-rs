//! Port of the type fixtures of `AbstractRequestHandlerTestCase`:
//! Tests/Extension/Type/CheckboxCollectionEntryType.php and
//! ItemFileType.php.
//!
//! Upstream: symfony/form Tests/Extension/Type/CheckboxCollectionEntryType.php Tests/Extension/Type/ItemFileType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{checkbox_type, file_type, text_type};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;

/// `CheckboxCollectionEntryType`: a `name` text field and an `active`
/// checkbox.
#[derive(Debug, Default, Clone, Copy)]
pub struct CheckboxCollectionEntryType;

impl CheckboxCollectionEntryType {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Extension\\Type\\CheckboxCollectionEntryType";
}

impl FormTypeInterface for CheckboxCollectionEntryType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add(
            BuilderChild::from("name"),
            Some(text_type::CLASS),
            arr!["required" => false],
        )?;
        builder.add(
            BuilderChild::from("active"),
            Some(checkbox_type::CLASS),
            arr!["required" => false],
        )?;
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ItemFileType`: an `item` text field and a `file` field.
#[derive(Debug, Default, Clone, Copy)]
pub struct ItemFileType;

impl ItemFileType {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Extension\\Type\\ItemFileType";
}

impl FormTypeInterface for ItemFileType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add(
            BuilderChild::from("item"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
        builder.add(
            BuilderChild::from("file"),
            Some(file_type::CLASS),
            PhpArray::new(),
        )?;
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Makes the fixtures known to `new $class()`.
pub fn register() {
    register_type(CheckboxCollectionEntryType::CLASS, || {
        Arc::new(CheckboxCollectionEntryType)
    });
    register_type(ItemFileType::CLASS, || Arc::new(ItemFileType));
}
