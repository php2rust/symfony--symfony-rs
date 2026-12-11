//! Port of Extension/HttpFoundation/HttpFoundationRequestHandlerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/HttpFoundation/HttpFoundationRequestHandlerTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php_value::{Handle, PhpArray, PhpString, Value};
use symfony_form::exception::Error;
use symfony_form::extension::http_foundation::{
    FormTypeHttpFoundationExtension, HttpFoundationRequestHandler,
};
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_type_extension_interface::FormTypeExtensionRef;
use symfony_form::forms;
use symfony_form::request_handler_interface::RequestHandlerRef;
use symfony_form::util::server_params::ServerParams;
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
