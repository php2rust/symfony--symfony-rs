//! Port of Symfony\Component\Form\Flow\FormFlow.php (with
//! FormFlowInterface.php).
//!
//! `FormFlow extends Form`: here it holds the `Form` part, whose `$this`
//! is the flow, so that events, children and views see the flow.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/FormFlow.php Flow/FormFlowInterface.php

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_property_access::PropertyPath;

use super::button_flow::ButtonFlow;
use super::form_flow_builder::FormFlowConfig;
use super::form_flow_cursor::FormFlowCursor;
use crate::exception::{Class, Error};
use crate::form::Form;
use crate::form_config_interface::{FormConfigInterface, FormConfigRef};
use crate::form_error::FormErrorRef;
use crate::form_error_iterator::FormErrorIterator;
use crate::form_interface::{Child, FormInterface, FormRef};
use crate::form_view::FormViewRef;

/// `FormFlow::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\FormFlow";
/// `FormFlowInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\Flow\\FormFlowInterface";

/// What changes on a flow besides its `Form` part.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP class"
)]
struct State {
    cursor: FormFlowCursor,
    clicked_flow_button: Option<FormRef>,
    finished: bool,
    reset: bool,
}

/// `FormFlow`: a form that is one step of a multistep flow.
pub struct FormFlow {
    form: Form,
    config: Arc<FormFlowConfig>,
    state: Mutex<State>,
}

impl std::fmt::Debug for FormFlow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFlow")
            .field("name", &self.form.get_name())
            .finish_non_exhaustive()
    }
}

impl FormFlow {
    /// `new FormFlow($config, $cursor)`.
    ///
    /// # Errors
    ///
    /// `LogicException` for a compound form without a data mapper.
    pub fn new(config: Arc<FormFlowConfig>, cursor: FormFlowCursor) -> Result<Arc<Self>, Error> {
        let form_config: FormConfigRef = Arc::clone(&config) as FormConfigRef;
        Form::check_config(&form_config)?;
        Ok(Arc::new_cyclic(|this: &Weak<Self>| Self {
            form: Form::with_this(form_config, this.clone()),
            config,
            state: Mutex::new(State {
                cursor,
                clicked_flow_button: None,
                finished: false,
                reset: false,
            }),
        }))
    }

    /// The flow a form is, if it is one (`$form instanceof
    /// FormFlowInterface`).
    pub fn of(form: &FormRef) -> Option<&Self> {
        form.as_any().downcast_ref::<Self>()
    }

    /// The `Form` that this class extends.
    pub(crate) const fn form(&self) -> &Form {
        &self.form
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this`, as a shared form.
    fn this(&self) -> Result<FormRef, Error> {
        self.form.this()
    }

    /// `reset()`.
    ///
    /// # Errors
    ///
    /// What the data storage and the step accessor throw.
    pub fn reset(&self) -> Result<(), Error> {
        self.config.get_data_storage()?.clear()?;
        let initial_step = self.config.get_initial_step()?;
        let mut state = self.state();
        state.cursor = state.cursor.with_current_step(&initial_step)?;
        state.reset = true;
        Ok(())
    }

    /// `movePrevious($step)`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when there is no previous step;
    /// `InvalidArgumentException` and `RuntimeException` for a step that
    /// cannot be moved back to.
    pub fn move_previous(&self, step: Option<&str>) -> Result<(), Error> {
        if let Some(step) = step.filter(|step| Value::from(*step).is_truthy()) {
            return self.move_back_to(step);
        }

        if !self.move_to(FormFlowCursor::get_previous_step)? {
            return Err(Error::new(
                Class::Runtime,
                "Cannot determine previous step.",
            ));
        }
        Ok(())
    }

    /// `moveNext()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when there is no next step.
    pub fn move_next(&self) -> Result<(), Error> {
        if !self.move_to(FormFlowCursor::get_next_step)? {
            return Err(Error::new(Class::Runtime, "Cannot determine next step."));
        }
        Ok(())
    }

    /// `newStepForm()`.
    ///
    /// # Errors
    ///
    /// What creating the form throws.
    pub fn new_step_form(&self) -> Result<FormRef, Error> {
        // after a reset, restart from the initial data only; without any,
        // the builder creates empty data
        let data = if self.state().reset {
            Value::Null
        } else {
            self.get_data()?
        };

        let type_ = self.config.get_type()?.get_inner_type().class();
        self.config.get_form_factory()?.create_named(
            &self.config.get_name(),
            type_,
            data,
            self.config.get_initial_options(),
        )
    }

    /// `getStepForm()`.
    ///
    /// # Errors
    ///
    /// What the clicked button's handler and creating the form throw.
    pub fn get_step_form(&self) -> Result<FormRef, Error> {
        if !self.is_submitted() || !self.is_valid()? {
            return self.this();
        }

        let clicked = self.state().clicked_flow_button.clone();
        if let Some(button) = clicked
            && let Some(button) = ButtonFlow::of(&button)
            && !button.is_handled()
        {
            button.handle()?;
        }

        if !self.is_valid()? {
            return self.this();
        }

        self.new_step_form()
    }

    /// `getCursor()`.
    pub fn get_cursor(&self) -> FormFlowCursor {
        self.state().cursor.clone()
    }

    /// `getConfig()`: the flow config.
    pub fn flow_config(&self) -> &FormFlowConfig {
        &self.config
    }

    /// `isFinished()`.
    pub fn is_finished(&self) -> bool {
        self.state().finished
    }

    /// `setClickedFlowButton($submittedData, $form)`.
    fn set_clicked_flow_button(&self, submitted_data: &Value, form: &FormRef) -> Result<(), Error> {
        let Value::Array(submitted_data) = submitted_data else {
            return Ok(());
        };

        for (name, child) in form.all() {
            let Some(child_data) = submitted_data.get(&Key::from_bytes(name.as_bytes())) else {
                continue;
            };

            if child.count() > 0 {
                self.set_clicked_flow_button(child_data, &child)?;

                if self.state().clicked_flow_button.is_some() {
                    return Ok(());
                }

                continue;
            }

            if ButtonFlow::of(&child).is_none() {
                continue;
            }

            child.submit(child_data.clone(), true)?;

            if child.is_clicked() == Some(true) {
                self.state().clicked_flow_button = Some(child);
                break;
            }
        }
        Ok(())
    }

    /// `moveBackTo($step)`.
    fn move_back_to(&self, step: &str) -> Result<(), Error> {
        let cursor = self.get_cursor();
        let Some(target_index) = cursor.get_steps().iter().position(|s| s == step) else {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("Step \"{step}\" does not exist."),
            ));
        };

        let current_step = cursor.get_current_step().to_owned();
        let current_index = cursor.get_step_index();

        if target_index == current_index {
            return Ok(());
        }

        if target_index > current_index {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "Cannot move back to step \"{step}\" because it is ahead of the current step \"{current_step}\"."
                ),
            ));
        }

        let mut data = self.get_data()?;

        let step_node = cursor.get_step_node(step)?;

        if step_node.is_group_or_skipped(&data)? {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "Cannot move back to step \"{step}\" because it is {}.",
                    if step_node.is_group() {
                        "a group"
                    } else {
                        "a skipped step"
                    }
                ),
            ));
        }

        let cursor = cursor.with_current_step(step)?;
        self.state().cursor = cursor;
        self.config.get_step_accessor()?.set_step(&mut data, step)?;
        self.config.get_data_storage()?.save(&data)
    }

    /// `move($direction)`.
    fn move_to(
        &self,
        direction: impl Fn(&FormFlowCursor) -> Option<String>,
    ) -> Result<bool, Error> {
        let mut data = self.get_data()?;
        let mut cursor = self.get_cursor();
        let mut new_step;

        loop {
            let Some(step) = direction(&cursor) else {
                return Ok(false);
            };
            new_step = step;

            if cursor.get_current_step() == new_step {
                return Ok(true);
            }

            cursor = cursor.with_current_step(&new_step)?;

            if !cursor.get_current_step_node().is_group_or_skipped(&data)? {
                break;
            }

            if cursor.is_last_step() {
                self.state().finished = true;

                if self.config.is_auto_reset() {
                    self.reset()?;
                }

                return Ok(true);
            }
        }

        self.state().cursor = cursor;
        self.config
            .get_step_accessor()?
            .set_step(&mut data, &new_step)?;
        self.config.get_data_storage()?.save(&data)?;

        Ok(true)
    }

    /// `isCurrentStepSubmitted($submittedData)`.
    fn is_current_step_submitted(&self, submitted_data: &PhpArray) -> bool {
        let cursor = self.get_cursor();
        for step in cursor.get_steps() {
            if submitted_data.contains_key(&Key::from_bytes(step.as_bytes())) {
                return step == cursor.get_current_step();
            }
        }

        true
    }
}

impl FormInterface for FormFlow {
    fn set_parent(&self, parent: Option<&FormRef>) -> Result<(), Error> {
        self.form.set_parent(parent)
    }

    fn get_parent(&self) -> Option<FormRef> {
        self.form.get_parent()
    }

    fn add(&self, child: Child, type_: Option<&str>, options: &PhpArray) -> Result<(), Error> {
        self.form.add(child, type_, options)
    }

    fn get(&self, name: &str) -> Result<FormRef, Error> {
        self.form.get(name)
    }

    fn has(&self, name: &str) -> bool {
        self.form.has(name)
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        self.form.remove(name)
    }

    fn all(&self) -> Vec<(String, FormRef)> {
        self.form.all()
    }

    fn count(&self) -> usize {
        self.form.count()
    }

    fn php_clone(&self) -> FormRef {
        let state = self.state();
        let (cursor, clicked_flow_button, finished, reset) = (
            state.cursor.clone(),
            state.clicked_flow_button.clone(),
            state.finished,
            state.reset,
        );
        drop(state);
        Arc::new_cyclic(|this: &Weak<Self>| Self {
            form: self.form.clone_with_this(this.clone()),
            config: Arc::clone(&self.config),
            state: Mutex::new(State {
                cursor,
                clicked_flow_button,
                finished,
                reset,
            }),
        })
    }

    fn get_errors(&self, deep: bool, flatten: bool) -> Result<FormErrorIterator, Error> {
        self.form.get_errors(deep, flatten)
    }

    fn set_data(&self, model_data: Value) -> Result<(), Error> {
        self.form.set_data(model_data)
    }

    fn get_data(&self) -> Result<Value, Error> {
        self.form.get_data()
    }

    fn get_norm_data(&self) -> Result<Value, Error> {
        self.form.get_norm_data()
    }

    fn get_view_data(&self) -> Result<Value, Error> {
        self.form.get_view_data()
    }

    fn get_extra_data(&self) -> PhpArray {
        self.form.get_extra_data()
    }

    fn get_config(&self) -> FormConfigRef {
        self.form.get_config()
    }

    fn is_submitted(&self) -> bool {
        self.form.is_submitted()
    }

    fn get_name(&self) -> String {
        self.form.get_name()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        self.form.get_property_path()
    }

    fn add_error(&self, error: FormErrorRef) -> Result<(), Error> {
        self.form.add_error(error)
    }

    fn is_valid(&self) -> Result<bool, Error> {
        self.form.is_valid()
    }

    fn is_required(&self) -> bool {
        self.form.is_required()
    }

    fn is_disabled(&self) -> bool {
        self.form.is_disabled()
    }

    fn is_empty(&self) -> Result<bool, Error> {
        self.form.is_empty()
    }

    fn is_synchronized(&self) -> bool {
        self.form.is_synchronized()
    }

    fn get_transformation_failure(&self) -> Option<Error> {
        self.form.get_transformation_failure()
    }

    fn initialize(&self) -> Result<(), Error> {
        self.form.initialize()
    }

    fn handle_request(&self, request: &Value) -> Result<(), Error> {
        self.form.handle_request(request)
    }

    fn submit(&self, submitted_data: Value, clear_missing: bool) -> Result<(), Error> {
        if self.is_submitted() {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "A form can only be submitted once.",
            ));
        }

        let Value::Array(submitted) = &submitted_data else {
            return Err(Error::transformation_failed(
                "The submitted data must be an array.",
            ));
        };

        if !self.is_current_step_submitted(submitted) {
            // the submitted data doesn't match the current step,
            // it's probably a reload of a POST visit from a different step
            return Ok(());
        }

        self.set_clicked_flow_button(&submitted_data, &self.this()?)?;

        let resets = self
            .state()
            .clicked_flow_button
            .as_ref()
            .and_then(ButtonFlow::of)
            .is_some_and(ButtonFlow::is_reset_action);
        self.form.submit(submitted_data, clear_missing && !resets)?;

        let clicked = self.state().clicked_flow_button.clone();
        let Some(clicked) = clicked else {
            return Ok(());
        };
        if !self.is_submitted() || !self.is_valid()? {
            return Ok(());
        }

        let finished = ButtonFlow::of(&clicked).is_some_and(ButtonFlow::is_finish_action);
        self.state().finished = finished;

        if finished && self.config.is_auto_reset() {
            self.reset()?;
        }

        Ok(())
    }

    fn get_root(&self) -> FormRef {
        self.form.get_root()
    }

    fn is_root(&self) -> bool {
        self.form.is_root()
    }

    fn create_view(&self, parent: Option<&FormViewRef>) -> Result<FormViewRef, Error> {
        self.form.create_view(parent)
    }

    fn clear_errors(&self, deep: bool) -> bool {
        self.form.clear_errors(deep)
    }

    fn get_clicked_button(&self) -> Option<FormRef> {
        self.form
            .get_clicked_button()
            .or_else(|| self.state().clicked_flow_button.clone())
    }

    fn has_clicked_button_method(&self) -> bool {
        true
    }

    fn class(&self) -> &'static str {
        CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
