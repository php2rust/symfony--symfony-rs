//! Port of Symfony\Component\Form\Extension\PasswordHasher\PasswordHasherExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/PasswordHasher/PasswordHasherExtension.php

use std::sync::Arc;

use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::exception::Error;
use crate::extension::password_hasher::event_listener::PasswordHasherListener;
use crate::extension::password_hasher::types::{
    FormTypePasswordHasherExtension, PasswordTypePasswordHasherExtension,
};
use crate::form_type_extension_interface::FormTypeExtensionRef;

/// `PasswordHasherExtension`: an [`AbstractExtension`] over
/// [`PasswordHasherLoader`]. Integrates the password hasher component
/// with the Form library.
pub type PasswordHasherExtension = AbstractExtension<PasswordHasherLoader>;

/// The type extensions of `PasswordHasherExtension`.
#[derive(Debug)]
pub struct PasswordHasherLoader {
    password_hasher_listener: Arc<PasswordHasherListener>,
}

impl ExtensionLoader for PasswordHasherLoader {
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![
            Arc::new(FormTypePasswordHasherExtension::new(Arc::clone(
                &self.password_hasher_listener,
            ))),
            Arc::new(PasswordTypePasswordHasherExtension::new(Arc::clone(
                &self.password_hasher_listener,
            ))),
        ])
    }
}

/// `new PasswordHasherExtension($passwordHasherListener)`.
pub fn password_hasher_extension(
    password_hasher_listener: Arc<PasswordHasherListener>,
) -> PasswordHasherExtension {
    AbstractExtension::new(PasswordHasherLoader {
        password_hasher_listener,
    })
}
