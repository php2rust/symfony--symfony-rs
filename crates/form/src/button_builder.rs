//! Port of Symfony\Component\Form\ButtonBuilder.php and
//! SubmitButtonBuilder.php.
//!
//! One `ButtonBuilder` struct builds both: a submit button builder is a
//! `ButtonBuilder` made with [`ButtonBuilder::submit`], as PHP's
//! `SubmitButtonBuilder` only changes `getForm()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ButtonBuilder.php SubmitButtonBuilder.php

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{EventSubscriber, Listener};
use symfony_property_access::PropertyPath;

use crate::button::{Button, Kind};
use crate::callable::Callable;
use crate::data_mapper_interface::DataMapperRef;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::{Class, Error};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface, FormBuilderRef};
use crate::form_config_builder::FormConfigBuilder;
use crate::form_config_interface::{
    DispatcherRef, FormConfigBuilderInterface, FormConfigInterface, FormConfigRef,
};
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::FormRef;
use crate::request_handler_interface::RequestHandlerRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// `ButtonBuilder::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\ButtonBuilder";
/// `SubmitButtonBuilder::class`.
pub const SUBMIT_CLASS: &str = "Symfony\\Component\\Form\\SubmitButtonBuilder";
/// `ButtonFlowBuilder::class`.
pub const FLOW_CLASS: &str = "Symfony\\Component\\Form\\Flow\\ButtonFlowBuilder";

/// The state that the setters change.
#[derive(Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP class"
)]
struct State {
    locked: bool,
    disabled: bool,
    type_: Option<ResolvedFormTypeRef>,
    attributes: PhpArray,
}

/// `ButtonBuilder` (and `SubmitButtonBuilder`): the builder of a button.
pub struct ButtonBuilder {
    name: String,
    options: PhpArray,
    /// A `ButtonFlowBuilder`'s form is a `ButtonFlow`.
    kind: Kind,
    state: Mutex<State>,
    /// The builder as its form type shares it.
    shared: OnceLock<Weak<dyn FormBuilderInterface>>,
}

impl std::fmt::Debug for ButtonBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(self.class())
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// `throw new BadMethodCallException($message)`.
fn bad_method_call<T>(message: &str) -> Result<T, Error> {
    Err(Error::new(Class::BadMethodCall, message))
}

/// The message of the methods that would add children.
const NO_CHILDREN: &str = "Buttons cannot have children.";
/// The message of the transformer methods.
const NO_TRANSFORMERS: &str = "Buttons do not support data transformers.";
/// The message of the data mapping methods.
const NO_MAPPING: &str = "Buttons do not support data mapping.";

impl ButtonBuilder {
    /// `new ButtonBuilder($name, $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name or one with illegal
    /// characters.
    pub fn new(name: Option<&str>, options: PhpArray) -> Result<Self, Error> {
        Self::with_kind(name, options, false)
    }

    /// `new SubmitButtonBuilder($name, $options)`.
    ///
    /// # Errors
    ///
    /// As [`ButtonBuilder::new`].
    pub fn submit(name: Option<&str>, options: PhpArray) -> Result<Self, Error> {
        Self::with_kind(name, options, true)
    }

    /// `new ButtonFlowBuilder($name, $options)`: a submit button builder
    /// whose form is a `ButtonFlow`.
    ///
    /// # Errors
    ///
    /// As [`ButtonBuilder::new`].
    pub fn flow(name: Option<&str>, options: PhpArray) -> Result<Self, Error> {
        let mut builder = Self::with_kind(name, options, true)?;
        builder.kind = Kind::Flow;
        Ok(builder)
    }

    /// Whether this is a `ButtonFlowBuilder`.
    pub fn is_flow(&self) -> bool {
        self.kind == Kind::Flow
    }

    fn with_kind(name: Option<&str>, options: PhpArray, submit: bool) -> Result<Self, Error> {
        let name = match name {
            None | Some("") => {
                return Err(Error::new(
                    Class::InvalidArgument,
                    "Buttons cannot have empty names.",
                ));
            }
            Some(name) => name,
        };
        FormConfigBuilder::validate_name(Some(name))?;
        Ok(Self {
            name: name.to_owned(),
            options,
            kind: if submit { Kind::Submit } else { Kind::Button },
            state: Mutex::default(),
            shared: OnceLock::new(),
        })
    }

    /// Whether this is a `SubmitButtonBuilder`.
    pub fn is_submit(&self) -> bool {
        self.kind.is_submit()
    }

    /// The class name.
    pub fn class(&self) -> &'static str {
        if self.is_flow() {
            FLOW_CLASS
        } else if self.is_submit() {
            SUBMIT_CLASS
        } else {
            CLASS
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `clone $this` with `$locked = true`.
    fn locked_copy(&self) -> Self {
        let mut state = self.state().clone();
        state.locked = true;
        Self {
            name: self.name.clone(),
            options: self.options.clone(),
            kind: self.kind,
            state: Mutex::new(state),
            shared: OnceLock::new(),
        }
    }
}

impl FormConfigInterface for ButtonBuilder {
    fn get_event_dispatcher(&self) -> Result<DispatcherRef, Error> {
        bad_method_call("Buttons do not support event dispatching.")
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        None
    }

    fn get_mapped(&self) -> bool {
        false
    }

    fn get_by_reference(&self) -> bool {
        false
    }

    fn get_inherit_data(&self) -> bool {
        false
    }

    fn get_compound(&self) -> bool {
        false
    }

    fn get_type(&self) -> Result<ResolvedFormTypeRef, Error> {
        self.state().type_.clone().ok_or_else(|| {
            Error::php(Thrown::new(
                "Error",
                format!("Typed property {CLASS}::$type must not be accessed before initialization"),
                0,
            ))
        })
    }

    fn get_view_transformers(&self) -> Vec<DataTransformerRef> {
        Vec::new()
    }

    fn get_model_transformers(&self) -> Vec<DataTransformerRef> {
        Vec::new()
    }

    fn get_data_mapper(&self) -> Option<DataMapperRef> {
        None
    }

    fn get_required(&self) -> bool {
        false
    }

    fn get_disabled(&self) -> bool {
        self.state().disabled
    }

    fn get_error_bubbling(&self) -> bool {
        false
    }

    fn get_empty_data(&self) -> Value {
        Value::Null
    }

    fn get_attributes(&self) -> PhpArray {
        self.state().attributes.clone()
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.state().attributes.contains_key(&Key::from(name))
    }

    fn get_attribute(&self, name: &str, default: Value) -> Value {
        self.state()
            .attributes
            .get(&Key::from(name))
            .cloned()
            .unwrap_or(default)
    }

    fn get_data(&self) -> Value {
        Value::Null
    }

    fn get_data_class(&self) -> Option<String> {
        None
    }

    fn get_data_locked(&self) -> bool {
        false
    }

    fn get_form_factory(&self) -> Result<FormFactoryRef, Error> {
        bad_method_call("Buttons do not support adding children.")
    }

    fn get_action(&self) -> Result<String, Error> {
        bad_method_call("Buttons do not support actions.")
    }

    fn get_method(&self) -> Result<String, Error> {
        bad_method_call("Buttons do not support methods.")
    }

    fn get_request_handler(&self) -> Result<RequestHandlerRef, Error> {
        bad_method_call("Buttons do not support request handlers.")
    }

    fn get_auto_initialize(&self) -> bool {
        false
    }

    fn get_options(&self) -> PhpArray {
        self.options.clone()
    }

    fn has_option(&self, name: &str) -> bool {
        self.options.contains_key(&Key::from(name))
    }

    fn get_option(&self, name: &str, default: Value) -> Value {
        self.options
            .get(&Key::from(name))
            .cloned()
            .unwrap_or(default)
    }

    fn get_is_empty_callback(&self) -> Result<Option<Callable>, Error> {
        bad_method_call("Buttons do not support \"is empty\" callback.")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl FormConfigBuilderInterface for ButtonBuilder {
    fn add_event_listener(
        &self,
        _event_name: &str,
        _listener: Listener,
        _priority: i64,
    ) -> Result<(), Error> {
        bad_method_call("Buttons do not support event listeners.")
    }

    fn add_event_subscriber(&self, _subscriber: Arc<dyn EventSubscriber>) -> Result<(), Error> {
        bad_method_call("Buttons do not support event subscribers.")
    }

    fn add_view_transformer(
        &self,
        _transformer: DataTransformerRef,
        _force_prepend: bool,
    ) -> Result<(), Error> {
        bad_method_call(NO_TRANSFORMERS)
    }

    fn reset_view_transformers(&self) -> Result<(), Error> {
        bad_method_call(NO_TRANSFORMERS)
    }

    fn add_model_transformer(
        &self,
        _transformer: DataTransformerRef,
        _force_append: bool,
    ) -> Result<(), Error> {
        bad_method_call(NO_TRANSFORMERS)
    }

    fn reset_model_transformers(&self) -> Result<(), Error> {
        bad_method_call(NO_TRANSFORMERS)
    }

    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error> {
        self.state().attributes.insert(Key::from(name), value);
        Ok(())
    }

    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error> {
        self.state().attributes = attributes;
        Ok(())
    }

    fn set_data_mapper(&self, _data_mapper: Option<DataMapperRef>) -> Result<(), Error> {
        bad_method_call("Buttons do not support data mappers.")
    }

    fn set_disabled(&self, disabled: bool) -> Result<(), Error> {
        self.state().disabled = disabled;
        Ok(())
    }

    fn set_empty_data(&self, _empty_data: Value) -> Result<(), Error> {
        bad_method_call("Buttons do not support empty data.")
    }

    fn set_error_bubbling(&self, _error_bubbling: bool) -> Result<(), Error> {
        bad_method_call("Buttons do not support error bubbling.")
    }

    fn set_required(&self, _required: bool) -> Result<(), Error> {
        bad_method_call("Buttons cannot be required.")
    }

    fn set_property_path(&self, _property_path: Option<PropertyPath>) -> Result<(), Error> {
        bad_method_call("Buttons do not support property paths.")
    }

    fn set_mapped(&self, _mapped: bool) -> Result<(), Error> {
        bad_method_call(NO_MAPPING)
    }

    fn set_by_reference(&self, _by_reference: bool) -> Result<(), Error> {
        bad_method_call(NO_MAPPING)
    }

    fn set_inherit_data(&self, _inherit_data: bool) -> Result<(), Error> {
        bad_method_call("Buttons do not support data inheritance.")
    }

    fn set_compound(&self, _compound: bool) -> Result<(), Error> {
        bad_method_call("Buttons cannot be compound.")
    }

    fn set_type(&self, type_: ResolvedFormTypeRef) -> Result<(), Error> {
        self.state().type_ = Some(type_);
        Ok(())
    }

    fn set_data(&self, _data: Value) -> Result<(), Error> {
        bad_method_call("Buttons do not support data.")
    }

    fn set_data_locked(&self, _locked: bool) -> Result<(), Error> {
        bad_method_call("Buttons do not support data locking.")
    }

    fn set_form_factory(&self, _form_factory: FormFactoryRef) -> Result<(), Error> {
        bad_method_call("Buttons do not support form factories.")
    }

    fn set_action(&self, _action: &str) -> Result<(), Error> {
        bad_method_call("Buttons do not support actions.")
    }

    fn set_method(&self, _method: &str) -> Result<(), Error> {
        bad_method_call("Buttons do not support methods.")
    }

    fn set_request_handler(&self, _request_handler: RequestHandlerRef) -> Result<(), Error> {
        bad_method_call("Buttons do not support request handlers.")
    }

    fn set_auto_initialize(&self, initialize: bool) -> Result<(), Error> {
        if initialize {
            return bad_method_call("Buttons do not support automatic initialization.");
        }
        Ok(())
    }

    fn get_form_config(&self) -> Result<FormConfigRef, Error> {
        // This method should be idempotent, so clone the builder
        Ok(Arc::new(self.locked_copy()))
    }

    fn set_is_empty_callback(&self, _callback: Option<Callable>) -> Result<(), Error> {
        bad_method_call("Buttons do not support \"is empty\" callback.")
    }
}

impl FormBuilderInterface for ButtonBuilder {
    fn add(
        &self,
        _child: BuilderChild,
        _type_: Option<&str>,
        _options: PhpArray,
    ) -> Result<&dyn FormBuilderInterface, Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn create(
        &self,
        _name: &str,
        _type_: Option<&str>,
        _options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn get(&self, _name: &str) -> Result<FormBuilderRef, Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn remove(&self, _name: &str) -> Result<(), Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn has(&self, _name: &str) -> Result<bool, Error> {
        Ok(false)
    }

    fn all(&self) -> Result<Vec<(String, FormBuilderRef)>, Error> {
        Ok(Vec::new())
    }

    fn count(&self) -> Result<usize, Error> {
        Ok(0)
    }

    fn get_form(&self) -> Result<FormRef, Error> {
        let config = self.get_form_config()?;
        let button = if self.is_flow() {
            Button::flow(config)
        } else if self.is_submit() {
            Button::submit(config)
        } else {
            Button::new(config)
        };
        Ok(button)
    }

    fn shared(&self) -> Option<FormBuilderRef> {
        self.shared.get()?.upgrade()
    }

    fn set_shared(&self, this: &FormBuilderRef) {
        // Only the first handle counts: a builder has one.
        let _ = self.shared.set(Arc::downgrade(this));
    }
}
