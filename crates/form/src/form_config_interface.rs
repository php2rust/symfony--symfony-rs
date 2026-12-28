//! Port of Symfony\Component\Form\FormConfigInterface.php and
//! FormConfigBuilderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormConfigInterface.php FormConfigBuilderInterface.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher::{EventDispatcherInterface, EventSubscriber, Listener};
use symfony_property_access::PropertyPath;

use crate::callable::Callable;
use crate::data_mapper_interface::DataMapperRef;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::Error;
use crate::form_factory_interface::FormFactoryRef;
use crate::request_handler_interface::RequestHandlerRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// A shared event dispatcher.
pub type DispatcherRef = Arc<dyn EventDispatcherInterface>;

/// A shared form configuration.
pub type FormConfigRef = Arc<dyn FormConfigInterface>;

/// `FormConfigInterface`: the configuration of a form. The getters
/// return copies (arrays) or shared objects, as PHP's do.
pub trait FormConfigInterface: Any + Send + Sync {
    /// `getEventDispatcher()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for a button.
    fn get_event_dispatcher(&self) -> Result<DispatcherRef, Error>;
    /// `getName()`.
    fn get_name(&self) -> String;
    /// `getPropertyPath()`.
    fn get_property_path(&self) -> Option<PropertyPath>;
    /// `getMapped()`.
    fn get_mapped(&self) -> bool;
    /// `getByReference()`.
    fn get_by_reference(&self) -> bool;
    /// `getInheritData()`.
    fn get_inherit_data(&self) -> bool;
    /// `getCompound()`.
    fn get_compound(&self) -> bool;
    /// `getType()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a type that was never set.
    fn get_type(&self) -> Result<ResolvedFormTypeRef, Error>;
    /// `getViewTransformers()`.
    fn get_view_transformers(&self) -> Vec<DataTransformerRef>;
    /// `getModelTransformers()`.
    fn get_model_transformers(&self) -> Vec<DataTransformerRef>;
    /// `getDataMapper()`.
    fn get_data_mapper(&self) -> Option<DataMapperRef>;
    /// `getRequired()`.
    fn get_required(&self) -> bool;
    /// `getDisabled()`.
    fn get_disabled(&self) -> bool;
    /// `getErrorBubbling()`.
    fn get_error_bubbling(&self) -> bool;
    /// `getEmptyData()`.
    fn get_empty_data(&self) -> Value;
    /// `getAttributes()`.
    fn get_attributes(&self) -> PhpArray;
    /// `hasAttribute($name)`.
    fn has_attribute(&self, name: &str) -> bool;
    /// `getAttribute($name, $default)`.
    fn get_attribute(&self, name: &str, default: Value) -> Value;
    /// `getData()`.
    fn get_data(&self) -> Value;
    /// `getDataClass()`.
    fn get_data_class(&self) -> Option<String>;
    /// `getDataLocked()`.
    fn get_data_locked(&self) -> bool;
    /// `getFormFactory()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` when no factory was set.
    fn get_form_factory(&self) -> Result<FormFactoryRef, Error>;
    /// `getAction()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for a button.
    fn get_action(&self) -> Result<String, Error>;
    /// `getMethod()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for a button.
    fn get_method(&self) -> Result<String, Error>;
    /// `getRequestHandler()`: a shared `NativeRequestHandler` when none
    /// was set.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for a button.
    fn get_request_handler(&self) -> Result<RequestHandlerRef, Error>;
    /// `getAutoInitialize()`.
    fn get_auto_initialize(&self) -> bool;
    /// `getOptions()`.
    fn get_options(&self) -> PhpArray;
    /// `hasOption($name)`.
    fn has_option(&self, name: &str) -> bool;
    /// `getOption($name, $default)`.
    fn get_option(&self, name: &str, default: Value) -> Value;
    /// `getIsEmptyCallback()`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for a button.
    fn get_is_empty_callback(&self) -> Result<Option<Callable>, Error>;
    /// The configuration as `Any`, for `instanceof`.
    fn as_any(&self) -> &dyn Any;
}

/// `FormConfigBuilderInterface`: the setters. Each fails with a
/// `BadMethodCallException` once the builder is locked.
#[expect(
    clippy::missing_errors_doc,
    reason = "every setter fails only when the builder is locked"
)]
pub trait FormConfigBuilderInterface: FormConfigInterface {
    /// `addEventListener($eventName, $listener, $priority)`.
    fn add_event_listener(
        &self,
        event_name: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<(), Error>;
    /// `addEventSubscriber($subscriber)`.
    fn add_event_subscriber(&self, subscriber: Arc<dyn EventSubscriber>) -> Result<(), Error>;
    /// `addViewTransformer($viewTransformer, $forcePrepend)`.
    fn add_view_transformer(
        &self,
        transformer: DataTransformerRef,
        force_prepend: bool,
    ) -> Result<(), Error>;
    /// `resetViewTransformers()`.
    fn reset_view_transformers(&self) -> Result<(), Error>;
    /// `addModelTransformer($modelTransformer, $forceAppend)`.
    fn add_model_transformer(
        &self,
        transformer: DataTransformerRef,
        force_append: bool,
    ) -> Result<(), Error>;
    /// `resetModelTransformers()`.
    fn reset_model_transformers(&self) -> Result<(), Error>;
    /// `setAttribute($name, $value)`.
    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error>;
    /// `setAttributes($attributes)`.
    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error>;
    /// `setDataMapper($dataMapper)`.
    fn set_data_mapper(&self, data_mapper: Option<DataMapperRef>) -> Result<(), Error>;
    /// `setDisabled($disabled)`.
    fn set_disabled(&self, disabled: bool) -> Result<(), Error>;
    /// `setEmptyData($emptyData)`.
    fn set_empty_data(&self, empty_data: Value) -> Result<(), Error>;
    /// `setErrorBubbling($errorBubbling)`.
    fn set_error_bubbling(&self, error_bubbling: bool) -> Result<(), Error>;
    /// `setRequired($required)`.
    fn set_required(&self, required: bool) -> Result<(), Error>;
    /// `setPropertyPath($propertyPath)`: a string becomes a
    /// `PropertyPath`.
    fn set_property_path(&self, property_path: Option<PropertyPath>) -> Result<(), Error>;
    /// `setMapped($mapped)`.
    fn set_mapped(&self, mapped: bool) -> Result<(), Error>;
    /// `setByReference($byReference)`.
    fn set_by_reference(&self, by_reference: bool) -> Result<(), Error>;
    /// `setInheritData($inheritData)`.
    fn set_inherit_data(&self, inherit_data: bool) -> Result<(), Error>;
    /// `setCompound($compound)`.
    fn set_compound(&self, compound: bool) -> Result<(), Error>;
    /// `setType($type)`.
    fn set_type(&self, type_: ResolvedFormTypeRef) -> Result<(), Error>;
    /// `setData($data)`.
    fn set_data(&self, data: Value) -> Result<(), Error>;
    /// `setDataLocked($locked)`.
    fn set_data_locked(&self, locked: bool) -> Result<(), Error>;
    /// `setFormFactory($formFactory)`.
    fn set_form_factory(&self, form_factory: FormFactoryRef) -> Result<(), Error>;
    /// `setAction($action)`.
    fn set_action(&self, action: &str) -> Result<(), Error>;
    /// `setMethod($method)`.
    fn set_method(&self, method: &str) -> Result<(), Error>;
    /// `setRequestHandler($requestHandler)`.
    fn set_request_handler(&self, request_handler: RequestHandlerRef) -> Result<(), Error>;
    /// `setAutoInitialize($initialize)`.
    fn set_auto_initialize(&self, initialize: bool) -> Result<(), Error>;
    /// `getFormConfig()`: a locked copy.
    fn get_form_config(&self) -> Result<FormConfigRef, Error>;
    /// `setIsEmptyCallback($isEmptyCallback)`.
    fn set_is_empty_callback(&self, callback: Option<Callable>) -> Result<(), Error>;
}
