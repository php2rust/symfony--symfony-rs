//! Port of the type fixtures of `CollectionTypeTest`:
//! Tests/Fixtures/AuthorType.php, BlockPrefixedFooTextType.php,
//! CollectionWithPreSetDataType.php,
//! CollectionWithRecursiveSetDataType.php, Product.php and
//! ProductType.php.
//!
//! Upstream: symfony/form Tests/Fixtures/AuthorType.php Tests/Fixtures/BlockPrefixedFooTextType.php Tests/Fixtures/CollectionWithPreSetDataType.php Tests/Fixtures/CollectionWithRecursiveSetDataType.php Tests/Fixtures/Product.php Tests/Fixtures/ProductType.php

use std::any::Any;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{collection_type, text_type, textarea_type};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_event::listener;
use php2rs_rustfony_form::form_events;
use php2rs_rustfony_form::form_interface::Child;
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::OptionsResolver;
use symfony_php_classes::{Body, UserClass};

use super::author::{AUTHOR, Author};
use super::classes;

/// The namespace of the fixtures.
macro_rules! fixture_class {
    ($class:literal) => {
        concat!("Symfony\\Component\\Form\\Tests\\Fixtures\\", $class)
    };
}

/// An options resolver error, as a form error.
fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `AuthorType`: `firstName` and `lastName` of an `Author`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AuthorType;

impl AuthorType {
    pub const CLASS: &'static str = fixture_class!("AuthorType");
}

impl FormTypeInterface for AuthorType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add(BuilderChild::from("firstName"), None, PhpArray::new())?;
        builder.add(BuilderChild::from("lastName"), None, PhpArray::new())?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([("data_class", Value::from(AUTHOR))])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `BlockPrefixedFooTextType`: the `block_prefix` option defaults to
/// `foo`.
#[derive(Debug, Default, Clone, Copy)]
pub struct BlockPrefixedFooTextType;

impl BlockPrefixedFooTextType {
    pub const CLASS: &'static str = fixture_class!("BlockPrefixedFooTextType");
}

impl FormTypeInterface for BlockPrefixedFooTextType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("block_prefix", Value::from("foo"))
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `CollectionWithPreSetDataType`: a collection that adds the children
/// `0` (a textarea) and `foo` before its data is set.
#[derive(Debug, Default, Clone, Copy)]
pub struct CollectionWithPreSetDataType;

impl CollectionWithPreSetDataType {
    pub const CLASS: &'static str = fixture_class!("CollectionWithPreSetDataType");
}

impl FormTypeInterface for CollectionWithPreSetDataType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_event_listener(
            form_events::PRE_SET_DATA,
            listener(|event| {
                let form = event.get_form();
                form.add(
                    Child::Name("0".to_owned()),
                    Some(textarea_type::CLASS),
                    &PhpArray::new(),
                )?;
                form.add(
                    Child::Name("foo".to_owned()),
                    Some(text_type::CLASS),
                    &PhpArray::new(),
                )
            }),
            0,
        )
    }

    fn get_parent(&self) -> Option<String> {
        Some(collection_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `CollectionWithRecursiveSetDataType`: a collection that adds `foo`
/// before its data is set, and sets its data again once after it is set.
#[derive(Debug, Default, Clone, Copy)]
pub struct CollectionWithRecursiveSetDataType;

impl CollectionWithRecursiveSetDataType {
    pub const CLASS: &'static str = fixture_class!("CollectionWithRecursiveSetDataType");
}

impl FormTypeInterface for CollectionWithRecursiveSetDataType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_event_listener(
            form_events::PRE_SET_DATA,
            listener(|event| {
                event.get_form().add(
                    Child::Name("foo".to_owned()),
                    Some(text_type::CLASS),
                    &PhpArray::new(),
                )
            }),
            0,
        )?;

        builder.add_event_listener(
            form_events::POST_SET_DATA,
            listener(|event| {
                let form = Arc::clone(event.get_form());
                let data = event.get_data().clone();
                let is_filled_array = matches!(&data, Value::Array(array) if !array.is_empty());
                if !is_filled_array || form.has("reentry_marker") {
                    return Ok(());
                }
                form.add(
                    Child::Name("reentry_marker".to_owned()),
                    Some(text_type::CLASS),
                    &PhpArray::new(),
                )?;
                form.set_data(data)
            }),
            256,
        )
    }

    fn get_parent(&self) -> Option<String> {
        Some(collection_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Product::class`.
pub const PRODUCT: &str = fixture_class!("Product");

/// `class Product`: the promoted properties `?int $id` and
/// `?string $name`, `null` by default.
fn declare_product() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        let mut info = ClassInfo::new(PRODUCT);
        let mut constructor = MethodInfo::new("__construct");
        for (name, ty) in [("id", "?int"), ("name", "?string")] {
            info = info.property(PropertyInfo::new(name).typed(ty));
            constructor =
                constructor.parameter(ParameterInfo::new(name).typed(ty).optional(Value::Null));
        }
        classes::declare(
            UserClass::new(info.method(constructor))
                .body("__construct", Body::rust(|_, _| Ok(Value::Null))),
            &["id", "name"],
        );
    });
}

/// `new Product($id, $name)`.
pub fn product(id: Option<i64>, name: &str) -> Value {
    declare_product();
    classes::new(
        PRODUCT,
        PhpArray::list([id.map_or(Value::Null, Value::Int), Value::from(name)]),
    )
}

/// `ProductType`: the `name` of a `Product`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProductType;

impl ProductType {
    pub const CLASS: &'static str = fixture_class!("ProductType");
}

impl FormTypeInterface for ProductType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(BuilderChild::from("name"), None, PhpArray::new())?;
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("data_class", Value::from(PRODUCT))
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Registers the fixture types for `new $class()`, `Author` and
/// `Product`.
pub fn register() {
    Author::register();
    declare_product();
    register_type(ProductType::CLASS, || Arc::new(ProductType));
    register_type(AuthorType::CLASS, || Arc::new(AuthorType));
    register_type(BlockPrefixedFooTextType::CLASS, || {
        Arc::new(BlockPrefixedFooTextType)
    });
    register_type(CollectionWithPreSetDataType::CLASS, || {
        Arc::new(CollectionWithPreSetDataType)
    });
    register_type(CollectionWithRecursiveSetDataType::CLASS, || {
        Arc::new(CollectionWithRecursiveSetDataType)
    });
}
