//! Port of the form type fixtures: Tests/Fixtures/FooType.php,
//! FooSubType.php, FormWithSameParentType.php, `RecursiveFormType*.php`,
//! ConfigurableFormType.php, FooTypeBarExtension.php,
//! FooTypeBazExtension.php, NullFormTypeGuesser.php, TestExtension.php and
//! NotMappedType.php.
//!
//! Upstream: symfony/form Tests/Fixtures/FooType.php Tests/Fixtures/FooSubType.php Tests/Fixtures/FormWithSameParentType.php Tests/Fixtures/RecursiveFormTypeFoo.php Tests/Fixtures/RecursiveFormTypeBar.php Tests/Fixtures/RecursiveFormTypeBaz.php Tests/Fixtures/ConfigurableFormType.php Tests/Fixtures/FooTypeBarExtension.php Tests/Fixtures/FooTypeBazExtension.php Tests/Fixtures/NullFormTypeGuesser.php Tests/Fixtures/TestExtension.php Tests/Fixtures/NotMappedType.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_extension_interface::FormExtensionInterface;
use php2rs_rustfony_form::form_type_extension_interface::{
    FormTypeExtensionInterface, FormTypeExtensionRef,
};
use php2rs_rustfony_form::form_type_guesser_interface::{
    FormTypeGuesserInterface, FormTypeGuesserRef,
};
use php2rs_rustfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use php2rs_rustfony_form::guess::{TypeGuess, ValueGuess};
use symfony_options_resolver::OptionsResolver;

/// A type fixture that extends `AbstractType` with only a parent.
macro_rules! simple_type {
    ($name:ident, $class:literal, $parent:expr) => {
        #[doc = concat!("`", $class, "`.")]
        #[derive(Debug, Default, Clone, Copy)]
        pub struct $name;

        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Form\\Tests\\Fixtures\\", $class);
        }

        impl FormTypeInterface for $name {
            fn class(&self) -> &'static str {
                Self::CLASS
            }

            fn get_parent(&self) -> Option<String> {
                $parent.map(str::to_owned)
            }

            fn as_any(&self) -> &dyn Any {
                self
            }
        }
    };
}

simple_type!(FooType, "FooType", None::<&str>);
simple_type!(FooSubType, "FooSubType", Some(FooType::CLASS));
simple_type!(
    FormWithSameParentType,
    "FormWithSameParentType",
    Some(FormWithSameParentType::CLASS)
);
simple_type!(
    RecursiveFormTypeFoo,
    "RecursiveFormTypeFoo",
    Some(RecursiveFormTypeBar::CLASS)
);
simple_type!(
    RecursiveFormTypeBar,
    "RecursiveFormTypeBar",
    Some(RecursiveFormTypeBaz::CLASS)
);
simple_type!(
    RecursiveFormTypeBaz,
    "RecursiveFormTypeBaz",
    Some(RecursiveFormTypeFoo::CLASS)
);

/// `NotMappedType`: not mapped by default.
#[derive(Debug, Default, Clone, Copy)]
pub struct NotMappedType;

impl NotMappedType {
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Fixtures\\NotMappedType";
}

impl FormTypeInterface for NotMappedType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("mapped", Value::from(false))
            .map(drop)
            .map_err(|e| {
                Error::php(php2rs_compatibility_tools::value::Thrown::new(
                    e.class().name(),
                    e.message().clone(),
                    0,
                ))
            })
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Registers the fixture types for `new $name()`.
pub fn register_types() {
    php2rs_rustfony_form::form_registry::register_type(NotMappedType::CLASS, || {
        Arc::new(NotMappedType)
    });
    php2rs_rustfony_form::form_registry::register_type(FooType::CLASS, || Arc::new(FooType));
    php2rs_rustfony_form::form_registry::register_type(FooSubType::CLASS, || Arc::new(FooSubType));
}

/// `ConfigurableFormType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ConfigurableFormType;

impl ConfigurableFormType {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Fixtures\\ConfigurableFormType";
}

impl FormTypeInterface for ConfigurableFormType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver.set_defined(["a", "b"]).map(drop).map_err(|e| {
            Error::php(php2rs_compatibility_tools::value::Thrown::new(
                e.class().name(),
                e.message().clone(),
                0,
            ))
        })
    }

    fn get_block_prefix(&self) -> String {
        "configurable_form_prefix".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `FooTypeBarExtension` and `FooTypeBazExtension`: set the attribute
/// `bar` or `baz` to `'x'`.
#[derive(Debug, Clone, Copy)]
pub struct FooTypeAttributeExtension(&'static str);

/// `new FooTypeBarExtension()`.
pub fn foo_type_bar_extension() -> FormTypeExtensionRef {
    Arc::new(FooTypeAttributeExtension("bar"))
}

/// `new FooTypeBazExtension()`.
pub fn foo_type_baz_extension() -> FormTypeExtensionRef {
    Arc::new(FooTypeAttributeExtension("baz"))
}

impl FormTypeExtensionInterface for FooTypeAttributeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![FooType::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.set_attribute(self.0, Value::from("x"))
    }

    fn class(&self) -> &'static str {
        if self.0 == "bar" {
            "Symfony\\Component\\Form\\Tests\\Fixtures\\FooTypeBarExtension"
        } else {
            "Symfony\\Component\\Form\\Tests\\Fixtures\\FooTypeBazExtension"
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `NullFormTypeGuesser`: guesses nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullFormTypeGuesser;

impl FormTypeGuesserInterface for NullFormTypeGuesser {
    fn guess_type(&self, _class: &str, _property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        Ok(None)
    }

    fn guess_required(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(None)
    }

    fn guess_max_length(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(None)
    }

    fn guess_pattern(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `TestExtension`: types and type extensions added one by one, and a
/// guesser.
pub struct TestExtension {
    types: Mutex<Vec<(String, FormTypeRef)>>,
    extensions: Mutex<Vec<(String, Vec<FormTypeExtensionRef>)>>,
    guesser: FormTypeGuesserRef,
}

impl TestExtension {
    /// `new TestExtension($guesser)`.
    pub fn new(guesser: FormTypeGuesserRef) -> Arc<Self> {
        Arc::new(Self {
            types: Mutex::default(),
            extensions: Mutex::default(),
            guesser,
        })
    }

    /// `addType($type)`.
    pub fn add_type(&self, type_: FormTypeRef) {
        if let Ok(mut types) = self.types.lock() {
            let class = type_.class().to_owned();
            types.retain(|(name, _)| *name != class);
            types.push((class, type_));
        }
    }

    /// `addTypeExtension($extension)`.
    pub fn add_type_extension(&self, extension: &FormTypeExtensionRef) {
        if let Ok(mut extensions) = self.extensions.lock() {
            for type_ in extension.get_extended_types() {
                if let Some(entry) = extensions.iter_mut().find(|(name, _)| *name == type_) {
                    entry.1.push(Arc::clone(extension));
                } else {
                    extensions.push((type_, vec![Arc::clone(extension)]));
                }
            }
        }
    }
}

impl FormExtensionInterface for TestExtension {
    fn get_type(&self, name: &str) -> Result<FormTypeRef, Error> {
        self.types
            .lock()
            .ok()
            .and_then(|types| {
                types
                    .iter()
                    .find_map(|(class, type_)| (class == name).then(|| Arc::clone(type_)))
            })
            .ok_or_else(|| {
                Error::php(php2rs_compatibility_tools::value::Thrown::new(
                    "Error",
                    format!("Undefined array key \"{name}\""),
                    0,
                ))
            })
    }

    fn has_type(&self, name: &str) -> bool {
        self.types
            .lock()
            .is_ok_and(|types| types.iter().any(|(class, _)| class == name))
    }

    fn get_type_extensions(&self, name: &str) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(self
            .extensions
            .lock()
            .ok()
            .and_then(|extensions| {
                extensions
                    .iter()
                    .find_map(|(type_, extensions)| (type_ == name).then(|| extensions.clone()))
            })
            .unwrap_or_default())
    }

    fn has_type_extensions(&self, name: &str) -> bool {
        self.extensions
            .lock()
            .is_ok_and(|extensions| extensions.iter().any(|(type_, _)| type_ == name))
    }

    fn get_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(Some(Arc::clone(&self.guesser)))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
