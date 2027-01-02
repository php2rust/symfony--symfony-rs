//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\RequestPayloadValueResolver.php:
//! maps the query string, the request payload or uploaded files to a
//! controller argument with `#[MapQueryString]`, `#[MapRequestPayload]`
//! or `#[MapUploadedFile]`, and validates it.
//!
//! The serializer and the validator depend on this crate (their data
//! collectors), so it cannot depend on them: the resolver is given a
//! [`PayloadSerializer`] (`SerializerInterface&DenormalizerInterface`) and
//! a [`PayloadValidator`] (`ValidatorInterface`), which those crates
//! implement for their own types. The serializer's exceptions reach the
//! resolver as [`PayloadError`]s, sorted as its `catch` blocks sort them;
//! the validator's violations as a [`PayloadViolationList`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/RequestPayloadValueResolver.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_translation_contracts::TranslatorInterface;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_attributes_listener;
use crate::controller_metadata::ArgumentMetadata;
use crate::event::{ControllerArgumentsEvent, ExpressionEvaluator};
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use crate::http_kernel::KernelEvents;
use crate::map_payload_attribute::{
    MapPayloadAttribute, MapQueryString, MapRequestPayload, MapUploadedFile,
    REQUEST_PAYLOAD_VALUE_RESOLVER,
};
use crate::uploaded_file_reference::UploadedFileReference;

/// `Symfony\Component\Validator\Constraints\All`.
const ALL: &str = "Symfony\\Component\\Validator\\Constraints\\All";
/// `Symfony\Component\Validator\Constraints\GroupSequence`.
const GROUP_SEQUENCE: &str = "Symfony\\Component\\Validator\\Constraints\\GroupSequence";

/// A `NotNormalizableValueException` of a `PartialDenormalizationException`.
#[derive(Debug, Clone, Default)]
pub struct NotNormalizableError {
    /// `getMessage()`.
    pub message: PhpString,
    /// `getPath()`.
    pub path: Option<String>,
    /// `getExpectedTypes()`.
    pub expected_types: Option<Vec<String>>,
    /// `canUseMessageForUser()`.
    pub can_use_message_for_user: bool,
}

/// What the serializer threw, as the resolver's `catch` blocks see it.
#[derive(Debug, Clone)]
pub enum PayloadError {
    /// `PartialDenormalizationException`: the data, the not normalizable
    /// value errors and the extra attributes of `getExtraAttributesError()`.
    PartialDenormalization {
        data: Value,
        errors: Vec<NotNormalizableError>,
        extra_attributes: Option<Vec<String>>,
        error: Throwable,
    },
    /// `UnsupportedFormatException`.
    UnsupportedFormat(Throwable),
    /// `NotEncodableValueException` (not an `UnsupportedFormatException`).
    NotEncodableValue(Throwable),
    /// `UnexpectedPropertyException`: its `$property`.
    UnexpectedProperty { property: String, error: Throwable },
    /// The serializer's `InvalidArgumentException` (or a subclass).
    InvalidArgument(Throwable),
    /// `NotNormalizableValueException`.
    NotNormalizable(Throwable),
    /// Anything else.
    Other(Throwable),
}

/// What `NotNormalizableValueException::createForUnexpectedDataType()` takes
/// for a value of another type; its message can be used for the user.
#[derive(Debug, Clone)]
pub struct UnexpectedData {
    pub message: String,
    pub data: Value,
    pub expected_type: &'static str,
    pub path: Option<String>,
    pub previous: Option<Throwable>,
}

impl PayloadError {
    /// The exception itself.
    pub fn throwable(&self) -> Throwable {
        match self {
            Self::PartialDenormalization { error, .. }
            | Self::UnsupportedFormat(error)
            | Self::NotEncodableValue(error)
            | Self::UnexpectedProperty { error, .. }
            | Self::InvalidArgument(error)
            | Self::NotNormalizable(error)
            | Self::Other(error) => error.clone(),
        }
    }
}

/// `SerializerInterface&DenormalizerInterface`: what the resolver calls.
pub trait PayloadSerializer: Send + Sync {
    /// `denormalize($data, $type, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn denormalize(
        &self,
        data: &Value,
        type_: &str,
        format: Option<&str>,
        context: &PhpArray,
    ) -> Result<Value, PayloadError>;

    /// `deserialize($data, $type, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn deserialize(
        &self,
        data: &PhpString,
        type_: &str,
        format: &str,
        context: &PhpArray,
    ) -> Result<Value, PayloadError>;

    /// `$serializer instanceof DecoderInterface &&
    /// $serializer->supportsDecoding($format)`.
    fn supports_decoding(&self, _format: &str) -> bool {
        false
    }

    /// `decode($data, $format, $context)`, or `None` when the serializer is
    /// not a `DecoderInterface`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn decode(
        &self,
        _data: &PhpString,
        _format: &str,
        _context: &PhpArray,
    ) -> Result<Option<Value>, PayloadError> {
        Ok(None)
    }

    /// `new PartialDenormalizationException(null,
    /// [NotNormalizableValueException::createForUnexpectedDataType(...)])`:
    /// the exception classes are the serializer's.
    fn unexpected_data_type(&self, error: UnexpectedData) -> PayloadError {
        PayloadError::PartialDenormalization {
            data: Value::Null,
            errors: vec![NotNormalizableError {
                message: PhpString::from(error.message),
                path: error.path,
                expected_types: Some(vec![error.expected_type.to_owned()]),
                can_use_message_for_user: true,
            }],
            extra_attributes: None,
            error: exception(PhpClass::UnexpectedValueException, ""),
        }
    }

    /// The names in the native type of a class's property
    /// (`ReflectionProperty::getType()`: the named type, or those of a
    /// union): the reflection is the serializer's. None for an unknown
    /// class or property.
    fn native_type_names(&self, _class: &str, _property: &str) -> Vec<String> {
        Vec::new()
    }
}

/// `new ConstraintViolation($message, $messageTemplate, $parameters, null,
/// $propertyPath, null)`.
#[derive(Debug, Clone)]
pub struct PayloadViolation {
    pub message: PhpString,
    pub template: PhpString,
    pub parameters: PhpArray,
    pub property_path: String,
}

/// A `ConstraintViolationList`.
pub trait PayloadViolationList: fmt::Debug + Send + Sync {
    /// `count()`.
    fn count(&self) -> usize;

    /// `add(new ConstraintViolation(...))`.
    fn add(&mut self, violation: PayloadViolation);

    /// `addAll($list)`.
    fn add_all(&mut self, other: &dyn PayloadViolationList);

    /// Each violation's `getPropertyPath()` and `getMessage()`.
    fn messages(&self) -> Vec<(PhpString, PhpString)>;

    /// The list, for the validator that made it.
    fn as_any(&self) -> &dyn Any;
}

/// `ValidatorInterface`: what the resolver calls.
pub trait PayloadValidator: Send + Sync {
    /// `new ConstraintViolationList()`.
    fn violation_list(&self) -> Box<dyn PayloadViolationList>;

    /// `validate($value, $constraints, $groups)`.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    fn validate(
        &self,
        value: &Value,
        constraints: &Value,
        groups: &Value,
    ) -> Result<Box<dyn PayloadViolationList>, Throwable>;

    /// `startContext()->atPath($path)->validate($value, $constraints,
    /// $groups)->getViolations()`.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    fn validate_at_path(
        &self,
        path: &str,
        value: &Value,
        constraints: &Value,
        groups: &Value,
    ) -> Result<Box<dyn PayloadViolationList>, Throwable>;

    /// `new Assert\All($constraints)`.
    ///
    /// # Errors
    ///
    /// What the constraint's constructor throws.
    fn all(&self, constraints: &Value) -> Result<Value, Throwable>;

    /// `new ValidationFailedException($value, $violations)`.
    fn validation_failed(&self, value: &Value, violations: &dyn PayloadViolationList) -> Throwable;
}

fn exception(class: PhpClass, message: impl Into<String>) -> Throwable {
    PhpException::new(class, message.into()).throwable()
}

fn near_miss(message: String) -> Throwable {
    PhpException::new(PhpClass::NearMissValueResolverException, message).throwable()
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

fn http(status: i64, message: impl Into<PhpString>, previous: Option<Throwable>) -> Throwable {
    HttpException::from_status_code(
        status,
        HttpArgs {
            message: message.into(),
            previous,
            ..HttpArgs::default()
        },
    )
    .throwable()
}

/// `$value instanceof $class` (its own class included).
fn is_instance(value: &Value, class: &str) -> bool {
    matches!(value, Value::Object(o)
        if o.class().eq_ignore_ascii_case(class) || o.instance_of(class))
}

/// `RequestPayloadValueResolver` (`@final`).
#[derive(Clone)]
pub struct RequestPayloadValueResolver {
    serializer: Arc<dyn PayloadSerializer>,
    validator: Option<Arc<dyn PayloadValidator>>,
    translator: Option<Arc<dyn TranslatorInterface>>,
    translation_domain: String,
    expression_language: Option<Arc<dyn ExpressionEvaluator>>,
}

impl fmt::Debug for RequestPayloadValueResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestPayloadValueResolver")
            .field("validator", &self.validator.is_some())
            .field("translator", &self.translator.is_some())
            .field("translation_domain", &self.translation_domain)
            .finish_non_exhaustive()
    }
}

/// `_max_collected_denormalization_errors` of the two contexts.
const MAX_COLLECTED_ERRORS: u16 = 50;

/// `CONTEXT_DENORMALIZE` and `CONTEXT_DESERIALIZE`.
fn collect_errors_context() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert("collect_denormalization_errors", Value::Bool(true));
    context.insert(
        "_max_collected_denormalization_errors",
        Value::Int(MAX_COLLECTED_ERRORS.into()),
    );
    context
}

/// `$a + $b`: the keys of `$a`, then those of `$b` it lacks.
fn union(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = a.clone();
    for (key, value) in b.iter() {
        if out.get(key).is_none() {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

impl RequestPayloadValueResolver {
    /// `Symfony\Component\HttpKernel\Controller\ArgumentResolver\RequestPayloadValueResolver`.
    pub const CLASS: &'static str = REQUEST_PAYLOAD_VALUE_RESOLVER;

    /// `new RequestPayloadValueResolver($serializer, $validator,
    /// $translator, $translationDomain = 'validators',
    /// $expressionLanguage)`.
    pub fn new(
        serializer: Arc<dyn PayloadSerializer>,
        validator: Option<Arc<dyn PayloadValidator>>,
        translator: Option<Arc<dyn TranslatorInterface>>,
        translation_domain: Option<&str>,
        expression_language: Option<Arc<dyn ExpressionEvaluator>>,
    ) -> Self {
        Self {
            serializer,
            validator,
            translator,
            translation_domain: translation_domain.unwrap_or("validators").to_owned(),
            expression_language,
        }
    }

    /// `onKernelControllerArguments($event)`.
    ///
    /// # Errors
    ///
    /// An `HttpException` of the attribute's status code when the payload
    /// is invalid, the mapping's own exceptions, a `\LogicException` for an
    /// untyped argument or invalid validation groups.
    pub fn on_kernel_controller_arguments(
        &self,
        event: &ControllerArgumentsEvent,
    ) -> Result<(), Throwable> {
        let arguments = event.get_arguments();
        let mut out = Vec::with_capacity(arguments.len());

        for argument in arguments {
            let Some(attribute) = MapPayloadAttribute::of(&argument) else {
                out.push(argument);
                continue;
            };
            let validation_failed_code = attribute.validation_failed_status_code();
            let request = event.get_request();
            let Some(metadata) = attribute.metadata().cloned() else {
                out.push(argument);
                continue;
            };

            if metadata.get_type().is_none() {
                return Err(exception(
                    PhpClass::LogicException,
                    format!(
                        "Could not resolve the \"${}\" controller argument: argument should be typed.",
                        metadata.get_name()
                    ),
                ));
            }

            let payload = match &self.validator {
                Some(validator) => self.validated_payload(
                    validator.as_ref(),
                    &request,
                    &metadata,
                    &attribute,
                    event,
                    validation_failed_code,
                )?,
                None => match self.map(&request, &metadata, &attribute) {
                    Ok(payload) => payload,
                    Err(PayloadError::PartialDenormalization { errors, error, .. }) => {
                        let message = errors
                            .iter()
                            .map(|e| e.message.to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("\n");
                        return Err(http(validation_failed_code, message, Some(error)));
                    }
                    Err(PayloadError::InvalidArgument(error)) => {
                        return Err(http(validation_failed_code, error.to_string(), Some(error)));
                    }
                    Err(other) => return Err(other.throwable()),
                },
            };

            if metadata.is_variadic() {
                // array_splice($arguments, $i, 1, $payload ?? [])
                match payload {
                    Value::Array(items) => out.extend(items.values().cloned()),
                    Value::Null => {}
                    other => out.push(other),
                }
                continue;
            }

            let payload = if payload.is_null() {
                if metadata.has_default_value() {
                    metadata.get_default_value()?
                } else if metadata.is_nullable() {
                    Value::Null
                } else {
                    return Err(http(validation_failed_code, "", None));
                }
            } else {
                payload
            };

            out.push(payload);
        }

        event.set_arguments(out);
        Ok(())
    }

    /// The `if ($this->validator)` branch: the payload, its denormalization
    /// errors and its violations.
    fn validated_payload(
        &self,
        validator: &dyn PayloadValidator,
        request: &RequestHandle,
        metadata: &ArgumentMetadata,
        attribute: &MapPayloadAttribute,
        event: &ControllerArgumentsEvent,
        validation_failed_code: i64,
    ) -> Result<Value, Throwable> {
        let mut violations = validator.violation_list();
        let payload = match self.map(request, metadata, attribute) {
            Ok(payload) => payload,
            Err(PayloadError::PartialDenormalization {
                data,
                errors,
                extra_attributes,
                ..
            }) => {
                for error in errors {
                    let mut parameters = PhpArray::new();
                    let mut template = "This value was of an unexpected type.";
                    if let Some(expected_types) =
                        error.expected_types.as_ref().filter(|t| !t.is_empty())
                    {
                        template = "This value should be of type {{ type }}.";
                        parameters.insert("{{ type }}", Value::string(expected_types.join("|")));
                    }
                    if error.can_use_message_for_user {
                        parameters.insert("hint", Value::String(error.message.clone()));
                    }
                    let message = self.trans(template, &parameters)?;
                    violations.add(PayloadViolation {
                        message,
                        template: PhpString::from(template),
                        parameters,
                        property_path: error.path.unwrap_or_default(),
                    });
                }
                if let Some(extra_attributes) = extra_attributes {
                    let template = "This attribute was not expected.";
                    for extra_attribute in extra_attributes {
                        if violations.count() >= MAX_COLLECTED_ERRORS.into() {
                            break;
                        }
                        let message = self.trans(template, &PhpArray::new())?;
                        violations.add(PayloadViolation {
                            message,
                            template: PhpString::from(template),
                            parameters: PhpArray::new(),
                            property_path: extra_attribute,
                        });
                    }
                }
                data
            }
            Err(PayloadError::InvalidArgument(error)) => {
                let message = PhpString::from(error.to_string());
                violations.add(PayloadViolation {
                    message: message.clone(),
                    template: message,
                    parameters: PhpArray::new(),
                    property_path: String::new(),
                });
                Value::Null
            }
            Err(other) => return Err(other.throwable()),
        };

        if !payload.is_null() && 0 == violations.count() {
            let mut constraints = attribute.constraints();
            let non_empty = match &constraints {
                Value::Null => false,
                Value::Array(a) => !a.is_empty(),
                other => other.is_truthy(),
            };
            if matches!(payload, Value::Array(_)) && non_empty && !is_instance(&constraints, ALL) {
                constraints = validator.all(&constraints)?;
            }
            let groups = self.resolve_validation_groups(&attribute.validation_groups(), event)?;

            let found = if matches!(attribute, MapPayloadAttribute::UploadedFile(_)) {
                validator.validate_at_path(metadata.get_name(), &payload, &constraints, &groups)?
            } else {
                validator.validate(&payload, &constraints, &groups)?
            };
            violations.add_all(found.as_ref());
        }

        if violations.count() > 0 {
            let message = violations
                .messages()
                .iter()
                .map(|(path, message)| {
                    let message = message.to_string_lossy();
                    if path.as_bytes().is_empty() {
                        message.into_owned()
                    } else {
                        format!("{}: {message}", path.to_string_lossy())
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let previous = validator.validation_failed(&payload, violations.as_ref());
            return Err(http(validation_failed_code, message, Some(previous)));
        }

        Ok(payload)
    }

    /// `$trans($template, $parameters, $this->translationDomain)`: the
    /// translator's `trans()`, else `strtr($m, $p)`.
    fn trans(&self, template: &str, parameters: &PhpArray) -> Result<PhpString, Throwable> {
        let thrown =
            |t: php2rs_compatibility_tools::value::Thrown| -> Throwable { std::sync::Arc::new(t) };
        match &self.translator {
            Some(translator) => translator
                .trans(
                    Some(template.as_bytes()),
                    parameters,
                    Some(&self.translation_domain),
                    None,
                )
                .map_err(thrown),
            None => symfony_translation_contracts::translator_trait::strtr(
                template.as_bytes(),
                parameters,
            )
            .map_err(thrown),
        }
    }

    /// `$payloadMapper($request, $argument->metadata, $argument)`.
    fn map(
        &self,
        request: &RequestHandle,
        metadata: &ArgumentMetadata,
        attribute: &MapPayloadAttribute,
    ) -> Result<Value, PayloadError> {
        match attribute {
            MapPayloadAttribute::QueryString(a) => self.map_query_string(request, metadata, a),
            MapPayloadAttribute::RequestPayload(a) => {
                self.map_request_payload(request, metadata, a)
            }
            MapPayloadAttribute::UploadedFile(a) => self.map_uploaded_file(request, metadata, a),
        }
    }

    /// `mapQueryString()`.
    fn map_query_string(
        &self,
        request: &RequestHandle,
        metadata: &ArgumentMetadata,
        attribute: &MapQueryString,
    ) -> Result<Value, PayloadError> {
        // a named parameter holding a JSON document, e.g. ?filter={"page":1}
        if let Some(key) = &attribute.key
            && let Some(Value::String(data)) =
                request.with(|r| r.query().all().get(&Key::from(key.clone())).cloned())
        {
            if data.as_bytes().is_empty() && !attribute.map_when_empty {
                return Ok(Value::Null);
            }
            return self.map_query_document(key, &data, metadata, attribute);
        }

        let data = request
            .with(|r| match &attribute.key {
                Some(key) => r.query().all_of(key),
                None => Ok(r.query().all().clone()),
            })
            .map_err(|e| PayloadError::Other(foundation(e)))?;
        if data.is_empty()
            && (metadata.is_nullable() || metadata.has_default_value())
            && !attribute.map_when_empty
        {
            return Ok(Value::Null);
        }

        let mut extra = collect_errors_context();
        extra.insert("filter_bool", Value::Bool(true));
        let context = union(&attribute.serialization_context, &extra);
        self.serializer.denormalize(
            &Value::Array(data),
            metadata.get_type().unwrap_or_default(),
            Some("csv"),
            &context,
        )
    }

    /// `mapQueryString()` for the JSON document of a named parameter.
    fn map_query_document(
        &self,
        key: &str,
        data: &PhpString,
        metadata: &ArgumentMetadata,
        attribute: &MapQueryString,
    ) -> Result<Value, PayloadError> {
        let context = union(&collect_errors_context(), &attribute.serialization_context);
        let type_ = metadata.get_type().unwrap_or_default();
        let bad_request =
            |message: String, error| Err(PayloadError::Other(http(400, message, Some(error))));
        match self.serializer.deserialize(data, type_, "json", &context) {
            // `UnsupportedFormatException` is a `NotEncodableValueException`
            Err(PayloadError::NotEncodableValue(e) | PayloadError::UnsupportedFormat(e)) => {
                bad_request(
                    format!("Query parameter \"{key}\" contains invalid \"json\" data."),
                    e,
                )
            }
            Err(PayloadError::UnexpectedProperty { property, error }) => bad_request(
                format!("Query parameter \"{key}\" contains invalid \"{property}\" property."),
                error,
            ),
            other => other,
        }
    }

    /// `mapRequestPayload()`.
    fn map_request_payload(
        &self,
        request: &RequestHandle,
        metadata: &ArgumentMetadata,
        attribute: &MapRequestPayload,
    ) -> Result<Value, PayloadError> {
        let other =
            |e: symfony_http_foundation::exception::Error| PayloadError::Other(foundation(e));
        let mut data = request.with_mut(|r| -> Result<Value, PayloadError> {
            let params = r.request().all().clone();
            if !params.is_empty() {
                return Ok(Value::Array(params));
            }
            match r.get_content(false).map_err(other)? {
                symfony_http_foundation::request::ContentValue::String(content) => {
                    Ok(Value::String(content))
                }
                symfony_http_foundation::request::ContentValue::Resource(_) => {
                    Ok(Value::String(PhpString::default()))
                }
            }
        })?;

        if matches!(&data, Value::String(s) if s.as_bytes().is_empty()) {
            if attribute.map_when_empty || request.with(|r| !r.files().all().is_empty()) {
                data = Value::Array(PhpArray::new());
            } else if metadata.is_nullable() || metadata.has_default_value() {
                return Ok(Value::Null);
            }
        }

        let Some(format) = request.with(Request::get_content_type_format) else {
            return Err(PayloadError::Other(http(415, "Unsupported format.", None)));
        };
        let mut format = format.to_string_lossy().into_owned();

        let accept_formats = attribute.accept_formats();
        check_format(&format, &accept_formats)?;

        let content_type = request.with(|r| r.headers().get("CONTENT_TYPE", None));
        let suffix_format =
            Request::get_structured_suffix_format(content_type.as_ref().map(PhpString::as_bytes));
        if let Some(suffix_format) = suffix_format
            && !self.serializer.supports_decoding(&format)
        {
            suffix_format.clone_into(&mut format);
        }

        if accept_formats.is_empty()
            && !["form", "json", "xml"].contains(&format.as_str())
            && !matches!(suffix_format, Some("json" | "xml"))
        {
            return Err(PayloadError::Other(http(
                415,
                format!(
                    "Unsupported format, \"{format}\" must be explicitly listed in \"acceptFormat\"."
                ),
                None,
            )));
        }

        let argument_type = metadata.get_type().unwrap_or_default();
        let type_ = if metadata.is_variadic() {
            format!("{}[]", attribute.type_.as_deref().unwrap_or(argument_type))
        } else if "array" == argument_type
            && let Some(element) = &attribute.type_
        {
            format!("{element}[]")
        } else {
            argument_type.to_owned()
        };

        if let Value::Array(params) = data {
            let files = request.with(|r| r.files().all().clone());
            let data = merge_params_and_files(params, self.wrap_uploaded_files(&files, &type_));
            let mut extra = collect_errors_context();
            if "form" == format {
                extra.insert("filter_bool", Value::Bool(true));
            }
            let context = union(&attribute.serialization_context, &extra);
            let denormalize_format = if has_non_string_scalar(&data) {
                format.as_str()
            } else {
                "csv"
            };
            return self.serializer.denormalize(
                &Value::Array(data),
                &type_,
                Some(denormalize_format),
                &context,
            );
        }

        if "form" == format {
            return Err(PayloadError::Other(http(
                400,
                "Request payload contains invalid \"form\" data.",
                None,
            )));
        }

        let content = data.to_php_string().unwrap_or_default();
        self.deserialize(&content, &type_, &format, attribute)
    }

    /// `wrapUploadedFiles($files, $type)`: the serializer gives a wrapped
    /// file only to properties and parameters typed for files. A file sent
    /// for a property whose native type accepts it stays as is, so that
    /// this also works without a type extractor.
    fn wrap_uploaded_files(&self, files: &PhpArray, type_: &str) -> PhpArray {
        let mut wrapped = PhpArray::new();
        for (key, file) in files.iter() {
            let accepted = is_instance(file, UPLOADED_FILE)
                && matches!(key, Key::Str(property)
                    if self.accepts_file(type_, &property.to_string_lossy(), file));
            wrapped.insert(
                key.clone(),
                if accepted {
                    file.clone()
                } else {
                    wrap_uploaded_file(file)
                },
            );
        }
        wrapped
    }

    /// `acceptsFile($class->getProperty($property)->getType(), $file)`.
    fn accepts_file(&self, class: &str, property: &str, file: &Value) -> bool {
        self.serializer
            .native_type_names(class, property)
            .iter()
            // is_a($name, \SplFileInfo::class, true)
            .any(|name| !name.eq_ignore_ascii_case("Stringable") && is_instance(file, name))
    }

    /// The `deserialize()` part of `mapRequestPayload()`.
    fn deserialize(
        &self,
        content: &PhpString,
        type_: &str,
        format: &str,
        attribute: &MapRequestPayload,
    ) -> Result<Value, PayloadError> {
        let deserialize_context =
            union(&collect_errors_context(), &attribute.serialization_context);
        match self
            .serializer
            .deserialize(content, type_, format, &deserialize_context)
        {
            Err(PayloadError::UnsupportedFormat(error)) => Err(PayloadError::Other(http(
                415,
                format!("Unsupported format: \"{format}\"."),
                Some(error),
            ))),
            Err(PayloadError::NotEncodableValue(error)) => Err(PayloadError::Other(http(
                400,
                format!("Request payload contains invalid \"{format}\" data."),
                Some(error),
            ))),
            Err(PayloadError::UnexpectedProperty { property, error }) => {
                Err(PayloadError::Other(http(
                    400,
                    format!("Request payload contains invalid \"{property}\" property."),
                    Some(error),
                )))
            }
            Err(PayloadError::NotNormalizable(error)) if type_.ends_with("[]") => {
                let decoded = self
                    .serializer
                    .decode(content, format, &deserialize_context)?;
                Err(match decoded {
                    None | Some(Value::Array(_)) => PayloadError::NotNormalizable(error),
                    Some(data) => self.serializer.unexpected_data_type(UnexpectedData {
                        message: format!(
                            "Data expected to be of type \"array\" (\"{}\" given).",
                            data.debug_type()
                        ),
                        data,
                        expected_type: "array",
                        path: None,
                        previous: Some(error),
                    }),
                })
            }
            other => other,
        }
    }

    /// `mapUploadedFile()`.
    fn map_uploaded_file(
        &self,
        request: &RequestHandle,
        metadata: &ArgumentMetadata,
        attribute: &MapUploadedFile,
    ) -> Result<Value, PayloadError> {
        let name = attribute
            .name
            .clone()
            .unwrap_or_else(|| metadata.get_name().to_owned());
        let files = request.with(|r| r.files().get(&name, Value::Null));
        if files.is_truthy() {
            let type_ = metadata.get_type().unwrap_or_default();
            let is_list = matches!(type_, "array" | "iterable");
            let Value::Array(items) = &files else {
                return Ok(if metadata.is_variadic() || is_list {
                    Value::Array(PhpArray::list([files]))
                } else {
                    files
                });
            };

            // is_a($argument->getType(), \SplFileInfo::class, true)
            if [UPLOADED_FILE, FILE, "SplFileInfo"].contains(&type_) {
                let name = metadata.get_name();
                let unexpected = if metadata.is_variadic() {
                    items
                        .iter()
                        .find(|(_, file)| matches!(file, Value::Array(_)))
                        .map(|(key, file)| {
                            let key = String::from_utf8_lossy(&key.bytes()).into_owned();
                            (file, format!("{name}[{key}]"))
                        })
                } else {
                    Some((&files, name.to_owned()))
                };
                if let Some((file, path)) = unexpected {
                    return Err(self.serializer.unexpected_data_type(UnexpectedData {
                        message: "Data expected to be of type \"file\" (\"array\" given)."
                            .to_owned(),
                        data: file.clone(),
                        expected_type: "file",
                        path: Some(path),
                        previous: None,
                    }));
                }
            }

            return Ok(files);
        }

        if metadata.is_nullable() || metadata.has_default_value() {
            return Ok(Value::Null);
        }

        Ok(if Some("array") == metadata.get_type() {
            Value::Array(PhpArray::new())
        } else {
            Value::Null
        })
    }

    /// `resolveValidationGroups()`.
    fn resolve_validation_groups(
        &self,
        validation_groups: &Value,
        event: &ControllerArgumentsEvent,
    ) -> Result<Value, Throwable> {
        let closure = matches!(validation_groups, Value::Object(o)
            if o.downcast_ref::<php2rs_compatibility_tools::value::object::Closure>().is_some());
        let validation_groups = if Expression::of(validation_groups).is_some() || closure {
            event.evaluate(
                validation_groups,
                self.expression_language
                    .as_deref()
                    .map(|e| e as &dyn ExpressionEvaluator),
            )?
        } else {
            validation_groups.clone()
        };

        if validation_groups.is_null()
            || matches!(validation_groups, Value::String(_))
            || is_instance(&validation_groups, GROUP_SEQUENCE)
        {
            return Ok(validation_groups);
        }

        let Value::Array(groups) = &validation_groups else {
            return Err(exception(
                PhpClass::LogicException,
                "The validation groups expression or closure must return a string, an array of strings, or a GroupSequence.",
            ));
        };

        for group in groups.values() {
            if Expression::of(group).is_some() {
                return Err(exception(
                    PhpClass::LogicException,
                    "Nested expressions in validation groups are not supported. Use a single Expression or a list of strings (or a GroupSequence) instead.",
                ));
            }

            if matches!(group, Value::Object(o) if o.downcast_ref::<php2rs_compatibility_tools::value::object::Closure>().is_some())
            {
                return Err(exception(
                    PhpClass::LogicException,
                    "Nested closures in validation groups are not supported. Use a single Closure or a list of strings (or a GroupSequence) instead.",
                ));
            }

            if is_instance(group, GROUP_SEQUENCE) {
                return Err(exception(
                    PhpClass::LogicException,
                    "GroupSequence cannot be used inside an array of validation groups. Pass the GroupSequence as the top-level validationGroups value instead.",
                ));
            }

            if !matches!(group, Value::String(_)) {
                return Err(exception(
                    PhpClass::LogicException,
                    "Validation groups must be strings.",
                ));
            }
        }

        Ok(validation_groups)
    }

    /// `getSubscribedEvents()`: gate attributes such as `#[IsGranted]` must
    /// be handled before the payload is mapped.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::CONTROLLER_ARGUMENTS,
            Subscription::Keyed(SubscribedMethod {
                method: "onKernelControllerArguments",
                priority: Some(-10100),
                before: Vec::new(),
                after: vec![controller_attributes_listener::CLASS],
            }),
        )]
    }
}

/// `mergeParamsAndFiles()`.
fn merge_params_and_files(mut params: PhpArray, mut files: PhpArray) -> PhpArray {
    let is_files_list = files.is_list();

    let keys: Vec<Key> = params.keys().cloned().collect();
    for key in keys {
        let (Some(Value::Array(value)), Some(Value::Array(file))) =
            (params.get(&key).cloned(), files.get(&key).cloned())
        else {
            continue;
        };
        params.insert(
            key.clone(),
            Value::Array(merge_params_and_files(value, file)),
        );
        files.remove(&key);
    }

    if !is_files_list {
        // array_replace($params, $files)
        for (key, value) in files.iter() {
            params.insert(key.clone(), value.clone());
        }
        return params;
    }

    for value in files.values() {
        let _ = params.push(value.clone());
    }

    params
}

/// The checks of `mapRequestPayload()` that the format is an accepted one.
fn check_format(format: &str, accept_formats: &[Value]) -> Result<(), PayloadError> {
    if !accept_formats.is_empty()
        && !accept_formats
            .iter()
            .any(|f| matches!(f, Value::String(s) if s.as_bytes() == format.as_bytes()))
    {
        let listed = accept_formats
            .iter()
            .map(|f| {
                f.to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>()
            .join("\", \"");
        return Err(PayloadError::Other(http(
            415,
            format!("Unsupported format, expects \"{listed}\", but \"{format}\" given."),
            None,
        )));
    }

    Ok(())
}

/// `UploadedFile::class`.
const FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\File";

const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

/// `$file instanceof UploadedFile ? new UploadedFileReference($file) :
/// $file`, in arrays too.
fn wrap_uploaded_file(file: &Value) -> Value {
    match file {
        Value::Array(files) => {
            let mut wrapped = PhpArray::new();
            for (key, file) in files.iter() {
                wrapped.insert(key.clone(), wrap_uploaded_file(file));
            }
            Value::Array(wrapped)
        }
        _ if is_instance(file, UPLOADED_FILE) => {
            Value::new_object(UploadedFileReference::new(file.clone()))
        }
        _ => file.clone(),
    }
}

/// `hasNonStringScalar()`: uploaded files are merged into the payload of
/// a "form" request, as objects or as null when the file input is left
/// empty; they are not scalars and must not make the payload look like a
/// typed one.
fn has_non_string_scalar(data: &PhpArray) -> bool {
    let mut stack = vec![data.clone()];
    while let Some(array) = stack.pop() {
        for value in array.values() {
            match value {
                Value::Array(inner) => stack.push(inner.clone()),
                Value::Null | Value::String(_) | Value::Object(_) => {}
                _ => return true,
            }
        }
    }
    false
}

impl ValueResolverInterface for RequestPayloadValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let attribute = [
            MapQueryString::CLASS,
            MapRequestPayload::CLASS,
            MapUploadedFile::CLASS,
        ]
        .iter()
        .find_map(|class| {
            argument
                .get_attributes_of_type(class, ArgumentMetadata::IS_INSTANCEOF)
                .first()
                .and_then(MapPayloadAttribute::of)
        });

        let Some(mut attribute) = attribute else {
            return Ok(Vec::new());
        };

        if matches!(attribute, MapPayloadAttribute::QueryString(_)) && argument.is_variadic() {
            return Err(exception(
                PhpClass::LogicException,
                format!(
                    "Mapping variadic argument \"${}\" is not supported.",
                    argument.get_name()
                ),
            ));
        }

        if let MapPayloadAttribute::RequestPayload(payload) = &attribute {
            if Some("array") == argument.get_type() {
                if payload.type_.as_deref().is_none_or(str::is_empty) {
                    return Err(near_miss(format!(
                        "Please set the $type argument of the #[{}] attribute to the type of the objects in the expected array.",
                        MapRequestPayload::CLASS
                    )));
                }
            } else if payload.type_.as_deref().is_some_and(|t| !t.is_empty())
                && !argument.is_variadic()
            {
                return Err(near_miss(format!(
                    "Please set its type to \"array\" when using argument $type of #[{}].",
                    MapRequestPayload::CLASS
                )));
            }
        }

        attribute.set_metadata(argument.clone());

        Ok(vec![attribute.object()])
    }
}

impl Callable for RequestPayloadValueResolver {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelControllerArguments" => {
                let Some(event) = event.downcast_ref::<ControllerArgumentsEvent>() else {
                    return Err(Box::new(exception(
                        PhpClass::TypeError,
                        format!(
                            "{}::onKernelControllerArguments(): Argument #1 ($event) must be of type {}",
                            Self::CLASS,
                            ControllerArgumentsEvent::CLASS
                        ),
                    )));
                };
                self.on_kernel_controller_arguments(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(Self::CLASS, other)),
        }
    }
}

impl EventSubscriber for RequestPayloadValueResolver {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
