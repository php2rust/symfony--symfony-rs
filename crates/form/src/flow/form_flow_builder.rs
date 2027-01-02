//! Port of Symfony\Component\Form\Flow\FormFlowBuilder.php (with
//! FormFlowBuilderInterface.php and FormFlowConfigInterface.php).
//!
//! `FormFlowBuilder extends FormBuilder`: here it holds a `FormBuilder`
//! and adds the steps, the initial options, the data storage and the
//! step accessor. Its `getFormConfig()` is a [`FormFlowConfig`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/FormFlowBuilder.php Flow/FormFlowBuilderInterface.php Flow/FormFlowConfigInterface.php

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher::{EventSubscriber, Listener};
use symfony_property_access::PropertyPath;

use super::data_storage::DataStorageRef;
use super::form_flow::FormFlow;
use super::form_flow_cursor::FormFlowCursor;
use super::step_accessor::StepAccessorRef;
use super::step_flow_builder::{FORM_TYPE, StepFlowBuilder, StepRef, find_step, put_step};
use crate::button_builder::ButtonBuilder;
use crate::callable::Callable;
use crate::data_mapper_interface::DataMapperRef;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::{Class, Error};
use crate::form_builder::{FormBuilder, setters};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface, FormBuilderRef};
use crate::form_config_builder::extends_config_builder;
use crate::form_config_interface::{
    DispatcherRef, FormConfigBuilderInterface, FormConfigInterface, FormConfigRef,
};
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::{Child, FormRef, form_object};
use crate::php;
use crate::request_handler_interface::RequestHandlerRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// What a flow builder adds to a form builder.
#[derive(Clone, Default)]
struct Flow {
    steps: Vec<(String, StepRef)>,
    initial_options: PhpArray,
    data_storage: Option<DataStorageRef>,
    step_accessor: Option<StepAccessorRef>,
}

impl Flow {
    /// `hasStep($name)`, at any depth.
    fn has_step(&self, name: &str) -> bool {
        find_step(&self.steps, name).is_some()
    }

    /// `getStep($name)`, at any depth.
    fn get_step(&self, name: &str) -> Result<StepRef, Error> {
        find_step(&self.steps, name).ok_or_else(|| {
            Error::new(
                Class::InvalidArgument,
                format!("Step \"{name}\" does not exist."),
            )
        })
    }

    /// `resolveFirstStep()`: the first step in depth-first pre-order that
    /// is neither a group nor skipped.
    fn first_step(&self, data: &Value) -> Result<String, Error> {
        first_navigable_step(&self.steps, data)?.ok_or_else(|| {
            Error::new(
                Class::Logic,
                "No navigable step found. All steps are groups or skipped.",
            )
        })
    }

    fn data_storage(&self) -> Result<DataStorageRef, Error> {
        self.data_storage.clone().ok_or_else(|| {
            uninitialized("Symfony\\Component\\Form\\Flow\\FormFlowBuilder::$dataStorage")
        })
    }

    fn step_accessor(&self) -> Result<StepAccessorRef, Error> {
        self.step_accessor.clone().ok_or_else(|| {
            uninitialized("Symfony\\Component\\Form\\Flow\\FormFlowBuilder::$stepAccessor")
        })
    }

    /// `getInitialStep()`.
    fn initial_step(&self, current_data: &Value) -> Result<String, Error> {
        let default_step = self.first_step(current_data)?;

        let data = self
            .initial_options
            .get(&Key::from("data"))
            .filter(|data| !matches!(data, Value::Null));
        let Some(data) = data else {
            return Ok(default_step);
        };

        let initial_step = self
            .step_accessor()?
            .get_step(data, Some(&default_step))?
            .unwrap_or_default();

        Ok(if self.has_step(&initial_step) {
            initial_step
        } else {
            default_step
        })
    }
}

/// `resolveFirstStep($steps)`: a skipped step takes its whole subtree with
/// it.
fn first_navigable_step(
    steps: &[(String, StepRef)],
    data: &Value,
) -> Result<Option<String>, Error> {
    for (_, step) in steps {
        if step.is_skipped(data)? {
            continue;
        }

        if !step.is_group() {
            return Ok(Some(step.get_name().to_owned()));
        }

        if let Some(name) = first_navigable_step(&step.get_steps(), data)? {
            return Ok(Some(name));
        }
    }

    Ok(None)
}

/// `resolveFirstNonGroupStep($steps)`: ignores the skip conditions, because
/// it runs while the data is still being created.
fn first_non_group_step(steps: &[(String, StepRef)]) -> Option<String> {
    steps.iter().find_map(|(_, step)| {
        if step.is_group() {
            first_non_group_step(&step.get_steps())
        } else {
            Some(step.get_name().to_owned())
        }
    })
}

/// PHP's `Error` for a typed property read before it is set.
fn uninitialized(property: &str) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        "Error",
        format!("Typed property {property} must not be accessed before initialization"),
        0,
    ))
}

/// `FormFlowBuilder`: a form builder with steps.
pub struct FormFlowBuilder {
    config: Arc<FormBuilder>,
    flow: Mutex<Flow>,
    /// The builder as its form type shares it.
    shared: OnceLock<Weak<dyn FormBuilderInterface>>,
}

impl std::fmt::Debug for FormFlowBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFlowBuilder")
            .field("name", &self.config.get_name())
            .finish_non_exhaustive()
    }
}

impl FormFlowBuilder {
    /// `new FormFlowBuilder($name, $dataClass, $dispatcher, $factory,
    /// $options)`.
    ///
    /// # Errors
    ///
    /// As `new FormBuilder(...)`.
    pub fn new(
        name: Option<&str>,
        data_class: Option<&str>,
        dispatcher: DispatcherRef,
        factory: FormFactoryRef,
        options: PhpArray,
    ) -> Result<Arc<Self>, Error> {
        Ok(Arc::new(Self {
            config: FormBuilder::new(name, data_class, dispatcher, factory, options)?,
            flow: Mutex::default(),
            shared: OnceLock::new(),
        }))
    }

    /// The flow builder a form builder is, if it is one
    /// (`$builder instanceof FormFlowBuilderInterface`).
    pub fn of(builder: &dyn FormBuilderInterface) -> Option<&Self> {
        builder.as_any().downcast_ref::<Self>()
    }

    /// The flow builder a form builder is, or the `\InvalidArgumentException`
    /// a flow type throws for another builder.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` ("The "..." can only be used with
    /// `FormFlowType`.").
    pub fn expect<'a>(
        builder: &'a dyn FormBuilderInterface,
        class: &str,
    ) -> Result<&'a Self, Error> {
        Self::of(builder).ok_or_else(|| {
            Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "InvalidArgumentException",
                format!("The \"{class}\" can only be used with FormFlowType."),
                0,
            ))
        })
    }

    fn flow(&self) -> MutexGuard<'_, Flow> {
        self.flow.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `createStepGroup($name)`.
    ///
    /// # Errors
    ///
    /// None in practice: a new step is not locked.
    pub fn create_step_group(&self, name: &str) -> Result<StepRef, Error> {
        let step = self.create_step(name, None, PhpArray::new());
        step.set_group(true)?;
        Ok(step)
    }

    /// `createStep($name, $type, $options)`.
    #[expect(
        clippy::unused_self,
        reason = "a method of FormFlowBuilderInterface, which type extensions call"
    )]
    pub fn create_step(&self, name: &str, type_: Option<&str>, options: PhpArray) -> StepRef {
        StepFlowBuilder::new(name, type_.unwrap_or(FORM_TYPE), options)
    }

    /// `addStep($name, $type, $options, $skip, $priority)`.
    ///
    /// # Errors
    ///
    /// None in practice: a new step is not locked.
    pub fn add_step(
        &self,
        name: &str,
        type_: Option<&str>,
        options: PhpArray,
        skip: Option<Callable>,
        priority: i64,
    ) -> Result<&dyn FormBuilderInterface, Error> {
        let step = self.create_step(name, type_, options);
        step.set_skip(skip)?.set_priority(priority)?;
        self.add_step_builder(step);
        Ok(self)
    }

    /// `addStep($step)` with a `StepFlowBuilderConfigInterface`.
    pub fn add_step_builder(&self, step: StepRef) -> &Self {
        put_step(&mut self.flow().steps, step);
        self
    }

    /// `removeStep($name)`.
    pub fn remove_step(&self, name: &str) -> &Self {
        self.flow().steps.retain(|(n, _)| n != name);
        self
    }

    /// `hasStep($name)`.
    pub fn has_step(&self, name: &str) -> bool {
        self.flow().has_step(name)
    }

    /// `getStep($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown step.
    pub fn get_step(&self, name: &str) -> Result<StepRef, Error> {
        self.flow().get_step(name)
    }

    /// `getSteps()`.
    pub fn get_steps(&self) -> Vec<(String, StepRef)> {
        self.flow().steps.clone()
    }

    /// `setInitialOptions($options)`.
    pub fn set_initial_options(&self, options: PhpArray) -> &Self {
        self.flow().initial_options = options;
        self
    }

    /// `getInitialStep()`.
    ///
    /// # Errors
    ///
    /// What the step accessor throws.
    pub fn get_initial_step(&self) -> Result<String, Error> {
        let flow = self.flow().clone();
        flow.initial_step(&self.config.get_data())
    }

    /// `getInitialOptions()`.
    pub fn get_initial_options(&self) -> PhpArray {
        self.flow().initial_options.clone()
    }

    /// `setDataStorage($dataStorage)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn set_data_storage(&self, data_storage: DataStorageRef) -> Result<&Self, Error> {
        let storage = Arc::clone(&data_storage);
        self.flow().data_storage = Some(data_storage);

        // make sure the current data is available immediately
        let data = storage.load(self.config.get_data())?;
        self.config.set_data(data)?;

        Ok(self)
    }

    /// `getDataStorage()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` before a storage is set.
    pub fn get_data_storage(&self) -> Result<DataStorageRef, Error> {
        self.flow().data_storage()
    }

    /// `setStepAccessor($stepAccessor)`.
    pub fn set_step_accessor(&self, step_accessor: StepAccessorRef) -> &Self {
        self.flow().step_accessor = Some(step_accessor);
        self
    }

    /// `getStepAccessor()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` before an accessor is set.
    pub fn get_step_accessor(&self) -> Result<StepAccessorRef, Error> {
        self.flow().step_accessor()
    }

    /// `isAutoReset()`.
    pub fn is_auto_reset(&self) -> bool {
        self.config
            .get_option("auto_reset", Value::Null)
            .is_truthy()
    }

    /// `getFormConfig()`: a [`FormFlowConfig`].
    fn flow_config(&self) -> Result<Arc<FormFlowConfig>, Error> {
        let config = self.config.get_form_config()?;
        let flow = self.flow().clone();
        let mut steps = Vec::with_capacity(flow.steps.len());
        for (name, step) in &flow.steps {
            steps.push((name.clone(), step.get_step_config()?));
        }
        Ok(Arc::new(FormFlowConfig {
            config,
            flow: Flow { steps, ..flow },
        }))
    }

    /// `createFormFlow()`.
    fn create_form_flow(&self) -> Result<Arc<FormFlow>, Error> {
        if self.flow().steps.is_empty() {
            return Err(Error::new(Class::InvalidArgument, "Steps not configured."));
        }

        // uasort() is stable
        self.flow()
            .steps
            .sort_by_key(|(_, step)| std::cmp::Reverse(step.get_priority()));

        if matches!(self.config.get_data(), Value::Null) {
            let empty_data = self.create_empty_data()?;
            self.config.set_data(empty_data)?;
        }

        let current_step = self.resolve_current_step()?;

        let config = self.flow_config()?;

        let step = self.get_step(&current_step)?;
        self.config.add(
            BuilderChild::from(step.get_name()),
            Some(step.get_type()?),
            step.get_options()?,
        )?;

        let cursor = FormFlowCursor::from_config(
            &config.get_steps(),
            &current_step,
            self.config.get_data(),
        )?;
        Self::prune_action_buttons(self.config.as_ref(), &cursor)?;

        FormFlow::new(config, cursor)
    }

    /// `createEmptyData()`.
    fn create_empty_data(&self) -> Result<Value, Error> {
        let mut empty_data = self.config.get_empty_data();

        if let Some(closure) = Callable::from_value(&empty_data)
            && empty_data
                .as_object()
                .is_some_and(|object| object.class().eq_ignore_ascii_case("Closure"))
        {
            // The closure expects the form it creates the data for, use a
            // provisional flow built from the same config
            let config = self.flow_config()?;
            let steps = config.get_steps();
            let first_step = first_non_group_step(&steps)
                .or_else(|| steps.first().map(|(name, _)| name.clone()))
                .unwrap_or_default();
            let cursor = FormFlowCursor::from_config(&steps, &first_step, Value::Null)?;
            let provisional = FormFlow::new(config, cursor)?;
            let provisional: FormRef = provisional;
            empty_data = closure.call(&[form_object(&provisional), Value::Null])?;
        } else if matches!(empty_data, Value::Object(_)) {
            empty_data = php::clone_object(&empty_data)?;
        }

        if matches!(empty_data, Value::Object(_) | Value::Array(_)) {
            return Ok(empty_data);
        }

        match self.config.get_data_class() {
            Some(data_class) => php::new_instance(&data_class),
            None => Ok(Value::from(PhpArray::new())),
        }
    }

    /// `resolveCurrentStep()`.
    fn resolve_current_step(&self) -> Result<String, Error> {
        let mut data = self.config.get_data();
        let accessor = self.get_step_accessor()?;

        // fall back to the first step when no step is stored yet or when
        // the stored one no longer exists
        let current_step = accessor
            .get_step(&data, None)?
            .filter(|step| !step.is_empty() && self.has_step(step));
        if let Some(current_step) = current_step {
            return Ok(current_step);
        }

        let flow = self.flow().clone();
        let current_step = flow.first_step(&data)?;
        accessor.set_step(&mut data, &current_step)?;
        self.config.set_data(data)?;

        Ok(current_step)
    }

    /// `pruneActionButtons($builder, $cursor)`.
    fn prune_action_buttons(
        builder: &dyn FormBuilderInterface,
        cursor: &FormFlowCursor,
    ) -> Result<(), Error> {
        for (name, child) in builder.all()? {
            if child.count()? > 0 {
                Self::prune_action_buttons(child.as_ref(), cursor)?;

                continue;
            }

            let is_button_flow = child
                .as_any()
                .downcast_ref::<ButtonBuilder>()
                .is_some_and(ButtonBuilder::is_flow);
            if !is_button_flow {
                continue;
            }
            let Some(include) = Callable::from_value(&child.get_option("include_if", Value::Null))
            else {
                continue;
            };

            if !include.call(&[cursor.value()])?.is_truthy() {
                builder.remove(&name)?;
            }
        }
        Ok(())
    }
}

extends_config_builder!(FormFlowBuilder, config);

impl FormConfigBuilderInterface for FormFlowBuilder {
    setters! {
        add_event_listener(event_name: &str, listener: Listener, priority: i64);
        add_event_subscriber(subscriber: Arc<dyn EventSubscriber>);
        add_view_transformer(transformer: DataTransformerRef, force_prepend: bool);
        reset_view_transformers();
        add_model_transformer(transformer: DataTransformerRef, force_append: bool);
        reset_model_transformers();
        set_attribute(name: &str, value: Value);
        set_attributes(attributes: PhpArray);
        set_data_mapper(data_mapper: Option<DataMapperRef>);
        set_disabled(disabled: bool);
        set_empty_data(empty_data: Value);
        set_error_bubbling(error_bubbling: bool);
        set_required(required: bool);
        set_property_path(property_path: Option<PropertyPath>);
        set_mapped(mapped: bool);
        set_by_reference(by_reference: bool);
        set_inherit_data(inherit_data: bool);
        set_compound(compound: bool);
        set_type(type_: ResolvedFormTypeRef);
        set_data(data: Value);
        set_data_locked(locked: bool);
        set_form_factory(form_factory: FormFactoryRef);
        set_action(action: &str);
        set_method(method: &str);
        set_request_handler(request_handler: RequestHandlerRef);
        set_auto_initialize(initialize: bool);
        set_is_empty_callback(callback: Option<Callable>);
    }

    fn get_form_config(&self) -> Result<FormConfigRef, Error> {
        Ok(self.flow_config()?)
    }
}

impl FormBuilderInterface for FormFlowBuilder {
    fn add(
        &self,
        child: BuilderChild,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<&dyn FormBuilderInterface, Error> {
        self.config.add(child, type_, options)?;
        Ok(self)
    }

    fn create(
        &self,
        name: &str,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        self.config.create(name, type_, options)
    }

    fn get(&self, name: &str) -> Result<FormBuilderRef, Error> {
        self.config.get(name)
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        self.config.remove(name)
    }

    fn has(&self, name: &str) -> Result<bool, Error> {
        self.config.has(name)
    }

    fn all(&self) -> Result<Vec<(String, FormBuilderRef)>, Error> {
        self.config.all()
    }

    fn count(&self) -> Result<usize, Error> {
        self.config.count()
    }

    fn get_form(&self) -> Result<FormRef, Error> {
        let flow = self.create_form_flow()?;
        let form: FormRef = flow;

        for (_, child) in self.all()? {
            if Self::of(child.as_ref()).is_some() {
                return Err(Error::new(
                    Class::Logic,
                    "Nested form flows is not currently supported.",
                ));
            }

            // Automatic initialization is only supported on root forms
            child.set_auto_initialize(false)?;
            form.add(Child::Form(child.get_form()?), None, &PhpArray::new())?;
        }

        if self.config.get_auto_initialize() {
            // Automatically initialize the form if it is configured so
            form.initialize()?;
        }

        Ok(form)
    }

    fn shared(&self) -> Option<FormBuilderRef> {
        self.shared.get()?.upgrade()
    }

    fn set_shared(&self, this: &FormBuilderRef) {
        // Only the first handle counts: a builder has one.
        let _ = self.shared.set(Arc::downgrade(this));
    }
}

/// The `getFormConfig()` of a flow builder: a locked form config with
/// the steps (as step configs), the initial options, the data storage
/// and the step accessor (`FormFlowConfigInterface`).
pub struct FormFlowConfig {
    config: FormConfigRef,
    flow: Flow,
}

impl std::fmt::Debug for FormFlowConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFlowConfig")
            .field("name", &self.config.get_name())
            .finish_non_exhaustive()
    }
}

impl FormFlowConfig {
    /// The flow config a form config is, if it is one.
    pub fn of(config: &FormConfigRef) -> Option<&Self> {
        config.as_any().downcast_ref::<Self>()
    }

    /// `getSteps()`.
    pub fn get_steps(&self) -> Vec<(String, StepRef)> {
        self.flow.steps.clone()
    }

    /// `hasStep($name)`.
    pub fn has_step(&self, name: &str) -> bool {
        self.flow.has_step(name)
    }

    /// `getStep($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown step.
    pub fn get_step(&self, name: &str) -> Result<StepRef, Error> {
        self.flow.get_step(name)
    }

    /// `getInitialStep()`.
    ///
    /// # Errors
    ///
    /// What the step accessor throws.
    pub fn get_initial_step(&self) -> Result<String, Error> {
        self.flow.initial_step(&self.config.get_data())
    }

    /// `getInitialOptions()`.
    pub fn get_initial_options(&self) -> PhpArray {
        self.flow.initial_options.clone()
    }

    /// `getDataStorage()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` without a storage.
    pub fn get_data_storage(&self) -> Result<DataStorageRef, Error> {
        self.flow.data_storage()
    }

    /// `getStepAccessor()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` without an accessor.
    pub fn get_step_accessor(&self) -> Result<StepAccessorRef, Error> {
        self.flow.step_accessor()
    }

    /// `isAutoReset()`.
    pub fn is_auto_reset(&self) -> bool {
        self.config
            .get_option("auto_reset", Value::Null)
            .is_truthy()
    }
}

extends_config_builder!(FormFlowConfig, config);
