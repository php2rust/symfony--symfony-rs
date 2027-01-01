//! The validator services of `FrameworkBundle`'s `validator.php` in a booted
//! container, as PHP objects the container creates by class:
//! `Validation::createValidatorBuilder()` ([`ValidatorBuilderObject`],
//! whose method calls configure the builder), its `getValidator()`
//! ([`ValidatorObject`]), `ContainerConstraintValidatorFactory` over the
//! container's service locator, `EmailValidator` and (feature
//! `property-info`) `PropertyInfoLoader`.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};
use psr_cache::CacheItemInterface;
use symfony_dependency_injection::bundle_support::service::add_interfaces;
#[cfg(feature = "property-info")]
use symfony_dependency_injection::class_metadata::ParameterMetadata;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_translation_contracts::translator_object::TranslatorObject;

use super::services::ConstraintValidatorObject;
use crate::cache_warmer::{VALIDATOR_CACHE_WARMER, ValidatorCacheWarmer};
use crate::constraint_validator_factory::ConstraintValidatorFactoryInterface;
use crate::constraints::email::EmailValidator;
use crate::constraints::no_suspicious_characters::NoSuspiciousCharactersValidator;
use crate::constraints::not_compromised_password::NotCompromisedPasswordValidator;
use crate::container_constraint_validator_factory::ContainerConstraintValidatorFactory;
use crate::exception::Error;
use crate::mapping::factory::MetadataFactoryInterface;
use crate::mapping::factory::metadata_cache::MetadataCache;
use crate::mapping::loader::LoaderInterface;
use crate::object_initializer_interface::ObjectInitializerInterface;
use crate::validator::ValidatorInterface;
use crate::validator::recursive_contextual_validator::{GroupProviderLocator, ProvidedGroups};
use crate::validator::recursive_validator::RecursiveValidator;
use crate::validator::traceable_validator::{Disabled, TraceableValidator};
use crate::validator::validator_object::{VALIDATOR_METHODS, call_validator_method};
use crate::validator_builder::ValidatorBuilder;

/// `Symfony\Component\Validator\Validation`.
pub const VALIDATION: &str = "Symfony\\Component\\Validator\\Validation";
/// `Symfony\Component\Validator\ValidatorBuilder`.
pub const VALIDATOR_BUILDER: &str = "Symfony\\Component\\Validator\\ValidatorBuilder";
/// `Symfony\Component\Validator\Validator\RecursiveValidator`.
pub const RECURSIVE_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Validator\\RecursiveValidator";
/// `Symfony\Component\Validator\Constraints\EmailValidator`.
pub const EMAIL_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\EmailValidator";

const VALIDATOR_TYPES: &[&str] = &[
    RECURSIVE_VALIDATOR,
    "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
    "Symfony\\Component\\Validator\\Mapping\\Factory\\MetadataFactoryInterface",
];

const FACTORY_TYPES: &[&str] = &[
    ContainerConstraintValidatorFactory::CLASS,
    "Symfony\\Component\\Validator\\ConstraintValidatorFactoryInterface",
];

fn is_one_of(types: &[&str], class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    types.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// A validator error as the container's.
fn di_error(error: &Error) -> DiError {
    let thrown = error.to_thrown();
    DiError::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy().into_owned(),
    )
    .with_code(thrown.code)
}

/// A service this port cannot take where a validator service needs one.
fn not_ported(what: &str, value: &Value) -> Thrown {
    Thrown::new(
        "LogicException",
        format!(
            "{what} of class \"{}\" is not ported: only the ported services can be used.",
            value.debug_type()
        ),
        0,
    )
}

/// A mapping format this build leaves out.
#[cfg(any(not(feature = "xml"), not(feature = "yaml")))]
fn without_feature(format: &str, feature: &str) -> Thrown {
    Thrown::new(
        "LogicException",
        format!("{format} mapping files need the \"{feature}\" feature of symfony-validator."),
        0,
    )
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .filter(|value| !value.is_null())
        .cloned()
}

fn string_of(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

fn strings_of(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(array)) => array.values().filter_map(string_of).collect(),
        Some(value) => string_of(value).into_iter().collect(),
        None => Vec::new(),
    }
}

/// The classes of each mapping file (`array<string, array<class-string,
/// mixed>>`), the classes given as keys.
fn mapped_classes(value: Option<&Value>) -> Vec<(String, Vec<String>)> {
    let name = |key: &Key| String::from_utf8_lossy(&key.bytes()).into_owned();
    let Some(Value::Array(files)) = value else {
        return Vec::new();
    };
    files
        .iter()
        .map(|(file, classes)| {
            let classes = match classes {
                Value::Array(classes) => classes
                    .iter()
                    // `isset($classes[$class])`
                    .filter(|(_, value)| !value.is_null())
                    .map(|(class, _)| name(class))
                    .collect(),
                _ => Vec::new(),
            };
            (name(file), classes)
        })
        .collect()
}

/// The container's service locator a value holds.
fn locator(value: &Value) -> Option<&ServiceLocator> {
    value.as_object()?.downcast_ref::<ServiceLocator>()
}

/// A PSR-11 container over a service locator value.
struct LocatorContainer(Value);

impl psr_container::ContainerInterface for LocatorContainer {
    fn get(&self, id: &[u8]) -> Result<Value, psr_container::Throwable> {
        let id = String::from_utf8_lossy(id);
        match locator(&self.0) {
            Some(locator) => locator.get(&id).map_err(|e| Arc::new(e) as _),
            None => Err(Arc::new(DiError::logic(
                "The service locator is not a container.",
            ))),
        }
    }

    fn has(&self, id: &[u8]) -> bool {
        let id = String::from_utf8_lossy(id);
        locator(&self.0).is_some_and(|locator| locator.has(&id))
    }
}

/// `setGroupProviderLocator($locator)`: each provider a service with
/// `getGroups($object)`.
struct LocatorGroupProviders(Value);

impl GroupProviderLocator for LocatorGroupProviders {
    fn get_groups(&self, provider: &str, object: &Object) -> Result<ProvidedGroups, Error> {
        let service = match locator(&self.0) {
            Some(locator) => locator
                .get(provider)
                .map_err(|e| Error::php(Thrown::new(e.class(), e.message(), e.code())))?,
            None => return Err(Error::php(not_ported("A group provider locator", &self.0))),
        };
        let Some(service_object) = service.as_object() else {
            return Err(Error::php(not_ported("A group provider", &service)));
        };
        let groups = service_object
            .call_method("getGroups", &[Value::Object(object.clone())])
            .unwrap_or_else(|| Err(not_ported("A group provider", &service)))
            .map_err(Error::php)?;
        ProvidedGroups::from_value(&groups).ok_or_else(|| {
            Error::php(Thrown::new(
                "TypeError",
                format!(
                    "{}::getGroups(): Return value must be of type Symfony\\Component\\Validator\\Constraints\\GroupSequence|array, {} returned",
                    service_object.class(),
                    groups.debug_type()
                ),
                0,
            ))
        })
    }
}

/// An object initializer service: its `initialize($object)`.
struct InitializerService(Value);

impl ObjectInitializerInterface for InitializerService {
    fn initialize(&self, object: &Object) -> Result<(), Error> {
        let Some(service) = self.0.as_object() else {
            return Err(Error::php(not_ported("An object initializer", &self.0)));
        };
        service
            .call_method("initialize", &[Value::Object(object.clone())])
            .unwrap_or_else(|| Err(not_ported("An object initializer", &self.0)))
            .map(|_| ())
            .map_err(Error::php)
    }
}

/// A constraint validator factory as a PHP object.
#[derive(Clone)]
pub struct ConstraintValidatorFactoryObject(pub Arc<dyn ConstraintValidatorFactoryInterface>);

impl fmt::Debug for ConstraintValidatorFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConstraintValidatorFactoryObject")
            .finish_non_exhaustive()
    }
}

impl PhpObject for ConstraintValidatorFactoryObject {
    fn class(&self) -> &str {
        ContainerConstraintValidatorFactory::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(FACTORY_TYPES, class)
    }
}

/// A metadata loader service (`addLoader($loader)`) as a PHP object.
#[derive(Clone)]
pub struct LoaderObject {
    class: String,
    loader: Arc<dyn LoaderInterface>,
}

impl LoaderObject {
    /// The loader `loader` of class `class`, as a value.
    pub fn value(class: impl Into<String>, loader: Arc<dyn LoaderInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            loader,
        })
    }

    /// The loader a value holds ([`Self::value`]).
    pub fn of(value: &Value) -> Option<Arc<dyn LoaderInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.loader))
    }
}

impl fmt::Debug for LoaderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoaderObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for LoaderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(
            &[
                &self.class,
                "Symfony\\Component\\Validator\\Mapping\\Loader\\LoaderInterface",
            ],
            class,
        )
    }
}

/// The validator `getValidator()` gives, as a PHP object: also the
/// `validator.mapping.class_metadata_factory`.
#[derive(Debug, Clone)]
pub struct ValidatorObject(pub Arc<RecursiveValidator>);

impl ValidatorObject {
    /// The validator a value holds.
    pub fn of(value: &Value) -> Option<Arc<RecursiveValidator>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }

    /// The validator a value holds, as a `ValidatorInterface`: a
    /// [`ValidatorObject`] or a [`TraceableValidatorObject`] (`validator`
    /// decorated by `debug.validator`).
    pub fn validator_of(value: &Value) -> Option<Arc<dyn ValidatorInterface>> {
        Self::of(value)
            .map(|v| v as Arc<dyn ValidatorInterface>)
            .or_else(|| {
                TraceableValidatorObject::of(value).map(|v| v as Arc<dyn ValidatorInterface>)
            })
    }

    /// The validator a value holds, as a `MetadataFactoryInterface`.
    pub fn metadata_factory_of(value: &Value) -> Option<Arc<dyn MetadataFactoryInterface>> {
        Self::of(value)
            .map(|v| v as Arc<dyn MetadataFactoryInterface>)
            .or_else(|| {
                TraceableValidatorObject::of(value).map(|v| v as Arc<dyn MetadataFactoryInterface>)
            })
    }
}

/// `TraceableValidator::class`.
pub const TRACEABLE_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Validator\\TraceableValidator";

/// The types of a [`TraceableValidatorObject`].
const TRACEABLE_VALIDATOR_TYPES: &[&str] = &[
    TRACEABLE_VALIDATOR,
    "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
    "Symfony\\Component\\Validator\\Mapping\\Factory\\MetadataFactoryInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// A `TraceableValidator` (`debug.validator`) as a PHP object, with
/// `reset()` (its `kernel.reset` tag).
#[derive(Debug, Clone)]
pub struct TraceableValidatorObject(pub Arc<TraceableValidator>);

impl TraceableValidatorObject {
    /// The traceable validator a value holds.
    pub fn of(value: &Value) -> Option<Arc<TraceableValidator>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for TraceableValidatorObject {
    fn class(&self) -> &str {
        TRACEABLE_VALIDATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(TRACEABLE_VALIDATOR_TYPES, class)
    }

    fn methods(&self) -> Vec<String> {
        let methods = VALIDATOR_METHODS.iter().chain(&["reset"]);
        methods.map(|method| (*method).to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("reset") {
            self.0.reset();
            return Some(Ok(Value::Null));
        }
        let validator = Arc::clone(&self.0) as Arc<dyn ValidatorInterface>;
        call_validator_method(&validator, name, arguments)
    }
}

/// `new TraceableValidator($validator, $disabled)` (`debug.validator`):
/// `$disabled` is a `\Closure` (`profiler.is_disabled_state_checker`) or
/// `null`.
fn construct_traceable_validator(arguments: &PhpArray) -> Result<Value, DiError> {
    let given = argument(arguments, 0, "validator").unwrap_or(Value::Null);
    let validator = ValidatorObject::validator_of(&given).ok_or_else(|| {
        DiError::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{TRACEABLE_VALIDATOR}::__construct(): Argument #1 ($validator) must be of type Symfony\\Component\\Validator\\Validator\\ValidatorInterface, {} given",
                given.debug_type()
            ),
        )
    })?;
    let disabled = match argument(arguments, 1, "disabled") {
        None | Some(Value::Null) => None,
        Some(closure) => {
            if Closure::from_value(&closure).is_none() {
                return Err(DiError::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{TRACEABLE_VALIDATOR}::__construct(): Argument #2 ($disabled) must be of type ?Closure, {} given",
                        closure.debug_type()
                    ),
                ));
            }
            let disabled: Disabled = Box::new(move || {
                Closure::from_value(&closure)
                    .and_then(|c| c.invoke(&[]).ok())
                    .is_some_and(|v| v.is_truthy())
            });
            Some(disabled)
        }
    };
    Ok(Value::new_object(TraceableValidatorObject(Arc::new(
        TraceableValidator::new(validator, disabled),
    ))))
}

impl PhpObject for ValidatorObject {
    fn class(&self) -> &str {
        RECURSIVE_VALIDATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(VALIDATOR_TYPES, class)
    }

    fn methods(&self) -> Vec<String> {
        VALIDATOR_METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let validator = Arc::clone(&self.0) as Arc<dyn ValidatorInterface>;
        call_validator_method(&validator, name, arguments)
    }
}

/// `Validation::createValidatorBuilder()`, as a PHP object: the method
/// calls of `validator.builder` configure it.
///
/// `setMappingCache($cache)` gives a pool service of symfony/cache
/// (`FrameworkBundle` sets `validator.mapping.cache.adapter` when the
/// kernel is not in debug mode) to [`ValidatorBuilder::set_mapping_cache`];
/// it keeps any other value, and `getValidator()` then throws a
/// `LogicException`.
#[derive(Debug, Default)]
pub struct ValidatorBuilderObject {
    builder: Mutex<ValidatorBuilder>,
    /// `$this->mappingCache`.
    mapping_cache: Mutex<Option<Value>>,
}

/// A pool service of symfony/cache as the metadata cache.
struct PoolMetadataCache(Arc<dyn symfony_cache::AdapterInterface>);

fn pool_error(error: &psr_cache::Throwable) -> Error {
    Error::php(Thrown::new(
        "Psr\\Cache\\InvalidArgumentException",
        error.to_string(),
        0,
    ))
}

impl MetadataCache for PoolMetadataCache {
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>, Error> {
        let item = self.0.get_item(key).map_err(|e| pool_error(&e))?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, key: &[u8], value: Value) -> Result<bool, Error> {
        let mut item = self.0.get_item(key).map_err(|e| pool_error(&e))?;
        item.set(value);
        Ok(self.0.save(&item))
    }
}

/// The message of `getValidator()` on a builder with a mapping cache.
const MAPPING_CACHE_NOT_PORTED: &str =
    "A pool service as the metadata cache (setMappingCache()) is not ported.";

impl ValidatorBuilderObject {
    /// The validator of the builder a value holds (`getValidator()`);
    /// `None` also for a builder with a mapping cache (not ported).
    pub fn validator_of(value: &Value) -> Option<Arc<RecursiveValidator>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        if object.mapping_cache().is_some() {
            return None;
        }
        Some(object.builder().get_validator())
    }

    fn mapping_cache(&self) -> std::sync::MutexGuard<'_, Option<Value>> {
        self.mapping_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A builder as the object a container holds.
    pub fn value(builder: ValidatorBuilder) -> Value {
        Value::new_object(Self {
            builder: Mutex::new(builder),
            mapping_cache: Mutex::new(None),
        })
    }

    /// The loaders of the builder a value holds (`getLoaders()`).
    pub fn loaders_of(value: &Value) -> Option<Vec<Arc<dyn LoaderInterface>>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.builder().get_loaders())
    }

    fn builder(&self) -> std::sync::MutexGuard<'_, ValidatorBuilder> {
        self.builder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[expect(clippy::too_many_lines, reason = "one arm per method of the builder")]
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let first = arguments.first().filter(|v| !v.is_null());
        let to_thrown = |e: Error| e.to_thrown();
        let mut builder = self.builder();
        let result: Result<(), Thrown> = match name.to_ascii_lowercase().as_str() {
            "getvalidator" => {
                if self.mapping_cache().is_some() {
                    return Some(Err(Thrown::new(
                        "LogicException",
                        MAPPING_CACHE_NOT_PORTED,
                        0,
                    )));
                }
                return Some(Ok(Value::new_object(ValidatorObject(
                    builder.get_validator(),
                ))));
            }
            "setconstraintvalidatorfactory" => match first.and_then(|v| {
                v.as_object()?
                    .downcast_ref::<ConstraintValidatorFactoryObject>()
                    .map(|f| Arc::clone(&f.0))
            }) {
                Some(factory) => {
                    builder.set_constraint_validator_factory(factory);
                    Ok(())
                }
                None => Err(not_ported(
                    "A constraint validator factory",
                    first.unwrap_or(&Value::Null),
                )),
            },
            "setgroupproviderlocator" => match first {
                Some(value) if locator(value).is_some() => {
                    builder
                        .set_group_provider_locator(Arc::new(LocatorGroupProviders(value.clone())));
                    Ok(())
                }
                other => Err(not_ported(
                    "A group provider locator",
                    other.unwrap_or(&Value::Null),
                )),
            },
            "settranslator" => match first.and_then(TranslatorObject::of) {
                Some(translator) => {
                    builder.set_translator(translator);
                    Ok(())
                }
                None => Err(not_ported("A translator", first.unwrap_or(&Value::Null))),
            },
            "settranslationdomain" => {
                builder.set_translation_domain(first.and_then(string_of).as_deref());
                Ok(())
            }
            "disabletranslation" => {
                builder.disable_translation();
                Ok(())
            }
            "enablepropertymetadataexistencecheck" => {
                builder.enable_property_metadata_existence_check();
                Ok(())
            }
            #[cfg(feature = "xml")]
            "addxmlmappings" => builder
                .add_xml_mappings(strings_of(first))
                .map(|_| ())
                .map_err(to_thrown),
            #[cfg(not(feature = "xml"))]
            "addxmlmappings" => Err(without_feature("XML", "xml")),
            #[cfg(feature = "yaml")]
            "addyamlmappings" => builder
                .add_yaml_mappings(strings_of(first))
                .map(|_| ())
                .map_err(to_thrown),
            #[cfg(not(feature = "yaml"))]
            "addyamlmappings" => Err(without_feature("YAML", "yaml")),
            "addmethodmapping" => builder
                .add_method_mapping(&first.and_then(string_of).unwrap_or_default())
                .map(|_| ())
                .map_err(to_thrown),
            "enableattributemapping" => builder
                .enable_attribute_mapping()
                .map(|_| ())
                .map_err(to_thrown),
            "addattributemappings" => {
                let mut mappings = Vec::new();
                if let Some(Value::Array(array)) = first {
                    for (class, attributes) in array.iter() {
                        let class = String::from_utf8_lossy(&class.bytes()).into_owned();
                        mappings.push((class, strings_of(Some(attributes))));
                    }
                }
                builder
                    .add_attribute_mappings(mappings)
                    .map(|_| ())
                    .map_err(to_thrown)
            }
            "addmappedclasses" => builder
                .add_mapped_classes(mapped_classes(first))
                .map(|_| ())
                .map_err(to_thrown),
            "setsharedmetadatakey" => builder
                .set_shared_metadata_key(first.and_then(string_of).as_deref())
                .map(|_| ())
                .map_err(to_thrown),
            "addloader" => match first.and_then(LoaderObject::of) {
                Some(loader) => {
                    builder.add_loader(loader);
                    Ok(())
                }
                None => Err(not_ported(
                    "A metadata loader",
                    first.unwrap_or(&Value::Null),
                )),
            },
            "addobjectinitializers" => {
                let initializers: Vec<Arc<dyn ObjectInitializerInterface>> = match first {
                    Some(Value::Array(array)) => array
                        .values()
                        .map(|v| Arc::new(InitializerService(v.clone())) as _)
                        .collect(),
                    _ => Vec::new(),
                };
                builder.add_object_initializers(initializers);
                Ok(())
            }
            "setmappingcache" => {
                if let Some(pool) = first.and_then(symfony_cache::dependency_injection::pool_of) {
                    builder
                        .set_mapping_cache(Arc::new(PoolMetadataCache(pool)))
                        .map(|_| ())
                        .map_err(to_thrown)
                } else {
                    *self.mapping_cache() = first.cloned();
                    Ok(())
                }
            }
            _ => return None,
        };
        Some(result.map(|()| Value::Null))
    }
}

impl PhpObject for ValidatorBuilderObject {
    fn class(&self) -> &str {
        VALIDATOR_BUILDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(&[VALIDATOR_BUILDER], class)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getValidator",
            "setConstraintValidatorFactory",
            "setGroupProviderLocator",
            "setTranslator",
            "setTranslationDomain",
            "disableTranslation",
            "enablePropertyMetadataExistenceCheck",
            "addXmlMappings",
            "addYamlMappings",
            "addMethodMapping",
            "enableAttributeMapping",
            "addAttributeMappings",
            "addMappedClasses",
            "setSharedMetadataKey",
            "addLoader",
            "addObjectInitializers",
            "setMappingCache",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(name, arguments)
    }
}

/// `new ContainerConstraintValidatorFactory($container)`.
fn construct_validator_factory(arguments: &PhpArray) -> Result<Value, DiError> {
    let container = argument(arguments, 0, "container").unwrap_or_default();
    if locator(&container).is_none() {
        return Err(DiError::logic(format!(
            "A constraint validator container of class \"{}\" is not ported: only a service locator can be used.",
            container.debug_type()
        )));
    }
    let factory = ContainerConstraintValidatorFactory::new(Arc::new(LocatorContainer(container)));
    Ok(Value::new_object(ConstraintValidatorFactoryObject(
        Arc::new(factory),
    )))
}

/// `new EmailValidator($defaultMode)`.
fn construct_email_validator(arguments: &PhpArray) -> Result<Value, DiError> {
    let mode = argument(arguments, 0, "defaultMode")
        .as_ref()
        .and_then(string_of)
        .unwrap_or_else(|| "html5".to_owned());
    let validator = EmailValidator::new(&mode).map_err(|e| di_error(&e))?;
    Ok(ConstraintValidatorObject::value(
        EMAIL_VALIDATOR,
        Arc::new(validator),
    ))
}

/// `NotCompromisedPasswordValidator::class`.
const NOT_COMPROMISED_PASSWORD_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\NotCompromisedPasswordValidator";
/// `NoSuspiciousCharactersValidator::class`.
const NO_SUSPICIOUS_CHARACTERS_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\NoSuspiciousCharactersValidator";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";

/// The interfaces and base classes that `ValidationBundle` tags.
const INTERFACES: [&str; 4] = [
    "Symfony\\Component\\Validator\\ConstraintValidatorInterface",
    "Symfony\\Component\\Validator\\GroupProviderInterface",
    "Symfony\\Component\\Validator\\ObjectInitializerInterface",
    "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
];

/// `new NotCompromisedPasswordValidator($httpClient, $charset, $enabled,
/// $endpoint)`.
#[cfg_attr(
    not(feature = "http-client"),
    expect(
        clippy::unnecessary_wraps,
        reason = "the signature of a container's constructor"
    )
)]
fn construct_not_compromised_password_validator(arguments: &PhpArray) -> Result<Value, DiError> {
    let charset = argument(arguments, 1, "charset")
        .as_ref()
        .and_then(string_of)
        .unwrap_or_else(|| "UTF-8".to_owned());
    let enabled = argument(arguments, 2, "enabled").is_none_or(|v| v.is_truthy());
    let endpoint = argument(arguments, 3, "endpoint")
        .as_ref()
        .and_then(string_of);
    let endpoint = endpoint.as_deref();
    let validator = match argument(arguments, 0, "httpClient") {
        None => NotCompromisedPasswordValidator::with_options(&charset, enabled, endpoint),
        #[cfg(feature = "http-client")]
        Some(client) => {
            use symfony_http_client::dependency_injection::services::HttpClientObject;

            let client = HttpClientObject::of(&client).ok_or_else(|| {
                let error = not_ported("An HTTP client", &client);
                DiError::logic(error.message.to_string_lossy().into_owned())
            })?;
            NotCompromisedPasswordValidator::new(Arc::new(client), &charset, enabled, endpoint)
        }
        // the validator says that it needs the feature when it is used
        #[cfg(not(feature = "http-client"))]
        Some(_) => NotCompromisedPasswordValidator::with_options(&charset, enabled, endpoint),
    };
    Ok(ConstraintValidatorObject::value(
        NOT_COMPROMISED_PASSWORD_VALIDATOR,
        Arc::new(validator),
    ))
}

/// `new NoSuspiciousCharactersValidator($defaultLocales)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a container's constructor"
)]
fn construct_no_suspicious_characters_validator(arguments: &PhpArray) -> Result<Value, DiError> {
    let locales = argument(arguments, 0, "defaultLocales");
    let locales = locales
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flat_map(PhpArray::values)
        .cloned();
    Ok(ConstraintValidatorObject::value(
        NO_SUSPICIOUS_CHARACTERS_VALIDATOR,
        Arc::new(NoSuspiciousCharactersValidator::new(locales)),
    ))
}

/// `new ValidatorCacheWarmer($validatorBuilder, $phpArrayFile,
/// $classProviders)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a container's constructor"
)]
fn construct_cache_warmer(arguments: &PhpArray) -> Result<Value, DiError> {
    Ok(Value::new_object(ValidatorCacheWarmer::new(
        argument(arguments, 0, "validatorBuilder").unwrap_or_default(),
        argument(arguments, 1, "phpArrayFile")
            .as_ref()
            .and_then(string_of)
            .unwrap_or_default(),
        argument(arguments, 2, "classProviders").unwrap_or_default(),
    )))
}

/// `new PropertyInfoLoader($listExtractor, $typeExtractor,
/// $accessExtractor, $classValidatorRegexp)`.
#[cfg(feature = "property-info")]
fn construct_property_info_loader(arguments: &PhpArray) -> Result<Value, DiError> {
    use symfony_property_info::dependency_injection::extractor_objects::PropertyInfoExtractorObject;
    use symfony_property_info::dependency_injection::reflection_extractor_object::ReflectionExtractorObject;
    use symfony_property_info::{
        PropertyAccessExtractor, PropertyListExtractor, PropertyTypeExtractor,
    };

    use crate::mapping::loader::property_info_loader::PropertyInfoLoader;

    fn extractor<T: ?Sized>(
        arguments: &PhpArray,
        position: i64,
        name: &str,
        from_info: impl Fn(
            Arc<dyn symfony_property_info::dependency_injection::extractor_objects::PropertyInfoService>,
        ) -> Arc<T>,
        from_reflection: impl Fn(
            Arc<symfony_property_info::extractor::reflection_extractor::ReflectionExtractor>,
        ) -> Arc<T>,
    ) -> Result<Arc<T>, DiError> {
        let value = argument(arguments, position, name).unwrap_or_default();
        PropertyInfoExtractorObject::of(&value)
            .map(&from_info)
            .or_else(|| ReflectionExtractorObject::of(&value).map(&from_reflection))
            .ok_or_else(|| {
                DiError::logic(format!(
                    "A property info extractor of class \"{}\" is not ported: only the ported extractors can be used.",
                    value.debug_type()
                ))
            })
    }

    let list = extractor(
        arguments,
        0,
        "listExtractor",
        |e| e as Arc<dyn PropertyListExtractor>,
        |e| e as Arc<dyn PropertyListExtractor>,
    )?;
    let types = extractor(
        arguments,
        1,
        "typeExtractor",
        |e| e as Arc<dyn PropertyTypeExtractor>,
        |e| e as Arc<dyn PropertyTypeExtractor>,
    )?;
    let access = extractor(
        arguments,
        2,
        "accessExtractor",
        |e| e as Arc<dyn PropertyAccessExtractor>,
        |e| e as Arc<dyn PropertyAccessExtractor>,
    )?;
    let regexp = argument(arguments, 3, "classValidatorRegexp")
        .as_ref()
        .and_then(string_of);
    Ok(LoaderObject::value(
        PropertyInfoLoader::CLASS,
        Arc::new(PropertyInfoLoader::new(list, types, access, regexp)),
    ))
}

/// The class `class` of `registry` (or a new one), with `constructor`.
fn add_constructor(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: fn(&PhpArray) -> Result<Value, DiError>,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The parameters of `PropertyInfoLoader::__construct()`:
/// `AddAutoMappingConfigurationPass` gives the last one by name.
#[cfg(feature = "property-info")]
fn add_property_info_loader_parameters(registry: &mut ClassRegistry) {
    let class = crate::mapping::loader::property_info_loader::PropertyInfoLoader::CLASS;
    let Some(metadata) = registry.class(class) else {
        return;
    };
    if metadata.declared_method("__construct").is_some() {
        return;
    }
    let extractor = |name: &str, ty: &str| {
        ParameterMetadata::new(
            name,
            Some(&format!("Symfony\\Component\\PropertyInfo\\{ty}")),
        )
    };
    let parameters = vec![
        extractor("listExtractor", "PropertyListExtractorInterface"),
        extractor("typeExtractor", "PropertyTypeExtractorInterface"),
        extractor("accessExtractor", "PropertyAccessExtractorInterface"),
        ParameterMetadata::new("classValidatorRegexp", Some("?string")).with_default(Value::Null),
    ];
    registry.add_class(
        (*metadata)
            .clone()
            .with_method(MethodMetadata::public("__construct").with_parameters(parameters)),
    );
}

/// `Validation::createValidatorBuilder()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a static method's implementation"
)]
fn create_validator_builder(_arguments: &PhpArray) -> Result<Value, DiError> {
    Ok(Value::new_object(ValidatorBuilderObject::default()))
}

/// Declares to `registry` the constructors of the validator services:
/// `Validation::createValidatorBuilder()`, `ContainerConstraintValidatorFactory`,
/// `EmailValidator` and `PropertyInfoLoader` (feature `property-info`).
/// The classes keep the metadata the registry already has for them.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    let mut validation = registry
        .class(VALIDATION)
        .map_or_else(|| ClassMetadata::class(VALIDATION), |c| (*c).clone());
    let implementation = MethodMetadata::default()
        .with_implementation(create_validator_builder)
        .implementation;
    match validation
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("createValidatorBuilder"))
    {
        Some(method) => method.implementation = implementation,
        None => validation.methods.push(
            MethodMetadata::public("createValidatorBuilder")
                .with_static(true)
                .with_return_type(VALIDATOR_BUILDER)
                .with_implementation(create_validator_builder),
        ),
    }
    registry.add_class(validation);

    add_constructor(
        registry,
        ContainerConstraintValidatorFactory::CLASS,
        construct_validator_factory,
    );
    add_constructor(registry, EMAIL_VALIDATOR, construct_email_validator);
    add_constructor(
        registry,
        NOT_COMPROMISED_PASSWORD_VALIDATOR,
        construct_not_compromised_password_validator,
    );
    add_constructor(
        registry,
        NO_SUSPICIOUS_CHARACTERS_VALIDATOR,
        construct_no_suspicious_characters_validator,
    );
    add_constructor(registry, VALIDATOR_CACHE_WARMER, construct_cache_warmer);
    super::comparison_services::register_classes(registry);
    add_constructor(registry, TRACEABLE_VALIDATOR, construct_traceable_validator);
    #[cfg(feature = "property-info")]
    add_constructor(
        registry,
        crate::mapping::loader::property_info_loader::PropertyInfoLoader::CLASS,
        construct_property_info_loader,
    );
    #[cfg(feature = "property-info")]
    add_property_info_loader_parameters(registry);
    add_interfaces(registry, &INTERFACES);
    for class in [
        "Symfony\\Component\\Validator\\Constraint",
        EXPRESSION_LANGUAGE,
    ] {
        if registry.class(class).is_none() {
            registry.add_class(ClassMetadata::class(class));
        }
    }
}
