//! The form services of a booted container (`FrameworkBundle`'s
//! `Resources/config/form.php`) as PHP values, and their constructors for
//! a container's class registry ([`register_classes`]).
//!
//! Each service is a [`ServiceObject`] that holds the Rust object behind
//! the interface PHP's code uses (`form.factory` holds a
//! [`FormFactoryRef`], `form.type.choice` a [`FormTypeRef`]...): the
//! `*_of()` functions give it back. The static `getExtendedTypes()` of the
//! type extension classes that `form.php` defines is declared in the
//! registry, for `FormPass`.
//!
//! The sanitizers of the HTML sanitizer extension are the services of a
//! locator, called by their `sanitize()` method ([`sanitizers_of`]): this
//! crate does not depend on symfony-html-sanitizer.
//!
//! Upstream: none

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_cache::adapter::SharedAdapter;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::{ErrorKind, Result as DiResult};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_security_csrf::values::token_manager_of;
use symfony_translation_contracts::TranslatorInterface;
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_validator::dependency_injection::validator_services::ValidatorObject;
use symfony_validator::mapping::factory::MetadataFactoryInterface;

use super::FormPass;
use crate::cache_warmer::{
    TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER, TypeInfoFormTypeGuesserCacheWarmer,
};
use crate::choice_list::factory::{
    CachingFactoryDecorator, ChoiceListFactoryRef, DefaultChoiceListFactory,
    PropertyAccessDecorator,
};
use crate::data_class_type::DataClassType;
use crate::enum_form_type_guesser::EnumFormTypeGuesser;
use crate::exception::{Class, Error};
use crate::extension::core::types::{
    BoundsType, ChoiceType, ColorType, FileType, FormType, TransformationFailureExtension,
};
use crate::extension::csrf::types::{DefaultTokenId, FormTypeCsrfExtension};
use crate::extension::dependency_injection::{
    DependencyInjectionExtension, Services, TypeContainer,
};
use crate::extension::html_sanitizer::{
    HtmlSanitizerInterface, SanitizerContainer, TextTypeHtmlSanitizerExtension,
};
use crate::extension::http_foundation::{
    FormFlowTypeSessionDataStorageExtension, FormTypeHttpFoundationExtension,
    HttpFoundationRequestHandler, form_flow_type_session_data_storage_extension,
};
use crate::extension::validator::types::{
    BoundsTypeValidatorExtension, FormTypeValidatorExtension, RepeatedTypeValidatorExtension,
    SubmitTypeValidatorExtension, UploadValidatorExtension,
};
use crate::extension::validator::validator_type_guesser::ValidatorTypeGuesser;
use crate::extension::validator::violation_mapper::{ViolationMapper, ViolationMapperInterface};
use crate::form_extension_interface::FormExtensionRef;
use crate::form_factory::FormFactory;
use crate::form_factory_interface::FormFactoryRef;
use crate::form_registry::FormRegistry;
use crate::form_registry_interface::FormRegistryRef;
use crate::form_renderer::FormRendererInterface;
use crate::form_type_extension_interface::{FormTypeExtensionInterface, FormTypeExtensionRef};
use crate::form_type_guesser_interface::FormTypeGuesserRef;
use crate::form_type_interface::FormTypeRef;
use crate::objects::factory::{factory_of, factory_value};
use crate::objects::request_handler::{request_handler_of, request_handler_value};
use crate::objects::types::{OwnFormType, OwnTypeExtension};
use crate::request_handler_interface::RequestHandlerRef;
use crate::resolved_form_type_factory::{ResolvedFormTypeFactory, ResolvedFormTypeFactoryRef};
use crate::type_info_form_type_guesser::TypeInfoFormTypeGuesser;
use crate::util::ServerParams;

const FORM_REGISTRY: &str = "Symfony\\Component\\Form\\FormRegistry";
const FORM_FACTORY: &str = "Symfony\\Component\\Form\\FormFactory";
const RESOLVED_FORM_TYPE_FACTORY: &str = "Symfony\\Component\\Form\\ResolvedFormTypeFactory";
const DEFAULT_CHOICE_LIST_FACTORY: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\DefaultChoiceListFactory";
const PROPERTY_ACCESS_DECORATOR: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\PropertyAccessDecorator";
const CACHING_FACTORY_DECORATOR: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\CachingFactoryDecorator";
const TRANSFORMATION_FAILURE_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension";
const FORM_TYPE_HTTP_FOUNDATION_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormTypeHttpFoundationExtension";
const HTTP_FOUNDATION_REQUEST_HANDLER: &str =
    "Symfony\\Component\\Form\\Extension\\HttpFoundation\\HttpFoundationRequestHandler";
const SERVER_PARAMS: &str = "Symfony\\Component\\Form\\Util\\ServerParams";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";
const FORM_FLOW_SESSION_EXTENSION: &str = form_flow_type_session_data_storage_extension::CLASS;
const ENUM_FORM_TYPE_GUESSER: &str = "Symfony\\Component\\Form\\EnumFormTypeGuesser";

const HTML_SANITIZER_EXTENSION: &str = TextTypeHtmlSanitizerExtension::CLASS;

/// A method of a service object: its name and what it does.
pub type Method<T> = (&'static str, fn(&T, &[Value]) -> Result<Value, Thrown>);

/// A form service: the Rust object behind its interface, as a PHP object
/// of its class.
pub struct ServiceObject<T: ?Sized + Send + Sync + 'static> {
    class: String,
    interfaces: &'static [&'static str],
    inner: Arc<T>,
    methods: &'static [Method<T>],
}

impl<T: ?Sized + Send + Sync + 'static> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<T: ?Sized + Send + Sync + 'static> ServiceObject<T> {
    /// The service of class `class` (which implements `interfaces`)
    /// over `inner`, as a value.
    pub fn value(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        inner: Arc<T>,
    ) -> Value {
        Self::with_methods(class, interfaces, inner, &[])
    }

    /// The same, with methods that code can call by name.
    pub fn with_methods(
        class: impl Into<String>,
        interfaces: &'static [&'static str],
        inner: Arc<T>,
        methods: &'static [Method<T>],
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            interfaces,
            inner,
            methods,
        }))
    }

    /// The object a value of this kind holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<T>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.inner))
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || self
                .interfaces
                .iter()
                .any(|interface| interface.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.methods
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let (_, method) = self
            .methods
            .iter()
            .find(|(method, _)| method.eq_ignore_ascii_case(name))?;
        Some(method(&self.inner, arguments))
    }
}

const FORM_TYPE_INTERFACE: &[&str] = &["Symfony\\Component\\Form\\FormTypeInterface"];
const FORM_TYPE_EXTENSION_INTERFACE: &[&str] =
    &["Symfony\\Component\\Form\\FormTypeExtensionInterface"];
const FORM_TYPE_GUESSER_INTERFACE: &[&str] =
    &["Symfony\\Component\\Form\\FormTypeGuesserInterface"];
const FORM_EXTENSION_INTERFACE: &[&str] = &["Symfony\\Component\\Form\\FormExtensionInterface"];
const FORM_REGISTRY_INTERFACE: &[&str] = &["Symfony\\Component\\Form\\FormRegistryInterface"];
const RESOLVED_FORM_TYPE_FACTORY_INTERFACE: &[&str] =
    &["Symfony\\Component\\Form\\ResolvedFormTypeFactoryInterface"];
const CHOICE_LIST_FACTORY_INTERFACE: &[&str] =
    &["Symfony\\Component\\Form\\ChoiceList\\Factory\\ChoiceListFactoryInterface"];
const CACHING_FACTORY_DECORATOR_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\ChoiceListFactoryInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// The methods of `ServerParams`, for an application's own request handler.
const SERVER_PARAMS_METHODS: &[Method<ServerParams>] = &[
    ("hasPostMaxSizeBeenExceeded", |params, _| {
        Ok(Value::Bool(params.has_post_max_size_been_exceeded()))
    }),
    ("getPostMaxSize", |params, _| {
        Ok(match params.get_post_max_size() {
            Some(Number::Int(size)) => Value::Int(size),
            Some(Number::Float(size)) => Value::Float(size),
            None => Value::Null,
        })
    }),
    ("getNormalizedIniPostMaxSize", |params, _| {
        Ok(Value::String(params.get_normalized_ini_post_max_size()))
    }),
    ("getContentLength", |params, _| {
        Ok(params.get_content_length())
    }),
];

/// A form type as a PHP value.
pub fn form_type_value(type_: FormTypeRef) -> Value {
    ServiceObject::value(type_.class(), FORM_TYPE_INTERFACE, type_)
}

/// A form type of class `class` as a PHP value that implements
/// `interfaces` (`FormTypeInterface` and others, such as `ResetInterface`)
/// and has `methods`.
pub fn form_type_value_with_methods(
    type_: FormTypeRef,
    interfaces: &'static [&'static str],
    methods: &'static [Method<dyn crate::form_type_interface::FormTypeInterface>],
) -> Value {
    Value::Object(Arc::new(ServiceObject {
        class: type_.class().to_owned(),
        interfaces,
        inner: type_,
        methods,
    }))
}

/// The form type a value holds ([`form_type_value`]), or the object of an
/// application's own class.
pub fn form_type_of(value: &Value) -> Option<FormTypeRef> {
    ServiceObject::<dyn crate::form_type_interface::FormTypeInterface>::of(value)
        .or_else(|| Some(Arc::new(OwnFormType::of(value.as_object()?)?)))
}

/// A form type extension as a PHP value.
pub fn form_type_extension_value(extension: FormTypeExtensionRef) -> Value {
    ServiceObject::value(extension.class(), FORM_TYPE_EXTENSION_INTERFACE, extension)
}

/// The form type extension a value holds ([`form_type_extension_value`]),
/// or the object of an application's own class.
pub fn form_type_extension_of(value: &Value) -> Option<FormTypeExtensionRef> {
    ServiceObject::<dyn FormTypeExtensionInterface>::of(value)
        .or_else(|| Some(Arc::new(OwnTypeExtension::of(value.as_object()?)?)))
}

/// A sanitizer service: an object with `sanitize($input)`.
struct SanitizerService(php2rs_compatibility_tools::value::value::Object);

impl HtmlSanitizerInterface for SanitizerService {
    fn sanitize(&self, input: &str) -> String {
        match self.0.call_method("sanitize", &[Value::from(input)]) {
            Some(Ok(clean)) => clean
                .to_php_string()
                .map_or_default(|clean| clean.to_string_lossy().into_owned()),
            _ => String::new(),
        }
    }
}

/// The service locator of the `html_sanitizer` tag.
struct SanitizerLocator(Value);

impl SanitizerContainer for SanitizerLocator {
    fn get(&self, id: &str) -> Result<Arc<dyn HtmlSanitizerInterface>, Error> {
        let sanitizer = symfony_dependency_injection::object::downcast::<
            symfony_dependency_injection::service_locator::ServiceLocator,
        >(&self.0)
        .map(|locator| locator.get(id))
        .transpose()
        .map_err(|error| from_container(&error))?
        .unwrap_or_default();
        match sanitizer {
            Value::Object(sanitizer) if sanitizer.methods().iter().any(|m| m == "sanitize") => {
                Ok(Arc::new(SanitizerService(sanitizer)))
            }
            other => Err(Error::from(Thrown::new(
                "TypeError",
                format!(
                    "The sanitizer \"{id}\" must be of type {HTML_SANITIZER_INTERFACE}, {} given",
                    other.debug_type()
                ),
                0,
            ))),
        }
    }
}

const HTML_SANITIZER_INTERFACE: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface";

/// The sanitizers of a service locator, by name, for the `$sanitizers`
/// argument of `TextTypeHtmlSanitizerExtension` and of the Twig bridge's
/// `HtmlSanitizerExtension`; `None` for another value.
pub fn sanitizers_of(value: &Value) -> Option<Arc<dyn SanitizerContainer>> {
    symfony_dependency_injection::object::downcast::<
        symfony_dependency_injection::service_locator::ServiceLocator,
    >(value)?;
    Some(Arc::new(SanitizerLocator(value.clone())))
}

/// A type guesser as a PHP value, of class `class`.
pub fn form_type_guesser_value(class: &str, guesser: FormTypeGuesserRef) -> Value {
    ServiceObject::value(class, FORM_TYPE_GUESSER_INTERFACE, guesser)
}

/// The type guesser a value holds ([`form_type_guesser_value`]).
pub fn form_type_guesser_of(value: &Value) -> Option<FormTypeGuesserRef> {
    ServiceObject::<dyn crate::form_type_guesser_interface::FormTypeGuesserInterface>::of(value)
}

/// The form factory a value holds (the `form.factory` service).
pub fn form_factory_of(value: &Value) -> Option<FormFactoryRef> {
    factory_of(value)
}

/// The form registry a value holds (the `form.registry` service).
pub fn form_registry_of(value: &Value) -> Option<FormRegistryRef> {
    ServiceObject::<dyn crate::form_registry_interface::FormRegistryInterface>::of(value)
}

/// The form extension a value holds (the `form.extension` service).
pub fn form_extension_of(value: &Value) -> Option<FormExtensionRef> {
    ServiceObject::<dyn crate::form_extension_interface::FormExtensionInterface>::of(value)
}

/// The choice list factory a value holds (`form.choice_list_factory`).
pub fn choice_list_factory_of(value: &Value) -> Option<ChoiceListFactoryRef> {
    ServiceObject::<dyn crate::choice_list::factory::ChoiceListFactoryInterface>::of(value)
}

pub(super) fn resolved_type_factory_of(value: &Value) -> Option<ResolvedFormTypeFactoryRef> {
    ServiceObject::<dyn crate::resolved_form_type_factory::ResolvedFormTypeFactoryInterface>::of(
        value,
    )
}

/// A container error, as a form exception thrown by PHP code.
fn from_container(error: &symfony_dependency_injection::Error) -> Error {
    Error::from(Thrown::new(error.class(), error.message(), error.code()))
}

/// A form exception, as the container reports it.
fn to_container(error: &Error) -> symfony_dependency_injection::Error {
    symfony_dependency_injection::Error::new(
        ErrorKind::Other(error.class_name()),
        error.message.clone(),
    )
}

/// PHP's `TypeError` for an argument of the wrong type.
pub(super) fn type_error(
    class: &str,
    position: i64,
    name: &str,
    expected: &str,
    given: &Value,
) -> symfony_dependency_injection::Error {
    symfony_dependency_injection::Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// The constructor argument at `position` (or named `name`).
pub(super) fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// The argument at `position`, converted by `of`; `TypeError` otherwise.
pub(super) fn required<T>(
    arguments: &PhpArray,
    (class, position, name, expected): (&str, i64, &str, &str),
    of: impl Fn(&Value) -> Option<T>,
) -> DiResult<T> {
    let value = argument(arguments, position, name);
    of(&value).ok_or_else(|| type_error(class, position, name, expected, &value))
}

/// A nullable argument at `position`, converted by `of`.
fn nullable<T>(
    arguments: &PhpArray,
    (class, position, name, expected): (&str, i64, &str, &str),
    of: impl Fn(&Value) -> Option<T>,
) -> DiResult<Option<T>> {
    let value = argument(arguments, position, name);
    if value.is_null() {
        return Ok(None);
    }
    of(&value)
        .map(Some)
        .ok_or_else(|| type_error(class, position, name, expected, &value))
}

/// The `?TypeResolverInterface $typeResolver` argument.
fn type_resolver(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> DiResult<Option<Arc<dyn symfony_type_info::type_resolver::TypeResolverInterface>>> {
    nullable(
        arguments,
        (
            class,
            position,
            "typeResolver",
            "?Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface",
        ),
        symfony_type_info::services::resolver_of,
    )
}

/// The `?TranslatorInterface $translator` argument.
fn translator_argument(
    class: &str,
    arguments: &PhpArray,
    position: i64,
) -> DiResult<Option<Arc<dyn TranslatorInterface>>> {
    nullable(
        arguments,
        (
            class,
            position,
            "translator",
            "?Symfony\\Contracts\\Translation\\TranslatorInterface",
        ),
        TranslatorObject::of,
    )
}

/// `new FormTypeCsrfExtension($defaultTokenManager, $defaultEnabled,
/// $defaultFieldName, $translator, $translationDomain, $serverParams,
/// $fieldAttr, $defaultTokenId)` (`form_csrf.php`).
fn form_type_csrf_extension(arguments: &PhpArray) -> DiResult<Value> {
    let class = FormTypeCsrfExtension::CLASS;
    let manager = argument(arguments, 0, "defaultTokenManager");
    if token_manager_of(&manager).is_none() {
        return Err(type_error(
            class,
            0,
            "defaultTokenManager",
            "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
            &manager,
        ));
    }
    let translator = translator_argument(class, arguments, 3)?;
    let translation_domain = arguments_value(arguments, 4, "translationDomain")
        .and_then(|v| v.to_php_string())
        .map(|domain| domain.to_string_lossy().into_owned());
    let server_params = nullable(
        arguments,
        (
            class,
            5,
            "serverParams",
            "?Symfony\\Component\\Form\\Util\\ServerParams",
        ),
        ServiceObject::<ServerParams>::of,
    )?;
    let mut extension = FormTypeCsrfExtension::new(manager)
        .with_default_enabled(
            arguments_value(arguments, 1, "defaultEnabled").is_none_or(|v| v.is_truthy()),
        )
        .with_translator(translator, translation_domain.as_deref());
    if let Some(name) =
        arguments_value(arguments, 2, "defaultFieldName").and_then(|v| v.to_php_string())
    {
        extension = extension.with_default_field_name(name.to_string_lossy().into_owned());
    }
    if let Some(params) = server_params {
        extension = extension.with_server_params(ServerParams::clone(&params));
    }
    if let Some(attr) =
        arguments_value(arguments, 6, "fieldAttr").and_then(|v| v.as_array().cloned())
    {
        extension = extension.with_field_attr(attr);
    }
    let token_id = match arguments_value(arguments, 7, "defaultTokenId") {
        Some(Value::Array(ids)) => DefaultTokenId::ByType(ids),
        Some(id) => id.to_php_string().map_or(DefaultTokenId::None, |id| {
            DefaultTokenId::Id(id.to_string_lossy().into_owned())
        }),
        None => DefaultTokenId::None,
    };
    Ok(form_type_extension_value(Arc::new(
        extension.with_default_token_id(token_id),
    )))
}

/// The argument at `position`, `None` when it is missing or `null`.
fn arguments_value(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    Some(argument(arguments, position, name)).filter(|value| !value.is_null())
}

/// `foreach ($iterable as $value)`: a `RewindableGenerator` (an
/// `IteratorArgument`), an array or a `Traversable` object.
fn values_of(iterable: &Value) -> Result<Vec<Value>, Error> {
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(iterable)
    {
        return generator
            .get_iterator()
            .map(|item| item.map(|(_, value)| value))
            .collect::<std::result::Result<Vec<Value>, _>>()
            .map_err(|error| from_container(&error));
    }
    match iterable {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Object(object) => match object.traverse() {
            Some(pairs) => Ok(pairs?.into_iter().map(|(_, value)| value).collect()),
            None => Err(not_iterable(iterable)),
        },
        _ => Err(not_iterable(iterable)),
    }
}

fn not_iterable(value: &Value) -> Error {
    Error::from(Thrown::new(
        "Error",
        format!(
            "foreach() argument must be of type array|object, {} given",
            value.debug_type()
        ),
        0,
    ))
}

/// A service of an iterable that is not of the expected kind.
fn not_a(kind: &str, value: &Value) -> Error {
    Error::new(
        Class::UnexpectedType,
        format!(
            "Expected argument of type \"{kind}\", \"{}\" given",
            value.debug_type()
        ),
    )
}

/// The services of `iterable`, each converted by `of`, at each
/// iteration.
fn services<T: 'static>(
    iterable: Value,
    kind: &'static str,
    of: fn(&Value) -> Option<T>,
) -> Services<T> {
    Box::new(move || {
        values_of(&iterable)?
            .iter()
            .map(|value| of(value).ok_or_else(|| not_a(kind, value)))
            .collect()
    })
}

/// The `ContainerInterface` of the form types: a service locator.
struct LocatorTypes(Value);

impl LocatorTypes {
    fn call(&self, method: &str, id: &str) -> Result<Value, Error> {
        let Value::Object(object) = &self.0 else {
            return Err(not_a("Psr\\Container\\ContainerInterface", &self.0));
        };
        object
            .call_method(method, &[Value::from(id)])
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{method}()", object.class()),
                    0,
                ))
            })
            .map_err(Error::from)
    }
}

impl TypeContainer for LocatorTypes {
    fn has(&self, id: &str) -> bool {
        self.call("has", id).is_ok_and(|has| has.is_truthy())
    }

    fn get(&self, id: &str) -> Result<FormTypeRef, Error> {
        let service = self.call("get", id)?;
        form_type_of(&service)
            .ok_or_else(|| not_a("Symfony\\Component\\Form\\FormTypeInterface", &service))
    }
}

/// `CachingFactoryDecorator::reset()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a service object's methods"
)]
fn reset_choice_lists(
    factory: &dyn crate::choice_list::factory::ChoiceListFactoryInterface,
    _: &[Value],
) -> Result<Value, Thrown> {
    let factory: &dyn Any = factory;
    if let Some(caching) = factory.downcast_ref::<CachingFactoryDecorator>() {
        caching.reset();
    }
    Ok(Value::Null)
}

/// Adds `constructor` to the class `class` of `registry` (its recorded
/// metadata kept, else a new class).
pub(super) fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> DiResult<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

const VIOLATION_MAPPER: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper";
const VALIDATOR_TYPE_GUESSER: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ValidatorTypeGuesser";
const VIOLATION_MAPPER_INTERFACE: &[&str] =
    &["Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapperInterface"];
const FORM_RENDERER: &str = "Symfony\\Component\\Form\\FormRenderer";
const FORM_RENDERER_INTERFACE: &str = "Symfony\\Component\\Form\\FormRendererInterface";

/// A `FormRendererInterface` service (`twig.form.renderer`): the
/// validator extensions call only its `humanize()`, which
/// `FormRenderer` does not let its engine change.
struct ServiceRenderer;

impl FormRendererInterface for ServiceRenderer {
    fn humanize(&self, text: &str) -> String {
        crate::form_renderer::humanize(text)
    }
}

/// The form renderer a value holds: a `FormRenderer` object.
fn form_renderer_of(value: &Value) -> Option<Arc<dyn FormRendererInterface>> {
    let object = value.as_object()?;
    (object.class().eq_ignore_ascii_case(FORM_RENDERER)
        || object.instance_of(FORM_RENDERER_INTERFACE))
    .then(|| Arc::new(ServiceRenderer) as Arc<dyn FormRendererInterface>)
}

/// The violation mapper a value holds (`form.violation_mapper`).
fn violation_mapper_of(value: &Value) -> Option<Arc<dyn ViolationMapperInterface>> {
    ServiceObject::<dyn ViolationMapperInterface>::of(value)
}

/// `new UploadValidatorExtension($translator, $translationDomain)`.
fn upload_validator_extension(arguments: &PhpArray) -> DiResult<Value> {
    let class = UploadValidatorExtension::CLASS;
    let translator = required(
        arguments,
        (
            class,
            0,
            "translator",
            "Symfony\\Contracts\\Translation\\TranslatorInterface",
        ),
        TranslatorObject::of,
    )?;
    let translation_domain = arguments_value(arguments, 1, "translationDomain")
        .and_then(|v| v.to_php_string())
        .map(|domain| domain.to_string_lossy().into_owned());
    Ok(form_type_extension_value(Arc::new(
        UploadValidatorExtension::new(translator, translation_domain),
    )))
}

/// `new DataClassType($dataClass, $parent, $blockPrefix, $fields,
/// $options)`, as `FormPass` defines it.
fn data_class_type(arguments: &PhpArray) -> Value {
    let string = |position: i64, name: &str| {
        arguments_value(arguments, position, name)
            .and_then(|value| value.to_php_string())
            .map_or_default(|value| value.to_string_lossy().into_owned())
    };
    let array = |position: i64, name: &str| match arguments_value(arguments, position, name) {
        Some(Value::Array(array)) => array,
        _ => PhpArray::new(),
    };
    form_type_value(Arc::new(DataClassType::new(
        &string(0, "dataClass"),
        &string(1, "parent"),
        &string(2, "blockPrefix"),
        DataClassType::fields_from_array(&array(3, "fields")),
        array(4, "options"),
    )))
}

/// The constructors of the validator extension services of `form.php`
/// (`form.type_extension.form.validator`, `.repeated.validator`,
/// `.submit.validator`, `form.type_guesser.validator`,
/// `form.type_extension.upload.validator`, `form.violation_mapper`).
#[expect(clippy::too_many_lines, reason = "one list of constructors")]
fn register_validator_classes(registry: &mut ClassRegistry) {
    add(registry, VIOLATION_MAPPER, |arguments| {
        let renderer = nullable(
            arguments,
            (
                VIOLATION_MAPPER,
                0,
                "formRenderer",
                "?Symfony\\Component\\Form\\FormRendererInterface",
            ),
            form_renderer_of,
        )?;
        let translator = translator_argument(VIOLATION_MAPPER, arguments, 1)?;
        let validator = nullable(
            arguments,
            (
                VIOLATION_MAPPER,
                2,
                "metadataFactory",
                "?Symfony\\Component\\Validator\\Mapping\\Factory\\MetadataFactoryInterface",
            ),
            ValidatorObject::validator_of,
        )?;
        let mapper: Arc<dyn ViolationMapperInterface> = Arc::new(ViolationMapper::new(
            renderer,
            translator,
            validator.map(|validator| -> Arc<dyn MetadataFactoryInterface> { validator }),
        ));
        Ok(ServiceObject::value(
            VIOLATION_MAPPER,
            VIOLATION_MAPPER_INTERFACE,
            mapper,
        ))
    });
    add(registry, FormTypeValidatorExtension::CLASS, |arguments| {
        let class = FormTypeValidatorExtension::CLASS;
        let validator = required(
            arguments,
            (
                class,
                0,
                "validator",
                "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
            ),
            ValidatorObject::validator_of,
        )?;
        let mapper = nullable(
            arguments,
            (
                class,
                1,
                "violationMapper",
                "?Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapperInterface",
            ),
            violation_mapper_of,
        )?;
        let renderer = nullable(
            arguments,
            (
                class,
                2,
                "formRenderer",
                "?Symfony\\Component\\Form\\FormRendererInterface",
            ),
            form_renderer_of,
        )?;
        let translator = translator_argument(class, arguments, 3)?;
        // The `Form` class with its attributes, and the `Form`
        // constraint, which PHP's autoloader gives the validator.
        crate::extension::validator::validator_extension::register_classes();
        Ok(form_type_extension_value(Arc::new(
            FormTypeValidatorExtension::new(validator, mapper, renderer, translator),
        )))
    });
    add(
        registry,
        UploadValidatorExtension::CLASS,
        upload_validator_extension,
    );
    add(registry, BoundsTypeValidatorExtension::CLASS, |_| {
        Ok(form_type_extension_value(Arc::new(
            BoundsTypeValidatorExtension,
        )))
    });
    add(registry, RepeatedTypeValidatorExtension::CLASS, |_| {
        Ok(form_type_extension_value(Arc::new(
            RepeatedTypeValidatorExtension,
        )))
    });
    add(registry, SubmitTypeValidatorExtension::CLASS, |_| {
        Ok(form_type_extension_value(Arc::new(
            SubmitTypeValidatorExtension,
        )))
    });
    add(registry, VALIDATOR_TYPE_GUESSER, |arguments| {
        let factory = required(
            arguments,
            (
                VALIDATOR_TYPE_GUESSER,
                0,
                "metadataFactory",
                "Symfony\\Component\\Validator\\Mapping\\Factory\\MetadataFactoryInterface",
            ),
            ValidatorObject::metadata_factory_of,
        )?;
        Ok(form_type_guesser_value(
            VALIDATOR_TYPE_GUESSER,
            Arc::new(ValidatorTypeGuesser::new(factory)),
        ))
    });
}

/// Declares the static `getExtendedTypes()` of the type extension class
/// `class`, which returns `types`.
pub fn extended_types(registry: &mut ClassRegistry, class: &str, types: &[String]) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone());
    let mut metadata = metadata;
    metadata
        .methods
        .retain(|method| method.name != "getExtendedTypes");
    let metadata = metadata.with_method(
        MethodMetadata::public("getExtendedTypes")
            .with_static(true)
            .with_return_type("iterable")
            .with_returns(Value::Array(PhpArray::list(
                types.iter().map(|t| Value::from(t.as_str())),
            ))),
    );
    registry.add_class(metadata);
}

/// Declares to `registry` the form classes a container build and its
/// services use: `FormPass` (whose constructor gives the pass), the
/// constructors of the ported services of `form.php`, and the static
/// `getExtendedTypes()` of its type extension classes. The classes keep
/// the metadata the registry already has for them.
#[expect(clippy::too_many_lines, reason = "one constructor per service class")]
pub fn register_classes(registry: &mut ClassRegistry) {
    super::helper_classes::register_classes(registry);
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    let pass = registry
        .class(FormPass::CLASS)
        .map_or_else(
            || ClassMetadata::class(FormPass::CLASS).with_interfaces(&[COMPILER_PASS_INTERFACE]),
            |c| (*c).clone(),
        )
        .with_constructor(|_| Ok(Pass::new(FormPass::new()).to_value()));
    registry.add_class(pass);

    add(registry, RESOLVED_FORM_TYPE_FACTORY, |_| {
        let factory: ResolvedFormTypeFactoryRef = Arc::new(ResolvedFormTypeFactory);
        Ok(ServiceObject::value(
            RESOLVED_FORM_TYPE_FACTORY,
            RESOLVED_FORM_TYPE_FACTORY_INTERFACE,
            factory,
        ))
    });
    add(registry, FORM_REGISTRY, |arguments| {
        let extensions = argument(arguments, 0, "extensions");
        let Value::Array(extensions) = &extensions else {
            return Err(type_error(
                FORM_REGISTRY,
                0,
                "extensions",
                "array",
                &extensions,
            ));
        };
        let extensions = extensions
            .values()
            .map(|extension| {
                form_extension_of(extension).ok_or_else(|| {
                    to_container(&Error::new(
                        Class::UnexpectedType,
                        format!(
                            "Expected argument of type \"Symfony\\Component\\Form\\FormExtensionInterface\", \"{}\" given",
                            extension.debug_type()
                        ),
                    ))
                })
            })
            .collect::<DiResult<Vec<FormExtensionRef>>>()?;
        let factory = required(
            arguments,
            (
                FORM_REGISTRY,
                1,
                "resolvedTypeFactory",
                "Symfony\\Component\\Form\\ResolvedFormTypeFactoryInterface",
            ),
            resolved_type_factory_of,
        )?;
        let form_registry: FormRegistryRef = Arc::new(FormRegistry::new(extensions, factory));
        Ok(ServiceObject::value(
            FORM_REGISTRY,
            FORM_REGISTRY_INTERFACE,
            form_registry,
        ))
    });
    add(registry, FORM_FACTORY, |arguments| {
        let form_registry = required(
            arguments,
            (
                FORM_FACTORY,
                0,
                "registry",
                "Symfony\\Component\\Form\\FormRegistryInterface",
            ),
            form_registry_of,
        )?;
        let factory: FormFactoryRef = FormFactory::new(form_registry);
        Ok(factory_value(&factory))
    });
    add(registry, DependencyInjectionExtension::CLASS, |arguments| {
        let class = DependencyInjectionExtension::CLASS;
        let type_container = argument(arguments, 0, "typeContainer");
        if !matches!(type_container, Value::Object(_)) {
            return Err(type_error(
                class,
                0,
                "typeContainer",
                "Psr\\Container\\ContainerInterface",
                &type_container,
            ));
        }
        let type_extensions = argument(arguments, 1, "typeExtensionServices");
        let Value::Array(type_extensions) = &type_extensions else {
            return Err(type_error(
                class,
                1,
                "typeExtensionServices",
                "array",
                &type_extensions,
            ));
        };
        let type_extensions = type_extensions
            .iter()
            .map(|(type_, iterable)| {
                (
                    String::from_utf8_lossy(type_.bytes().as_ref()).into_owned(),
                    services(
                        iterable.clone(),
                        "Symfony\\Component\\Form\\FormTypeExtensionInterface",
                        form_type_extension_of,
                    ),
                )
            })
            .collect();
        let guessers = services(
            argument(arguments, 2, "guesserServices"),
            "Symfony\\Component\\Form\\FormTypeGuesserInterface",
            form_type_guesser_of,
        );
        let extension: FormExtensionRef = Arc::new(DependencyInjectionExtension::new(
            Box::new(LocatorTypes(type_container)),
            type_extensions,
            guessers,
        ));
        Ok(ServiceObject::value(
            class,
            FORM_EXTENSION_INTERFACE,
            extension,
        ))
    });

    add(registry, DEFAULT_CHOICE_LIST_FACTORY, |_| {
        let factory: ChoiceListFactoryRef = Arc::new(DefaultChoiceListFactory);
        Ok(ServiceObject::value(
            DEFAULT_CHOICE_LIST_FACTORY,
            CHOICE_LIST_FACTORY_INTERFACE,
            factory,
        ))
    });
    add(registry, PROPERTY_ACCESS_DECORATOR, |arguments| {
        let decorated = required(
            arguments,
            (
                PROPERTY_ACCESS_DECORATOR,
                0,
                "decoratedFactory",
                "Symfony\\Component\\Form\\ChoiceList\\Factory\\ChoiceListFactoryInterface",
            ),
            choice_list_factory_of,
        )?;
        let accessor = nullable(
            arguments,
            (
                PROPERTY_ACCESS_DECORATOR,
                1,
                "propertyAccessor",
                "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
            ),
            PropertyAccessorObject::of,
        )?;
        let factory: ChoiceListFactoryRef = Arc::new(PropertyAccessDecorator::new(
            decorated,
            accessor.map(|a| {
                a as crate::choice_list::factory::property_access_decorator::PropertyAccessorRef
            }),
        ));
        Ok(ServiceObject::value(
            PROPERTY_ACCESS_DECORATOR,
            CHOICE_LIST_FACTORY_INTERFACE,
            factory,
        ))
    });
    add(registry, CACHING_FACTORY_DECORATOR, |arguments| {
        let decorated = required(
            arguments,
            (
                CACHING_FACTORY_DECORATOR,
                0,
                "decoratedFactory",
                "Symfony\\Component\\Form\\ChoiceList\\Factory\\ChoiceListFactoryInterface",
            ),
            choice_list_factory_of,
        )?;
        let factory: ChoiceListFactoryRef = Arc::new(CachingFactoryDecorator::new(decorated));
        Ok(Value::Object(Arc::new(ServiceObject {
            class: CACHING_FACTORY_DECORATOR.to_owned(),
            interfaces: CACHING_FACTORY_DECORATOR_INTERFACES,
            inner: factory,
            methods: &[("reset", reset_choice_lists)],
        })))
    });

    add(
        registry,
        crate::extension::core::types::form_type::CLASS,
        |arguments| {
            let accessor = nullable(
                arguments,
                (
                    crate::extension::core::types::form_type::CLASS,
                    0,
                    "propertyAccessor",
                    "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
                ),
                PropertyAccessorObject::of,
            )?;
            Ok(form_type_value(Arc::new(FormType::new(accessor.map(
                |a| {
                    a as crate::choice_list::factory::property_access_decorator::PropertyAccessorRef
                },
            )))))
        },
    );
    add(
        registry,
        crate::extension::core::types::choice_type::CLASS,
        |arguments| {
            let class = crate::extension::core::types::choice_type::CLASS;
            let factory = nullable(
                arguments,
                (
                    class,
                    0,
                    "choiceListFactory",
                    "?Symfony\\Component\\Form\\ChoiceList\\Factory\\ChoiceListFactoryInterface",
                ),
                choice_list_factory_of,
            )?;
            let translator = translator_argument(class, arguments, 1)?;
            Ok(form_type_value(Arc::new(ChoiceType::new(
                factory, translator,
            ))))
        },
    );
    add(
        registry,
        crate::extension::core::types::file_type::CLASS,
        |arguments| {
            let translator = translator_argument(
                crate::extension::core::types::file_type::CLASS,
                arguments,
                0,
            )?;
            Ok(form_type_value(Arc::new(FileType::new(translator))))
        },
    );

    add(
        registry,
        crate::extension::core::types::color_type::CLASS,
        |arguments| {
            let translator = translator_argument(
                crate::extension::core::types::color_type::CLASS,
                arguments,
                0,
            )?;
            Ok(form_type_value(Arc::new(ColorType::new(translator))))
        },
    );

    add(
        registry,
        crate::extension::core::types::bounds_type::CLASS,
        |arguments| {
            let translator = translator_argument(
                crate::extension::core::types::bounds_type::CLASS,
                arguments,
                0,
            )?;
            Ok(form_type_value(Arc::new(BoundsType::new(translator))))
        },
    );
    add(registry, crate::data_class_type::CLASS, |arguments| {
        Ok(data_class_type(arguments))
    });

    add(registry, TRANSFORMATION_FAILURE_EXTENSION, |arguments| {
        let translator = translator_argument(TRANSFORMATION_FAILURE_EXTENSION, arguments, 0)?;
        Ok(form_type_extension_value(Arc::new(
            TransformationFailureExtension::new(translator),
        )))
    });
    add(registry, FORM_FLOW_SESSION_EXTENSION, |arguments| {
        let request_stack = nullable(
            arguments,
            (
                FORM_FLOW_SESSION_EXTENSION,
                0,
                "requestStack",
                "?Symfony\\Component\\HttpFoundation\\RequestStack",
            ),
            RequestStackObject::stack,
        )?;
        Ok(form_type_extension_value(Arc::new(
            FormFlowTypeSessionDataStorageExtension::new(request_stack),
        )))
    });
    add(registry, HTML_SANITIZER_EXTENSION, |arguments| {
        let sanitizers = required(
            arguments,
            (
                HTML_SANITIZER_EXTENSION,
                0,
                "sanitizers",
                "Psr\\Container\\ContainerInterface",
            ),
            sanitizers_of,
        )?;
        let default = arguments_value(arguments, 1, "defaultSanitizer")
            .and_then(|name| name.to_php_string())
            .map_or_else(
                || "default".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            );
        Ok(form_type_extension_value(Arc::new(
            TextTypeHtmlSanitizerExtension::new(sanitizers, &default),
        )))
    });
    add(registry, TypeInfoFormTypeGuesser::CLASS, |arguments| {
        let cache = nullable(
            arguments,
            (
                TypeInfoFormTypeGuesser::CLASS,
                1,
                "cache",
                "?Psr\\Cache\\CacheItemPoolInterface",
            ),
            symfony_cache::dependency_injection::pool_of,
        )?;
        Ok(form_type_guesser_value(
            TypeInfoFormTypeGuesser::CLASS,
            Arc::new(TypeInfoFormTypeGuesser::new(
                type_resolver(arguments, TypeInfoFormTypeGuesser::CLASS, 0)?,
                cache.map(|pool| Arc::new(SharedAdapter(pool)) as _),
            )),
        ))
    });
    add(
        registry,
        TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER,
        |arguments| {
            let text = |value: &Value| {
                value
                    .to_php_string()
                    .map(|value| value.to_string_lossy().into_owned())
            };
            let fields = argument(arguments, 0, "fields");
            let fields = fields
                .as_array()
                .into_iter()
                .flat_map(PhpArray::iter)
                .map(|(class, fields)| {
                    let fields = fields.as_array().into_iter().flat_map(PhpArray::values);
                    let class = String::from_utf8_lossy(&class.bytes()).into_owned();
                    (class, fields.filter_map(text).collect())
                })
                .collect();
            Ok(Value::new_object(TypeInfoFormTypeGuesserCacheWarmer::new(
                fields,
                text(&argument(arguments, 1, "phpArrayFile")).unwrap_or_default(),
                type_resolver(arguments, TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER, 2)?,
            )))
        },
    );
    add(registry, ENUM_FORM_TYPE_GUESSER, |_| {
        Ok(form_type_guesser_value(
            ENUM_FORM_TYPE_GUESSER,
            Arc::new(EnumFormTypeGuesser::new()),
        ))
    });
    add(registry, FORM_TYPE_HTTP_FOUNDATION_EXTENSION, |arguments| {
        let handler = nullable(
            arguments,
            (
                FORM_TYPE_HTTP_FOUNDATION_EXTENSION,
                0,
                "requestHandler",
                "?Symfony\\Component\\Form\\RequestHandlerInterface",
            ),
            request_handler_of,
        )?;
        Ok(form_type_extension_value(Arc::new(
            FormTypeHttpFoundationExtension::new(handler),
        )))
    });
    add(registry, HTTP_FOUNDATION_REQUEST_HANDLER, |arguments| {
        let server_params = nullable(
            arguments,
            (
                HTTP_FOUNDATION_REQUEST_HANDLER,
                0,
                "serverParams",
                "?Symfony\\Component\\Form\\Util\\ServerParams",
            ),
            ServiceObject::<ServerParams>::of,
        )?;
        let handler: RequestHandlerRef = Arc::new(HttpFoundationRequestHandler::new(
            server_params.map(|params| ServerParams::clone(&params)),
        ));
        Ok(request_handler_value(&handler))
    });
    add(registry, SERVER_PARAMS, |arguments| {
        let stack = nullable(
            arguments,
            (
                SERVER_PARAMS,
                0,
                "requestStack",
                "?Symfony\\Component\\HttpFoundation\\RequestStack",
            ),
            RequestStackObject::stack,
        )?;
        Ok(Value::Object(Arc::new(ServiceObject {
            class: SERVER_PARAMS.to_owned(),
            interfaces: &[],
            inner: Arc::new(ServerParams::new(stack)),
            methods: SERVER_PARAMS_METHODS,
        })))
    });

    add(
        registry,
        FormTypeCsrfExtension::CLASS,
        form_type_csrf_extension,
    );

    register_validator_classes(registry);

    let ported: [FormTypeExtensionRef; 6] = [
        Arc::new(FormFlowTypeSessionDataStorageExtension::new(None)),
        Arc::new(TransformationFailureExtension::new(None)),
        Arc::new(FormTypeHttpFoundationExtension::new(None)),
        Arc::new(BoundsTypeValidatorExtension),
        Arc::new(RepeatedTypeValidatorExtension),
        Arc::new(SubmitTypeValidatorExtension),
    ];
    for extension in ported {
        extended_types(registry, extension.class(), &extension.get_extended_types());
    }
    extended_types(
        registry,
        FormTypeCsrfExtension::CLASS,
        &FormTypeCsrfExtension::new(Value::Null).get_extended_types(),
    );
    // `FormTypeValidatorExtension::getExtendedTypes()` (its instance
    // needs a validator).
    extended_types(
        registry,
        FormTypeValidatorExtension::CLASS,
        &[FORM_TYPE.to_owned()],
    );
    // `UploadValidatorExtension::getExtendedTypes()` (its instance needs a
    // translator).
    extended_types(
        registry,
        UploadValidatorExtension::CLASS,
        &[FORM_TYPE.to_owned()],
    );
    extended_types(registry, HTML_SANITIZER_EXTENSION, &[TEXT_TYPE.to_owned()]);
    #[cfg(feature = "data-collector")]
    super::data_collector_services::register_classes(registry);
}
