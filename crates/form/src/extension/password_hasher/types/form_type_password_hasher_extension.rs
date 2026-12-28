//! Port of Symfony\Component\Form\Extension\PasswordHasher\Type\FormTypePasswordHasherExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/PasswordHasher/Type/FormTypePasswordHasherExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use crate::exception::Error;
use crate::extension::core::types::form_type;
use crate::extension::password_hasher::event_listener::PasswordHasherListener;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_event::listener;
use crate::form_events;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `FormTypePasswordHasherExtension`: hashes the registered passwords
/// once the root form is submitted. Deprecated since Symfony 8.2:
/// passwords are hashed during the `form.post_validate` event, which
/// requires the validator extension.
#[derive(Debug)]
pub struct FormTypePasswordHasherExtension {
    password_hasher_listener: Arc<PasswordHasherListener>,
}

impl FormTypePasswordHasherExtension {
    /// `FormTypePasswordHasherExtension::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Extension\\PasswordHasher\\Type\\FormTypePasswordHasherExtension";

    /// `new FormTypePasswordHasherExtension($passwordHasherListener)`.
    pub fn new(password_hasher_listener: Arc<PasswordHasherListener>) -> Self {
        let message = format!(
            "The \"{}\" class is deprecated, passwords are hashed during the \"form.post_validate\" event instead.",
            Self::CLASS
        );
        trigger_deprecation(b"symfony/form", b"8.2", message.as_bytes());
        Self {
            password_hasher_listener,
        }
    }
}

impl FormTypeExtensionInterface for FormTypePasswordHasherExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_type::CLASS.to_owned()]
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
                form_events::POST_SUBMIT,
                listener(move |event| password_hasher_listener.register_password(event)),
                0,
            )?;
        }

        let password_hasher_listener = Arc::clone(&self.password_hasher_listener);
        builder.add_event_listener(
            form_events::POST_SUBMIT,
            listener(move |event| password_hasher_listener.hash_passwords(event)),
            0,
        )
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
