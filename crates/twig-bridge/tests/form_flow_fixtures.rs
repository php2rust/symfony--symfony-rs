//! Port of the form flow fixtures of the extension tests: the `Register`
//! data class, the three step types, `RegisterNavigatorType` and
//! `RegisterType`.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/Fixtures/FormFlow/Data/Register.php Tests/Extension/Fixtures/FormFlow/Step/RegisterOrganizationType.php Tests/Extension/Fixtures/FormFlow/Step/RegisterCredentialsType.php Tests/Extension/Fixtures/FormFlow/Step/RegisterConfirmationType.php Tests/Extension/Fixtures/FormFlow/RegisterNavigatorType.php Tests/Extension/Fixtures/FormFlow/RegisterType.php

use std::any::Any;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value, php_array};
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{checkbox_type, email_type, password_type, text_type};
use symfony_form::flow::data_storage::{DataStorageObject, InMemoryDataStorage};
use symfony_form::flow::form_flow_builder::FormFlowBuilder;
use symfony_form::flow::types::{
    ABSTRACT_FLOW_TYPE, form_flow_type, navigator_flow_type, next_flow_type,
};
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_registry::register_type;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_type_info::class_table;

/// The namespace of the fixtures.
macro_rules! fixture_class {
    ($class:literal) => {
        concat!(
            "Symfony\\Bridge\\Twig\\Tests\\Extension\\Fixtures\\FormFlow\\",
            $class
        )
    };
}

/// `Register::class`.
pub const REGISTER: &str = fixture_class!("Data\\Register");

/// A property: `public ?string $name = null`.
fn nullable_string(name: &str) -> PropertyInfo {
    PropertyInfo::new(name)
        .typed("?string")
        .default_value(Value::Null)
}

static REGISTER_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(REGISTER)
        // organization step
        .property(nullable_string("company"))
        // credential step
        .property(nullable_string("email"))
        .property(nullable_string("password"))
        // confirmation step
        .property(
            PropertyInfo::new("agreeTerms")
                .typed("bool")
                .default_value(Value::Bool(false)),
        )
        .property(
            PropertyInfo::new("currentStep")
                .typed("string")
                .default_value(Value::from("organization")),
        )
});

/// `final class Register`: public properties only.
#[derive(Debug)]
pub struct Register {
    store: PropertyStore,
}

impl Register {
    /// `new Register()`.
    pub fn new_value() -> Value {
        Value::new_object(Self {
            store: PropertyStore::new(&REGISTER_CLASS),
        })
    }
}

/// `$object->$name = $value`.
pub fn set(object: &Value, name: &str, value: impl Into<Value>) {
    if let Some(store) = object.as_object().and_then(|o| o.property_store()) {
        store.set(name, value.into());
    }
}

impl PhpObject for Register {
    /// `clone $register`: a shallow copy.
    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        let store = PropertyStore::new(&REGISTER_CLASS);
        for (key, value) in self.store.to_array().iter() {
            if let Key::Str(name) = key {
                store.set_bytes(name.as_bytes(), value.clone());
            }
        }
        Ok(php2rs_compatibility_tools::value::value::new_object(Self {
            store,
        }))
    }

    fn class(&self) -> &str {
        REGISTER
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&REGISTER_CLASS)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// A step type: `AbstractType` with `buildForm()` and `'inherit_data' =>
/// true`.
macro_rules! step_type {
    ($name:ident, $class:expr, |$builder:ident| $build:block) => {
        #[doc = concat!("`", stringify!($name), "`.")]
        #[derive(Debug, Default, Clone, Copy)]
        pub struct $name;

        impl $name {
            pub const CLASS: &'static str = $class;
        }

        impl FormTypeInterface for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn build_form(
                &self,
                $builder: &dyn FormBuilderInterface,
                _options: &PhpArray,
            ) -> Result<(), Error> {
                $build
                Ok(())
            }

            fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
                resolver
                    .set_default("inherit_data", true)
                    .map_err(|e| resolver_error(&e))?;
                Ok(())
            }

            fn as_any(&self) -> &dyn Any {
                self
            }
        }
    };
}

step_type!(
    RegisterOrganizationType,
    fixture_class!("Step\\RegisterOrganizationType"),
    |builder| {
        builder.add("company".into(), Some(text_type::CLASS), PhpArray::new())?;
    }
);

step_type!(
    RegisterCredentialsType,
    fixture_class!("Step\\RegisterCredentialsType"),
    |builder| {
        builder.add("email".into(), Some(email_type::CLASS), PhpArray::new())?;
        builder.add(
            "password".into(),
            Some(password_type::CLASS),
            PhpArray::new(),
        )?;
    }
);

step_type!(
    RegisterConfirmationType,
    fixture_class!("Step\\RegisterConfirmationType"),
    |builder| {
        builder.add(
            "agreeTerms".into(),
            Some(checkbox_type::CLASS),
            PhpArray::new(),
        )?;
    }
);

/// `final class RegisterNavigatorType extends AbstractType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RegisterNavigatorType;

impl RegisterNavigatorType {
    pub const CLASS: &'static str = fixture_class!("RegisterNavigatorType");
}

impl FormTypeInterface for RegisterNavigatorType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(
            "skip".into(),
            Some(next_flow_type::CLASS),
            php_array!["clear_submission" => true],
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("with_reset", true)
            .map_err(|e| resolver_error(&e))?;
        Ok(())
    }

    fn get_parent(&self) -> Option<String> {
        Some(navigator_flow_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `class RegisterType extends AbstractFlowType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RegisterType;

impl RegisterType {
    pub const CLASS: &'static str = fixture_class!("RegisterType");
}

impl FormTypeInterface for RegisterType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    /// `buildFormFlow()`.
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        let builder = FormFlowBuilder::expect(builder, ABSTRACT_FLOW_TYPE)?;
        builder.add_step(
            "organization",
            Some(RegisterOrganizationType::CLASS),
            PhpArray::new(),
            None,
            0,
        )?;
        builder.add_step(
            "credentials",
            Some(RegisterCredentialsType::CLASS),
            PhpArray::new(),
            None,
            0,
        )?;
        builder.add_step(
            "confirmation",
            Some(RegisterConfirmationType::CLASS),
            PhpArray::new(),
            None,
            0,
        )?;
        builder.add(
            "navigator".into(),
            Some(RegisterNavigatorType::CLASS),
            PhpArray::new(),
        )?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("data_class", DefaultValue::from(REGISTER)),
                (
                    "data_storage",
                    DefaultValue::from(DataStorageObject::value(Arc::new(
                        InMemoryDataStorage::new("register"),
                    ))),
                ),
                ("step_property_path", DefaultValue::from("currentStep")),
            ])
            .map_err(|e| resolver_error(&e))?;
        Ok(())
    }

    fn get_parent(&self) -> Option<String> {
        Some(form_flow_type::CLASS.to_owned())
    }

    fn is_flow_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Declares the data class and the types.
pub fn register() {
    if class_table::get(REGISTER).is_none() {
        class_table::declare_class(REGISTER_CLASS.clone());
    }
    symfony_form::php::register_class(REGISTER, Register::new_value);

    register_type(RegisterOrganizationType::CLASS, || {
        Arc::new(RegisterOrganizationType)
    });
    register_type(RegisterCredentialsType::CLASS, || {
        Arc::new(RegisterCredentialsType)
    });
    register_type(RegisterConfirmationType::CLASS, || {
        Arc::new(RegisterConfirmationType)
    });
    register_type(RegisterNavigatorType::CLASS, || {
        Arc::new(RegisterNavigatorType)
    });
    register_type(RegisterType::CLASS, || Arc::new(RegisterType));
}
