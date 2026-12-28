//! Port of Symfony\Component\Form\FormConfigBuilder.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormConfigBuilder.php

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{EventSubscriber, ImmutableEventDispatcher, Listener};
use symfony_property_access::PropertyPath;

use crate::callable::Callable;
use crate::data_mapper_interface::DataMapperRef;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::{Class, Error};
use crate::form_config_interface::{
    DispatcherRef, FormConfigBuilderInterface, FormConfigInterface, FormConfigRef,
};
use crate::form_factory_interface::FormFactoryRef;
use crate::native_request_handler::NativeRequestHandler;
use crate::request_handler_interface::RequestHandlerRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// The message of most setters once the builder is locked.
pub(crate) const LOCKED: &str = "FormConfigBuilder methods cannot be accessed anymore once the builder is turned into a FormConfigInterface instance.";

/// The message of `setAction()`, `setMethod()` and
/// `setRequestHandler()` once the builder is locked.
const LOCKED_SHORT: &str = "The config builder cannot be modified anymore.";

/// The properties of the builder.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
struct Config {
    locked: bool,
    dispatcher: DispatcherRef,
    name: String,
    property_path: Option<PropertyPath>,
    mapped: bool,
    by_reference: bool,
    inherit_data: bool,
    compound: bool,
    type_: Option<ResolvedFormTypeRef>,
    view_transformers: Vec<DataTransformerRef>,
    model_transformers: Vec<DataTransformerRef>,
    data_mapper: Option<DataMapperRef>,
    required: bool,
    disabled: bool,
    error_bubbling: bool,
    empty_data: Value,
    attributes: PhpArray,
    data: Value,
    data_class: Option<String>,
    data_locked: bool,
    form_factory: Option<FormFactoryRef>,
    action: String,
    method: String,
    request_handler: Option<RequestHandlerRef>,
    auto_initialize: bool,
    options: PhpArray,
    is_empty_callback: Option<Callable>,
}

/// `FormConfigBuilder`: the configuration of a form, until
/// `getFormConfig()` locks a copy of it.
pub struct FormConfigBuilder {
    config: Mutex<Config>,
}

impl std::fmt::Debug for FormConfigBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormConfigBuilder")
            .field("name", &self.config().name)
            .finish_non_exhaustive()
    }
}

/// `preg_match('/^[a-zA-Z0-9_][a-zA-Z0-9_\-:]*$/D', $name)`.
fn is_valid_name_pattern(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':'))
}

/// `$array[$name]` with a string key as PHP normalizes it.
fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes())
}

impl FormConfigBuilder {
    /// `new FormConfigBuilder($name, $dataClass, $dispatcher, $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an invalid name or an unknown data
    /// class.
    pub fn new(
        name: Option<&str>,
        data_class: Option<&str>,
        dispatcher: DispatcherRef,
        options: PhpArray,
    ) -> Result<Self, Error> {
        Self::validate_name(name)?;
        if let Some(class) = data_class
            && !crate::php::class_exists(class)
        {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "Class \"{class}\" not found. Is the \"data_class\" form option set correctly?"
                ),
            ));
        }
        Ok(Self {
            config: Mutex::new(Config {
                locked: false,
                dispatcher,
                name: name.unwrap_or_default().to_owned(),
                property_path: None,
                mapped: true,
                by_reference: true,
                inherit_data: false,
                compound: false,
                type_: None,
                view_transformers: Vec::new(),
                model_transformers: Vec::new(),
                data_mapper: None,
                required: true,
                disabled: false,
                error_bubbling: false,
                empty_data: Value::Null,
                attributes: PhpArray::new(),
                data: Value::Null,
                data_class: data_class.map(str::to_owned),
                data_locked: false,
                form_factory: None,
                action: String::new(),
                method: "POST".to_owned(),
                request_handler: None,
                auto_initialize: false,
                options,
                is_empty_callback: None,
            }),
        })
    }

    /// `FormConfigBuilder::validateName($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a name with illegal characters.
    pub fn validate_name(name: Option<&str>) -> Result<(), Error> {
        if Self::is_valid_name(name) {
            return Ok(());
        }
        Err(Error::new(
            Class::InvalidArgument,
            format!(
                "The name \"{}\" contains illegal characters. Names should start with a letter, digit or underscore and only contain letters, digits, numbers, underscores (\"_\"), hyphens (\"-\") and colons (\":\").",
                name.unwrap_or_default()
            ),
        ))
    }

    /// `FormConfigBuilder::isValidName($name)`.
    pub fn is_valid_name(name: Option<&str>) -> bool {
        name.is_none_or(|name| name.is_empty() || is_valid_name_pattern(name))
    }

    fn config(&self) -> MutexGuard<'_, Config> {
        self.config.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `getFormConfig()` locked this copy.
    pub fn is_locked(&self) -> bool {
        self.config().locked
    }

    /// The properties, for a change, unless the builder is locked.
    fn unlocked(&self, message: &str) -> Result<MutexGuard<'_, Config>, Error> {
        let config = self.config();
        if config.locked {
            return Err(Error::new(Class::BadMethodCall, message));
        }
        Ok(config)
    }

    /// Changes a property unless the builder is locked.
    fn change(&self, f: impl FnOnce(&mut Config)) -> Result<(), Error> {
        f(&mut *self.unlocked(LOCKED)?);
        Ok(())
    }

    /// The locked copy that `getFormConfig()` returns.
    pub(crate) fn locked_copy(&self) -> Result<Self, Error> {
        let mut config = self.unlocked(LOCKED)?.clone();
        config.locked = true;
        // `getEventDispatcher()` wraps the dispatcher once the copy is
        // locked; wrap it now.
        config.dispatcher = Arc::new(ImmutableEventDispatcher::new(config.dispatcher));
        Ok(Self {
            config: Mutex::new(config),
        })
    }
}

impl FormConfigInterface for FormConfigBuilder {
    fn get_event_dispatcher(&self) -> Result<DispatcherRef, Error> {
        Ok(Arc::clone(&self.config().dispatcher))
    }

    fn get_name(&self) -> String {
        self.config().name.clone()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        self.config().property_path.clone()
    }

    fn get_mapped(&self) -> bool {
        self.config().mapped
    }

    fn get_by_reference(&self) -> bool {
        self.config().by_reference
    }

    fn get_inherit_data(&self) -> bool {
        self.config().inherit_data
    }

    fn get_compound(&self) -> bool {
        self.config().compound
    }

    fn get_type(&self) -> Result<ResolvedFormTypeRef, Error> {
        self.config().type_.clone().ok_or_else(|| {
            Error::php(Thrown::new(
                "Error",
                "Typed property Symfony\\Component\\Form\\FormConfigBuilder::$type must not be accessed before initialization",
                0,
            ))
        })
    }

    fn get_view_transformers(&self) -> Vec<DataTransformerRef> {
        self.config().view_transformers.clone()
    }

    fn get_model_transformers(&self) -> Vec<DataTransformerRef> {
        self.config().model_transformers.clone()
    }

    fn get_data_mapper(&self) -> Option<DataMapperRef> {
        self.config().data_mapper.clone()
    }

    fn get_required(&self) -> bool {
        self.config().required
    }

    fn get_disabled(&self) -> bool {
        self.config().disabled
    }

    fn get_error_bubbling(&self) -> bool {
        self.config().error_bubbling
    }

    fn get_empty_data(&self) -> Value {
        self.config().empty_data.clone()
    }

    fn get_attributes(&self) -> PhpArray {
        self.config().attributes.clone()
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.config().attributes.contains_key(&key(name))
    }

    fn get_attribute(&self, name: &str, default: Value) -> Value {
        self.config()
            .attributes
            .get(&key(name))
            .cloned()
            .unwrap_or(default)
    }

    fn get_data(&self) -> Value {
        self.config().data.clone()
    }

    fn get_data_class(&self) -> Option<String> {
        self.config().data_class.clone()
    }

    fn get_data_locked(&self) -> bool {
        self.config().data_locked
    }

    fn get_form_factory(&self) -> Result<FormFactoryRef, Error> {
        self.config().form_factory.clone().ok_or_else(|| {
            Error::new(
                Class::BadMethodCall,
                "The form factory must be set before retrieving it.",
            )
        })
    }

    fn get_action(&self) -> Result<String, Error> {
        Ok(self.config().action.clone())
    }

    fn get_method(&self) -> Result<String, Error> {
        Ok(self.config().method.clone())
    }

    fn get_request_handler(&self) -> Result<RequestHandlerRef, Error> {
        Ok(self
            .config()
            .request_handler
            .get_or_insert_with(NativeRequestHandler::shared)
            .clone())
    }

    fn get_auto_initialize(&self) -> bool {
        self.config().auto_initialize
    }

    fn get_options(&self) -> PhpArray {
        self.config().options.clone()
    }

    fn has_option(&self, name: &str) -> bool {
        self.config().options.contains_key(&key(name))
    }

    fn get_option(&self, name: &str, default: Value) -> Value {
        self.config()
            .options
            .get(&key(name))
            .cloned()
            .unwrap_or(default)
    }

    fn get_is_empty_callback(&self) -> Result<Option<Callable>, Error> {
        Ok(self.config().is_empty_callback.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl FormConfigBuilderInterface for FormConfigBuilder {
    fn add_event_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), Error> {
        let dispatcher = Arc::clone(&self.unlocked(LOCKED)?.dispatcher);
        dispatcher
            .add_listener(event_name, listener, priority)
            .map_err(|e| Error::new(Class::BadMethodCall, e.to_string()))?;
        Ok(())
    }

    fn add_event_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), Error> {
        let dispatcher = Arc::clone(&self.unlocked(LOCKED)?.dispatcher);
        dispatcher
            .add_subscriber(subscriber)
            .map_err(|e| Error::new(Class::BadMethodCall, e.to_string()))?;
        Ok(())
    }

    fn add_view_transformer(
        &self,
        transformer: DataTransformerRef,
        force_prepend: bool,
    ) -> Result<(), Error> {
        self.change(|c| {
            if force_prepend {
                c.view_transformers.insert(0, transformer);
            } else {
                c.view_transformers.push(transformer);
            }
        })
    }

    fn reset_view_transformers(&self) -> Result<(), Error> {
        self.change(|c| c.view_transformers.clear())
    }

    fn add_model_transformer(
        &self,
        transformer: DataTransformerRef,
        force_append: bool,
    ) -> Result<(), Error> {
        self.change(|c| {
            if force_append {
                c.model_transformers.push(transformer);
            } else {
                c.model_transformers.insert(0, transformer);
            }
        })
    }

    fn reset_model_transformers(&self) -> Result<(), Error> {
        self.change(|c| c.model_transformers.clear())
    }

    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error> {
        self.change(|c| {
            c.attributes.insert(key(name), value);
        })
    }

    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error> {
        self.change(|c| c.attributes = attributes)
    }

    fn set_data_mapper(&self, data_mapper: Option<DataMapperRef>) -> Result<(), Error> {
        self.change(|c| c.data_mapper = data_mapper)
    }

    fn set_disabled(&self, disabled: bool) -> Result<(), Error> {
        self.change(|c| c.disabled = disabled)
    }

    fn set_empty_data(&self, empty_data: Value) -> Result<(), Error> {
        self.change(|c| c.empty_data = empty_data)
    }

    fn set_error_bubbling(&self, error_bubbling: bool) -> Result<(), Error> {
        self.change(|c| c.error_bubbling = error_bubbling)
    }

    fn set_required(&self, required: bool) -> Result<(), Error> {
        self.change(|c| c.required = required)
    }

    fn set_property_path(&self, property_path: Option<PropertyPath>) -> Result<(), Error> {
        self.change(|c| c.property_path = property_path)
    }

    fn set_mapped(&self, mapped: bool) -> Result<(), Error> {
        self.change(|c| c.mapped = mapped)
    }

    fn set_by_reference(&self, by_reference: bool) -> Result<(), Error> {
        self.change(|c| c.by_reference = by_reference)
    }

    fn set_inherit_data(&self, inherit_data: bool) -> Result<(), Error> {
        self.change(|c| c.inherit_data = inherit_data)
    }

    fn set_compound(&self, compound: bool) -> Result<(), Error> {
        self.change(|c| c.compound = compound)
    }

    fn set_type(&self, type_: ResolvedFormTypeRef) -> Result<(), Error> {
        self.change(|c| c.type_ = Some(type_))
    }

    fn set_data(&self, data: Value) -> Result<(), Error> {
        self.change(|c| c.data = data)
    }

    fn set_data_locked(&self, locked: bool) -> Result<(), Error> {
        self.change(|c| c.data_locked = locked)
    }

    fn set_form_factory(&self, form_factory: FormFactoryRef) -> Result<(), Error> {
        self.change(|c| c.form_factory = Some(form_factory))
    }

    fn set_action(&self, action: &str) -> Result<(), Error> {
        action.clone_into(&mut self.unlocked(LOCKED_SHORT)?.action);
        Ok(())
    }

    fn set_method(&self, method: &str) -> Result<(), Error> {
        self.unlocked(LOCKED_SHORT)?.method = method.to_ascii_uppercase();
        Ok(())
    }

    fn set_request_handler(&self, request_handler: RequestHandlerRef) -> Result<(), Error> {
        self.unlocked(LOCKED_SHORT)?.request_handler = Some(request_handler);
        Ok(())
    }

    fn set_auto_initialize(&self, initialize: bool) -> Result<(), Error> {
        self.change(|c| c.auto_initialize = initialize)
    }

    fn get_form_config(&self) -> Result<FormConfigRef, Error> {
        Ok(Arc::new(self.locked_copy()?))
    }

    fn set_is_empty_callback(&self, callback: Option<Callable>) -> Result<(), Error> {
        self.config().is_empty_callback = callback;
        Ok(())
    }
}

/// Implements `FormConfigInterface` and `FormConfigBuilderInterface` for
/// a type that extends `FormConfigBuilder` (a field `$field`).
macro_rules! extends_config_builder {
    ($type:ty, $field:ident) => {
        impl $crate::form_config_interface::FormConfigInterface for $type {
            fn get_event_dispatcher(
                &self,
            ) -> Result<$crate::form_config_interface::DispatcherRef, $crate::exception::Error>
            {
                self.$field.get_event_dispatcher()
            }
            fn get_name(&self) -> String {
                self.$field.get_name()
            }
            fn get_property_path(&self) -> Option<symfony_property_access::PropertyPath> {
                self.$field.get_property_path()
            }
            fn get_mapped(&self) -> bool {
                self.$field.get_mapped()
            }
            fn get_by_reference(&self) -> bool {
                self.$field.get_by_reference()
            }
            fn get_inherit_data(&self) -> bool {
                self.$field.get_inherit_data()
            }
            fn get_compound(&self) -> bool {
                self.$field.get_compound()
            }
            fn get_type(
                &self,
            ) -> Result<
                $crate::resolved_form_type_interface::ResolvedFormTypeRef,
                $crate::exception::Error,
            > {
                self.$field.get_type()
            }
            fn get_view_transformers(
                &self,
            ) -> Vec<$crate::data_transformer_interface::DataTransformerRef> {
                self.$field.get_view_transformers()
            }
            fn get_model_transformers(
                &self,
            ) -> Vec<$crate::data_transformer_interface::DataTransformerRef> {
                self.$field.get_model_transformers()
            }
            fn get_data_mapper(&self) -> Option<$crate::data_mapper_interface::DataMapperRef> {
                self.$field.get_data_mapper()
            }
            fn get_required(&self) -> bool {
                self.$field.get_required()
            }
            fn get_disabled(&self) -> bool {
                self.$field.get_disabled()
            }
            fn get_error_bubbling(&self) -> bool {
                self.$field.get_error_bubbling()
            }
            fn get_empty_data(&self) -> php2rs_compatibility_tools::value::Value {
                self.$field.get_empty_data()
            }
            fn get_attributes(&self) -> php2rs_compatibility_tools::value::PhpArray {
                self.$field.get_attributes()
            }
            fn has_attribute(&self, name: &str) -> bool {
                self.$field.has_attribute(name)
            }
            fn get_attribute(
                &self,
                name: &str,
                default: php2rs_compatibility_tools::value::Value,
            ) -> php2rs_compatibility_tools::value::Value {
                self.$field.get_attribute(name, default)
            }
            fn get_data(&self) -> php2rs_compatibility_tools::value::Value {
                self.$field.get_data()
            }
            fn get_data_class(&self) -> Option<String> {
                self.$field.get_data_class()
            }
            fn get_data_locked(&self) -> bool {
                self.$field.get_data_locked()
            }
            fn get_form_factory(
                &self,
            ) -> Result<$crate::form_factory_interface::FormFactoryRef, $crate::exception::Error>
            {
                self.$field.get_form_factory()
            }
            fn get_action(&self) -> Result<String, $crate::exception::Error> {
                self.$field.get_action()
            }
            fn get_method(&self) -> Result<String, $crate::exception::Error> {
                self.$field.get_method()
            }
            fn get_request_handler(
                &self,
            ) -> Result<
                $crate::request_handler_interface::RequestHandlerRef,
                $crate::exception::Error,
            > {
                self.$field.get_request_handler()
            }
            fn get_auto_initialize(&self) -> bool {
                self.$field.get_auto_initialize()
            }
            fn get_options(&self) -> php2rs_compatibility_tools::value::PhpArray {
                self.$field.get_options()
            }
            fn has_option(&self, name: &str) -> bool {
                self.$field.has_option(name)
            }
            fn get_option(
                &self,
                name: &str,
                default: php2rs_compatibility_tools::value::Value,
            ) -> php2rs_compatibility_tools::value::Value {
                self.$field.get_option(name, default)
            }
            fn get_is_empty_callback(
                &self,
            ) -> Result<Option<$crate::callable::Callable>, $crate::exception::Error> {
                self.$field.get_is_empty_callback()
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
        }
    };
}

pub(crate) use extends_config_builder;
