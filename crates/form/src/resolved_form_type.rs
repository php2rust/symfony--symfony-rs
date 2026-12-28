//! Port of Symfony\Component\Form\ResolvedFormType.php.
//!
//! Form flow builders are not ported yet: a flow type gets a
//! `FormBuilder`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ResolvedFormType.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::EventDispatcher;
use symfony_options_resolver::OptionsResolver;

use crate::button_builder::ButtonBuilder;
use crate::exception::Error;
use crate::flow::form_flow_builder::FormFlowBuilder;
use crate::form_builder::FormBuilder;
use crate::form_builder_interface::{FormBuilderInterface, FormBuilderRef};
use crate::form_factory_interface::FormFactoryRef;
use crate::form_interface::FormRef;
use crate::form_type_extension_interface::FormTypeExtensionRef;
use crate::form_type_interface::FormTypeRef;
use crate::form_view::{FormView, FormViewRef};
use crate::resolved_form_type_interface::{ResolvedFormTypeInterface, ResolvedFormTypeRef};

/// `ResolvedFormType`: a form type with its parent and type extensions.
pub struct ResolvedFormType {
    this: Weak<Self>,
    inner_type: FormTypeRef,
    type_extensions: Vec<FormTypeExtensionRef>,
    parent: Option<ResolvedFormTypeRef>,
    options_resolver: Mutex<Option<OptionsResolver>>,
}

impl std::fmt::Debug for ResolvedFormType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedFormType")
            .field("inner_type", &self.inner_type.class())
            .finish_non_exhaustive()
    }
}

/// An options-resolver error as this component's error.
fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

impl ResolvedFormType {
    /// `new ResolvedFormType($innerType, $typeExtensions, $parent)`.
    pub fn new(
        inner_type: FormTypeRef,
        type_extensions: Vec<FormTypeExtensionRef>,
        parent: Option<ResolvedFormTypeRef>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            inner_type,
            type_extensions,
            parent,
            options_resolver: Mutex::new(None),
        })
    }

    /// `newBuilder($name, $dataClass, $factory, $options)`.
    ///
    /// # Errors
    ///
    /// What creating the builder throws.
    pub fn new_builder(
        &self,
        name: &str,
        data_class: Option<&str>,
        factory: &FormFactoryRef,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        if self.inner_type.is_button_type() {
            return Ok(Arc::new(ButtonBuilder::new(Some(name), options)?));
        }
        if self.inner_type.is_submit_button_type() {
            return Ok(Arc::new(ButtonBuilder::submit(Some(name), options)?));
        }
        if self.inner_type.is_button_flow_type() {
            return Ok(Arc::new(ButtonBuilder::flow(Some(name), options)?));
        }
        if self.inner_type.is_flow_type() {
            return Ok(FormFlowBuilder::new(
                Some(name),
                data_class,
                Arc::new(EventDispatcher::new()),
                Arc::clone(factory),
                options,
            )?);
        }
        Ok(FormBuilder::new(
            Some(name),
            data_class,
            Arc::new(EventDispatcher::new()),
            Arc::clone(factory),
            options,
        )?)
    }

    /// `newView($parent)`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn new_view(&self, parent: Option<&FormViewRef>) -> FormViewRef {
        FormView::new(parent)
    }
}

impl ResolvedFormTypeInterface for ResolvedFormType {
    fn get_block_prefix(&self) -> String {
        self.inner_type.get_block_prefix()
    }

    fn get_parent(&self) -> Option<ResolvedFormTypeRef> {
        self.parent.clone()
    }

    fn get_inner_type(&self) -> FormTypeRef {
        Arc::clone(&self.inner_type)
    }

    fn get_type_extensions(&self) -> Vec<FormTypeExtensionRef> {
        self.type_extensions.clone()
    }

    fn create_builder(
        &self,
        factory: &FormFactoryRef,
        name: &str,
        options: &PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        let options = self.get_options_resolver()?.resolve(options).map_err(|e| {
            // Only an options-resolver `ExceptionInterface` is wrapped: an
            // exception that a closure throws passes through.
            if !e.class().is_exception_interface() {
                return resolver_error(&e);
            }
            let mut thrown = Thrown::new(
                e.class().name(),
                format!(
                    "An error has occurred resolving the options of the form \"{}\": {}",
                    self.inner_type.class(),
                    e.message().to_string_lossy()
                ),
                0,
            );
            thrown.previous = Some(Box::new(resolver_error(&e).to_thrown()));
            Error::php(thrown)
        })?;
        let data_class = match options.get(&Key::from_bytes(b"data_class")) {
            Some(Value::String(class)) => Some(class.to_string_lossy().into_owned()),
            _ => None,
        };
        let builder = self.new_builder(name, data_class.as_deref(), factory, options)?;
        if let Some(this) = self.this.upgrade() {
            builder.set_type(this)?;
        }
        Ok(builder)
    }

    fn create_view(
        &self,
        _form: &FormRef,
        parent: Option<&FormViewRef>,
    ) -> Result<FormViewRef, Error> {
        Ok(self.new_view(parent))
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if let Some(parent) = &self.parent {
            parent.build_form(builder, options)?;
        }
        self.inner_type.build_form(builder, options)?;
        for extension in &self.type_extensions {
            extension.build_form(builder, options)?;
        }
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if let Some(parent) = &self.parent {
            parent.build_view(view, form, options)?;
        }
        self.inner_type.build_view(view, form, options)?;
        for extension in &self.type_extensions {
            extension.build_view(view, form, options)?;
        }
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if let Some(parent) = &self.parent {
            parent.finish_view(view, form, options)?;
        }
        self.inner_type.finish_view(view, form, options)?;
        for extension in &self.type_extensions {
            extension.finish_view(view, form, options)?;
        }
        Ok(())
    }

    fn get_options_resolver(&self) -> Result<OptionsResolver, Error> {
        if let Some(resolver) = self
            .options_resolver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            return Ok(resolver.handle());
        }
        let resolver = match &self.parent {
            Some(parent) => parent.get_options_resolver()?.php_clone(),
            None => OptionsResolver::new(),
        };
        self.inner_type.configure_options(&resolver)?;
        for extension in &self.type_extensions {
            extension.configure_options(&resolver)?;
        }
        let mut stored = self
            .options_resolver
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(stored.get_or_insert(resolver).handle())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
