//! The service definitions of `Resources/config/validator.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Resources/config/validator.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_iterator,
    tagged_locator,
};
use symfony_dependency_injection::loader::lock;

const CONTAINER_CONSTRAINT_VALIDATOR_FACTORY: &str =
    "Symfony\\Component\\Validator\\ContainerConstraintValidatorFactory";
const CONSTANT_FUNCTION_PROVIDER: &str =
    "Symfony\\Component\\ExpressionLanguage\\ConstantFunctionProvider";
const EMAIL_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\EmailValidator";
const EQUAL_TO_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\EqualToValidator";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const EXPRESSION_LANGUAGE_PROVIDER: &str =
    "Symfony\\Component\\Validator\\Constraints\\ExpressionLanguageProvider";
const EXPRESSION_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\ExpressionValidator";
const FORM: &str = "Symfony\\Component\\Form\\Form";
const GREATER_THAN_OR_EQUAL_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\GreaterThanOrEqualValidator";
const GREATER_THAN_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\GreaterThanValidator";
const IDENTICAL_TO_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\IdenticalToValidator";
const LESS_THAN_OR_EQUAL_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\LessThanOrEqualValidator";
const LESS_THAN_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\LessThanValidator";
const NOT_COMPROMISED_PASSWORD_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\NotCompromisedPasswordValidator";
const NOT_EQUAL_TO_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\NotEqualToValidator";
const NOT_IDENTICAL_TO_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\NotIdenticalToValidator";
const NO_SUSPICIOUS_CHARACTERS_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\NoSuspiciousCharactersValidator";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const PROPERTY_INFO_LOADER: &str =
    "Symfony\\Component\\Validator\\Mapping\\Loader\\PropertyInfoLoader";
const RANGE_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\RangeValidator";
const VALIDATION: &str = "Symfony\\Component\\Validator\\Validation";
const VALIDATOR_BUILDER: &str = "Symfony\\Component\\Validator\\ValidatorBuilder";
const VALIDATOR_CACHE_WARMER: &str =
    "Symfony\\Component\\Validator\\CacheWarmer\\ValidatorCacheWarmer";
const VALIDATOR_INTERFACE: &str = "Symfony\\Component\\Validator\\Validator\\ValidatorInterface";
const WHEN_VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraints\\WhenValidator";

/// `\dirname($file)`.
fn directory(file: Option<&str>) -> Option<String> {
    let dir = std::path::Path::new(file?).parent()?;
    Some(dir.to_string_lossy().into_owned())
}

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
///
/// The directory of `EmailValidator`'s file, which `load()` globs for the
/// built-in constraint validators, comes from the class registry; the
/// files are the ones on disk there (none for a class without a file).
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    let (validators_dir, constant_providers) = {
        let container = lock(container.container());
        let registry = container.class_registry();
        let file = registry.class(EMAIL_VALIDATOR).and_then(|c| c.file.clone());
        let providers = if registry.class(CONSTANT_FUNCTION_PROVIDER).is_some() {
            php_array![
                inline_service(Some(CONSTANT_FUNCTION_PROVIDER))
                    .args(php_array![php_array!["*", "*::*"]])?
            ]
        } else {
            PhpArray::new()
        };
        (directory(file.as_deref()), providers)
    };
    container.parameters().set(
        "validator.mapping.cache.file",
        "%kernel.build_dir%/validation.php",
    )?;
    services
        .set(Some("validator"), Some(VALIDATOR_INTERFACE))?
        .factory(php_array![service("validator.builder"), "getValidator"])?;
    services.alias(VALIDATOR_INTERFACE, "validator")?;
    services
        .set(Some("validator.builder"), Some(VALIDATOR_BUILDER))?
        .factory(php_array![VALIDATION, "createValidatorBuilder"])?
        .call(
            "setConstraintValidatorFactory",
            php_array![service("validator.validator_factory")],
            false,
        )?
        .call(
            "setGroupProviderLocator",
            php_array![tagged_locator(
                "validator.group_provider",
                None,
                PhpArray::new(),
                true
            )],
            false,
        )?
        .call(
            "setTranslator",
            php_array![service("translator").ignore_on_invalid()],
            false,
        )?
        .call(
            "setTranslationDomain",
            php_array![param("validator.translation_domain")],
            false,
        )?;
    services.alias("validator.mapping.class_metadata_factory", "validator")?;
    services
        .set(
            Some("validator.mapping.cache_warmer"),
            Some(VALIDATOR_CACHE_WARMER),
        )?
        .args(php_array![
            service("validator.builder"),
            param("validator.mapping.cache.file"),
            tagged_iterator(
                "validator.warmup_class_provider",
                None,
                PhpArray::new(),
                true
            )
        ])?
        .tag("kernel.cache_warmer", php_array!["priority" => 25])?;
    services
        .set(Some("cache.validator"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("validator.mapping.cache.adapter"),
            Some(PHP_ARRAY_ADAPTER),
        )?
        .factory(php_array![PHP_ARRAY_ADAPTER, "create"])?
        .args(php_array![
            param("validator.mapping.cache.file"),
            service("cache.validator")
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services
        .set(
            Some("validator.validator_factory"),
            Some(CONTAINER_CONSTRAINT_VALIDATOR_FACTORY),
        )?
        .args(php_array![abstract_arg("Constraint validators locator")])?;
    // lists the built-in constraints for the translation extractor; as excluded definitions, they are never instantiated
    if let Some(validators_dir) = validators_dir {
        services
            .load(
                "Symfony\\Component\\Validator\\Constraints\\",
                &format!("{validators_dir}/*Validator.php"),
            )
            .r#abstract(true)?
            .tag("container.excluded", PhpArray::new())?
            .tag("validator.constraint_validator", PhpArray::new())?;
    }
    services
        .set(Some("validator.expression"), Some(EXPRESSION_VALIDATOR))?
        .args(php_array![
            service("validator.expression_language").null_on_invalid()
        ])?
        .tag(
            "validator.constraint_validator",
            php_array!["alias" => "validator.expression"],
        )?;
    services
        .set(
            Some("validator.expression_language"),
            Some(EXPRESSION_LANGUAGE),
        )?
        .args(php_array![
            service("cache.validator_expression_language").null_on_invalid(),
            constant_providers
        ])?
        .call(
            "registerProvider",
            php_array![service("validator.expression_language_provider").ignore_on_invalid()],
            false,
        )?;
    services
        .set(Some("cache.validator_expression_language"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.system"],
        )?;
    services.set(
        Some("validator.expression_language_provider"),
        Some(EXPRESSION_LANGUAGE_PROVIDER),
    )?;
    services
        .set(Some("validator.email"), Some(EMAIL_VALIDATOR))?
        .args(php_array![abstract_arg("Default mode")])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(
            Some("validator.not_compromised_password"),
            Some(NOT_COMPROMISED_PASSWORD_VALIDATOR),
        )?
        .args(php_array![
            service("http_client").null_on_invalid(),
            param("kernel.charset"),
            false
        ])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(Some("validator.when"), Some(WHEN_VALIDATOR))?
        .args(php_array![
            service("validator.expression_language").null_on_invalid()
        ])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(
            Some("validator.no_suspicious_characters"),
            Some(NO_SUSPICIOUS_CHARACTERS_VALIDATOR),
        )?
        .args(php_array![param("kernel.enabled_locales")])?
        .tag(
            "validator.constraint_validator",
            php_array!["alias" => NO_SUSPICIOUS_CHARACTERS_VALIDATOR],
        )?;
    services
        .set(Some("validator.equal_to"), Some(EQUAL_TO_VALIDATOR))?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(Some("validator.not_equal_to"), Some(NOT_EQUAL_TO_VALIDATOR))?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(Some("validator.identical_to"), Some(IDENTICAL_TO_VALIDATOR))?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(
            Some("validator.not_identical_to"),
            Some(NOT_IDENTICAL_TO_VALIDATOR),
        )?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(Some("validator.less_than"), Some(LESS_THAN_VALIDATOR))?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(
            Some("validator.less_than_or_equal"),
            Some(LESS_THAN_OR_EQUAL_VALIDATOR),
        )?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(Some("validator.greater_than"), Some(GREATER_THAN_VALIDATOR))?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(
            Some("validator.greater_than_or_equal"),
            Some(GREATER_THAN_OR_EQUAL_VALIDATOR),
        )?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(Some("validator.range"), Some(RANGE_VALIDATOR))?
        .args(php_array![Value::Null, service("clock").null_on_invalid()])?
        .tag("validator.constraint_validator", PhpArray::new())?;
    services
        .set(
            Some("validator.property_info_loader"),
            Some(PROPERTY_INFO_LOADER),
        )?
        .args(php_array![
            service("property_info"),
            service("property_info"),
            service("property_info")
        ])?
        .tag("validator.auto_mapper", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "property_info"],
        )?;
    services
        .set(Some("validator.form.attribute_metadata"), Some(FORM))?
        .tag("container.excluded", PhpArray::new())?
        .tag("validator.attribute_metadata", PhpArray::new())?;

    Ok(())
}
