//! Port of Symfony\Component\Form\FormFactory.php.
//!
//! Type guessers are not ported yet: `createBuilderForProperty()` uses
//! `TextType`, as upstream does when the registry has no guesser. Form
//! flow builders are not ported yet.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormFactory.php

use std::sync::{Arc, Weak};

use php_value::{Key, PhpArray, Value};

use crate::exception::{Class, Error};
use crate::form_builder_interface::FormBuilderRef;
use crate::form_factory_interface::{FormFactoryInterface, FormFactoryRef};
use crate::form_registry_interface::FormRegistryRef;

/// `TextType::class`.
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";

/// `FormFactory`: creates forms from the registry's types.
pub struct FormFactory {
    this: Weak<Self>,
    registry: FormRegistryRef,
}

impl std::fmt::Debug for FormFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFactory").finish_non_exhaustive()
    }
}

impl FormFactory {
    /// `new FormFactory($registry)`.
    pub fn new(registry: FormRegistryRef) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            registry,
        })
    }

    /// `$this`, as a shared factory.
    fn this(&self) -> Result<FormFactoryRef, Error> {
        match self.this.upgrade() {
            Some(this) => Ok(this),
            None => Err(Error::new(Class::Logic, "The form factory is gone.")),
        }
    }
}

impl FormFactoryInterface for FormFactory {
    fn create_builder(
        &self,
        type_: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let name = self.registry.get_type(type_)?.get_block_prefix();
        self.create_named_builder(&name, type_, data, options)
    }

    fn create_named_builder(
        &self,
        name: &str,
        type_: &str,
        data: Value,
        mut options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let data_key = Key::from_bytes(b"data");
        if !matches!(data, Value::Null) && !options.contains_key(&data_key) {
            options.insert(data_key, data);
        }
        let type_ = self.registry.get_type(type_)?;
        let builder = type_.create_builder(&self.this()?, name, &options)?;
        type_.build_form(builder.as_ref(), &builder.get_options())?;
        Ok(builder)
    }

    fn create_builder_for_property(
        &self,
        _class: &str,
        property: &str,
        data: Value,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        self.create_named_builder(property, TEXT_TYPE, data, options)
    }
}
