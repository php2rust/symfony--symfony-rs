//! Port of AbstractRequestHandlerTestCase.php: the tests as functions
//! over a [`Subject`], which `NativeRequestHandlerTest` and
//! `HttpFoundationRequestHandlerTest` implement.
//!
//! PHP warnings are not recorded here, so
//! `testSubmitExpandedMultipleChoiceWithPartialDataDoesNotEmitArrayFlipWarning`
//! checks the data only: `array_flip()` skips the `null` entries without a
//! warning in this port.
//!
//! Upstream: symfony/form Tests/AbstractRequestHandlerTestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::core::types::{
    checkbox_type, choice_type, collection_type, form_type, text_type,
};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_error_iterator::ErrorItem;
use php2rs_rustfony_form::form_event::listener;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::{Child, FormRef};
use php2rs_rustfony_form::request_handler_interface::RequestHandlerRef;
use php2rs_rustfony_form::util::server_params::ServerParams;
use php2rs_rustfony_form::{FormBuilder, FormError, form_events, forms};
use symfony_event_dispatcher::EventDispatcher;

use crate::common::{assert_equals, assert_same};
use crate::fixtures::extension_types::{self, CheckboxCollectionEntryType, ItemFileType};

/// What the two test classes give the shared tests.
pub trait Subject: Sized {
    /// `getRequestHandler()`, with the test's server parameters.
    fn request_handler(server_params: ServerParams) -> RequestHandlerRef;

    /// `setUp()` of the subclass, after the parent's.
    fn set_up() {}

    /// `setRequestData($method, $data, $files)`: the new `$this->request`.
    fn set_request_data(method: &str, data: PhpArray, files: PhpArray) -> Value;

    /// `getUploadedFile($suffix)`.
    fn uploaded_file(suffix: &str) -> Value;

    /// `getInvalidFile()`.
    fn invalid_file() -> Value;

    /// `getFailedUploadedFile($errorCode)`.
    fn failed_uploaded_file(error_code: i64) -> Value;

    /// `createBuilder($name, $compound, $options)` when the subclass
    /// overrides it.
    fn form_factory(handler: &RequestHandlerRef) -> Option<FormFactoryRef> {
        let _ = handler;
        None
    }
}

/// The state that `setUp()` makes.
pub struct Test<S> {
    pub request_handler: RequestHandlerRef,
    pub factory: FormFactoryRef,
    pub request: Value,
    _subject: std::marker::PhantomData<S>,
}

/// `$this->serverParams` with `contentLength` and `postMaxSize`.
fn server_params(content_length: Option<i64>, post_max_size: &str) -> ServerParams {
    ServerParams::new(None)
        .with_content_length(content_length.map_or(Value::Null, Value::Int))
        .with_normalized_ini_post_max_size(post_max_size.as_bytes())
}

impl<S: Subject> Test<S> {
    /// `setUp()`.
    pub fn set_up() -> Self {
        Self::with_server_params(server_params(None, ""))
    }

    fn with_server_params(server_params: ServerParams) -> Self {
        extension_types::register();
        S::set_up();
        Self {
            request_handler: S::request_handler(server_params),
            factory: forms::create_form_factory(),
            request: Value::Null,
            _subject: std::marker::PhantomData,
        }
    }

    /// `setRequestData($method, $data, $files)`.
    pub fn set_request_data(&mut self, method: &str, data: PhpArray, files: PhpArray) {
        self.request = S::set_request_data(method, data, files);
    }

    /// `$this->requestHandler->handleRequest($form, $this->request)`.
    pub fn handle_request(&self, form: &FormRef) -> Result<(), Error> {
        self.request_handler.handle_request(form, &self.request)
    }

    /// `createBuilder($name, $compound, $options)`.
    pub fn create_builder(
        &self,
        name: &str,
        compound: bool,
        options: PhpArray,
    ) -> Result<Arc<FormBuilder>, Error> {
        let factory = S::form_factory(&self.request_handler).unwrap_or_else(|| {
            php2rs_rustfony_form::FormFactory::new(Arc::new(
                php2rs_rustfony_form::FormRegistry::new(
                    Vec::new(),
                    Arc::new(
                        php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory,
                    ),
                ),
            ))
        });
        let builder = FormBuilder::new(
            Some(name),
            None,
            Arc::new(EventDispatcher::new()),
            factory,
            options,
        )?;
        builder.set_compound(compound)?;

        if compound {
            builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
        }

        Ok(builder)
    }

    /// `createForm($name, $method, $compound)`.
    pub fn create_form(
        &self,
        name: &str,
        method: Option<&str>,
        compound: bool,
    ) -> Result<FormRef, Error> {
        let config = self.create_builder(name, compound, PhpArray::new())?;

        if let Some(method) = method {
            config.set_method(method)?;
        }

        config.get_form()
    }
}

/// `$form->add($child)`.
fn add(parent: &FormRef, child: &FormRef) -> Result<(), Error> {
    parent.add(Child::Form(Arc::clone(child)), None, &PhpArray::new())
}

/// `$form->add($name, $type, $options)`.
fn add_named(parent: &FormRef, name: &str, type_: &str, options: &PhpArray) -> Result<(), Error> {
    parent.add(Child::Name(name.to_owned()), Some(type_), options)
}

/// `assertSame($expected, $actual)`.
#[track_caller]
fn assert_identical(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `methodExceptPatchProvider()`.
pub const METHODS_EXCEPT_PATCH: [&str; 4] = ["POST", "PUT", "DELETE", "GET"];

/// `methodExceptGetProvider()`.
pub const METHODS_EXCEPT_GET: [&str; 4] = ["POST", "PUT", "DELETE", "PATCH"];

/// `methodProvider()`.
pub const METHODS: [&str; 5] = ["GET", "POST", "PUT", "DELETE", "PATCH"];

/// `methodExceptGetAndPatchProvider()`.
const METHODS_EXCEPT_GET_AND_PATCH: [&str; 3] = ["POST", "PUT", "DELETE"];

pub fn test_submit_checkbox_in_collection_form_with_empty_data<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create(
            collection_type::CLASS,
            Value::from(list![true, false, true]),
            arr!["entry_type" => checkbox_type::CLASS, "method" => method],
        )?;

        test.set_request_data(
            method,
            arr!["collection" => PhpArray::new()],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert_identical(&Value::from(list![false, false, false]), &form.get_data()?);
    }
    Ok(())
}

pub fn test_submit_checkbox_in_collection_form_with_partial_data<S: Subject>() -> Result<(), Error>
{
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create(
            collection_type::CLASS,
            Value::from(list![true, false, true]),
            arr!["entry_type" => checkbox_type::CLASS, "method" => method],
        )?;

        test.set_request_data(
            method,
            arr!["collection" => arr![1 => true]],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert_identical(&Value::from(list![false, true, false]), &form.get_data()?);
    }
    Ok(())
}

pub fn test_submit_collection_form_with_allow_delete_removes_missing_entries<S: Subject>()
-> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create(
            collection_type::CLASS,
            Value::from(list![
                arr!["name" => "first", "active" => true],
                arr!["name" => "second", "active" => true],
            ]),
            arr![
                "entry_type" => CheckboxCollectionEntryType::CLASS,
                "allow_delete" => true,
                "method" => method,
            ],
        )?;

        test.set_request_data(
            method,
            arr!["collection" => arr![0 => arr!["name" => "first", "active" => "1"]]],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert_identical(
            &Value::from(arr![0 => arr!["name" => "first", "active" => true]]),
            &form.get_data()?,
        );
    }
    Ok(())
}

pub fn test_submit_checkbox_form_with_empty_data<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create(
            form_type::CLASS,
            Value::from(arr!["subform" => arr!["checkbox" => true]]),
            arr!["method" => method],
        )?;
        add_named(
            &form,
            "subform",
            form_type::CLASS,
            &arr!["compound" => true],
        )?;

        add_named(
            &form.get("subform")?,
            "checkbox",
            checkbox_type::CLASS,
            &PhpArray::new(),
        )?;

        test.set_request_data(method, arr!["form" => PhpArray::new()], PhpArray::new());

        test.handle_request(&form)?;

        assert_equals(
            &Value::from(arr!["subform" => arr!["checkbox" => false]]),
            &form.get_data()?,
        );
    }
    Ok(())
}

pub fn test_submit_expanded_multiple_choice_with_partial_data_does_not_emit_array_flip_warning<
    S: Subject,
>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create_named(
            "roles",
            choice_type::CLASS,
            Value::Null,
            arr![
                "method" => method,
                "multiple" => true,
                "expanded" => true,
                "choices" => arr![
                    "User" => "ROLE_USER",
                    "Admin" => "ROLE_ADMIN",
                    "Super Admin" => "ROLE_SUPER_ADMIN",
                ],
            ],
        )?;

        test.set_request_data(method, arr!["roles" => list!["ROLE_USER"]], PhpArray::new());

        test.handle_request(&form)?;

        assert_identical(&Value::from(list!["ROLE_USER"]), &form.get_data()?);
    }
    Ok(())
}

/// A `form` form with the `displayedColumns` checkboxes.
fn form_with_checkboxes<S: Subject>(test: &Test<S>, method: &str) -> Result<FormRef, Error> {
    let form = test.factory.create_named(
        "form",
        form_type::CLASS,
        Value::Null,
        arr!["method" => method],
    )?;
    add_named(
        &form,
        "displayedColumns",
        choice_type::CLASS,
        &arr![
            "choices" => arr!["foo" => "foo", "bar" => "bar"],
            "expanded" => true,
            "multiple" => true,
        ],
    )?;
    Ok(form)
}

pub fn test_do_not_submit_absent_named_form_with_checkboxes_when_request_body_contains_other_data<
    S: Subject,
>() -> Result<(), Error> {
    for method in METHODS {
        let mut test = Test::<S>::set_up();
        let form = form_with_checkboxes(&test, method)?;

        test.set_request_data(method, arr!["other_field" => "value"], PhpArray::new());

        test.handle_request(&form)?;

        assert!(!form.is_submitted());
    }
    Ok(())
}

pub fn test_submit_named_form_with_missing_checkboxes_when_form_key_is_present_in_request<
    S: Subject,
>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = form_with_checkboxes(&test, method)?;

        test.set_request_data(method, arr!["form" => PhpArray::new()], PhpArray::new());

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(
            &Value::from(PhpArray::new()),
            &form.get("displayedColumns")?.get_data()?,
        );
    }
    Ok(())
}

/// A form `name` with the text field `type` and the form `details` with
/// `checkboxes`; when `type` is submitted, `details` is replaced by a form
/// with the field `text` only.
fn form_with_replaced_details<S: Subject>(
    test: &Test<S>,
    name: &str,
    method: &str,
    checkboxes: &[(&str, PhpArray)],
) -> Result<FormRef, Error> {
    let builder = test.factory.create_named_builder(
        name,
        form_type::CLASS,
        Value::Null,
        arr!["method" => method],
    )?;
    builder.add(
        BuilderChild::from("type"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("details"),
        Some(form_type::CLASS),
        PhpArray::new(),
    )?;
    let details = builder.get("details")?;
    for (name, options) in checkboxes {
        details.add(
            BuilderChild::from(*name),
            Some(checkbox_type::CLASS),
            options.clone(),
        )?;
    }
    builder.get("type")?.add_event_listener(
        form_events::POST_SUBMIT,
        listener(|event| {
            let parent = event
                .get_form()
                .get_parent()
                .unwrap_or_else(|| panic!("no parent"));
            add_named(&parent, "details", form_type::CLASS, &PhpArray::new())?;
            add_named(
                &parent.get("details")?,
                "text",
                text_type::CLASS,
                &PhpArray::new(),
            )
        }),
        0,
    )?;
    builder.get_form()
}

/// `$form->getExtraData()` is `[]`.
#[track_caller]
fn assert_no_extra_data(form: &FormRef) {
    assert_identical(
        &Value::from(PhpArray::new()),
        &Value::from(form.get_extra_data()),
    );
}

pub fn test_missing_checkbox_is_not_extra_data_when_its_parent_is_replaced_on_submit<S: Subject>()
-> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let checkboxes = [
            ("checkbox", PhpArray::new()),
            ("custom", arr!["false_values" => list!["0"]]),
        ];
        let form = form_with_replaced_details(&test, "form", method, &checkboxes)?;

        test.set_request_data(
            method,
            arr!["form" => arr!["type" => "text", "details" => arr!["text" => "value"]]],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        let details = form.get("details")?;
        assert!(!details.has("checkbox"));
        assert_no_extra_data(&details);
        assert_identical(&Value::from(arr!["text" => "value"]), &details.get_data()?);
    }
    Ok(())
}

pub fn test_submit_missing_checkbox_with_non_null_false_value<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create_named(
            "form",
            form_type::CLASS,
            Value::from(arr!["checkbox" => true]),
            arr!["method" => method],
        )?;
        add_named(&form, "text", text_type::CLASS, &PhpArray::new())?;
        add_named(
            &form,
            "checkbox",
            checkbox_type::CLASS,
            &arr!["false_values" => list!["0"]],
        )?;

        test.set_request_data(
            method,
            arr!["form" => arr!["text" => "value"]],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert!(form.get("checkbox")?.is_synchronized());
        assert_identical(&Value::Bool(false), &form.get("checkbox")?.get_data()?);
    }
    Ok(())
}

pub fn test_submit_expanded_choice_without_selection_uses_empty_data<S: Subject>()
-> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = test.factory.create_named(
            "form",
            form_type::CLASS,
            Value::Null,
            arr!["method" => method],
        )?;
        add_named(&form, "text", text_type::CLASS, &PhpArray::new())?;
        add_named(
            &form,
            "choice",
            choice_type::CLASS,
            &arr![
                "choices" => arr!["foo" => "foo", "bar" => "bar"],
                "expanded" => true,
                "multiple" => true,
                "empty_data" => list!["bar"],
            ],
        )?;

        test.set_request_data(
            method,
            arr!["form" => arr!["text" => "value"]],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert_identical(&Value::from(list!["bar"]), &form.get("choice")?.get_data()?);
    }
    Ok(())
}

/// The unnamed form with the fields `text` and `checkbox`.
fn unnamed_form<S: Subject>(test: &Test<S>, data: Value, method: &str) -> Result<FormRef, Error> {
    let form = test
        .factory
        .create_named("", form_type::CLASS, data, arr!["method" => method])?;
    add_named(&form, "text", text_type::CLASS, &PhpArray::new())?;
    add_named(&form, "checkbox", checkbox_type::CLASS, &PhpArray::new())?;
    Ok(form)
}

pub fn test_do_not_submit_unnamed_form_with_checkbox_when_request_contains_none_of_its_fields<
    S: Subject,
>() -> Result<(), Error> {
    for method in METHODS {
        let mut test = Test::<S>::set_up();
        let form = unnamed_form(&test, Value::Null, method)?;

        test.set_request_data(method, arr!["other" => "value"], PhpArray::new());

        test.handle_request(&form)?;

        assert!(!form.is_submitted(), "{method}");
    }
    Ok(())
}

pub fn test_submit_unnamed_form_with_checkbox_when_request_contains_one_of_its_fields<
    S: Subject,
>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_PATCH {
        let mut test = Test::<S>::set_up();
        let form = unnamed_form(&test, Value::from(arr!["checkbox" => true]), method)?;

        test.set_request_data(
            method,
            arr!["text" => "value", "other" => "value"],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted(), "{method}");
        assert_identical(
            &Value::from(arr!["checkbox" => false, "text" => "value"]),
            &form.get_data()?,
        );
    }
    Ok(())
}

/// An empty request does not submit the unnamed form whose only field is
/// `name`, and leaves `data`.
fn do_not_submit_unnamed_form_on_empty_request<S: Subject>(
    data: &PhpArray,
    name: &str,
    type_: &str,
    options: &PhpArray,
) -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET_AND_PATCH {
        let mut test = Test::<S>::set_up();
        let data = Value::from(data.clone());
        let form = test.factory.create_named(
            "",
            form_type::CLASS,
            data.clone(),
            arr!["method" => method],
        )?;
        add_named(&form, name, type_, options)?;

        test.set_request_data(method, PhpArray::new(), PhpArray::new());

        test.handle_request(&form)?;

        assert!(!form.is_submitted(), "{method}");
        assert_identical(&data, &form.get_data()?);
    }
    Ok(())
}

pub fn test_do_not_submit_unnamed_form_holding_only_checkboxes_on_empty_request<S: Subject>()
-> Result<(), Error> {
    do_not_submit_unnamed_form_on_empty_request::<S>(
        &arr!["checkbox" => true],
        "checkbox",
        checkbox_type::CLASS,
        &PhpArray::new(),
    )
}

pub fn test_do_not_submit_unnamed_form_holding_only_checkboxes_of_a_collection_with_allow_delete<
    S: Subject,
>() -> Result<(), Error> {
    do_not_submit_unnamed_form_on_empty_request::<S>(
        &arr!["items" => list![true, true]],
        "items",
        collection_type::CLASS,
        &arr!["entry_type" => checkbox_type::CLASS, "allow_delete" => true],
    )
}

pub fn test_missing_checkbox_is_not_extra_data_when_its_parent_is_replaced_on_submit_in_unnamed_form<
    S: Subject,
>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET_AND_PATCH {
        let mut test = Test::<S>::set_up();
        let checkboxes = [("checkbox", PhpArray::new())];
        let form = form_with_replaced_details(&test, "", method, &checkboxes)?;

        test.set_request_data(
            method,
            arr!["type" => "text", "details" => arr!["text" => "value"]],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_no_extra_data(&form.get("details")?);
    }
    Ok(())
}

pub fn test_submit_zero_string_to_simple_form<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), false)?;

        test.set_request_data(method, arr!["param1" => "0"], PhpArray::new());

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&Value::from("0"), &form.get_data()?);
    }
    Ok(())
}

pub fn test_post_max_size_error_replaces_the_errors_of_the_discarded_submission<S: Subject>()
-> Result<(), Error> {
    let mut test = Test::<S>::with_server_params(server_params(Some(1024 + 1), "1K"));
    let builder = test.factory.create_named_builder(
        "name",
        form_type::CLASS,
        Value::Null,
        arr!["post_max_size_message" => "Max {{ max }}!"],
    )?;
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(|event| {
            event
                .get_form()
                .add_error(FormError::message("Invalid CSRF token."))
                .map(drop)
        }),
        0,
    )?;
    let form = builder.get_form()?;
    test.set_request_data("POST", PhpArray::new(), PhpArray::new());

    test.handle_request(&form)?;

    let error = FormError::new(
        "Max 1K!",
        Some("Max {{ max }}!"),
        arr!["{{ max }}" => "1K"],
        None,
        Value::Null,
    );
    error.set_origin(&form)?;

    let errors = form.get_errors(false, true)?;
    let errors: Vec<_> = errors.iter().filter_map(ErrorItem::error).collect();
    assert_eq!(1, errors.len());
    assert!(*errors[0] == error, "{:?}", errors[0]);
    assert!(form.is_submitted());
    assert!(!form.is_valid()?);
    Ok(())
}

pub fn test_submit_if_name_in_request<S: Subject>() -> Result<(), Error> {
    for method in METHODS {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), false)?;

        test.set_request_data(method, arr!["param1" => "DATA"], PhpArray::new());

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&Value::from("DATA"), &form.get_data()?);
    }
    Ok(())
}

pub fn test_do_not_submit_if_wrong_request_method<S: Subject>() -> Result<(), Error> {
    for method in METHODS {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), false)?;

        let other_method = if method == "POST" { "PUT" } else { "POST" };

        test.set_request_data(other_method, arr!["param1" => "DATA"], PhpArray::new());

        test.handle_request(&form)?;

        assert!(!form.is_submitted());
    }
    Ok(())
}

/// `testDoNoSubmitSimpleFormIfNameNotInRequestAndNotGetRequest` and
/// `testDoNotSubmitCompoundFormIfNameNotInRequestAndNotGetRequest`.
fn do_not_submit_if_name_not_in_request<S: Subject>(compound: bool) -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), compound)?;

        test.set_request_data(method, arr!["paramx" => PhpArray::new()], PhpArray::new());

        test.handle_request(&form)?;

        assert!(!form.is_submitted());
    }
    Ok(())
}

pub fn test_do_no_submit_simple_form_if_name_not_in_request_and_not_get_request<S: Subject>()
-> Result<(), Error> {
    do_not_submit_if_name_not_in_request::<S>(false)
}

pub fn test_do_not_submit_compound_form_if_name_not_in_request_and_not_get_request<S: Subject>()
-> Result<(), Error> {
    do_not_submit_if_name_not_in_request::<S>(true)
}

pub fn test_do_not_submit_if_name_not_in_request_and_get_request<S: Subject>() -> Result<(), Error>
{
    let mut test = Test::<S>::set_up();
    let form = test.create_form("param1", Some("GET"), false)?;

    test.set_request_data("GET", arr!["paramx" => PhpArray::new()], PhpArray::new());

    test.handle_request(&form)?;

    assert!(!form.is_submitted());
    Ok(())
}

pub fn test_submit_form_with_empty_name_if_at_least_one_field_in_request<S: Subject>()
-> Result<(), Error> {
    for method in METHODS {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("", Some(method), true)?;
        add(&form, &test.create_form("param1", None, false)?)?;
        add(&form, &test.create_form("param2", None, false)?)?;

        test.set_request_data(
            method,
            arr!["param1" => "submitted value", "paramx" => "submitted value"],
            PhpArray::new(),
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert!(form.get("param1")?.is_submitted());
        assert_identical(
            &Value::from("submitted value"),
            &form.get("param1")?.get_data()?,
        );

        if method == "PATCH" {
            assert!(!form.get("param2")?.is_submitted());
        } else {
            assert!(form.get("param2")?.is_submitted());
        }

        assert_identical(&Value::Null, &form.get("param2")?.get_data()?);
    }
    Ok(())
}

pub fn test_do_not_submit_form_with_empty_name_if_no_field_in_request<S: Subject>()
-> Result<(), Error> {
    for method in METHODS {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("", Some(method), true)?;
        add(&form, &test.create_form("param1", None, false)?)?;
        add(&form, &test.create_form("param2", None, false)?)?;

        test.set_request_data(method, arr!["paramx" => "submitted value"], PhpArray::new());

        test.handle_request(&form)?;

        assert!(!form.is_submitted());
    }
    Ok(())
}

pub fn test_merge_params_and_files<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), true)?;
        add(&form, &test.create_form("field1", None, false)?)?;
        add(
            &form,
            &test
                .create_builder("field2", false, arr!["allow_file_upload" => true])?
                .get_form()?,
        )?;
        let file = S::uploaded_file("");

        test.set_request_data(
            method,
            arr!["param1" => arr!["field1" => "DATA"]],
            arr!["param1" => arr!["field2" => file.clone()]],
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&Value::from("DATA"), &form.get("field1")?.get_data()?);
        assert_identical(&file, &form.get("field2")?.get_data()?);
    }
    Ok(())
}

pub fn test_integer_children<S: Subject>() -> Result<(), Error> {
    let mut test = Test::<S>::set_up();
    let form = test.create_form("root", Some("POST"), true)?;
    add_named(&form, "0", text_type::CLASS, &PhpArray::new())?;
    add_named(&form, "1", text_type::CLASS, &PhpArray::new())?;

    test.set_request_data("POST", arr!["root" => arr!["1" => "bar"]], PhpArray::new());

    test.handle_request(&form)?;

    assert_identical(&Value::Null, &form.get("0")?.get_data()?);
    assert_identical(&Value::from("bar"), &form.get("1")?.get_data()?);
    Ok(())
}

pub fn test_merge_params_and_files_multiple<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), true)?;
        add(
            &form,
            &test
                .create_builder(
                    "field1",
                    false,
                    arr!["allow_file_upload" => true, "multiple" => true],
                )?
                .get_form()?,
        )?;
        let file1 = S::uploaded_file("");
        let file2 = S::uploaded_file("");

        test.set_request_data(
            method,
            arr!["param1" => arr!["field1" => list!["foo", "bar", "baz"]]],
            arr!["param1" => arr!["field1" => list![file1.clone(), file2.clone()]]],
        );

        test.handle_request(&form)?;
        let data = form.get("field1")?.get_data()?;

        assert!(form.is_submitted());
        let Value::Array(data) = data else {
            panic!("{data:?} is not an array");
        };
        assert_eq!(5, data.len());
        assert_same(&list!["foo", "bar", "baz", file1, file2], &data);
    }
    Ok(())
}

pub fn test_param_takes_precedence_over_file<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("param1", Some(method), false)?;
        let file = S::uploaded_file("");

        test.set_request_data(method, arr!["param1" => "DATA"], arr!["param1" => file]);

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&Value::from("DATA"), &form.get_data()?);
    }
    Ok(())
}

/// The `items` collection of `ItemFileType` entries under a `root` form.
fn item_collection<S: Subject>(test: &Test<S>) -> Result<FormRef, Error> {
    let form = test.create_form("root", Some("POST"), true)?;
    add_named(
        &form,
        "items",
        collection_type::CLASS,
        &arr!["entry_type" => ItemFileType::CLASS, "allow_add" => true],
    )?;
    Ok(form)
}

pub fn test_merge_zero_indexed_collection<S: Subject>() -> Result<(), Error> {
    let mut test = Test::<S>::set_up();
    let form = item_collection(&test)?;

    let file = S::uploaded_file("");

    test.set_request_data(
        "POST",
        arr!["root" => arr!["items" => arr![0 => arr!["item" => "test"]]]],
        arr!["root" => arr!["items" => arr![0 => arr!["file" => file]]]],
    );

    test.handle_request(&form)?;

    let items_form = form.get("items")?;

    assert!(form.is_submitted());
    assert!(form.is_valid()?);

    assert!(items_form.has("0"));
    assert!(!items_form.has("1"));

    assert_equals(
        &Value::from("test"),
        &items_form.get("0")?.get("item")?.get_data()?,
    );
    assert!(!matches!(
        items_form.get("0")?.get("file")?.get_data()?,
        Value::Null
    ));
    Ok(())
}

pub fn test_merge_partial_data_from_collection<S: Subject>() -> Result<(), Error> {
    let mut test = Test::<S>::set_up();
    let form = item_collection(&test)?;

    let file = S::uploaded_file("");
    let file2 = S::uploaded_file("");

    test.set_request_data(
        "POST",
        arr!["root" => arr!["items" => arr![1 => arr!["item" => "test"]]]],
        arr!["root" => arr!["items" => arr![
            0 => arr!["file" => file],
            1 => arr!["file" => file2],
        ]]],
    );

    test.handle_request(&form)?;

    let items_form = form.get("items")?;
    let data = items_form.get_data()?;
    assert!(form.is_submitted());
    assert!(form.is_valid()?);

    let Value::Array(data) = data else {
        panic!("{data:?} is not an array");
    };
    assert_eq!(2, data.len());
    assert!(data.contains_key(&Key::Int(0)));
    assert!(data.contains_key(&Key::Int(1)));

    assert_identical(&Value::Null, &items_form.get("0")?.get("item")?.get_data()?);
    assert!(!matches!(
        items_form.get("0")?.get("file")?.get_data()?,
        Value::Null
    ));
    assert_equals(
        &Value::from("test"),
        &items_form.get("1")?.get("item")?.get_data()?,
    );
    assert!(!matches!(
        items_form.get("1")?.get("file")?.get_data()?,
        Value::Null
    ));
    Ok(())
}

/// A simple `param1` form that accepts files.
fn file_form<S: Subject>(test: &Test<S>, method: &str) -> Result<FormRef, Error> {
    let builder = test.create_builder("param1", false, arr!["allow_file_upload" => true])?;
    builder.set_method(method)?;
    builder.get_form()
}

pub fn test_submit_file_if_no_param<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = file_form(&test, method)?;
        let file = S::uploaded_file("");

        test.set_request_data(
            method,
            arr!["param1" => Value::Null],
            arr!["param1" => file.clone()],
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&file, &form.get_data()?);
    }
    Ok(())
}

pub fn test_submit_multiple_files<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = file_form(&test, method)?;
        let file = S::uploaded_file("");

        test.set_request_data(
            method,
            arr!["param1" => Value::Null],
            arr![
                "param2" => S::uploaded_file("2"),
                "param1" => file.clone(),
                "param3" => S::uploaded_file("3"),
            ],
        );

        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&file, &form.get_data()?);
    }
    Ok(())
}

pub fn test_submit_file_with_nameless_form<S: Subject>() -> Result<(), Error> {
    for method in METHODS_EXCEPT_GET {
        let mut test = Test::<S>::set_up();
        let form = test.create_form("", Some(method), true)?;
        let file_form = test
            .create_builder("document", false, arr!["allow_file_upload" => true])?
            .get_form()?;
        add(&form, &file_form)?;
        let file = S::uploaded_file("");
        test.set_request_data(
            method,
            arr!["document" => Value::Null],
            arr!["document" => file.clone()],
        );
        test.handle_request(&form)?;

        assert!(form.is_submitted());
        assert_identical(&file, &file_form.get_data()?);
    }
    Ok(())
}

/// `getPostMaxSizeFixtures()`: content length, `post_max_size`, whether
/// the form fails.
const POST_MAX_SIZE_FIXTURES: [(Option<i64>, &str, bool); 10] = [
    (Some(1024_i64.pow(3) + 1), "1G", true),
    (Some(1024_i64.pow(3)), "1G", false),
    (Some(1024_i64.pow(2) + 1), "1M", true),
    (Some(1024_i64.pow(2)), "1M", false),
    (Some(1024 + 1), "1K", true),
    (Some(1024), "1K", false),
    (None, "1K", false),
    (Some(1024), "", false),
    (Some(1024), "0", false),
    (Some(1024), "-1", false),
];

pub fn test_add_form_error_if_post_max_size_exceeded<S: Subject>() -> Result<(), Error> {
    for (content_length, ini_max, should_fail) in POST_MAX_SIZE_FIXTURES {
        let mut test = Test::<S>::with_server_params(server_params(content_length, ini_max));

        let options = arr!["post_max_size_message" => "Max {{ max }}!"];
        let form = test.factory.create_named(
            "name",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType",
            Value::Null,
            options,
        )?;
        test.set_request_data("POST", PhpArray::new(), PhpArray::new());

        test.handle_request(&form)?;

        let errors = form.get_errors(false, true)?;
        let errors: Vec<_> = errors.iter().filter_map(ErrorItem::error).collect();
        if should_fail {
            let error = FormError::new(
                format!("Max {ini_max}!"),
                Some("Max {{ max }}!"),
                arr!["{{ max }}" => ini_max],
                None,
                Value::Null,
            );
            error.set_origin(&form)?;

            assert_eq!(1, errors.len(), "{content_length:?} {ini_max}");
            assert!(*errors[0] == error, "{:?}", errors[0]);
            assert!(form.is_submitted());
        } else {
            assert_eq!(0, errors.len(), "{content_length:?} {ini_max}");
            assert!(!form.is_submitted());
        }
    }
    Ok(())
}

pub fn test_uploaded_files_are_accepted<S: Subject>() {
    let test = Test::<S>::set_up();
    let accepted = test.request_handler.is_file_upload(&S::uploaded_file(""));
    assert!(matches!(accepted, Ok(true)));
}

pub fn test_invalid_files_are_rejected<S: Subject>() {
    let test = Test::<S>::set_up();
    let accepted = test.request_handler.is_file_upload(&S::invalid_file());
    assert!(matches!(accepted, Ok(false)));
}

/// `uploadFileErrorCodes()`: the error code and the expected one.
const UPLOAD_FILE_ERROR_CODES: [(i64, Option<i64>); 8] = [
    // no error
    (0, None),
    // upload_max_filesize ini directive
    (1, Some(1)),
    // MAX_FILE_SIZE from form
    (2, Some(2)),
    // partially uploaded
    (3, Some(3)),
    // no file upload
    (4, Some(4)),
    // missing temporary directory
    (6, Some(6)),
    // write failure
    (7, Some(7)),
    // stopped by extension
    (8, Some(8)),
];

pub fn test_failed_file_upload_is_turned_into_form_error<S: Subject>() {
    for (error_code, expected_error_code) in UPLOAD_FILE_ERROR_CODES {
        let test = Test::<S>::set_up();
        let error = test
            .request_handler
            .get_upload_file_error(&S::failed_uploaded_file(error_code));
        assert!(matches!(error, Ok(code) if code == expected_error_code));
    }
}
