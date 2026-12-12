//! Port of Symfony\Component\Form\Extension\PasswordHasher\Type\FormTypePasswordHasherExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/PasswordHasher/Type/FormTypePasswordHasherExtension.php

use std::any::Any;
use std::sync::Arc;

use php_value::PhpArray;

use crate::exception::Error;
use crate::extension::core::types::form_type;
use crate::extension::password_hasher::event_listener::PasswordHasherListener;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_event::listener;
use crate::form_events;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `FormTypePasswordHasherExtension`: hashes the registered passwords
/// once the root form is submitted.
#[derive(Debug)]
pub struct FormTypePasswordHasherExtension {
    password_hasher_listener: Arc<PasswordHasherListener>,
}

impl FormTypePasswordHasherExtension {
    /// `FormTypePasswordHasherExtension::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Extension\\PasswordHasher\\Type\\FormTypePasswordHasherExtension";

    /// `new FormTypePasswordHasherExtension($passwordHasherListener)`.
    pub const fn new(password_hasher_listener: Arc<PasswordHasherListener>) -> Self {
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
        _options: &PhpArray,
    ) -> Result<(), Error> {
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
