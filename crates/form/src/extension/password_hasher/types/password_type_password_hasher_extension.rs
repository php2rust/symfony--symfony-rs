//! Port of Symfony\Component\Form\Extension\PasswordHasher\Type\PasswordTypePasswordHasherExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/PasswordHasher/Type/PasswordTypePasswordHasherExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use crate::exception::Error;
use crate::extension::core::types::{password_type, resolver_error};
use crate::extension::password_hasher::event_listener::PasswordHasherListener;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_event::listener;
use crate::form_events;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `PropertyPath::class`.
const PROPERTY_PATH: &str = "Symfony\\Component\\PropertyAccess\\PropertyPath";

/// `PasswordTypePasswordHasherExtension`: the `hash_property_path`
/// option of `PasswordType`.
#[derive(Debug)]
pub struct PasswordTypePasswordHasherExtension {
    password_hasher_listener: Arc<PasswordHasherListener>,
}

impl PasswordTypePasswordHasherExtension {
    /// `PasswordTypePasswordHasherExtension::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Extension\\PasswordHasher\\Type\\PasswordTypePasswordHasherExtension";

    /// `new PasswordTypePasswordHasherExtension($passwordHasherListener)`.
    pub const fn new(password_hasher_listener: Arc<PasswordHasherListener>) -> Self {
        Self {
            password_hasher_listener,
        }
    }
}

impl FormTypeExtensionInterface for PasswordTypePasswordHasherExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![password_type::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if options
            .get(&Key::from("hash_property_path"))
            .is_some_and(Value::is_truthy)
        {
            let password_hasher_listener = Arc::clone(&self.password_hasher_listener);
            builder.add_event_listener(
                form_events::POST_VALIDATE,
                listener(move |event| password_hasher_listener.hash_password(event)),
                0,
            )?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([("hash_property_path", DefaultValue::from(Value::Null))])?;

            resolver.set_allowed_types("hash_property_path", ["null", "string", PROPERTY_PATH])?;

            resolver.set_info(
                "hash_property_path",
                "A valid PropertyAccess syntax where the hashed password will be set.",
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
