//! Port of NativeRequestHandlerTest.php. PHP's superglobals are
//! symfony-http-foundation's globals, which each test thread has its own
//! copy of.
//!
//! Upstream: symfony/form Tests/NativeRequestHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_builder_interface::FormBuilderInterface;
use php2rs_rustfony_form::native_request_handler::NativeRequestHandler;
use php2rs_rustfony_form::request_handler_interface::RequestHandlerRef;
use php2rs_rustfony_form::util::server_params::ServerParams;
use symfony_http_foundation::php::{Globals, set_globals, with_globals};

use crate::abstract_request_handler_test_case::{self as base, Test};
use crate::common::{assert_equals, assert_exception, assert_same};

/// `UPLOAD_ERR_OK`.
const UPLOAD_ERR_OK: i64 = 0;
/// `UPLOAD_ERR_NO_FILE`.
const UPLOAD_ERR_NO_FILE: i64 = 4;

/// `NativeRequestHandlerTest`'s part of the shared tests.
struct Subject;

impl base::Subject for Subject {
    fn request_handler(server_params: ServerParams) -> RequestHandlerRef {
        Arc::new(NativeRequestHandler::new(Some(server_params)))
    }

    /// `$_GET = $_POST = $_FILES = $_SERVER = []`.
    fn set_up() {
        set_globals(Globals::default());
    }

    fn set_request_data(method: &str, data: PhpArray, files: PhpArray) -> Value {
        with_globals(|globals| {
            if method == "GET" {
                globals.get = data;
                globals.files = PhpArray::new();
            } else {
                globals.post = data;
                globals.files = files;
            }

            globals.server = arr!["REQUEST_METHOD" => method];
        });
        Value::Null
    }

    fn uploaded_file(suffix: &str) -> Value {
        Value::from(arr![
            "name" => format!("upload{suffix}.txt"),
            "type" => "text/plain",
            "tmp_name" => format!("owfdskjasdfsa{suffix}"),
            "error" => UPLOAD_ERR_OK,
            "size" => 100_i64,
        ])
    }

    fn invalid_file() -> Value {
        Value::from(arr![
            "name" => "upload.txt",
            "type" => "text/plain",
            "tmp_name" => "owfdskjasdfsa",
            "error" => "0",
            "size" => "100",
        ])
    }

    fn failed_uploaded_file(error_code: i64) -> Value {
        Value::from(arr![
            "name" => "upload.txt",
            "type" => "text/plain",
            "tmp_name" => "owfdskjasdfsa",
            "error" => error_code,
            "size" => 100_i64,
        ])
    }
}

/// `$_SERVER['HTTP_X_HTTP_METHOD_OVERRIDE'] = $method`.
fn override_method(method: &str) {
    with_globals(|globals| {
        globals.server.insert(
            php2rs_compatibility_tools::value::Key::from("HTTP_X_HTTP_METHOD_OVERRIDE"),
            Value::from(method),
        );
    });
}

#[test]
fn testRequestShouldBeNull() -> Result<(), Error> {
    let test = Test::<Subject>::set_up();
    let form = test.create_form("name", Some("GET"), false)?;
    assert_exception(
        "UnexpectedTypeException",
        test.request_handler
            .handle_request(&form, &Value::from("request")),
    );
    Ok(())
}

#[test]
fn testMethodOverrideHeaderTakesPrecedenceIfPost() -> Result<(), Error> {
    let mut test = Test::<Subject>::set_up();
    let form = test.create_form("param1", Some("PUT"), false)?;

    test.set_request_data("POST", arr!["param1" => "DATA"], PhpArray::new());

    override_method("PUT");

    test.handle_request(&form)?;

    assert!(form.is_submitted());
    assert!(Value::from("DATA").identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testConvertEmptyUploadedFilesToNull() -> Result<(), Error> {
    let mut test = Test::<Subject>::set_up();
    let form = test.create_form("param1", Some("POST"), false)?;

    test.set_request_data(
        "POST",
        PhpArray::new(),
        arr!["param1" => arr![
            "name" => "",
            "type" => "",
            "tmp_name" => "",
            "error" => UPLOAD_ERR_NO_FILE,
            "size" => 0_i64,
        ]],
    );

    test.handle_request(&form)?;

    assert!(form.is_submitted());
    assert!(matches!(form.get_data()?, Value::Null));
    Ok(())
}

#[test]
fn testFixBuggyFilesArray() -> Result<(), Error> {
    let mut test = Test::<Subject>::set_up();
    let form = test.create_form("param1", Some("POST"), true)?;
    let field_form = test
        .create_builder("field", false, arr!["allow_file_upload" => true])?
        .get_form()?;
    form.add(
        php2rs_rustfony_form::form_interface::Child::Form(Arc::clone(&field_form)),
        None,
        &PhpArray::new(),
    )?;

    test.set_request_data(
        "POST",
        PhpArray::new(),
        arr!["param1" => arr![
            "name" => arr!["field" => "upload.txt"],
            "full_path" => arr!["field" => "path/to/file/upload.txt"],
            "type" => arr!["field" => "text/plain"],
            "tmp_name" => arr!["field" => "owfdskjasdfsa"],
            "error" => arr!["field" => UPLOAD_ERR_OK],
            "size" => arr!["field" => 100_i64],
        ]],
    );

    test.handle_request(&form)?;

    assert!(form.is_submitted());
    assert_equals(
        &Value::from(arr![
            "name" => "upload.txt",
            "full_path" => "path/to/file/upload.txt",
            "type" => "text/plain",
            "tmp_name" => "owfdskjasdfsa",
            "error" => UPLOAD_ERR_OK,
            "size" => 100_i64,
        ]),
        &field_form.get_data()?,
    );
    Ok(())
}

#[test]
fn testFixBuggyNestedFilesArray() -> Result<(), Error> {
    let mut test = Test::<Subject>::set_up();
    let form = test.create_form("param1", Some("POST"), true)?;
    let field_form = test.create_form("field", None, true)?;
    form.add(
        php2rs_rustfony_form::form_interface::Child::Form(Arc::clone(&field_form)),
        None,
        &PhpArray::new(),
    )?;
    let subfield_form = test
        .create_builder("subfield", false, arr!["allow_file_upload" => true])?
        .get_form()?;
    field_form.add(
        php2rs_rustfony_form::form_interface::Child::Form(Arc::clone(&subfield_form)),
        None,
        &PhpArray::new(),
    )?;

    test.set_request_data(
        "POST",
        PhpArray::new(),
        arr!["param1" => arr![
            "name" => arr!["field" => arr!["subfield" => "upload.txt"]],
            "type" => arr!["field" => arr!["subfield" => "text/plain"]],
            "tmp_name" => arr!["field" => arr!["subfield" => "owfdskjasdfsa"]],
            "error" => arr!["field" => arr!["subfield" => UPLOAD_ERR_OK]],
            "size" => arr!["field" => arr!["subfield" => 100_i64]],
        ]],
    );

    test.handle_request(&form)?;

    assert!(subfield_form.is_submitted());
    assert_equals(
        &Value::from(arr![
            "name" => "upload.txt",
            "type" => "text/plain",
            "tmp_name" => "owfdskjasdfsa",
            "error" => UPLOAD_ERR_OK,
            "size" => 100_i64,
        ]),
        &subfield_form.get_data()?,
    );
    Ok(())
}

#[test]
fn testMethodOverrideHeaderIgnoredIfNotPost() -> Result<(), Error> {
    let mut test = Test::<Subject>::set_up();
    let form = test.create_form("param1", Some("POST"), false)?;

    test.set_request_data("GET", arr!["param1" => "DATA"], PhpArray::new());

    override_method("PUT");

    test.handle_request(&form)?;

    assert!(!form.is_submitted());
    Ok(())
}

/// A `foo` form with the method `PUT` and a `bar` child (and a `_method`
/// child when `method_child`), submitted with `_method`.
fn submit_method_field(
    method_child: bool,
    submitted_method: &str,
) -> Result<php2rs_rustfony_form::form_interface::FormRef, Error> {
    let mut test = Test::<Subject>::set_up();
    let form = test.create_form("foo", Some("PUT"), true)?;
    let mut children = vec![];
    if method_child {
        children.push(test.create_form("_method", None, false)?);
    }
    children.push(test.create_form("bar", None, false)?);
    for child in children {
        form.add(
            php2rs_rustfony_form::form_interface::Child::Form(child),
            None,
            &PhpArray::new(),
        )?;
    }

    test.set_request_data(
        "PUT",
        arr!["foo" => arr!["_method" => submitted_method, "bar" => "baz"]],
        PhpArray::new(),
    );

    test.handle_request(&form)?;
    Ok(form)
}

#[test]
fn testFormIgnoresMethodFieldIfRequestMethodIsMatched() -> Result<(), Error> {
    let form = submit_method_field(false, "PUT")?;

    assert_same(&PhpArray::new(), &form.get_extra_data());
    Ok(())
}

#[test]
fn testFormDoesNotIgnoreMethodFieldIfRequestMethodIsNotMatched() -> Result<(), Error> {
    let form = submit_method_field(false, "DELETE")?;

    assert_same(&arr!["_method" => "DELETE"], &form.get_extra_data());
    Ok(())
}

#[test]
fn testMethodSubFormIsSubmitted() -> Result<(), Error> {
    let form = submit_method_field(true, "PUT")?;

    assert!(form.get("_method")?.is_submitted());
    assert!(Value::from("PUT").identical(&form.get("_method")?.get_data()?));
    Ok(())
}

// The tests inherited from `AbstractRequestHandlerTestCase`.

#[test]
fn testSubmitCheckboxInCollectionFormWithEmptyData() -> Result<(), Error> {
    base::test_submit_checkbox_in_collection_form_with_empty_data::<Subject>()
}

#[test]
fn testSubmitCheckboxInCollectionFormWithPartialData() -> Result<(), Error> {
    base::test_submit_checkbox_in_collection_form_with_partial_data::<Subject>()
}

#[test]
fn testSubmitCollectionFormWithAllowDeleteRemovesMissingEntries() -> Result<(), Error> {
    base::test_submit_collection_form_with_allow_delete_removes_missing_entries::<Subject>()
}

#[test]
fn testSubmitCheckboxFormWithEmptyData() -> Result<(), Error> {
    base::test_submit_checkbox_form_with_empty_data::<Subject>()
}

#[test]
fn testSubmitIfNameInRequest() -> Result<(), Error> {
    base::test_submit_if_name_in_request::<Subject>()
}

#[test]
fn testDoNotSubmitIfWrongRequestMethod() -> Result<(), Error> {
    base::test_do_not_submit_if_wrong_request_method::<Subject>()
}

#[test]
fn testDoNoSubmitSimpleFormIfNameNotInRequestAndNotGetRequest() -> Result<(), Error> {
    base::test_do_no_submit_simple_form_if_name_not_in_request_and_not_get_request::<Subject>()
}

#[test]
fn testDoNotSubmitCompoundFormIfNameNotInRequestAndNotGetRequest() -> Result<(), Error> {
    base::test_do_not_submit_compound_form_if_name_not_in_request_and_not_get_request::<Subject>()
}

#[test]
fn testDoNotSubmitIfNameNotInRequestAndGetRequest() -> Result<(), Error> {
    base::test_do_not_submit_if_name_not_in_request_and_get_request::<Subject>()
}

#[test]
fn testSubmitFormWithEmptyNameIfAtLeastOneFieldInRequest() -> Result<(), Error> {
    base::test_submit_form_with_empty_name_if_at_least_one_field_in_request::<Subject>()
}

#[test]
fn testDoNotSubmitFormWithEmptyNameIfNoFieldInRequest() -> Result<(), Error> {
    base::test_do_not_submit_form_with_empty_name_if_no_field_in_request::<Subject>()
}

#[test]
fn testMergeParamsAndFiles() -> Result<(), Error> {
    base::test_merge_params_and_files::<Subject>()
}

#[test]
fn testIntegerChildren() -> Result<(), Error> {
    base::test_integer_children::<Subject>()
}

#[test]
fn testMergeParamsAndFilesMultiple() -> Result<(), Error> {
    base::test_merge_params_and_files_multiple::<Subject>()
}

#[test]
fn testParamTakesPrecedenceOverFile() -> Result<(), Error> {
    base::test_param_takes_precedence_over_file::<Subject>()
}

#[test]
fn testMergeZeroIndexedCollection() -> Result<(), Error> {
    base::test_merge_zero_indexed_collection::<Subject>()
}

#[test]
fn testMergePartialDataFromCollection() -> Result<(), Error> {
    base::test_merge_partial_data_from_collection::<Subject>()
}

#[test]
fn testSubmitFileIfNoParam() -> Result<(), Error> {
    base::test_submit_file_if_no_param::<Subject>()
}

#[test]
fn testSubmitMultipleFiles() -> Result<(), Error> {
    base::test_submit_multiple_files::<Subject>()
}

#[test]
fn testSubmitFileWithNamelessForm() -> Result<(), Error> {
    base::test_submit_file_with_nameless_form::<Subject>()
}

#[test]
fn testAddFormErrorIfPostMaxSizeExceeded() -> Result<(), Error> {
    base::test_add_form_error_if_post_max_size_exceeded::<Subject>()
}

#[test]
fn testUploadedFilesAreAccepted() {
    base::test_uploaded_files_are_accepted::<Subject>();
}

#[test]
fn testInvalidFilesAreRejected() {
    base::test_invalid_files_are_rejected::<Subject>();
}

#[test]
fn testFailedFileUploadIsTurnedIntoFormError() {
    base::test_failed_file_upload_is_turned_into_form_error::<Subject>();
}

#[test]
fn testSubmitExpandedMultipleChoiceWithPartialDataDoesNotEmitArrayFlipWarning() -> Result<(), Error>
{
    base::test_submit_expanded_multiple_choice_with_partial_data_does_not_emit_array_flip_warning::<
        Subject,
    >()
}

#[test]
fn testDoNotSubmitAbsentNamedFormWithCheckboxesWhenRequestBodyContainsOtherData()
-> Result<(), Error> {
    base::test_do_not_submit_absent_named_form_with_checkboxes_when_request_body_contains_other_data::<
        Subject,
    >()
}

#[test]
fn testSubmitNamedFormWithMissingCheckboxesWhenFormKeyIsPresentInRequest() -> Result<(), Error> {
    base::test_submit_named_form_with_missing_checkboxes_when_form_key_is_present_in_request::<
        Subject,
    >()
}

#[test]
fn testMissingCheckboxIsNotExtraDataWhenItsParentIsReplacedOnSubmit() -> Result<(), Error> {
    base::test_missing_checkbox_is_not_extra_data_when_its_parent_is_replaced_on_submit::<Subject>()
}

#[test]
fn testSubmitMissingCheckboxWithNonNullFalseValue() -> Result<(), Error> {
    base::test_submit_missing_checkbox_with_non_null_false_value::<Subject>()
}

#[test]
fn testSubmitExpandedChoiceWithoutSelectionUsesEmptyData() -> Result<(), Error> {
    base::test_submit_expanded_choice_without_selection_uses_empty_data::<Subject>()
}

#[test]
fn testDoNotSubmitUnnamedFormWithCheckboxWhenRequestContainsNoneOfItsFields() -> Result<(), Error> {
    base::test_do_not_submit_unnamed_form_with_checkbox_when_request_contains_none_of_its_fields::<
        Subject,
    >()
}

#[test]
fn testSubmitUnnamedFormWithCheckboxWhenRequestContainsOneOfItsFields() -> Result<(), Error> {
    base::test_submit_unnamed_form_with_checkbox_when_request_contains_one_of_its_fields::<Subject>(
    )
}

#[test]
fn testDoNotSubmitUnnamedFormHoldingOnlyCheckboxesOnEmptyRequest() -> Result<(), Error> {
    base::test_do_not_submit_unnamed_form_holding_only_checkboxes_on_empty_request::<Subject>()
}

#[test]
fn testDoNotSubmitUnnamedFormHoldingOnlyCheckboxesOfACollectionWithAllowDelete() -> Result<(), Error>
{
    base::test_do_not_submit_unnamed_form_holding_only_checkboxes_of_a_collection_with_allow_delete::<
        Subject,
    >()
}

#[test]
fn testMissingCheckboxIsNotExtraDataWhenItsParentIsReplacedOnSubmitInUnnamedForm()
-> Result<(), Error> {
    base::test_missing_checkbox_is_not_extra_data_when_its_parent_is_replaced_on_submit_in_unnamed_form::<Subject>()
}

#[test]
fn testSubmitZeroStringToSimpleForm() -> Result<(), Error> {
    base::test_submit_zero_string_to_simple_form::<Subject>()
}

#[test]
fn testPostMaxSizeErrorReplacesTheErrorsOfTheDiscardedSubmission() -> Result<(), Error> {
    base::test_post_max_size_error_replaces_the_errors_of_the_discarded_submission::<Subject>()
}
