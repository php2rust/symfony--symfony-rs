//! Test doubles for PHPUnit's `createMock()` and `createStub()`.
//!
//! Upstream: none

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_form::FormViewRef;
use php2rs_rustfony_form::exception::{Class, Error};
use php2rs_rustfony_form::form_builder_interface::{FormBuilderInterface, FormBuilderRef};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::FormRef;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionRef;
use php2rs_rustfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use php2rs_rustfony_form::resolved_form_type_interface::{
    ResolvedFormTypeInterface, ResolvedFormTypeRef,
};
use symfony_options_resolver::OptionsResolver;

/// The inner type of [`MockType`].
#[derive(Debug)]
struct MockInnerType;

impl FormTypeInterface for MockInnerType {
    fn class(&self) -> &'static str {
        "Mock_FormTypeInterface"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A `createMock(ResolvedFormTypeInterface::class)` whose `createView()`
/// returns a fixed view and records its arguments.
pub struct MockType {
    view: FormViewRef,
    calls: Mutex<Vec<(FormRef, Option<FormViewRef>)>>,
    build_view_calls: Mutex<Vec<BuildViewCall>>,
}

/// The arguments of a call to `buildView()`, and the view's children at
/// the time of the call.
#[derive(Clone)]
pub struct BuildViewCall {
    pub view: FormViewRef,
    pub form: FormRef,
    pub options: PhpArray,
    pub children: Vec<(String, FormViewRef)>,
}

impl MockType {
    pub fn new(view: &FormViewRef) -> Arc<Self> {
        Arc::new(Self {
            view: Arc::clone(view),
            calls: Mutex::new(Vec::new()),
            build_view_calls: Mutex::new(Vec::new()),
        })
    }

    /// The calls to `buildView()`.
    pub fn build_view_calls(&self) -> Vec<BuildViewCall> {
        self.build_view_calls
            .lock()
            .map_or_default(|calls| calls.clone())
    }

    /// The arguments of the calls to `createView()`.
    pub fn calls(&self) -> Vec<(FormRef, Option<FormViewRef>)> {
        self.calls.lock().map_or_default(|calls| calls.clone())
    }
}

impl ResolvedFormTypeInterface for MockType {
    fn get_block_prefix(&self) -> String {
        String::new()
    }

    fn get_parent(&self) -> Option<ResolvedFormTypeRef> {
        None
    }

    fn get_inner_type(&self) -> FormTypeRef {
        Arc::new(MockInnerType)
    }

    fn get_type_extensions(&self) -> Vec<FormTypeExtensionRef> {
        Vec::new()
    }

    fn create_builder(
        &self,
        _factory: &FormFactoryRef,
        _name: &str,
        _options: &PhpArray,
    ) -> Result<FormBuilderRef, Error> {
        Err(Error::new(
            Class::BadMethodCall,
            "createBuilder() is not mocked.",
        ))
    }

    fn create_view(
        &self,
        form: &FormRef,
        parent: Option<&FormViewRef>,
    ) -> Result<FormViewRef, Error> {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push((Arc::clone(form), parent.cloned()));
        }
        Ok(Arc::clone(&self.view))
    }

    fn build_form(
        &self,
        _builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if let Ok(mut calls) = self.build_view_calls.lock() {
            calls.push(BuildViewCall {
                view: Arc::clone(view),
                form: Arc::clone(form),
                options: options.clone(),
                children: view.children(),
            });
        }
        Ok(())
    }

    fn finish_view(
        &self,
        _view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn get_options_resolver(&self) -> Result<OptionsResolver, Error> {
        Ok(OptionsResolver::new())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
