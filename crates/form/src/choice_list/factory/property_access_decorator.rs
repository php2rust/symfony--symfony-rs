//! Port of Symfony\Component\Form\ChoiceList\Factory\PropertyAccessDecorator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/PropertyAccessDecorator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_property_access::property_path::PropertyPathInterface;
use symfony_property_access::property_path_builder::PathArg;
use symfony_property_access::{PropertyAccess, PropertyAccessorInterface, PropertyPath};

use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::choice_list::factory::choice_list_factory_interface::{
    ChoiceListFactoryInterface, ChoiceListFactoryRef, ViewOptions,
};
use crate::choice_list::loader::ChoiceLoaderRef;
use crate::choice_list::view::ChoiceListViewRef;
use crate::exception::Error;

/// A shared property accessor.
pub type PropertyAccessorRef = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// The property-access exception the decorator catches.
const UNEXPECTED_TYPE: &str =
    "Symfony\\Component\\PropertyAccess\\Exception\\UnexpectedTypeException";

/// `PropertyAccessDecorator`: options given as property paths (strings
/// or `PropertyPath` objects) become callables that read the path.
pub struct PropertyAccessDecorator {
    decorated_factory: ChoiceListFactoryRef,
    property_accessor: PropertyAccessorRef,
}

impl std::fmt::Debug for PropertyAccessDecorator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertyAccessDecorator")
            .finish_non_exhaustive()
    }
}

/// A property access error as this component's error.
fn access_error(error: &symfony_property_access::exception::Error) -> Error {
    Error::php(error.to_thrown())
}

/// What a path option holds.
enum Path {
    /// Not a path: passed on as it is.
    None,
    /// A path (a string, or a `PropertyPath` object).
    Path(PropertyPath),
}

impl PropertyAccessDecorator {
    /// `new PropertyAccessDecorator($decoratedFactory, $propertyAccessor)`.
    pub fn new(
        decorated_factory: ChoiceListFactoryRef,
        property_accessor: Option<PropertyAccessorRef>,
    ) -> Self {
        Self {
            decorated_factory,
            property_accessor: property_accessor
                .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor())),
        }
    }

    /// `getDecoratedFactory()`.
    pub fn get_decorated_factory(&self) -> &ChoiceListFactoryRef {
        &self.decorated_factory
    }

    /// `if (\is_string($x)) $x = new PropertyPath($x);` then
    /// `$x instanceof PropertyPathInterface`.
    fn path(value: &Value) -> Result<Path, Error> {
        match value {
            Value::String(path) => {
                let path =
                    PropertyPath::new(&path.to_string_lossy()).map_err(|e| access_error(&e))?;
                Ok(Path::Path(path))
            }
            Value::Object(object) => Ok(object
                .downcast_ref::<PropertyPath>()
                .map_or(Path::None, |path| Path::Path(path.clone()))),
            _ => Ok(Path::None),
        }
    }

    /// `static fn ($choice) => $accessor->getValue($choice, $path)`, with
    /// `on_unexpected_type` as the result when the path is not readable
    /// (`None`: the exception is thrown), and `null` for choices that are
    /// neither objects nor arrays when `only_containers`.
    fn reader(
        &self,
        path: PropertyPath,
        on_unexpected_type: Option<Value>,
        only_containers: bool,
    ) -> Value {
        let accessor = self.property_accessor.clone();
        Callable::new(move |arguments| {
            let choice = arguments.first().unwrap_or(&Value::Null);
            if only_containers && !matches!(choice, Value::Object(_) | Value::Array(_)) {
                return Ok(Value::Null);
            }
            match accessor.get_value(choice, PathArg::Path(&path as &dyn PropertyPathInterface)) {
                Ok(value) => Ok(value),
                Err(error) => match &on_unexpected_type {
                    Some(fallback) if error.is_a(UNEXPECTED_TYPE) => Ok(fallback.clone()),
                    _ => Err(access_error(&error)),
                },
            }
        })
        .to_value()
    }

    /// The `$value` argument: a path becomes a reader that gives `null`
    /// for choices that are neither objects nor arrays.
    fn value_option(&self, value: &Value) -> Result<Value, Error> {
        // The callable may be invoked with a non-object/array value
        // when such values are passed to
        // ChoiceListInterface::getValuesForChoices(). Handle this case
        // so that the call to getValue() doesn't break.
        Ok(match Self::path(value)? {
            Path::Path(path) => self.reader(path, None, true),
            Path::None => value.clone(),
        })
    }

    /// The `$filter` argument: a path becomes
    /// `(\is_object($choice) || \is_array($choice)) && $accessor->getValue(...)`.
    fn filter_option(&self, filter: &Value) -> Result<Value, Error> {
        Ok(match Self::path(filter)? {
            Path::Path(path) => {
                let accessor = self.property_accessor.clone();
                Callable::new(move |arguments| {
                    let choice = arguments.first().unwrap_or(&Value::Null);
                    if !matches!(choice, Value::Object(_) | Value::Array(_)) {
                        return Ok(Value::Bool(false));
                    }
                    accessor
                        .get_value(choice, PathArg::Path(&path as &dyn PropertyPathInterface))
                        .map(|value| Value::Bool(value.is_truthy()))
                        .map_err(|e| access_error(&e))
                })
                .to_value()
            }
            Path::None => filter.clone(),
        })
    }

    /// A view option: a path becomes a reader.
    fn view_option(
        &self,
        value: &Value,
        on_unexpected_type: Option<Value>,
    ) -> Result<Value, Error> {
        Ok(match Self::path(value)? {
            Path::Path(path) => self.reader(path, on_unexpected_type, false),
            Path::None => value.clone(),
        })
    }
}

impl ChoiceListFactoryInterface for PropertyAccessDecorator {
    fn create_list_from_choices(
        &self,
        choices: &Value,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error> {
        let value = self.value_option(value)?;
        let filter = self.filter_option(filter)?;

        self.decorated_factory
            .create_list_from_choices(choices, &value, &filter)
    }

    fn create_list_from_loader(
        &self,
        loader: ChoiceLoaderRef,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error> {
        let value = self.value_option(value)?;
        let filter = self.filter_option(filter)?;

        self.decorated_factory
            .create_list_from_loader(loader, &value, &filter)
    }

    fn create_view(
        &self,
        list: &ChoiceListRef,
        options: &ViewOptions,
    ) -> Result<ChoiceListViewRef, Error> {
        let options = ViewOptions {
            label: self.view_option(&options.label, None)?,
            // Assume not preferred if not readable
            preferred_choices: self
                .view_option(&options.preferred_choices, Some(Value::Bool(false)))?,
            index: self.view_option(&options.index, None)?,
            // Don't group if path is not readable
            group_by: self.view_option(&options.group_by, Some(Value::Null))?,
            attr: self.view_option(&options.attr, None)?,
            label_translation_parameters: self
                .view_option(&options.label_translation_parameters, None)?,
            duplicate_preferred_choices: options.duplicate_preferred_choices,
            help: self.view_option(&options.help, None)?,
        };

        self.decorated_factory.create_view(list, &options)
    }
}
