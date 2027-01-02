//! Port of Symfony\Component\Form\Form.php.
//!
//! A form is shared ([`FormRef`]) and changes through `&self`: no lock
//! is held while listeners, transformers, data mappers or other forms
//! run, so they may call back into the form. A child holds its parent
//! weakly.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Form.php Util/InheritDataAwareIterator.php

use std::any::Any;
use std::cmp::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_property_access::PropertyPath;

use crate::exception::{Class, Error};
use crate::flow::form_flow::FormFlow;
use crate::form_config_interface::FormConfigRef;
use crate::form_error::FormErrorRef;
use crate::form_error_iterator::{ErrorItem, FormErrorIterator};
use crate::form_event::{FormEvent, Kind, from_throwable};
use crate::form_interface::{Child, FormInterface, FormRef, form_object};
use crate::form_view::FormViewRef;
use crate::util::form_util::FormUtil;
use crate::{form_events, php};

/// `TextType::class`.
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";

/// `TransformationFailedException::class`.
const TRANSFORMATION_FAILED: &str =
    "Symfony\\Component\\Form\\Exception\\TransformationFailedException";

/// The failure of a form that takes no array.
const ARRAY_GIVEN: &str = "Submitted data was expected to be text or number, array given.";

/// The failure of a form that takes no file upload.
const FILE_UPLOAD_GIVEN: &str =
    "Submitted data was expected to be text or number, file upload given.";

/// The form's properties.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream PHP class's bool properties"
)]
#[derive(Clone)]
struct State {
    parent: Option<Weak<dyn FormInterface>>,
    children: Vec<(String, FormRef)>,
    errors: Vec<FormErrorRef>,
    submitted: bool,
    clicked_button: Option<FormRef>,
    model_data: Value,
    norm_data: Value,
    view_data: Value,
    /// The normalized data given by a guessed `empty_data`, when the
    /// submitted value is empty.
    guessed_norm_data: Value,
    extra_data: PhpArray,
    transformation_failure: Option<Error>,
    default_data_set: bool,
    lock_set_data: bool,
    name: String,
    inherit_data: bool,
    property_path: Option<PropertyPath>,
}

/// `Form`: a form of the form tree.
pub struct Form {
    /// `$this`: the form, or the `FormFlow` it is the base of.
    this: Weak<dyn FormInterface>,
    config: FormConfigRef,
    state: Mutex<State>,
}

impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form")
            .field("name", &self.state().name)
            .finish_non_exhaustive()
    }
}

/// `new \RecursiveIteratorIterator(new InheritDataAwareIterator($forms))`:
/// the forms, with each `inherit_data` form replaced by its children.
pub(crate) fn inherit_data_aware(forms: impl IntoIterator<Item = FormRef>) -> Vec<FormRef> {
    fn walk(forms: Vec<FormRef>, leaves: &mut Vec<FormRef>) {
        for form in forms {
            if form.get_config().get_inherit_data() {
                walk(
                    form.all().into_iter().map(|(_, child)| child).collect(),
                    leaves,
                );
            } else {
                leaves.push(form);
            }
        }
    }
    let mut leaves = Vec::new();
    walk(forms.into_iter().collect(), &mut leaves);
    leaves
}

/// `$array[$name]` with a name as PHP turns it into a key.
fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes())
}

impl Form {
    /// `new Form($config)`.
    ///
    /// # Errors
    ///
    /// `LogicException` for a compound form without a data mapper.
    pub fn new(config: FormConfigRef) -> Result<Arc<Self>, Error> {
        Self::check_config(&config)?;
        Ok(Arc::new_cyclic(|this: &Weak<Self>| {
            Self::with_this(config, this.clone())
        }))
    }

    /// `parent::__construct($config)`'s check: compound forms need a data
    /// mapper.
    ///
    /// # Errors
    ///
    /// `LogicException` for a compound form without a data mapper.
    pub(crate) fn check_config(config: &FormConfigRef) -> Result<(), Error> {
        // Compound forms always need a data mapper, otherwise calls to
        // `setData` and `add` will not lead to the correct population of
        // the child forms.
        if config.get_compound() && config.get_data_mapper().is_none() {
            return Err(Error::new(
                Class::Logic,
                "Compound forms need a data mapper.",
            ));
        }
        Ok(())
    }

    /// The `Form` part of a form whose `$this` is `this` (a subclass, such
    /// as `FormFlow`, holds it). The config is checked with
    /// [`Self::check_config`].
    pub(crate) fn with_this(config: FormConfigRef, this: Weak<dyn FormInterface>) -> Self {
        // If the form inherits the data from its parent, it is not
        // necessary to call setData() with the default data.
        let inherit_data = config.get_inherit_data();
        let name = config.get_name();
        Self {
            this,
            config,
            state: Mutex::new(State {
                parent: None,
                children: Vec::new(),
                errors: Vec::new(),
                submitted: false,
                clicked_button: None,
                model_data: Value::Null,
                norm_data: Value::Null,
                guessed_norm_data: Value::Null,
                view_data: Value::Null,
                extra_data: PhpArray::new(),
                transformation_failure: None,
                default_data_set: inherit_data,
                lock_set_data: false,
                name,
                inherit_data,
                property_path: None,
            }),
        }
    }

    /// The `Form` part of a copy of this form (`clone`), whose `$this` is
    /// `this`: the children are cloned too.
    pub(crate) fn clone_with_this(&self, this: Weak<dyn FormInterface>) -> Self {
        let mut state = self.state().clone();
        state.children = state
            .children
            .into_iter()
            .map(|(name, child)| (name, child.php_clone()))
            .collect();
        Self {
            this,
            config: Arc::clone(&self.config),
            state: Mutex::new(state),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this`, as a shared form.
    pub(crate) fn this(&self) -> Result<FormRef, Error> {
        match self.this.upgrade() {
            Some(this) => Ok(this),
            None => Err(Error::new(Class::Logic, "The form is gone.")),
        }
    }

    /// The children, in order.
    /// The first child, in order, that is not in `visited`.
    fn next_child(&self, visited: &[FormRef]) -> Option<(String, FormRef)> {
        self.state()
            .children
            .iter()
            .find(|(_, child)| !visited.iter().any(|v| Arc::ptr_eq(v, child)))
            .cloned()
    }

    fn children(&self) -> Vec<(String, FormRef)> {
        self.state().children.clone()
    }

    /// The parent's data, for a form that inherits it.
    fn inherited(
        &self,
        get: impl FnOnce(&FormRef) -> Result<Value, Error>,
    ) -> Result<Value, Error> {
        match self.get_parent() {
            Some(parent) => get(&parent),
            None => Err(Error::new(
                Class::Runtime,
                "The form is configured to inherit its parent's data, but does not have a parent.",
            )),
        }
    }

    /// Sets the default data once, unless a listener asks for the data
    /// while it is being set.
    fn ensure_default_data(&self, getter: &str, hint: &str) -> Result<(), Error> {
        let (default_data_set, lock_set_data) = {
            let state = self.state();
            (state.default_data_set, state.lock_set_data)
        };
        if default_data_set {
            return Ok(());
        }
        if lock_set_data {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "A cycle was detected. Listeners to the PRE_SET_DATA event must not call {getter}() if the form data has not already been set.{hint}"
                ),
            ));
        }
        self.set_data(self.config.get_data())
    }

    /// `(string) $this->getPropertyPath()`.
    fn property_path_string(&self) -> String {
        self.get_property_path()
            .map_or_default(|path| path.to_string())
    }

    /// A transformation failure with its message prefixed; other errors
    /// pass through.
    fn wrap(&self, prefix: &str, error: Error) -> Error {
        if !error.is_a(TRANSFORMATION_FAILED) {
            return error;
        }
        let invalid = error.invalid_message().cloned().unwrap_or_default();
        let mut wrapped = Error::transformation_failed(format!(
            "{prefix} \"{}\": {}",
            self.property_path_string(),
            error.message
        ));
        wrapped.code = error.code;
        wrapped.set_invalid_message(invalid.message, invalid.parameters);
        wrapped.with_previous(error)
    }

    /// `modelToNorm($value)`.
    fn model_to_norm(&self, mut value: Value) -> Result<Value, Error> {
        for transformer in self.config.get_model_transformers() {
            value = transformer
                .transform(&value)
                .map_err(|e| self.wrap("Unable to transform data for property path", e))?;
        }
        Ok(value)
    }

    /// `normToModel($value)`.
    fn norm_to_model(&self, mut value: Value) -> Result<Value, Error> {
        for transformer in self.config.get_model_transformers().iter().rev() {
            value = transformer
                .reverse_transform(&value)
                .map_err(|e| self.wrap("Unable to reverse value for property path", e))?;
        }
        Ok(value)
    }

    /// `normToView($value)`.
    fn norm_to_view(&self, mut value: Value) -> Result<Value, Error> {
        let transformers = self.config.get_view_transformers();
        if transformers.is_empty() && !self.config.get_compound() {
            return match value {
                Value::Null
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::String(_) => Ok(Value::from(php::string_cast(&value)?)),
                value => Ok(value),
            };
        }
        for transformer in transformers {
            value = transformer
                .transform(&value)
                .map_err(|e| self.wrap("Unable to transform value for property path", e))?;
        }
        Ok(value)
    }

    /// `viewToNorm($value)`.
    fn view_to_norm(&self, mut value: Value) -> Result<Value, Error> {
        let transformers = self.config.get_view_transformers();
        if transformers.is_empty() {
            return Ok(match value {
                Value::String(s) if s.as_bytes().is_empty() => Value::Null,
                value => value,
            });
        }
        for transformer in transformers.iter().rev() {
            value = transformer
                .reverse_transform(&value)
                .map_err(|e| self.wrap("Unable to reverse value for property path", e))?;
        }
        Ok(value)
    }

    /// Dispatches a form event when it has listeners; the event's data
    /// afterwards.
    fn dispatch(&self, kind: Kind, name: &str, data: Value) -> Result<Value, Error> {
        let dispatcher = self.config.get_event_dispatcher()?;
        if !dispatcher.has_listeners(Some(name)) {
            return Ok(data);
        }
        let mut event = FormEvent::new(kind, self.this()?, data);
        dispatcher
            .dispatch(&mut event, Some(name))
            .map_err(from_throwable)?;
        Ok(event.get_data().clone())
    }

    /// `(bool) $this->config->getOption($name, false)`.
    fn option_is_truthy(&self, name: &str) -> bool {
        self.config.get_option(name, Value::Null).is_truthy()
    }

    /// Submits the children, and takes their values out of `submitted`.
    fn submit_children(&self, submitted: &mut PhpArray, clear_missing: bool) -> Result<(), Error> {
        // The children are iterated live, as an `OrderedHashMap`: a
        // child that a listener removes is skipped, and a child that it
        // adds is submitted too.
        let mut visited: Vec<FormRef> = Vec::new();
        while let Some((name, child)) = self.next_child(&visited) {
            visited.push(Arc::clone(&child));
            let child_data = submitted.get(&key(&name)).cloned();
            if child_data.is_none() && !clear_missing {
                continue;
            }
            let child_data = child_data.unwrap_or_else(|| {
                // Browsers omit unchecked checkboxes: submit their first false value instead
                match child.get_config().get_option("false_values", Value::Null) {
                    Value::Array(false_values) => false_values
                        .get(&Key::Int(0))
                        .cloned()
                        .unwrap_or(Value::Null),
                    _ => Value::Null,
                }
            });
            child.submit(child_data, clear_missing)?;
            submitted.remove(&key(&name));

            if self.state().clicked_button.is_some() {
                continue;
            }
            if child.is_clicked() == Some(true) {
                self.state().clicked_button = Some(child);
                continue;
            }
            if child.has_clicked_button_method()
                && let Some(button) = child.get_clicked_button()
            {
                self.state().clicked_button = Some(button);
            }
        }
        Ok(())
    }

    /// The body of `submit()` inside its `try`: sets the model, norm and
    /// view data it reaches.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the variables of upstream's method"
    )]
    fn submit_data(
        &self,
        submitted: &mut Value,
        clear_missing: bool,
        array_not_allowed: bool,
        data: &mut (Value, Value, Value),
    ) -> Result<(), Error> {
        let failure = self.state().transformation_failure.clone();
        if let Some(failure) = failure {
            return Err(failure);
        }
        *submitted = self.dispatch(
            Kind::PreSubmit,
            form_events::PRE_SUBMIT,
            // A clone: when a listener fails, `$submittedData` keeps the
            // submitted value.
            submitted.clone(),
        )?;

        if array_not_allowed && matches!(submitted, Value::Array(_)) {
            let handler = self.config.get_request_handler()?;
            if !handler.is_file_upload(submitted)? {
                *submitted = Value::Null;
                return Err(Error::transformation_failed(ARRAY_GIVEN));
            }
            if !self.option_is_truthy("allow_file_upload") {
                *submitted = Value::Null;
                return Err(Error::transformation_failed(FILE_UPLOAD_GIVEN));
            }
        }

        let compound = self.config.get_compound();
        if compound {
            if matches!(submitted, Value::Null) {
                *submitted = Value::from(PhpArray::new());
            }
            let Value::Array(mut submitted_array) = submitted.clone() else {
                return Err(Error::transformation_failed(
                    "Compound forms expect an array or NULL on submission.",
                ));
            };
            self.submit_children(&mut submitted_array, clear_missing)?;
            *submitted = Value::from(submitted_array.clone());
            self.state().extra_data = submitted_array;
        }

        if self.state().inherit_data {
            return Ok(());
        }

        let mut view_data = if compound {
            self.state().view_data.clone()
        } else {
            submitted.clone()
        };
        let is_empty = FormUtil::is_empty(&view_data);
        if is_empty {
            let empty_data = self.config.get_empty_data();
            view_data = match empty_data.as_object() {
                Some(object) if object.class().eq_ignore_ascii_case("Closure") => {
                    match crate::callable::Callable::from_value(&empty_data) {
                        Some(closure) => closure.call(&[form_object(&self.this()?), view_data])?,
                        None => empty_data,
                    }
                }
                _ => empty_data,
            };
        }
        data.2 = view_data.clone();

        let children: Vec<FormRef> = self.children().into_iter().map(|(_, c)| c).collect();
        if !children.is_empty()
            && let Some(mapper) = self.config.get_data_mapper()
        {
            mapper.map_forms_to_data(&inherit_data_aware(children), &mut view_data)?;
            data.2 = view_data.clone();
        }

        let norm_data = self.view_to_norm(view_data)?;
        if is_empty
            && self
                .config
                .get_attribute("empty_data_guessed", Value::Null)
                .is_truthy()
        {
            self.state().guessed_norm_data = norm_data.clone();
        }
        let norm_data = self.dispatch(Kind::Submit, form_events::SUBMIT, norm_data)?;
        data.1 = norm_data.clone();
        data.0 = self.norm_to_model(norm_data.clone())?;
        data.2 = self.norm_to_view(norm_data)?;
        Ok(())
    }

    /// The `Form` that `form` is, or that it extends.
    pub(crate) fn of(form: &FormRef) -> Option<&Self> {
        form.as_any()
            .downcast_ref::<Self>()
            .or_else(|| FormFlow::of(form).map(FormFlow::form))
    }

    /// `addRenamed($child, $name, $propertyPath)`: adds back a submitted
    /// child that was removed from this form, under another name and
    /// property path. False when `child` is no `Form`.
    ///
    /// # Errors
    ///
    /// `AlreadySubmittedException` when this form is submitted.
    pub(crate) fn add_renamed(
        &self,
        child: &FormRef,
        name: &str,
        property_path: PropertyPath,
    ) -> Result<bool, Error> {
        let Some(renamed) = Self::of(child) else {
            return Ok(false);
        };
        if self.state().submitted {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "You cannot add children to a submitted form.",
            ));
        }
        {
            let mut state = renamed.state();
            name.clone_into(&mut state.name);
            state.property_path = Some(property_path);
            state.parent = Some(self.this.clone());
        }
        let mut state = self.state();
        match state.children.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = Arc::clone(child),
            None => state.children.push((name.to_owned(), Arc::clone(child))),
        }
        Ok(true)
    }

    /// `hasErrors()`: whether this form or one of its children has an
    /// error, without a list of the errors.
    fn has_errors(&self) -> Result<bool, Error> {
        if !self.state().errors.is_empty() {
            return Ok(true);
        }
        for (_, child) in self.children() {
            let has_errors = if let Some(form) = child.as_any().downcast_ref::<Self>() {
                (!form.state().submitted || !form.is_disabled()) && form.has_errors()?
            } else {
                (!child.is_submitted() || !child.is_valid()?)
                    && child.get_errors(true, true)?.count() != 0
            };
            if has_errors {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `sort($children)`: by descending `priority` view variable, keeping
    /// the order of equal priorities.
    fn sort(children: &mut Vec<(String, FormViewRef)>) {
        let priorities: Vec<Value> = children
            .iter()
            .map(|(_, child)| match child.var("priority") {
                Value::Null => Value::Int(0),
                priority => priority,
            })
            .collect();
        if priorities.iter().all(|p| matches!(p, Value::Int(0))) {
            return;
        }
        let mut indexed: Vec<(usize, (String, FormViewRef))> =
            children.drain(..).enumerate().collect();
        indexed.sort_by(|(a, _), (b, _)| {
            match php2rs_compatibility_tools::value::ops::compare(&priorities[*b], &priorities[*a])
            {
                Ordering::Equal => a.cmp(b),
                order => order,
            }
        });
        children.extend(indexed.into_iter().map(|(_, child)| child));
    }
}

impl FormInterface for Form {
    fn set_parent(&self, parent: Option<&FormRef>) -> Result<(), Error> {
        let mut state = self.state();
        if state.submitted {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "You cannot set the parent of a submitted form.",
            ));
        }
        if parent.is_some() && state.name.is_empty() {
            return Err(Error::new(
                Class::Logic,
                "A form with an empty name cannot have a parent form.",
            ));
        }
        state.parent = parent.map(Arc::downgrade);
        Ok(())
    }

    fn get_parent(&self) -> Option<FormRef> {
        self.state().parent.as_ref().and_then(Weak::upgrade)
    }

    fn add(&self, child: Child, type_: Option<&str>, options: &PhpArray) -> Result<(), Error> {
        if self.state().submitted {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "You cannot add children to a submitted form.",
            ));
        }
        if !self.config.get_compound() {
            return Err(Error::new(
                Class::Logic,
                "You cannot add children to a simple form. Maybe you should set the option \"compound\" to true?",
            ));
        }
        let child = match child {
            Child::Name(name) => {
                let mut options = options.clone();
                options.insert(key("auto_initialize"), Value::Bool(false));
                let data_class = self.config.get_data_class();
                let factory = self.config.get_form_factory()?;
                match (type_, data_class) {
                    (Some(type_), _) => factory.create_named(&name, type_, Value::Null, options)?,
                    (None, None) => factory.create_named(&name, TEXT_TYPE, Value::Null, options)?,
                    (None, Some(class)) => {
                        factory.create_for_property(&class, &name, Value::Null, options)?
                    }
                }
            }
            Child::Form(child) => {
                if child.get_config().get_auto_initialize() {
                    return Err(Error::new(
                        Class::Runtime,
                        format!(
                            "Automatic initialization is only supported on root forms. You should set the \"auto_initialize\" option to false on the field \"{}\".",
                            child.get_name()
                        ),
                    ));
                }
                child
            }
        };

        let name = child.get_name();
        {
            let mut state = self.state();
            match state.children.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = Arc::clone(&child),
                None => state.children.push((name, Arc::clone(&child))),
            }
        }
        child.set_parent(Some(&self.this()?))?;

        let map = {
            let state = self.state();
            !state.lock_set_data && state.default_data_set && !state.inherit_data
        };
        if map {
            let view_data = self.get_view_data()?;
            if let Some(mapper) = self.config.get_data_mapper() {
                mapper.map_data_to_forms(&view_data, &inherit_data_aware([child]))?;
            }
        }
        Ok(())
    }

    fn get(&self, name: &str) -> Result<FormRef, Error> {
        self.state()
            .children
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, child)| Arc::clone(child))
            .ok_or_else(|| {
                Error::new(
                    Class::OutOfBounds,
                    format!("Child \"{name}\" does not exist."),
                )
            })
    }

    fn has(&self, name: &str) -> bool {
        self.state().children.iter().any(|(n, _)| n == name)
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        if self.state().submitted {
            return Err(Error::new(
                Class::AlreadySubmitted,
                "You cannot remove children from a submitted form.",
            ));
        }
        if let Ok(child) = self.get(name) {
            if !child.is_submitted() {
                child.set_parent(None)?;
            }
            self.state().children.retain(|(n, _)| n != name);
        }
        Ok(())
    }

    fn all(&self) -> Vec<(String, FormRef)> {
        self.children()
    }

    fn get_errors(&self, deep: bool, flatten: bool) -> Result<FormErrorIterator, Error> {
        let mut errors: Vec<ErrorItem> = self
            .state()
            .errors
            .iter()
            .cloned()
            .map(ErrorItem::Error)
            .collect();
        if deep {
            for (_, child) in self.children() {
                if child.is_submitted() && child.is_valid()? {
                    continue;
                }
                let iterator = child.get_errors(true, flatten)?;
                if iterator.count() == 0 {
                    continue;
                }
                if flatten {
                    errors.extend(iterator.iter().cloned());
                } else {
                    errors.push(ErrorItem::Iterator(iterator));
                }
            }
        }
        Ok(FormErrorIterator::new(self.this()?, errors))
    }

    fn set_data(&self, model_data: Value) -> Result<(), Error> {
        {
            let state = self.state();
            // If the form is submitted while disabled, it is set to
            // submitted, but the data is not changed. In such cases (i.e.
            // when the form is not initialized yet) don't abort this
            // method.
            if state.submitted && state.default_data_set {
                return Err(Error::new(
                    Class::AlreadySubmitted,
                    "You cannot change the data of a submitted form.",
                ));
            }
            // If the form inherits its parent's data, disallow data setting
            // to prevent merge conflicts.
            if state.inherit_data {
                return Err(Error::new(
                    Class::Runtime,
                    "You cannot change the data of a form inheriting its parent data.",
                ));
            }
        }
        // Don't allow modifications of the configured data if the data is
        // locked.
        if self.config.get_data_locked() && !model_data.identical(&self.config.get_data()) {
            return Ok(());
        }
        let mut model_data = if model_data.as_object().is_some() && !self.config.get_by_reference()
        {
            php::clone_object(&model_data)?
        } else {
            model_data
        };
        {
            let mut state = self.state();
            if state.lock_set_data {
                return Err(Error::new(
                    Class::Runtime,
                    "A cycle was detected. Listeners to the PRE_SET_DATA event must not call setData(). You should call setData() on the FormEvent object instead.",
                ));
            }
            state.lock_set_data = true;
        }

        // Hook to change content of the model data before transformation
        // and mapping children.
        model_data = self.dispatch(Kind::PreSetData, form_events::PRE_SET_DATA, model_data)?;

        // Treat data as strings unless a transformer exists.
        if matches!(
            model_data,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        ) && self.config.get_view_transformers().is_empty()
            && self.config.get_model_transformers().is_empty()
        {
            model_data = Value::from(php::string_cast(&model_data)?);
        }

        // Synchronize representations - must not change the content!
        // Transformation exceptions are not caught on initialization.
        let norm_data = self.model_to_norm(model_data.clone())?;
        let view_data = self.norm_to_view(norm_data.clone())?;

        // Validate if view data matches data class (unless empty).
        if !FormUtil::is_empty(&view_data)
            && let Some(data_class) = self.config.get_data_class()
            && !php::instance_of(&view_data, &data_class)
        {
            let actual_type = view_data.debug_type();
            return Err(Error::new(
                Class::Logic,
                format!(
                    "The form's view data is expected to be a \"{data_class}\", but it is a \"{actual_type}\". You can avoid this error by setting the \"data_class\" option to null or by adding a view transformer that transforms \"{actual_type}\" to an instance of \"{data_class}\"."
                ),
            ));
        }

        let children = {
            let mut state = self.state();
            state.model_data = model_data.clone();
            state.norm_data = norm_data;
            state.view_data = view_data.clone();
            state.default_data_set = true;
            state.lock_set_data = false;
            state.children.clone()
        };

        // Compound forms don't need to invoke this method if they don't
        // have children.
        if !children.is_empty()
            && let Some(mapper) = self.config.get_data_mapper()
        {
            // Update child forms from the data (unless their config data
            // is locked).
            mapper.map_data_to_forms(
                &view_data,
                &inherit_data_aware(children.into_iter().map(|(_, c)| c)),
            )?;
        }

        self.dispatch(Kind::PostSetData, form_events::POST_SET_DATA, model_data)?;
        Ok(())
    }

    fn get_data(&self) -> Result<Value, Error> {
        if self.state().inherit_data {
            return self.inherited(|parent| parent.get_data());
        }
        self.ensure_default_data(
            "getData",
            " You should call getData() on the FormEvent object instead.",
        )?;
        Ok(self.state().model_data.clone())
    }

    fn get_norm_data(&self) -> Result<Value, Error> {
        if self.state().inherit_data {
            return self.inherited(|parent| parent.get_norm_data());
        }
        self.ensure_default_data("getNormData", "")?;
        Ok(self.state().norm_data.clone())
    }

    fn get_view_data(&self) -> Result<Value, Error> {
        if self.state().inherit_data {
            return self.inherited(|parent| parent.get_view_data());
        }
        self.ensure_default_data("getViewData", "")?;
        Ok(self.state().view_data.clone())
    }

    fn get_extra_data(&self) -> PhpArray {
        self.state().extra_data.clone()
    }

    fn get_config(&self) -> FormConfigRef {
        Arc::clone(&self.config)
    }

    fn is_submitted(&self) -> bool {
        self.state().submitted
    }

    fn get_name(&self) -> String {
        self.state().name.clone()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        let cached = self.state().property_path.clone();
        if let Some(path) = cached {
            return Some(path);
        }
        if let Some(path) = self.config.get_property_path() {
            self.state().property_path = Some(path.clone());
            return Some(path);
        }
        let name = self.get_name();
        if name.is_empty() {
            return None;
        }
        let mut parent = self.get_parent();
        while let Some(form) = &parent {
            if !form.get_config().get_inherit_data() {
                break;
            }
            parent = form.get_parent();
        }
        let path = if parent.is_some_and(|p| p.get_config().get_data_class().is_none()) {
            PropertyPath::new(&format!("[{name}]"))
        } else {
            PropertyPath::new(&name)
        }
        .ok()?;
        self.state().property_path = Some(path.clone());
        Some(path)
    }

    fn add_error(&self, error: FormErrorRef) -> Result<(), Error> {
        if !error.has_origin() {
            error.set_origin(&self.this()?)?;
        }
        match self.get_parent() {
            Some(parent) if self.config.get_error_bubbling() => parent.add_error(error)?,
            _ => self.state().errors.push(error),
        }
        Ok(())
    }

    fn is_valid(&self) -> Result<bool, Error> {
        if !self.state().submitted {
            return Err(Error::new(
                Class::Logic,
                "Cannot check if an unsubmitted form is valid. Call Form::isSubmitted() and ensure that it's true before calling Form::isValid().",
            ));
        }
        if self.is_disabled() {
            return Ok(true);
        }
        Ok(!self.has_errors()?)
    }

    fn is_required(&self) -> bool {
        match self.get_parent() {
            Some(parent) if !parent.is_required() => false,
            _ => self.config.get_required(),
        }
    }

    fn is_disabled(&self) -> bool {
        match self.get_parent() {
            Some(parent) if parent.is_disabled() => true,
            _ => self.config.get_disabled(),
        }
    }

    fn is_empty(&self) -> Result<bool, Error> {
        for (_, child) in self.children() {
            if !child.is_empty()? {
                return Ok(false);
            }
        }
        let model_data = {
            let state = self.state();
            // a guessed "empty_data" stands for null in a property that refuses it, the field was still left empty
            if !state.guessed_norm_data.is_null()
                && state.guessed_norm_data.identical(&state.norm_data)
            {
                return Ok(true);
            }
            state.model_data.clone()
        };
        if let Some(callback) = self.config.get_is_empty_callback()? {
            return Ok(callback.call(&[model_data])?.is_truthy());
        }
        Ok(FormUtil::is_empty(&model_data) || php::is_empty_collection(&model_data)?)
    }

    fn is_synchronized(&self) -> bool {
        self.state().transformation_failure.is_none()
    }

    fn get_transformation_failure(&self) -> Option<Error> {
        self.state().transformation_failure.clone()
    }

    fn initialize(&self) -> Result<(), Error> {
        if self.state().parent.is_some() {
            return Err(Error::new(
                Class::Runtime,
                "Only root forms should be initialized.",
            ));
        }
        // Guarantee that the *_SET_DATA events have been triggered once
        // the form is initialized. This makes sure that dynamically added
        // or removed fields are already visible after initialization.
        if !self.state().default_data_set {
            self.set_data(self.config.get_data())?;
        }
        Ok(())
    }

    fn handle_request(&self, request: &Value) -> Result<(), Error> {
        self.config
            .get_request_handler()?
            .handle_request(&self.this()?, request)
    }

    fn submit(&self, submitted_data: Value, clear_missing: bool) -> Result<(), Error> {
        {
            let mut state = self.state();
            if state.submitted {
                return Err(Error::new(
                    Class::AlreadySubmitted,
                    "A form can only be submitted once.",
                ));
            }
            // Initialize errors in the very beginning so we're sure they
            // are collectable during submission only.
            state.errors.clear();
        }

        // Obviously, a disabled form should not change its data upon
        // submission.
        if self.is_disabled() {
            self.state().submitted = true;
            return Ok(());
        }

        // The data must be initialized if it was not initialized yet.
        // This is necessary to guarantee that the *_SET_DATA listeners
        // are always invoked before submit() takes place.
        if !self.state().default_data_set {
            self.set_data(self.config.get_data())?;
        }

        let mut array_not_allowed = false;

        // Treat false as NULL to support binding false to checkboxes.
        // Don't convert NULL to a string here in order to determine later
        // whether an empty value has been submitted or whether no value
        // has been submitted at all. This is important for processing
        // checkboxes and radio buttons with empty values.
        let mut submitted = match submitted_data {
            Value::Bool(false) => Value::Null,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                Value::from(php::string_cast(&submitted_data)?)
            }
            data if self.config.get_request_handler()?.is_file_upload(&data)? => {
                if self.option_is_truthy("allow_file_upload") {
                    data
                } else {
                    self.state().transformation_failure =
                        Some(Error::transformation_failed(FILE_UPLOAD_GIVEN));
                    Value::Null
                }
            }
            Value::Array(array)
                if !self.config.get_compound() && !self.option_is_truthy("multiple") =>
            {
                if self.option_is_truthy("allow_array_submission") {
                    // The failure is reported after PRE_SUBMIT so that listeners
                    // get a chance to turn the array into data the form accepts.
                    array_not_allowed = true;
                    Value::Array(array)
                } else {
                    self.state().transformation_failure =
                        Some(Error::transformation_failed(ARRAY_GIVEN));
                    Value::Null
                }
            }
            data => data,
        };

        let mut data = (Value::Null, Value::Null, Value::Null);
        if let Err(error) =
            self.submit_data(&mut submitted, clear_missing, array_not_allowed, &mut data)
        {
            if !error.is_a(TRANSFORMATION_FAILED) {
                return Err(error);
            }
            let inherit_data = {
                let mut state = self.state();
                state.transformation_failure = Some(error);
                state.inherit_data
            };
            // If $viewData was not yet set, set it to $submittedData so
            // that the erroneous data is accessible on the form.
            // Forms that inherit data never set any data, because the
            // getters forward to the parent form's getters anyway.
            if matches!(data.2, Value::Null) && !inherit_data {
                data.2 = submitted;
            }
        }

        let view_data = {
            let mut state = self.state();
            state.submitted = true;
            state.model_data = data.0;
            state.norm_data = data.1;
            state.view_data = data.2;
            state.view_data.clone()
        };

        self.dispatch(Kind::PostSubmit, form_events::POST_SUBMIT, view_data)?;
        Ok(())
    }

    #[expect(
        clippy::expect_used,
        reason = "Form::new is the only constructor and returns the Arc that `this` points to"
    )]
    fn get_root(&self) -> FormRef {
        match self.get_parent() {
            Some(parent) => parent.get_root(),
            None => self.this.upgrade().expect("a form lives in its Arc"),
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

        for (name, child) in self.children() {
            let child_view = child.create_view(Some(&view))?;
            view.set_child(&name, child_view);
        }

        let mut children = view.children();
        Self::sort(&mut children);
        view.set_children(children);

        type_.finish_view(&view, &this, &options)?;
        Ok(view)
    }

    fn clear_errors(&self, deep: bool) -> bool {
        self.state().errors.clear();
        if deep {
            for (_, child) in self.children() {
                child.clear_errors(true);
            }
        }
        true
    }

    fn get_clicked_button(&self) -> Option<FormRef> {
        let clicked = self.state().clicked_button.clone();
        if let Some(button) = clicked {
            return Some(button);
        }
        self.get_parent()
            .filter(|parent| parent.has_clicked_button_method())
            .and_then(|parent| parent.get_clicked_button())
    }

    fn has_clicked_button_method(&self) -> bool {
        true
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Form"
    }

    fn php_clone(&self) -> FormRef {
        // `__clone()`: the children are cloned too.
        Arc::new_cyclic(|this: &Weak<Self>| self.clone_with_this(this.clone()))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
