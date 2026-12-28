//! Port of Extension/Core/Type/FileTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/FileTypeTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::abstract_extension::AbstractExtension;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::core_extension::CoreLoader;
use php2rs_rustfony_form::extension::core::types::file_type;
use php2rs_rustfony_form::extension::http_foundation::HttpFoundationRequestHandler;
use php2rs_rustfony_form::form_builder_interface::FormBuilderRef;
use php2rs_rustfony_form::form_error_iterator::ErrorItem;
use php2rs_rustfony_form::form_event::listener;
use php2rs_rustfony_form::form_events;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::FormRef;
use php2rs_rustfony_form::native_request_handler::NativeRequestHandler;
use php2rs_rustfony_form::request_handler_interface::RequestHandlerRef;
use symfony_http_foundation::file::File;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_translation_contracts::TranslatorTrait;

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::assert_array_is_rejected;

const CASE: Case = Case::new(file_type::CLASS);

/// `UPLOAD_ERR_OK`.
const UPLOAD_ERR_OK: i64 = 0;

/// `$this->factory`, with `getExtensions()`: a `CoreExtension` with an
/// `IdentityTranslator`.
fn factory() -> FormFactoryRef {
    let mut builder = FormFactoryBuilder::new(true);
    builder.add_extension(Arc::new(AbstractExtension::new(CoreLoader::new(
        None,
        None,
        Some(Arc::new(TranslatorTrait::new())),
    ))));
    builder.get_form_factory()
}

/// `__DIR__.'/../../../Fixtures/'.$name`.
fn fixture(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/form/Tests/Fixtures")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// A request handler of `requestHandlerProvider()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handler {
    HttpFoundation,
    Native,
}

/// `requestHandlerProvider()`.
const HANDLERS: [Handler; 2] = [Handler::HttpFoundation, Handler::Native];

impl Handler {
    fn request_handler(self) -> RequestHandlerRef {
        match self {
            Self::HttpFoundation => Arc::new(HttpFoundationRequestHandler::default()),
            Self::Native => Arc::new(NativeRequestHandler::default()),
        }
    }

    /// `createUploadedFile($requestHandler, $path, $originalName, $errorCode)`.
    fn uploaded_file(self, path: &str, original_name: &str, error_code: i64) -> Value {
        match self {
            Self::HttpFoundation => Value::new_object(
                UploadedFile::new(
                    path.as_bytes().to_vec(),
                    original_name,
                    None,
                    Some(error_code),
                    true,
                )
                .unwrap_or_else(|e| panic!("uploaded file: {e:?}")),
            ),
            Self::Native => Value::from(arr![
                "name" => original_name,
                "error" => error_code,
                "type" => "text/plain",
                "tmp_name" => path,
                "size" => Value::Null,
            ]),
        }
    }
}

/// `$this->factory->createBuilder(static::TESTED_TYPE, null, $options)
/// ->setRequestHandler($requestHandler)`.
fn builder_with(handler: Handler, options: PhpArray) -> Result<FormBuilderRef, Error> {
    let builder = factory().create_builder(CASE.tested_type, Value::Null, options)?;
    builder.set_request_handler(handler.request_handler())?;
    Ok(builder)
}

/// `builder_with($requestHandler, $options)->getForm()`.
fn form_with(handler: Handler, options: PhpArray) -> Result<FormRef, Error> {
    builder_with(handler, options)?.get_form()
}

/// `$form->getErrors()[$index]->getMessage()`.
fn error_message(form: &FormRef, index: usize) -> Result<String, Error> {
    let errors = form.get_errors(false, true)?;
    match errors.iter().nth(index).and_then(ErrorItem::error) {
        Some(error) => Ok(error.get_message().to_owned()),
        None => panic!("no error {index}"),
    }
}

/// `assertMatchesRegularExpression($pattern, $string)`.
#[track_caller]
fn assert_matches(pattern: &str, string: &str) {
    let matched = Pcre::new(pattern.as_bytes())
        .ok()
        .and_then(|regex| regex.captures_from(string.as_bytes(), 0).ok())
        .flatten()
        .is_some();
    assert!(matched, "{string:?} does not match {pattern}");
}

// https://github.com/symfony/symfony/pull/5028
#[test]
fn testSetData() -> Result<(), Error> {
    let form = factory()
        .create_builder(CASE.tested_type, Value::Null, PhpArray::new())?
        .get_form()?;
    let data = Value::new_object(
        File::new(fixture("foo").into_bytes(), false).unwrap_or_else(|e| panic!("file: {e:?}")),
    );

    form.set_data(data.clone())?;

    // Ensures the data class is defined to accept File instance
    assert_identical(&data, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmit() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, PhpArray::new())?;
        let data = handler.uploaded_file(&fixture("foo"), "foo.jpg", UPLOAD_ERR_OK);

        form.submit(data.clone(), true)?;

        assert_identical(&data, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testSetDataMultiple() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, arr!["multiple" => true])?;

        let data = Value::from(list![
            handler.uploaded_file(&fixture("foo"), "foo.jpg", UPLOAD_ERR_OK),
            handler.uploaded_file(&fixture("foo2"), "foo2.jpg", UPLOAD_ERR_OK),
        ]);

        form.set_data(data.clone())?;
        assert_identical(&data, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testSubmitMultiple() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, arr!["multiple" => true])?;

        let data = Value::from(list![
            handler.uploaded_file(&fixture("foo"), "foo.jpg", UPLOAD_ERR_OK),
            handler.uploaded_file(&fixture("foo2"), "foo2.jpg", UPLOAD_ERR_OK),
        ]);

        form.submit(data.clone(), true)?;
        assert_identical(&data, &form.get_data()?);

        let view = form.create_view(None)?;
        assert_identical(&Value::from("file[]"), &view.var("full_name"));
        let attr = match view.var("attr") {
            Value::Array(attr) => attr,
            _ => PhpArray::new(),
        };
        assert!(attr.contains_key(&Key::from("multiple")));
    }
    Ok(())
}

#[test]
fn testDontPassValueToView() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, PhpArray::new())?;
        form.submit(
            Value::from(arr![
                "file" => handler.uploaded_file(&fixture("foo"), "foo.jpg", UPLOAD_ERR_OK),
            ]),
            true,
        )?;

        assert_eq!(
            Value::from(""),
            form.create_view(None)?.var("value"),
            "{handler:?}"
        );
    }
    Ok(())
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    let view = factory()
        .create(CASE.tested_type, Value::Null, PhpArray::new())?
        .create_view(None)?;

    assert_identical(&Value::Bool(true), &view.var("multipart"));
    Ok(())
}

#[test]
fn testSubmitNullWhenMultiple() -> Result<(), Error> {
    let form = factory().create(CASE.tested_type, Value::Null, arr!["multiple" => true])?;
    // submitted data when an input file is uploaded without choosing any file
    form.submit(Value::from(list![Value::Null]), true)?;

    let empty = Value::from(PhpArray::new());
    assert_identical(&empty, &form.get_data()?);
    assert_identical(&empty, &form.get_norm_data()?);
    assert_identical(&empty, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmittedFilePathsAreDropped() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, PhpArray::new())?;
        form.submit(Value::from("file:///etc/passwd"), true)?;

        assert_identical(&Value::Null, &form.get_data()?);
        assert_identical(&Value::Null, &form.get_norm_data()?);
        assert_identical(&Value::from(""), &form.get_view_data()?);
    }
    Ok(())
}

#[test]
fn testMultipleSubmittedFilePathsAreDropped() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, arr!["multiple" => true])?;
        form.submit(
            Value::from(list![
                "file:///etc/passwd",
                Handler::HttpFoundation.uploaded_file(&fixture("foo"), "foo.jpg", UPLOAD_ERR_OK),
                Handler::Native.uploaded_file(&fixture("foo2"), "foo2.jpg", UPLOAD_ERR_OK),
            ]),
            true,
        )?;

        let count = match form.get_data()? {
            Value::Array(data) => data.len(),
            _ => 0,
        };
        assert_eq!(1, count, "{handler:?}");
    }
    Ok(())
}

#[test]
fn testSubmitNonArrayValueWhenMultiple() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, arr!["multiple" => true])?;
        form.submit(Value::Null, true)?;

        let empty = Value::from(PhpArray::new());
        assert_identical(&empty, &form.get_data()?);
        assert_identical(&empty, &form.get_norm_data()?);
        assert_identical(&empty, &form.get_view_data()?);
    }
    Ok(())
}

#[test]
fn testSubmitArrayValueWhenNotMultipleButAllowed() -> Result<(), Error> {
    for handler in HANDLERS {
        let form = form_with(handler, arr!["allow_array_submission" => true])?;
        form.submit(Value::from(list!["file.txt"]), true)?;

        assert_array_is_rejected(&form);
    }
    Ok(())
}

#[test]
fn testArraySetByPreSubmitListenersIsDiscardedWhenNotAllowed() -> Result<(), Error> {
    for handler in HANDLERS {
        let builder = builder_with(handler, PhpArray::new())?;
        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(|event| event.set_data(Value::from(list!["file.txt"]))),
            1,
        )?;
        let form = builder.get_form()?;
        form.submit(Value::from("file.txt"), true)?;

        assert_identical(&Value::Null, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testPreSubmitListenersCanTurnArraysIntoFileUploads() -> Result<(), Error> {
    let file = Handler::Native.uploaded_file(&fixture("foo"), "foo.jpg", UPLOAD_ERR_OK);

    let builder = builder_with(Handler::Native, arr!["allow_array_submission" => true])?;
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(|event| {
            let upload = match event.get_data() {
                Value::Array(data) => data.get(&Key::from("upload")).cloned(),
                _ => None,
            };
            event.set_data(upload.unwrap_or_default())
        }),
        0,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from(arr!["upload" => file.clone()]), true)?;

    assert!(form.is_synchronized());
    assert_identical(&file, &form.get_data()?);
    Ok(())
}

/// `uploadFileErrorCodes()`.
const UPLOAD_FILE_ERROR_CODES: [(&str, i64, &str); 8] = [
    ("no error", UPLOAD_ERR_OK, ""),
    (
        "upload_max_filesize ini directive",
        1,
        r"/The file is too large. Allowed maximum size is \d+ \S+\./",
    ),
    ("MAX_FILE_SIZE from form", 2, r"/The file is too large\./"),
    (
        "partially uploaded",
        3,
        r"/The file could not be uploaded\./",
    ),
    ("no file upload", 4, r"/The file could not be uploaded\./"),
    (
        "missing temporary directory",
        6,
        r"/The file could not be uploaded\./",
    ),
    ("write failure", 7, r"/The file could not be uploaded\./"),
    (
        "stopped by extension",
        8,
        r"/The file could not be uploaded\./",
    ),
];

/// The checks of the failed upload tests: `$errors` errors, each one
/// matching the expected message.
fn assert_upload_errors(
    form: &FormRef,
    error_code: i64,
    expected: &str,
    errors: usize,
) -> Result<(), Error> {
    if error_code == UPLOAD_ERR_OK {
        assert!(form.is_valid()?);
    } else {
        assert!(!form.is_valid()?);
        if errors > 1 {
            assert_eq!(errors, form.get_errors(false, true)?.count());
        }
        for index in 0..errors {
            assert_matches(expected, &error_message(form, index)?);
        }
    }
    Ok(())
}

/// A `$_FILES` entry of the native request handler tests.
fn native_file(name: &str, error_code: i64) -> Value {
    Value::from(arr![
        "name" => name,
        "type" => "text/plain",
        "tmp_name" => "owfdskjasdfsa",
        "error" => error_code,
        "size" => 100,
    ])
}

#[test]
fn testFailedFileUploadIsTurnedIntoFormErrorUsingHttpFoundationRequestHandler() -> Result<(), Error>
{
    for (_name, error_code, expected) in UPLOAD_FILE_ERROR_CODES {
        let form = form_with(Handler::HttpFoundation, PhpArray::new())?;
        form.submit(
            Handler::HttpFoundation.uploaded_file(&fixture("foo"), "foo", error_code),
            true,
        )?;

        assert_upload_errors(&form, error_code, expected, 1)?;
    }
    Ok(())
}

#[test]
fn testFailedFileUploadIsTurnedIntoFormErrorUsingNativeRequestHandler() -> Result<(), Error> {
    for (_name, error_code, expected) in UPLOAD_FILE_ERROR_CODES {
        let form = form_with(Handler::Native, PhpArray::new())?;
        form.submit(native_file("foo.txt", error_code), true)?;

        assert_upload_errors(&form, error_code, expected, 1)?;
    }
    Ok(())
}

#[test]
fn testMultipleSubmittedFailedFileUploadsAreTurnedIntoFormErrorUsingHttpFoundationRequestHandler()
-> Result<(), Error> {
    for (_name, error_code, expected) in UPLOAD_FILE_ERROR_CODES {
        let form = form_with(Handler::HttpFoundation, arr!["multiple" => true])?;
        form.submit(
            Value::from(list![
                Handler::HttpFoundation.uploaded_file(&fixture("foo"), "foo", error_code),
                Handler::HttpFoundation.uploaded_file(&fixture("foo"), "bar", error_code),
            ]),
            true,
        )?;

        assert_upload_errors(&form, error_code, expected, 2)?;
    }
    Ok(())
}

#[test]
fn testMultipleSubmittedFailedFileUploadsAreTurnedIntoFormErrorUsingNativeRequestHandler()
-> Result<(), Error> {
    for (_name, error_code, expected) in UPLOAD_FILE_ERROR_CODES {
        let form = form_with(Handler::Native, arr!["multiple" => true])?;
        form.submit(
            Value::from(list![
                native_file("foo.txt", error_code),
                native_file("bar.txt", error_code),
            ]),
            true,
        )?;

        assert_upload_errors(&form, error_code, expected, 2)?;
    }
    Ok(())
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("empty"), Value::Null)
}
