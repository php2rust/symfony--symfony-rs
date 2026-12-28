//! Port of Tests/Fixtures/User.php and RepeatedPasswordField.php.
//!
//! Upstream: symfony/form Tests/Fixtures/User.php Tests/Fixtures/RepeatedPasswordField.php

use std::any::Any;
use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{password_type, repeated_type};
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{DefaultValue, OptionsResolver};

/// `User::class`.
pub const USER: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\User";

/// `PasswordAuthenticatedUserInterface::class`.
const PASSWORD_AUTHENTICATED_USER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\User\\PasswordAuthenticatedUserInterface";

/// The class of `User`.
static CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut class = ClassInfo::new(USER)
        .property(PropertyInfo::new("password").visibility(Visibility::Private))
        .method(MethodInfo::new("getPassword"))
        .method(MethodInfo::new("setPassword").parameter(ParameterInfo::new("password")));
    class.interfaces = vec![PASSWORD_AUTHENTICATED_USER_INTERFACE.to_owned()];
    class
});

/// `class User implements PasswordAuthenticatedUserInterface`.
#[derive(Debug)]
pub struct User {
    store: PropertyStore,
}

impl User {
    /// `new User()`.
    pub fn object() -> Value {
        let store = PropertyStore::new(&CLASS);
        store.set("password", Value::Null);
        Value::new_object(Self { store })
    }

    /// Declares the class for `new User()` (`data_class`).
    pub fn register() {
        if symfony_type_info::class_table::get(USER).is_none() {
            symfony_type_info::class_table::declare_interface(
                PASSWORD_AUTHENTICATED_USER_INTERFACE,
                &[],
            );
            symfony_type_info::class_table::declare_class(CLASS.clone());
        }
        php2rs_rustfony_form::php::register_class(USER, Self::object);
    }

    /// `$user->getPassword()`.
    pub fn get_password(user: &Value) -> Value {
        user.as_object()
            .and_then(|u| u.call_method("getPassword", &[]))
            .and_then(Result::ok)
            .unwrap_or(Value::Null)
    }

    /// `$user->setPassword($password)`.
    pub fn set_password(user: &Value, password: &str) {
        if let Some(store) = user.as_object().and_then(|u| u.property_store()) {
            store.set("password", Value::from(password));
        }
    }
}

impl PhpObject for User {
    fn class(&self) -> &'static str {
        USER
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(PASSWORD_AUTHENTICATED_USER_INTERFACE)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CLASS)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getPassword".to_owned(), "setPassword".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getpassword" => self.store.get("password").unwrap_or(Value::Null),
            "setpassword" => {
                self.store.set(
                    "password",
                    arguments.first().cloned().unwrap_or(Value::Null),
                );
                Value::Null
            }
            _ => return None,
        }))
    }
}

/// `class RepeatedPasswordField extends AbstractType`.
#[derive(Debug, Clone, Copy)]
pub struct RepeatedPasswordField;

impl RepeatedPasswordField {
    /// `RepeatedPasswordField::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Fixtures\\RepeatedPasswordField";
}

impl FormTypeInterface for RepeatedPasswordField {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn get_parent(&self) -> Option<String> {
        Some(repeated_type::CLASS.to_owned())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let mut first_options = PhpArray::new();
        first_options.insert("hash_property_path", Value::from("password"));
        resolver
            .set_defaults([
                ("mapped", DefaultValue::from(Value::Bool(false))),
                (
                    "type",
                    DefaultValue::from(Value::from(password_type::CLASS)),
                ),
                (
                    "first_options",
                    DefaultValue::from(Value::Array(first_options)),
                ),
            ])
            .map(drop)
            .map_err(|e| Error::php(Thrown::new(e.class().name(), e.message().clone(), 0)))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
