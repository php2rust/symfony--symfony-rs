//! Port of Symfony\Component\Form\Extension\Core\Type\FileType.php.
//!
//! `getMaxFilesize()` reads PHP's default `upload_max_filesize`, `2M`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/FileType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Number, PhpArray, PhpString, Value};
use symfony_http_foundation::file;
use symfony_http_foundation::uploaded_file::{DEFAULT_UPLOAD_MAX_FILESIZE, parse_filesize};
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_translation_contracts::{TranslatorInterface, strtr};

use super::{option, resolver_error};
use crate::callable::Callable;
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_error::{FormError, FormErrorRef};
use crate::form_event::listener;
use crate::form_interface::{FormRef, form_object};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::{form_events, php};

/// `FileType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType";

/// `FileType::KIB_BYTES`.
pub const KIB_BYTES: i64 = 1024;
/// `FileType::MIB_BYTES`.
pub const MIB_BYTES: i64 = 1_048_576;

/// `UPLOAD_ERR_INI_SIZE`.
const UPLOAD_ERR_INI_SIZE: i64 = 1;
/// `UPLOAD_ERR_FORM_SIZE`.
const UPLOAD_ERR_FORM_SIZE: i64 = 2;

/// `FileType`: a file input. Its submitted data is always an uploaded
/// file (or a list of them).
#[derive(Clone, Default)]
pub struct FileType {
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl std::fmt::Debug for FileType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileType")
            .field("translator", &self.translator.is_some())
            .finish()
    }
}

/// `self::SUFFIXES[$coef]`.
const fn suffix(coef: i64) -> &'static str {
    match coef {
        KIB_BYTES => "KiB",
        MIB_BYTES => "MiB",
        _ => "bytes",
    }
}

/// `$a / $b` with PHP's `/`: an `int` when the division is exact.
fn divide(a: Number, b: i64) -> Number {
    match a {
        Number::Int(a) if b != 0 && a % b == 0 => Number::Int(a / b),
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
        Number::Int(a) => Number::Float(a as f64 / b as f64),
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
        Number::Float(a) => Number::Float(a / b as f64),
    }
}

/// `(string) $number`.
fn number_string(number: Number) -> String {
    let value = match number {
        Number::Int(i) => Value::Int(i),
        Number::Float(f) => Value::Float(f),
    };
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `round($number, $places)`: always a float.
fn round(number: Number, places: usize) -> Number {
    #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
    let value = match number {
        Number::Int(i) => i as f64,
        Number::Float(f) => f,
    };
    Number::Float(php::round(value, places))
}

/// `FileType::moreDecimalsThan($double, $numberOfDecimals)`.
fn more_decimals_than(double: &str, number_of_decimals: usize) -> bool {
    let value = double.parse::<f64>().unwrap_or(0.0);
    double.len() > number_string(round(Number::Float(value), number_of_decimals)).len()
}

/// `FileType::factorizeSizes($size, $limit)`: the limit in the largest
/// unit that shows it with at most two decimals, and the unit.
fn factorize_sizes(size: i64, limit: Number) -> (String, &'static str) {
    let mut coef = MIB_BYTES;
    let coef_factor = KIB_BYTES;

    let mut limit_as_string = number_string(divide(limit, coef));

    // Restrict the limit to 2 decimals (without rounding! we
    // need the precise value)
    while more_decimals_than(&limit_as_string, 2) {
        coef /= coef_factor;
        limit_as_string = number_string(divide(limit, coef));
    }

    // Convert size to the same measure, but round to 2 decimals
    let mut size_as_string = number_string(round(divide(Number::Int(size), coef), 2));

    // If the size and limit produce the same string output
    // (due to rounding), reduce the coefficient. (Stops at bytes: PHP
    // would go on with a float coefficient that has no suffix.)
    while size_as_string == limit_as_string && coef > 1 {
        coef /= coef_factor;
        limit_as_string = number_string(divide(limit, coef));
        size_as_string = number_string(round(divide(Number::Int(size), coef), 2));
    }

    (limit_as_string, suffix(coef))
}

impl FileType {
    /// `new FileType($translator)`.
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self { translator }
    }

    /// `FileType::getMaxFilesize()`: `upload_max_filesize` in bytes.
    fn get_max_filesize() -> Number {
        parse_filesize(DEFAULT_UPLOAD_MAX_FILESIZE)
    }

    /// `getFileUploadError($errorCode)`.
    fn get_file_upload_error(&self, error_code: i64) -> Result<FormErrorRef, Error> {
        let mut message_parameters = PhpArray::new();

        let message_template = if error_code == UPLOAD_ERR_INI_SIZE {
            let (limit_as_string, suffix) = factorize_sizes(0, Self::get_max_filesize());
            message_parameters.insert(Key::from("{{ limit }}"), Value::from(limit_as_string));
            message_parameters.insert(Key::from("{{ suffix }}"), Value::from(suffix));
            "The file is too large. Allowed maximum size is {{ limit }} {{ suffix }}."
        } else if error_code == UPLOAD_ERR_FORM_SIZE {
            "The file is too large."
        } else {
            "The file could not be uploaded."
        };

        let message: PhpString = match &self.translator {
            Some(translator) => translator
                .trans(
                    Some(message_template.as_bytes()),
                    &message_parameters,
                    Some("validators"),
                    None,
                )
                .map_err(Error::php)?,
            None => strtr(message_template.as_bytes(), &message_parameters).map_err(Error::php)?,
        };

        Ok(FormError::file_upload_error(
            message.to_string_lossy().into_owned(),
            Some(message_template),
            message_parameters,
        ))
    }

    /// The `PRE_SUBMIT` listener: the submitted data becomes an uploaded
    /// file, a list of them, or `null`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the options that upstream's closure reads"
    )]
    fn pre_submit(
        &self,
        event: &mut crate::form_event::FormEvent,
        multiple: bool,
        allow_array_submission: bool,
    ) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        let request_handler = form.get_config().get_request_handler()?;

        if multiple {
            let mut data = Vec::new();
            let files = match event.get_data() {
                Value::Array(files) => files.values().cloned().collect(),
                _ => Vec::new(),
            };

            for file in files {
                if request_handler.is_file_upload(&file)? {
                    if let Some(error_code) = request_handler.get_upload_file_error(&file)? {
                        form.add_error(self.get_file_upload_error(error_code)?)?;
                    }
                    data.push(file);
                }
            }

            // Since the array is never considered empty in the view data format
            // on submission, we need to evaluate the configured empty data here
            let data = if data.is_empty() {
                let empty_data = form.get_config().get_empty_data();
                match Callable::from_value(&empty_data) {
                    Some(closure) => {
                        closure.call(&[form_object(&form), Value::Array(PhpArray::new())])?
                    }
                    None => empty_data,
                }
            } else {
                Value::Array(PhpArray::list(data))
            };

            event.set_data(data)
        } else {
            let data = event.get_data().clone();
            if request_handler.is_file_upload(&data)? {
                if let Some(error_code) = request_handler.get_upload_file_error(&data)? {
                    form.add_error(self.get_file_upload_error(error_code)?)?;
                }
                Ok(())
            } else if allow_array_submission && matches!(data, Value::Array(_)) {
                Ok(())
            } else {
                event.set_data(Value::Null)
            }
        }
    }
}

impl FormTypeInterface for FileType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        // Ensure that submitted data is always an uploaded file or an array of some
        let multiple = option(options, "multiple").is_truthy();
        let allow_array_submission = option(options, "allow_array_submission").is_truthy();
        let this = self.clone();
        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |event| this.pre_submit(event, multiple, allow_array_submission)),
            0,
        )
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        let multiple = option(options, "multiple").is_truthy();
        view.with_vars(|vars| -> Result<(), Error> {
            if multiple {
                let full_name = vars
                    .get(&Key::from("full_name"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let mut full_name = php::string_cast(&full_name)?.as_bytes().to_vec();
                full_name.extend_from_slice(b"[]");
                vars.insert(
                    Key::from("full_name"),
                    Value::from(PhpString::from(full_name)),
                );
                let mut attr = match vars.get(&Key::from("attr")) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                attr.insert(Key::from("multiple"), Value::from("multiple"));
                vars.insert(Key::from("attr"), Value::Array(attr));
            }

            vars.insert(Key::from("type"), Value::from("file"));
            vars.insert(Key::from("value"), Value::from(""));
            Ok(())
        })
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = (form, options);
        view.set_var("multipart", Value::Bool(true));
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        // `class_exists(File::class)`: symfony/http-foundation is a
        // dependency.
        php::declare_class(file::CLASS);
        let data_class = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("multiple")?.is_truthy() {
                Value::Null
            } else {
                Value::from(file::CLASS)
            })
        });

        let empty_data = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("multiple")?.is_truthy() {
                Value::Array(PhpArray::new())
            } else {
                Value::Null
            })
        });

        resolver
            .set_defaults([
                ("compound", DefaultValue::from(false)),
                ("data_class", data_class),
                ("empty_data", empty_data),
                ("multiple", DefaultValue::from(false)),
                ("allow_file_upload", DefaultValue::from(true)),
                (
                    "invalid_message",
                    DefaultValue::from("Please select a valid file."),
                ),
            ])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "file".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
