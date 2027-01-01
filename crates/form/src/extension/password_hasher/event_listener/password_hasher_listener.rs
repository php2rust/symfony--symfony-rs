//! Port of Symfony\Component\Form\Extension\PasswordHasher\EventListener\PasswordHasherListener.php.
//!
//! The user object is a PHP value, which [`PasswordUser`] gives to the
//! password hasher.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/PasswordHasher/EventListener/PasswordHasherListener.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_password_hasher::UserPasswordHasherInterface;
pub use symfony_password_hasher::objects::{PASSWORD_AUTHENTICATED_USER_INTERFACE, PasswordUser};
use symfony_property_access::{PathArg, PropertyAccess, PropertyPath};

use crate::choice_list::factory::property_access_decorator::PropertyAccessorRef;
use crate::exception::{Class, Error};
use crate::extension::core::types::repeated_type;
use crate::form_event::FormEvent;
use crate::form_interface::FormRef;

/// The user password hasher this listener calls.
pub type UserPasswordHasherRef = Arc<dyn UserPasswordHasherInterface + Send + Sync>;

/// A password `registerPassword()` keeps: `['form' => ...,
/// 'property_path' => ..., 'password' => ...]`.
struct Password {
    form: FormRef,
    property_path: Value,
    plain: Value,
}

/// `class PasswordHasherListener`.
pub struct PasswordHasherListener {
    password_hasher: UserPasswordHasherRef,
    property_accessor: PropertyAccessorRef,
    passwords: Mutex<Vec<Password>>,
}

impl fmt::Debug for PasswordHasherListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordHasherListener")
            .finish_non_exhaustive()
    }
}

fn invalid_configuration(message: impl Into<String>) -> Error {
    Error::new(Class::InvalidConfiguration, message)
}

/// The deprecation of a method that `hashPassword()` replaces.
fn trigger_deprecation_of(method: &str) {
    let message = format!(
        "The \"{}::{method}()\" method is deprecated, use \"hashPassword()\" instead.",
        PasswordHasherListener::CLASS
    );
    trigger_deprecation(b"symfony/form", b"8.2", message.as_bytes());
}

impl PasswordHasherListener {
    /// `PasswordHasherListener::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Extension\\PasswordHasher\\EventListener\\PasswordHasherListener";

    /// `new PasswordHasherListener($passwordHasher, $propertyAccessor)`.
    pub fn new(
        password_hasher: UserPasswordHasherRef,
        property_accessor: Option<PropertyAccessorRef>,
    ) -> Self {
        Self {
            password_hasher,
            property_accessor: property_accessor
                .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor())),
            passwords: Mutex::new(Vec::new()),
        }
    }

    fn passwords(&self) -> std::sync::MutexGuard<'_, Vec<Password>> {
        self.passwords
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `hashPassword($event)`: hashes the password of a valid form, on
    /// its `form.post_validate` event.
    ///
    /// # Errors
    ///
    /// An `InvalidConfigurationException` for a mapped field or when the
    /// parent's data is no user, and what the hasher and the property
    /// accessor throw.
    pub fn hash_password(&self, event: &FormEvent) -> Result<(), Error> {
        let data = event.get_data();
        if data.is_null() || matches!(data, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        let form = event.get_form();

        Self::assert_not_mapped(form)?;

        if !form.get_root().is_valid()? {
            return Ok(());
        }

        let property_path = form
            .get_config()
            .get_option("hash_property_path", Value::Null);
        self.set_hashed_password(form, &property_path, data)
    }

    /// Sets the hash of `plain` at `property_path` of the form's user.
    fn set_hashed_password(
        &self,
        form: &FormRef,
        property_path: &Value,
        plain: &Value,
    ) -> Result<(), Error> {
        let mut user = Self::get_user(form)?;
        let Some(password_user) = PasswordUser::of(&user) else {
            return Ok(());
        };
        let plain = crate::php::string_cast(plain)?
            .to_string_lossy()
            .into_owned();
        let hash = self
            .password_hasher
            .hash_password(&password_user, &plain)
            .map_err(|e| Error::php(Thrown::new(e.class().name(), e.message(), 0)))?;
        self.set_value(&mut user, property_path, Value::from(hash.as_str()))
    }

    /// `registerPassword($event)`: deprecated since Symfony 8.2, use
    /// [`PasswordHasherListener::hash_password`].
    ///
    /// # Errors
    ///
    /// An `InvalidConfigurationException` for a mapped field.
    pub fn register_password(&self, event: &mut FormEvent) -> Result<(), Error> {
        trigger_deprecation_of("registerPassword");

        let data = event.get_data();
        if data.is_null() || matches!(data, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        Self::assert_not_mapped(event.get_form())?;

        let form = Arc::clone(event.get_form());
        let property_path = form
            .get_config()
            .get_option("hash_property_path", Value::Null);
        let password = event.get_data().clone();
        self.passwords().push(Password {
            form,
            property_path,
            plain: password,
        });
        Ok(())
    }

    /// `hashPasswords($event)`: deprecated since Symfony 8.2, use
    /// [`PasswordHasherListener::hash_password`].
    ///
    /// # Errors
    ///
    /// An `InvalidConfigurationException` when the parent's data is no
    /// user, and what the hasher and the property accessor throw.
    pub fn hash_passwords(&self, event: &mut FormEvent) -> Result<(), Error> {
        let form = event.get_form();

        if !form.is_root() {
            return Ok(());
        }

        trigger_deprecation_of("hashPasswords");
        let passwords = std::mem::take(&mut *self.passwords());
        if form.is_valid()? {
            for password in passwords {
                self.set_hashed_password(&password.form, &password.property_path, &password.plain)?;
            }
        }

        Ok(())
    }

    /// `reset()`: forgets the registered passwords.
    pub fn reset(&self) {
        self.passwords().clear();
    }

    /// `$this->propertyAccessor->setValue($user, $propertyPath, $value)`.
    fn set_value(
        &self,
        user: &mut Value,
        property_path: &Value,
        value: Value,
    ) -> Result<(), Error> {
        let result = if let Value::Object(object) = property_path {
            let Some(path) = object.downcast_ref::<PropertyPath>() else {
                return Err(Error::unexpected_type(
                    property_path,
                    "string|PropertyPathInterface",
                ));
            };
            self.property_accessor
                .set_value(user, PathArg::Path(path), value)
        } else {
            let path = crate::php::string_cast(property_path)?
                .to_string_lossy()
                .into_owned();
            self.property_accessor
                .set_value(user, PathArg::String(&path), value)
        };
        result.map_err(|e| Error::php(e.to_thrown()))
    }

    /// `getTargetForm($form)`.
    fn get_target_form(form: &FormRef) -> Result<FormRef, Error> {
        let Some(parent_form) = form.get_parent() else {
            return Ok(Arc::clone(form));
        };

        let mut parent_type = Some(parent_form.get_config().get_type()?);
        while let Some(current) = parent_type {
            if current
                .get_inner_type()
                .class()
                .eq_ignore_ascii_case(repeated_type::CLASS)
            {
                return Ok(parent_form);
            }
            parent_type = current.get_parent();
        }

        Ok(Arc::clone(form))
    }

    /// `getUser($form)`.
    fn get_user(form: &FormRef) -> Result<Value, Error> {
        let parent = Self::get_target_form(form)?.get_parent();
        let user = match &parent {
            Some(parent) => parent.get_data()?,
            None => Value::Null,
        };

        if !user.is_truthy() || PasswordUser::of(&user).is_none() {
            return Err(invalid_configuration(format!(
                "The \"hash_property_path\" option only supports \"{PASSWORD_AUTHENTICATED_USER_INTERFACE}\" objects, \"{}\" given.",
                user.debug_type()
            )));
        }

        Ok(user)
    }

    /// `assertNotMapped($form)`.
    fn assert_not_mapped(form: &FormRef) -> Result<(), Error> {
        if Self::get_target_form(form)?.get_config().get_mapped() {
            return Err(invalid_configuration(
                "The \"hash_property_path\" option cannot be used on mapped field.",
            ));
        }
        Ok(())
    }
}
