//! Port of Symfony\Component\Form\Button.php and SubmitButton.php.
//!
//! One `Button` struct is both: a submit button is a `Button` made with
//! [`Button::submit`], which is clickable (`ClickableInterface`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Button.php SubmitButton.php ClickableInterface.php

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php_value::{PhpArray, Value};
use symfony_property_access::PropertyPath;

use crate::exception::{Class, Error};
use crate::form_config_interface::FormConfigRef;
use crate::form_error::FormErrorRef;
use crate::form_error_iterator::FormErrorIterator;
use crate::form_interface::{Child, FormInterface, FormRef};
use crate::form_view::FormViewRef;

/// `Button::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Button";
/// `SubmitButton::class`.
pub const SUBMIT_CLASS: &str = "Symfony\\Component\\Form\\SubmitButton";

/// The message of the methods that would use children.
const NO_CHILDREN: &str = "Buttons cannot have children.";

/// What changes on a button.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP class"
)]
#[derive(Clone, Default)]
struct State {
    parent: Option<Weak<dyn FormInterface>>,
    submitted: bool,
    /// `SubmitButton::$clicked`.
    clicked: bool,
}

/// `Button` (and `SubmitButton`): a form element without data.
pub struct Button {
    this: Weak<Self>,
    config: FormConfigRef,
    submit: bool,
    state: Mutex<State>,
}

impl std::fmt::Debug for Button {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(self.class())
            .field("name", &self.config.get_name())
            .finish_non_exhaustive()
    }
}

/// `throw new BadMethodCallException($message)`.
fn bad_method_call<T>(message: &str) -> Result<T, Error> {
    Err(Error::new(Class::BadMethodCall, message))
}

impl Button {
    /// `new Button($config)`.
    pub fn new(config: FormConfigRef) -> Arc<Self> {
        Self::with_kind(config, false)
    }

    /// `new SubmitButton($config)`.
    pub fn submit(config: FormConfigRef) -> Arc<Self> {
        Self::with_kind(config, true)
    }

    fn with_kind(config: FormConfigRef, submit: bool) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| Self {
            this: this.clone(),
            config,
            submit,
            state: Mutex::default(),
        })
    }

    /// Whether this is a `SubmitButton`.
    pub fn is_submit(&self) -> bool {
        self.submit
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this`, as a shared form.
    fn this(&self) -> Result<FormRef, Error> {
        match self.this.upgrade() {
            Some(this) => Ok(this),
            None => Err(Error::new(Class::Logic, "The button is gone.")),
        }
    }

    /// `Button::submit()`.
    fn submit_button(&self) -> Result<(), Error> {
        let mut state = self.state();
        if state.submitted {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "A form can only be submitted once.",
            ));
        }
        state.submitted = true;
        Ok(())
    }
}

impl FormInterface for Button {
    fn set_parent(&self, parent: Option<&FormRef>) -> Result<(), Error> {
        let mut state = self.state();
        if state.submitted {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "You cannot set the parent of a submitted button.",
            ));
        }
        state.parent = parent.map(Arc::downgrade);
        Ok(())
    }

    fn get_parent(&self) -> Option<FormRef> {
        self.state().parent.as_ref().and_then(Weak::upgrade)
    }

    fn add(&self, _child: Child, _type_: Option<&str>, _options: &PhpArray) -> Result<(), Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn get(&self, _name: &str) -> Result<FormRef, Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn has(&self, _name: &str) -> bool {
        false
    }

    fn remove(&self, _name: &str) -> Result<(), Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn all(&self) -> Vec<(String, FormRef)> {
        Vec::new()
    }

    fn count(&self) -> usize {
        0
    }

    fn offset_exists(&self, _name: &str) -> bool {
        false
    }

    fn offset_get(&self, _name: &str) -> Result<FormRef, Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn offset_set(&self, _name: Option<&str>, _child: FormRef) -> Result<(), Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn offset_unset(&self, _name: &str) -> Result<(), Error> {
        bad_method_call(NO_CHILDREN)
    }

    fn php_clone(&self) -> FormRef {
        let state = self.state().clone();
        Arc::new_cyclic(|this: &Weak<Self>| Self {
            this: this.clone(),
            config: Arc::clone(&self.config),
            submit: self.submit,
            state: Mutex::new(state),
        })
    }

    fn get_errors(&self, _deep: bool, _flatten: bool) -> Result<FormErrorIterator, Error> {
        Ok(FormErrorIterator::new(self.this()?, Vec::new()))
    }

    fn set_data(&self, _model_data: Value) -> Result<(), Error> {
        // no-op, called during initialization of the form tree
        Ok(())
    }

    fn get_data(&self) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn get_norm_data(&self) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn get_view_data(&self) -> Result<Value, Error> {
        Ok(Value::Null)
    }

    fn get_extra_data(&self) -> PhpArray {
        PhpArray::new()
    }

    fn get_config(&self) -> FormConfigRef {
        Arc::clone(&self.config)
    }

    fn is_submitted(&self) -> bool {
        self.state().submitted
    }

    fn get_name(&self) -> String {
        self.config.get_name()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        None
    }

    fn add_error(&self, _error: FormErrorRef) -> Result<(), Error> {
        bad_method_call("Buttons cannot have errors.")
    }

    fn is_valid(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn is_required(&self) -> bool {
        false
    }

    fn is_disabled(&self) -> bool {
        if self.get_parent().is_some_and(|parent| parent.is_disabled()) {
            return true;
        }
        self.config.get_disabled()
    }

    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn is_synchronized(&self) -> bool {
        true
    }

    fn get_transformation_failure(&self) -> Option<Error> {
        None
    }

    fn initialize(&self) -> Result<(), Error> {
        bad_method_call(
            "Buttons cannot be initialized. Call initialize() on the root form instead.",
        )
    }

    fn handle_request(&self, _request: &Value) -> Result<(), Error> {
        bad_method_call(
            "Buttons cannot handle requests. Call handleRequest() on the root form instead.",
        )
    }

    fn submit(&self, submitted_data: Value, _clear_missing: bool) -> Result<(), Error> {
        if !self.submit {
            return self.submit_button();
        }
        // SubmitButton::submit()
        if self.config.get_disabled() {
            self.state().clicked = false;
            return Ok(());
        }
        self.submit_button()?;
        self.state().clicked = !matches!(submitted_data, Value::Null);
        Ok(())
    }

    #[expect(
        clippy::expect_used,
        reason = "Button::new is the only constructor and returns the Arc that `this` points to"
    )]
    fn get_root(&self) -> FormRef {
        match self.get_parent() {
            Some(parent) => parent.get_root(),
            None => self.this.upgrade().expect("a button lives in its Arc"),
        }
    }

    fn is_root(&self) -> bool {
        self.state().parent.is_none()
    }

    fn create_view(&self, parent: Option<&FormViewRef>) -> Result<FormViewRef, Error> {
        let parent = match parent {
            Some(parent) => Some(Arc::clone(parent)),
            None => match self.get_parent() {
                Some(form) => Some(form.create_view(None)?),
                None => None,
            },
        };

        let this = self.this()?;
        let type_ = self.config.get_type()?;
        let options = self.config.get_options();

        let view = type_.create_view(&this, parent.as_ref())?;

        type_.build_view(&view, &this, &options)?;
        type_.finish_view(&view, &this, &options)?;

        Ok(view)
    }

    fn is_clicked(&self) -> Option<bool> {
        self.submit.then(|| self.state().clicked)
    }

    fn class(&self) -> &'static str {
        if self.submit { SUBMIT_CLASS } else { CLASS }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
