//! Port of ResolvedFormTypeTest.php.
//!
//! Upstream: symfony/form Tests/ResolvedFormTypeTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::FormRef;
use php2rs_rustfony_form::form_type_extension_interface::{
    FormTypeExtensionInterface, FormTypeExtensionRef,
};
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use php2rs_rustfony_form::resolved_form_type::ResolvedFormType;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::resolved_form_type_interface::{
    ResolvedFormTypeInterface, ResolvedFormTypeRef,
};
use php2rs_rustfony_form::{FormBuilder, FormFactory, FormRegistry, FormView, FormViewRef};
use symfony_event_dispatcher::EventDispatcher;
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as ResolverError;

use crate::common::{assert_exception, assert_same};

/// `FormType::class`.
const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

/// An options resolver error as a form error.
fn resolver_error(error: &ResolverError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `$this->calls`: `[method => [object, ...]]`, each object by its label.
type Calls = Arc<Mutex<Vec<(&'static str, &'static str)>>>;

/// `UsageTrackingTrait`: records the calls of `buildForm()`,
/// `buildView()` and `finishView()`.
fn track(calls: &Calls, method: &'static str, label: &'static str) {
    if let Ok(mut calls) = calls.lock() {
        calls.push((method, label));
    }
}

/// `$this->calls[$method]`.
fn calls_of(calls: &Calls, method: &str) -> Vec<&'static str> {
    calls.lock().map_or_default(|calls| {
        calls
            .iter()
            .filter(|(m, _)| *m == method)
            .map(|(_, label)| *label)
            .collect()
    })
}

/// `UsageTrackingFormType` and `UsageTrackingParentFormType`.
struct UsageTrackingFormType {
    calls: Calls,
    parent: bool,
}

impl FormTypeInterface for UsageTrackingFormType {
    fn class(&self) -> &'static str {
        if self.parent {
            "Symfony\\Component\\Form\\Tests\\UsageTrackingParentFormType"
        } else {
            "Symfony\\Component\\Form\\Tests\\UsageTrackingFormType"
        }
    }

    fn get_parent(&self) -> Option<String> {
        (!self.parent)
            .then(|| "Symfony\\Component\\Form\\Tests\\UsageTrackingParentFormType".to_owned())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let result = if self.parent {
            resolver.set_default("a", "a_default").map(drop)
        } else {
            resolver
                .set_default("b", "b_default")
                .and_then(|r| r.set_defined("data_class"))
                .and_then(|r| r.set_required("foo"))
                .map(drop)
        };
        result.map_err(|e| resolver_error(&e))
    }

    fn build_form(
        &self,
        _builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        track(&self.calls, "buildForm", self.label());
        Ok(())
    }

    fn build_view(
        &self,
        _view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        track(&self.calls, "buildView", self.label());
        Ok(())
    }

    fn finish_view(
        &self,
        _view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        track(&self.calls, "finishView", self.label());
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl UsageTrackingFormType {
    fn label(&self) -> &'static str {
        if self.parent { "parentType" } else { "type" }
    }
}

/// `UsageTrackingFormTypeExtension`.
struct UsageTrackingFormTypeExtension {
    calls: Calls,
    label: &'static str,
    default_options: PhpArray,
}

impl FormTypeExtensionInterface for UsageTrackingFormTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![FORM_TYPE.to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults_array(&self.default_options)
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn build_form(
        &self,
        _builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        track(&self.calls, "buildForm", self.label);
        Ok(())
    }

    fn build_view(
        &self,
        _view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        track(&self.calls, "buildView", self.label);
        Ok(())
    }

    fn finish_view(
        &self,
        _view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        track(&self.calls, "finishView", self.label);
        Ok(())
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\UsageTrackingFormTypeExtension"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `setUp()`.
struct Setup {
    calls: Calls,
    resolved_type: Arc<ResolvedFormType>,
    form_factory: FormFactoryRef,
}

fn set_up() -> Setup {
    let calls = Calls::default();
    let parent_type = Arc::new(UsageTrackingFormType {
        calls: Arc::clone(&calls),
        parent: true,
    });
    let type_ = Arc::new(UsageTrackingFormType {
        calls: Arc::clone(&calls),
        parent: false,
    });
    let extension = |label, default_options| -> FormTypeExtensionRef {
        Arc::new(UsageTrackingFormTypeExtension {
            calls: Arc::clone(&calls),
            label,
            default_options,
        })
    };
    let extension1 = extension("extension1", arr!["c" => "c_default"]);
    let extension2 = extension("extension2", arr!["d" => "d_default"]);
    let parent_resolved_type = ResolvedFormType::new(parent_type, Vec::new(), None);
    let resolved_type = ResolvedFormType::new(
        type_,
        vec![extension1, extension2],
        Some(parent_resolved_type as ResolvedFormTypeRef),
    );
    let form_factory = FormFactory::new(Arc::new(FormRegistry::new(
        Vec::new(),
        Arc::new(ResolvedFormTypeFactory),
    )));
    Setup {
        calls,
        resolved_type,
        form_factory,
    }
}

/// The two types are the same object.
fn same_type(expected: &Arc<ResolvedFormType>, actual: &ResolvedFormTypeRef) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(expected), Arc::as_ptr(actual))
}

#[test]
fn testGetOptionsResolver() -> Result<(), Error> {
    let setup = set_up();
    let given_options = arr!["a" => "a_custom", "c" => "c_custom", "foo" => "bar"];
    let resolved_options = arr![
        "a" => "a_custom",
        "b" => "b_default",
        "c" => "c_custom",
        "d" => "d_default",
        "foo" => "bar",
    ];

    let resolver = setup.resolved_type.get_options_resolver()?;

    crate::common::assert_equals(
        &Value::from(resolved_options),
        &Value::from(
            resolver
                .resolve(&given_options)
                .map_err(|e| resolver_error(&e))?,
        ),
    );
    Ok(())
}

#[test]
fn testCreateBuilder() -> Result<(), Error> {
    let setup = set_up();
    let given_options = arr!["a" => "a_custom", "c" => "c_custom", "foo" => "bar"];
    let resolved_options = arr![
        "b" => "b_default",
        "d" => "d_default",
        "a" => "a_custom",
        "c" => "c_custom",
        "foo" => "bar",
    ];

    let builder =
        setup
            .resolved_type
            .create_builder(&setup.form_factory, "name", &given_options)?;

    assert!(same_type(&setup.resolved_type, &builder.get_type()?));
    assert_same(&resolved_options, &builder.get_options());
    assert!(builder.get_data_class().is_none());
    Ok(())
}

#[test]
fn testCreateBuilderWithDataClassOption() -> Result<(), Error> {
    let setup = set_up();
    let resolved_options = arr![
        "a" => "a_default",
        "b" => "b_default",
        "c" => "c_default",
        "d" => "d_default",
        "data_class" => "stdClass",
        "foo" => "bar",
    ];

    let builder = setup.resolved_type.create_builder(
        &setup.form_factory,
        "name",
        &arr!["data_class" => "stdClass", "foo" => "bar"],
    )?;

    assert!(same_type(&setup.resolved_type, &builder.get_type()?));
    assert_same(&resolved_options, &builder.get_options());
    assert_eq!(Some("stdClass"), builder.get_data_class().as_deref());
    Ok(())
}

#[test]
fn testFailsCreateBuilderOnInvalidFormOptionsResolution() {
    let setup = set_up();
    let result = setup
        .resolved_type
        .create_builder(&setup.form_factory, "name", &PhpArray::new())
        .map(drop);
    assert_eq!(
        Some(
            "An error has occurred resolving the options of the form \"Symfony\\Component\\Form\\Tests\\UsageTrackingFormType\": The required option \"foo\" is missing."
        ),
        result.as_ref().err().map(|e| e.message.as_str())
    );
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\MissingOptionsException",
        result,
    );
}

#[test]
fn testBuildForm() -> Result<(), Error> {
    let setup = set_up();
    let builder = FormBuilder::new(
        None,
        None,
        Arc::new(EventDispatcher::new()),
        Arc::clone(&setup.form_factory),
        PhpArray::new(),
    )?;
    setup
        .resolved_type
        .build_form(&*builder, &PhpArray::new())?;

    assert_eq!(
        vec!["parentType", "type", "extension1", "extension2"],
        calls_of(&setup.calls, "buildForm")
    );
    Ok(())
}

impl Setup {
    /// `$this->formFactory->create()`.
    fn create_form(&self) -> Result<FormRef, Error> {
        self.form_factory
            .create(FORM_TYPE, Value::Null, PhpArray::new())
    }
}

#[test]
fn testCreateView() -> Result<(), Error> {
    let setup = set_up();
    let view = setup
        .resolved_type
        .create_view(&setup.create_form()?, None)?;

    assert!(view.parent().is_none());
    Ok(())
}

#[test]
fn testCreateViewWithParent() -> Result<(), Error> {
    let setup = set_up();
    let parent_view = FormView::new(None);

    let view = setup
        .resolved_type
        .create_view(&setup.create_form()?, Some(&parent_view))?;

    assert!(
        view.parent()
            .is_some_and(|parent| Arc::ptr_eq(&parent_view, &parent))
    );
    Ok(())
}

#[test]
fn testBuildView() -> Result<(), Error> {
    let setup = set_up();
    setup.resolved_type.build_view(
        &FormView::new(None),
        &setup.create_form()?,
        &PhpArray::new(),
    )?;

    assert_eq!(
        vec!["parentType", "type", "extension1", "extension2"],
        calls_of(&setup.calls, "buildView")
    );
    Ok(())
}

#[test]
fn testFinishView() -> Result<(), Error> {
    let setup = set_up();
    setup.resolved_type.finish_view(
        &FormView::new(None),
        &setup.create_form()?,
        &PhpArray::new(),
    )?;

    assert_eq!(
        vec!["parentType", "type", "extension1", "extension2"],
        calls_of(&setup.calls, "finishView")
    );
    Ok(())
}

/// `ConfigurableFormType` and the types of
/// `provideTypeClassBlockPrefixTuples()`: a type of the class, with
/// maybe its own block prefix.
struct NamedType(&'static str, Option<&'static str>);

impl FormTypeInterface for NamedType {
    fn class(&self) -> &'static str {
        self.0
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defined(["a", "b"])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        match self.1 {
            Some(prefix) => prefix.to_owned(),
            None => php2rs_rustfony_form::util::string_util::StringUtil::fqcn_to_block_prefix(
                self.0.as_bytes(),
            )
            .map_or_default(|prefix| prefix.to_string_lossy().into_owned()),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testGetBlockPrefix() {
    let resolved_type = ResolvedFormType::new(
        Arc::new(NamedType(
            "Symfony\\Component\\Form\\Tests\\Fixtures\\ConfigurableFormType",
            Some("configurable_form_prefix"),
        )),
        Vec::new(),
        None,
    );

    assert_eq!("configurable_form_prefix", resolved_type.get_block_prefix());
}

#[test]
fn testBlockPrefixDefaultsToFQCNIfNoName() {
    let cases = [
        ("Symfony\\Component\\Form\\Tests\\Fixtures\\FooType", "foo"),
        ("Symfony\\Component\\Form\\Tests\\Fixtures\\Foo", "foo"),
        ("Symfony\\Component\\Form\\Tests\\Fixtures\\Type", "type"),
        (
            "Symfony\\Component\\Form\\Tests\\Fixtures\\FooBarHTMLType",
            "foo_bar_html",
        ),
        (
            "Symfony\\Component\\Form\\Tests\\Fixtures\\Foo1Bar2Type",
            "foo1_bar2",
        ),
        (
            "Symfony\\Component\\Form\\Tests\\Fixtures\\FBooType",
            "f_boo",
        ),
    ];
    for (type_class, block_prefix) in cases {
        let resolved_type =
            ResolvedFormType::new(Arc::new(NamedType(type_class, None)), Vec::new(), None);

        assert_eq!(block_prefix, resolved_type.get_block_prefix());
    }
}
