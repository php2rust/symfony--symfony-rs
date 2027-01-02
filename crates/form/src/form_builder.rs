//! Port of Symfony\Component\Form\FormBuilder.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormBuilder.php

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher::{EventSubscriber, Listener};
use symfony_property_access::PropertyPath;

use crate::callable::Callable;
use crate::data_mapper_interface::DataMapperRef;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::{Class, Error};
use crate::form::Form;
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface, FormBuilderRef};
use crate::form_config_builder::{FormConfigBuilder, extends_config_builder};
use crate::form_config_interface::{
    DispatcherRef, FormConfigBuilderInterface, FormConfigInterface, FormConfigRef,
};
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::{Child, FormRef};
use crate::request_handler_interface::RequestHandlerRef;
use crate::resolved_form_type_interface::ResolvedFormTypeRef;

/// The message once the builder is locked.
const LOCKED: &str = "FormBuilder methods cannot be accessed anymore once the builder is turned into a FormConfigInterface instance.";

/// `TextType::class`.
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";

/// `$children` (`null` for a child not resolved yet) and
/// `$unresolvedChildren`, in insertion order.
#[derive(Default, Clone)]
struct Children {
    children: Vec<(String, Option<FormBuilderRef>)>,
    unresolved: Vec<(String, Option<String>, PhpArray)>,
}

impl Children {
    /// `$this->children[$name] = $child`.
    fn set(&mut self, name: &str, child: Option<FormBuilderRef>) {
        match self.children.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = child,
            None => self.children.push((name.to_owned(), child)),
        }
    }

    /// `unset($this->unresolvedChildren[$name])`, returning it.
    fn take_unresolved(&mut self, name: &str) -> Option<(Option<String>, PhpArray)> {
        let index = self.unresolved.iter().position(|(n, _, _)| n == name)?;
        let (_, type_, options) = self.unresolved.remove(index);
        Some((type_, options))
    }
}

/// `FormBuilder`: a `FormConfigBuilder` with children.
pub struct FormBuilder {
    config: FormConfigBuilder,
    children: Mutex<Children>,
    /// The builder as its form type shares it.
    shared: OnceLock<Weak<dyn FormBuilderInterface>>,
}

impl std::fmt::Debug for FormBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormBuilder")
            .field("name", &self.config.get_name())
            .finish_non_exhaustive()
    }
}

impl FormBuilder {
    /// `new FormBuilder($name, $dataClass, $dispatcher, $factory,
    /// $options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an invalid name or an unknown data
    /// class.
    pub fn new(
        name: Option<&str>,
        data_class: Option<&str>,
        dispatcher: DispatcherRef,
        factory: FormFactoryRef,
        options: PhpArray,
    ) -> Result<Arc<Self>, Error> {
        let config = FormConfigBuilder::new(name, data_class, dispatcher, options)?;
        config.set_form_factory(factory)?;
        Ok(Arc::new(Self {
            config,
            children: Mutex::default(),
            shared: OnceLock::new(),
        }))
    }

    fn children(&self) -> MutexGuard<'_, Children> {
        self.children.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn check_unlocked(&self) -> Result<(), Error> {
        if self.config.is_locked() {
            return Err(Error::new(Class::BadMethodCall, LOCKED));
        }
        Ok(())
    }

    /// `$this->children` and `$this->unresolvedChildren` of a builder (or
    /// of the copy `getFormConfig()` returns): the names, with `true` for
    /// the resolved ones.
    pub fn child_names(&self) -> (Vec<(String, bool)>, Vec<String>) {
        let children = self.children();
        (
            children
                .children
                .iter()
                .map(|(name, child)| (name.clone(), child.is_some()))
                .collect(),
            children
                .unresolved
                .iter()
                .map(|(name, _, _)| name.clone())
                .collect(),
        )
    }

    /// `resolveChild($name)`.
    fn resolve_child(
        &self,
        name: &str,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let child = self.create(name, type_, options)?;
        self.children().set(name, Some(Arc::clone(&child)));
        Ok(child)
    }

    /// `resolveChildren()`.
    fn resolve_children(&self) -> Result<(), Error> {
        let unresolved = std::mem::take(&mut self.children().unresolved);
        for (name, type_, options) in unresolved {
            let child = self.create(&name, type_.as_deref(), options)?;
            self.children().set(&name, Some(child));
        }
        Ok(())
    }
}

extends_config_builder!(FormBuilder, config);

/// The setters: `FormConfigBuilder`'s, on the builder.
macro_rules! setters {
    ($($method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            fn $method(&self, $($arg: $ty),*) -> Result<(), $crate::exception::Error> {
                self.config.$method($($arg),*)
            }
        )*
    };
}

pub(crate) use setters;

impl FormConfigBuilderInterface for FormBuilder {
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

    /// `getFormConfig()`: a locked copy without children.
    fn get_form_config(&self) -> Result<FormConfigRef, Error> {
        Ok(Arc::new(Self {
            config: self.config.locked_copy()?,
            children: Mutex::default(),
            shared: OnceLock::new(),
        }))
    }
}

impl FormBuilderInterface for FormBuilder {
    fn add(
        &self,
        child: BuilderChild,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<&dyn FormBuilderInterface, Error> {
        self.check_unlocked()?;
        let mut children = self.children();
        match child {
            BuilderChild::Builder(child) => {
                let name = child.get_name();
                children.set(&name, Some(child));
                children.take_unresolved(&name);
            }
            BuilderChild::Name(name) => {
                children.set(&name, None);
                match children.unresolved.iter_mut().find(|(n, _, _)| *n == name) {
                    Some(entry) => {
                        entry.1 = type_.map(str::to_owned);
                        entry.2 = options;
                    }
                    None => children
                        .unresolved
                        .push((name, type_.map(str::to_owned), options)),
                }
            }
        }
        Ok(self)
    }

    fn create(
        &self,
        name: &str,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        self.check_unlocked()?;
        let data_class = self.config.get_data_class();
        let factory = self.config.get_form_factory()?;
        match (type_, data_class) {
            (Some(type_), _) => factory.create_named_builder(name, type_, Value::Null, options),
            (None, None) => factory.create_named_builder(name, TEXT_TYPE, Value::Null, options),
            (None, Some(class)) => {
                factory.create_builder_for_property(&class, name, Value::Null, options)
            }
        }
    }

    fn get(&self, name: &str) -> Result<FormBuilderRef, Error> {
        self.check_unlocked()?;
        let unresolved = self.children().take_unresolved(name);
        if let Some((type_, options)) = unresolved {
            return self.resolve_child(name, type_.as_deref(), options);
        }
        let child = self
            .children()
            .children
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, child)| child.clone());
        child.ok_or_else(|| {
            Error::new(
                Class::InvalidArgument,
                format!("The child with the name \"{name}\" does not exist."),
            )
        })
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        self.check_unlocked()?;
        let mut children = self.children();
        children.take_unresolved(name);
        children.children.retain(|(n, _)| n != name);
        Ok(())
    }

    fn has(&self, name: &str) -> Result<bool, Error> {
        self.check_unlocked()?;
        let children = self.children();
        Ok(children.unresolved.iter().any(|(n, _, _)| n == name)
            || children
                .children
                .iter()
                .any(|(n, child)| n == name && child.is_some()))
    }

    fn all(&self) -> Result<Vec<(String, FormBuilderRef)>, Error> {
        self.check_unlocked()?;
        self.resolve_children()?;
        Ok(self
            .children()
            .children
            .iter()
            .filter_map(|(name, child)| child.clone().map(|child| (name.clone(), child)))
            .collect())
    }

    fn count(&self) -> Result<usize, Error> {
        self.check_unlocked()?;
        Ok(self.children().children.len())
    }

    fn get_form(&self) -> Result<FormRef, Error> {
        self.check_unlocked()?;
        self.resolve_children()?;
        let form: FormRef = Form::new(self.get_form_config()?)?;
        let children = self.children().children.clone();
        for (_, child) in children {
            if let Some(child) = child {
                child.set_auto_initialize(false)?;
                let child = child.get_form()?;
                form.add(Child::Form(child), None, &PhpArray::new())?;
            }
        }
        if self.config.get_auto_initialize() {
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
