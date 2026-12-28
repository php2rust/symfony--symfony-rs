//! Port of Extension/HttpFoundation/HttpFoundationRequestHandlerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/HttpFoundation/HttpFoundationRequestHandlerTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::collection_type;
use php2rs_rustfony_form::extension::http_foundation::{
    FormTypeHttpFoundationExtension, HttpFoundationRequestHandler,
};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionRef;
use php2rs_rustfony_form::request_handler_interface::RequestHandlerRef;
use php2rs_rustfony_form::util::server_params::ServerParams;
use php2rs_rustfony_form::{Callable, forms};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::uploaded_file::UploadedFile;

use crate::abstract_request_handler_test_case::{self as base, Test};
use crate::common::{assert_exception, object};

/// `__DIR__.'/../../Fixtures/'.$name`.
fn fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/form/Tests/Fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// `new UploadedFile(__DIR__.'/../../Fixtures/foo'.$suffix, 'foo'.$suffix,
/// null, $error, true)`.
fn uploaded_file(suffix: &str, error: Option<i64>) -> Value {
    let name = format!("foo{suffix}");
    match UploadedFile::new(fixture(&name), name.as_str(), None, error, true) {
        Ok(file) => Value::new_object(file),
        Err(error) => panic!("uploaded file: {error:?}"),
    }
}

/// `HttpFoundationRequestHandlerTest`'s part of the shared tests.
struct Subject;

impl base::Subject for Subject {
    fn request_handler(server_params: ServerParams) -> RequestHandlerRef {
        Arc::new(HttpFoundationRequestHandler::new(Some(server_params)))
    }

    /// `Request::create('http://localhost', $method, $data, [], $files)`.
    fn set_request_data(method: &str, data: PhpArray, files: PhpArray) -> Value {
        let request = Request::create_with(
            "http://localhost",
            Create {
                method: Some(PhpString::from(method)),
                parameters: data,
                files,
                ..Create::default()
            },
        )
        .unwrap_or_else(|error| panic!("request: {error:?}"));
        RequestObject::value(Handle::new(request))
    }

    fn uploaded_file(suffix: &str) -> Value {
        uploaded_file(suffix, None)
    }

    fn invalid_file() -> Value {
        Value::from("file:///etc/passwd")
    }

    fn failed_uploaded_file(error_code: i64) -> Value {
        uploaded_file("", Some(error_code))
    }

    /// `Forms::createFormFactoryBuilder()->addTypeExtension(new
    /// FormTypeHttpFoundationExtension($this->requestHandler))->getFormFactory()`.
    fn form_factory(handler: &RequestHandlerRef) -> Option<FormFactoryRef> {
        let extension: FormTypeExtensionRef = Arc::new(FormTypeHttpFoundationExtension::new(Some(
            Arc::clone(handler),
        )));
        Some(
            forms::create_form_factory_builder()
                .add_type_extension(&extension)
                .get_form_factory(),
        )
    }
}

#[test]
fn testRequestShouldNotBeNull() -> Result<(), Error> {
    let test = Test::<Subject>::set_up();
    let form = test.create_form("name", Some("GET"), false)?;
    assert_exception(
        "UnexpectedTypeException",
        test.request_handler.handle_request(&form, &Value::Null),
    );
    Ok(())
}

#[test]
fn testRequestShouldBeInstanceOfRequest() -> Result<(), Error> {
    let test = Test::<Subject>::set_up();
    let form = test.create_form("name", Some("GET"), false)?;
    assert_exception(
        "UnexpectedTypeException",
        test.request_handler
            .handle_request(&form, &object(PhpArray::new())),
    );
    Ok(())
}

#[test]
fn testPatchSkipsDeleteEmptyForUnsubmittedCollectionEntries() -> Result<(), Error> {
    let mut test = Test::<Subject>::set_up();
    let checked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&checked);
    let delete_empty = Callable::new(move |arguments| {
        let value = arguments.first().cloned().unwrap_or_default();
        let is_null = value.is_null();
        if let Ok(mut seen) = seen.lock() {
            seen.push(value);
        }
        Ok(Value::Bool(is_null))
    });
    let factory = <Subject as base::Subject>::form_factory(&test.request_handler)
        .unwrap_or_else(|| panic!("no factory"));
    let form = factory.create_named(
        "collection",
        collection_type::CLASS,
        Value::from(list!["kept", "", "original"]),
        arr![
            "method" => "PATCH",
            "allow_add" => true,
            "delete_empty" => delete_empty.to_value(),
        ],
    )?;

    test.set_request_data(
        "PATCH",
        arr!["collection" => arr![2 => "updated", 3 => ""]],
        PhpArray::new(),
    );
    form.handle_request(&test.request)?;

    assert_eq!(Value::from(list!["kept", "", "updated"]), form.get_data()?);
    let checked = checked.lock().map(|checked| checked.clone());
    assert_eq!(
        Some(vec![Value::from("updated"), Value::Null]),
        checked.ok()
    );
    assert!(!form.get("0")?.is_submitted());
    assert!(!form.get("1")?.is_submitted());
    assert!(form.get("2")?.is_submitted());
    assert!(!form.has("3"));
    assert!(form.is_valid()?);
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
