//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\validator.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! The directory of `EmailValidator`'s file, which the file's `load()`
//! globs for the built-in constraint validators, comes from the class
//! registry; the files are the ones on disk there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/validator.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_locator,
};

/// `EmailValidator::class`, whose directory holds the constraint
/// validators.
pub(super) const EMAIL_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Constraints\\EmailValidator";

/// The comparison validators, each `[null, service('clock')->nullOnInvalid()]`.
const COMPARISONS: &[(&str, &str)] = &[
    ("validator.equal_to", "EqualToValidator"),
    ("validator.not_equal_to", "NotEqualToValidator"),
    ("validator.identical_to", "IdenticalToValidator"),
    ("validator.not_identical_to", "NotIdenticalToValidator"),
    ("validator.less_than", "LessThanValidator"),
    ("validator.less_than_or_equal", "LessThanOrEqualValidator"),
    ("validator.greater_than", "GreaterThanValidator"),
    (
        "validator.greater_than_or_equal",
        "GreaterThanOrEqualValidator",
    ),
    ("validator.range", "RangeValidator"),
];

/// `return static function (ContainerConfigurator $container) { ... }`;
/// `validators_dir` is `\dirname((new \ReflectionClass(EmailValidator::class))->getFileName())`.
pub(super) fn configure(container: &ContainerConfigurator, validators_dir: &str) -> Result<()> {
    container.parameters().set(
        "validator.mapping.cache.file",
        "%kernel.build_dir%/validation.php",
    )?;

    let services = container.services()?;
    services
        .set(
            Some("validator"),
            Some("Symfony\\Component\\Validator\\Validator\\ValidatorInterface"),
        )?
        .factory(php_array![service("validator.builder"), "getValidator"])?;
    services.alias(
        "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
        "validator",
    )?;

    services
        .set(
            Some("validator.builder"),
            Some("Symfony\\Component\\Validator\\ValidatorBuilder"),
        )?
        .factory(php_array![
            "Symfony\\Component\\Validator\\Validation",
            "createValidatorBuilder",
        ])?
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
            Some("Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\ValidatorCacheWarmer"),
        )?
        .args(php_array![
            service("validator.builder"),
            param("validator.mapping.cache.file"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;

    services
        .set(
            Some("validator.mapping.cache.adapter"),
            Some("Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter"),
        )?
        .factory(php_array![
            "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter",
            "create",
        ])?
        .args(php_array![
            param("validator.mapping.cache.file"),
            service("cache.validator"),
        ])?;

    services
        .set(
            Some("validator.validator_factory"),
            Some("Symfony\\Component\\Validator\\ContainerConstraintValidatorFactory"),
        )?
        .args(php_array![abstract_arg("Constraint validators locator")])?;

    // lists the built-in constraints for the translation extractor; as excluded definitions, they are never instantiated
    services
        .load(
            "Symfony\\Component\\Validator\\Constraints\\",
            &format!("{validators_dir}/*Validator.php"),
        )
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?
        .tag("validator.constraint_validator", PhpArray::new())?;

    services
        .set(
            Some("validator.expression"),
            Some("Symfony\\Component\\Validator\\Constraints\\ExpressionValidator"),
        )?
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
            Some("Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"),
        )?
        .args(php_array![
            service("cache.validator_expression_language").null_on_invalid()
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
        .tag("cache.pool", PhpArray::new())?;

    services.set(
        Some("validator.expression_language_provider"),
        Some("Symfony\\Component\\Validator\\Constraints\\ExpressionLanguageProvider"),
    )?;

    services
        .set(Some("validator.email"), Some(EMAIL_VALIDATOR))?
        .args(php_array![abstract_arg("Default mode")])?
        .tag("validator.constraint_validator", PhpArray::new())?;

    services
        .set(
            Some("validator.not_compromised_password"),
            Some("Symfony\\Component\\Validator\\Constraints\\NotCompromisedPasswordValidator"),
        )?
        .args(php_array![
            service("http_client").null_on_invalid(),
            param("kernel.charset"),
            false,
        ])?
        .tag("validator.constraint_validator", PhpArray::new())?;

    services
        .set(
            Some("validator.when"),
            Some("Symfony\\Component\\Validator\\Constraints\\WhenValidator"),
        )?
        .args(php_array![
            service("validator.expression_language").null_on_invalid()
        ])?
        .tag("validator.constraint_validator", PhpArray::new())?;

    let no_suspicious_characters =
        "Symfony\\Component\\Validator\\Constraints\\NoSuspiciousCharactersValidator";
    services
        .set(
            Some("validator.no_suspicious_characters"),
            Some(no_suspicious_characters),
        )?
        .args(php_array![param("kernel.enabled_locales")])?
        .tag(
            "validator.constraint_validator",
            php_array!["alias" => no_suspicious_characters],
        )?;

    for (id, class) in COMPARISONS {
        services
            .set(
                Some(id),
                Some(&format!(
                    "Symfony\\Component\\Validator\\Constraints\\{class}"
                )),
            )?
            .args(php_array![Value::Null, service("clock").null_on_invalid()])?
            .tag("validator.constraint_validator", PhpArray::new())?;
    }

    services
        .set(
            Some("validator.property_info_loader"),
            Some("Symfony\\Component\\Validator\\Mapping\\Loader\\PropertyInfoLoader"),
        )?
        .args(php_array![
            service("property_info"),
            service("property_info"),
            service("property_info"),
        ])?
        .tag("validator.auto_mapper", PhpArray::new())?;

    services
        .set(
            Some("validator.form.attribute_metadata"),
            Some("Symfony\\Component\\Form\\Form"),
        )?
        .tag("container.excluded", PhpArray::new())?
        .tag("validator.attribute_metadata", PhpArray::new())?;

    Ok(())
}
