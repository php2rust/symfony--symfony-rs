//! The service definitions of `Resources/config/form.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/form.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_locator,
};

const BOUNDS_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\BoundsType";
const BOUNDS_TYPE_VALIDATOR_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\Type\\BoundsTypeValidatorExtension";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";
const CACHING_FACTORY_DECORATOR: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\CachingFactoryDecorator";
const CHOICE_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType";
const COLOR_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType";
const DEFAULT_CHOICE_LIST_FACTORY: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\DefaultChoiceListFactory";
const DEPENDENCY_INJECTION_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\DependencyInjection\\DependencyInjectionExtension";
const ENUM_FORM_TYPE_GUESSER: &str = "Symfony\\Component\\Form\\EnumFormTypeGuesser";
const FILE_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType";
const FORM_FACTORY: &str = "Symfony\\Component\\Form\\FormFactory";
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";
const FORM_FLOW_TYPE_SESSION_DATA_STORAGE_EXTENSION: &str = "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormFlowTypeSessionDataStorageExtension";
const FORM_REGISTRY: &str = "Symfony\\Component\\Form\\FormRegistry";
const FORM_REGISTRY_INTERFACE: &str = "Symfony\\Component\\Form\\FormRegistryInterface";
const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";
const FORM_TYPE_HTTP_FOUNDATION_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormTypeHttpFoundationExtension";
const FORM_TYPE_VALIDATOR_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\Type\\FormTypeValidatorExtension";
const HTTP_FOUNDATION_REQUEST_HANDLER: &str =
    "Symfony\\Component\\Form\\Extension\\HttpFoundation\\HttpFoundationRequestHandler";
const PHP_ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";
const PROPERTY_ACCESS_DECORATOR: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Factory\\PropertyAccessDecorator";
const REPEATED_TYPE_VALIDATOR_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\Type\\RepeatedTypeValidatorExtension";
const RESOLVED_FORM_TYPE_FACTORY: &str = "Symfony\\Component\\Form\\ResolvedFormTypeFactory";
const RESOLVED_FORM_TYPE_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Form\\ResolvedFormTypeFactoryInterface";
const SERVER_PARAMS: &str = "Symfony\\Component\\Form\\Util\\ServerParams";
const SUBMIT_TYPE_VALIDATOR_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\Type\\SubmitTypeValidatorExtension";
const TEXT_TYPE_HTML_SANITIZER_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\HtmlSanitizer\\Type\\TextTypeHtmlSanitizerExtension";
const TRANSFORMATION_FAILURE_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension";
const TYPE_INFO_FORM_TYPE_GUESSER: &str = "Symfony\\Component\\Form\\TypeInfoFormTypeGuesser";
const TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER: &str =
    "Symfony\\Component\\Form\\CacheWarmer\\TypeInfoFormTypeGuesserCacheWarmer";
const UPLOAD_VALIDATOR_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\Type\\UploadValidatorExtension";
const VALIDATOR_TYPE_GUESSER: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ValidatorTypeGuesser";
const VIOLATION_MAPPER: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper";
const VIOLATION_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapperInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("form.resolved_type_factory"),
        Some(RESOLVED_FORM_TYPE_FACTORY),
    )?;
    services.alias(
        RESOLVED_FORM_TYPE_FACTORY_INTERFACE,
        "form.resolved_type_factory",
    )?;
    services
        .set(Some("form.violation_mapper"), Some(VIOLATION_MAPPER))?
        .args(php_array![
            service("twig.form.renderer").ignore_on_invalid(),
            service("translator").ignore_on_invalid(),
            service("validator").ignore_on_invalid()
        ])?;
    services.alias(VIOLATION_MAPPER_INTERFACE, "form.violation_mapper")?;
    services
        .set(Some("form.registry"), Some(FORM_REGISTRY))?
        .args(php_array![
            php_array![service("form.extension")],
            service("form.resolved_type_factory")
        ])?;
    services.alias(FORM_REGISTRY_INTERFACE, "form.registry")?;
    services
        .set(Some("form.factory"), Some(FORM_FACTORY))?
        .args(php_array![service("form.registry")])?;
    services.alias(FORM_FACTORY_INTERFACE, "form.factory")?;
    services
        .set(Some("form.extension"), Some(DEPENDENCY_INJECTION_EXTENSION))?
        .args(php_array![
            abstract_arg(concat!(
                "All services with tag \"form.type\" are stored in a service ",
                "locator by FormPass"
            )),
            abstract_arg(concat!(
                "All services with tag \"form.type_extension\" are stored here ",
                "by FormPass"
            )),
            abstract_arg("All services with tag \"form.type_guesser\" are stored here by FormPass")
        ])?;
    services
        .set(
            Some("form.type_guesser.validator"),
            Some(VALIDATOR_TYPE_GUESSER),
        )?
        .args(php_array![service(
            "validator.mapping.class_metadata_factory"
        )])?
        .tag("form.type_guesser", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "validator"],
        )?;
    services
        .set(
            Some("form.type_guesser.enum_type"),
            Some(ENUM_FORM_TYPE_GUESSER),
        )?
        .tag("form.type_guesser", PhpArray::new())?;
    services
        .set(
            Some("form.type_guesser.type_info"),
            Some(TYPE_INFO_FORM_TYPE_GUESSER),
        )?
        .args(php_array![
            service("type_info.resolver").null_on_invalid(),
            service("form.type_guesser.type_info.cache").null_on_invalid()
        ])?
        .tag("form.type_guesser", PhpArray::new())?;
    services
        .set(
            Some("form.type_guesser.type_info.cache_warmer"),
            Some(TYPE_INFO_FORM_TYPE_GUESSER_CACHE_WARMER),
        )?
        .args(php_array![
            abstract_arg("the guessed fields of the data classes, set by FormPass"),
            "%kernel.build_dir%/form_type_guesser.php",
            service("type_info.resolver").null_on_invalid()
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(Some("cache.form"), None)?
        .parent("cache.system")?
        .private()?
        .tag("cache.pool", PhpArray::new())?;
    services
        .set(
            Some("form.type_guesser.type_info.cache"),
            Some(CACHE_ITEM_POOL_INTERFACE),
        )?
        .factory(php_array![PHP_ARRAY_ADAPTER, "create"])?
        .args(php_array![
            "%kernel.build_dir%/form_type_guesser.php",
            service("cache.form")
        ])?;
    services.alias("form.property_accessor", "property_accessor")?;
    services.set(
        Some("form.choice_list_factory.default"),
        Some(DEFAULT_CHOICE_LIST_FACTORY),
    )?;
    services
        .set(
            Some("form.choice_list_factory.property_access"),
            Some(PROPERTY_ACCESS_DECORATOR),
        )?
        .args(php_array![
            service("form.choice_list_factory.default"),
            service("form.property_accessor")
        ])?;
    services
        .set(
            Some("form.choice_list_factory.cached"),
            Some(CACHING_FACTORY_DECORATOR),
        )?
        .args(php_array![service(
            "form.choice_list_factory.property_access"
        )])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.alias(
        "form.choice_list_factory",
        "form.choice_list_factory.cached",
    )?;
    services
        .set(Some("form.type.form"), Some(FORM_TYPE))?
        .args(php_array![service("form.property_accessor")])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(Some("form.type.choice"), Some(CHOICE_TYPE))?
        .args(php_array![
            service("form.choice_list_factory"),
            service("translator").ignore_on_invalid()
        ])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(Some("form.type.file"), Some(FILE_TYPE))?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(Some("form.type.color"), Some(COLOR_TYPE))?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(Some("form.type.bounds"), Some(BOUNDS_TYPE))?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag("form.type", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.form.transformation_failure_handling"),
            Some(TRANSFORMATION_FAILURE_EXTENSION),
        )?
        .args(php_array![service("translator").ignore_on_invalid()])?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.form.html_sanitizer"),
            Some(TEXT_TYPE_HTML_SANITIZER_EXTENSION),
        )?
        .args(php_array![tagged_locator(
            "html_sanitizer",
            Some("sanitizer"),
            PhpArray::new(),
            true
        )])?
        .tag("form.type_extension", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "html_sanitizer"],
        )?;
    services
        .set(
            Some("form.type_extension.form.http_foundation"),
            Some(FORM_TYPE_HTTP_FOUNDATION_EXTENSION),
        )?
        .args(php_array![service(
            "form.type_extension.form.request_handler"
        )])?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.form.flow.session_data_storage"),
            Some(FORM_FLOW_TYPE_SESSION_DATA_STORAGE_EXTENSION),
        )?
        .args(php_array![service("request_stack").ignore_on_invalid()])?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.form.request_handler"),
            Some(HTTP_FOUNDATION_REQUEST_HANDLER),
        )?
        .args(php_array![service("form.server_params")])?;
    services
        .set(Some("form.server_params"), Some(SERVER_PARAMS))?
        .args(php_array![service("request_stack")])?;
    services
        .set(
            Some("form.type_extension.form.validator"),
            Some(FORM_TYPE_VALIDATOR_EXTENSION),
        )?
        .args(php_array![
            service("validator"),
            service("form.violation_mapper"),
            service("twig.form.renderer").ignore_on_invalid(),
            service("translator").ignore_on_invalid()
        ])?
        .tag("form.type_extension", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "validator"],
        )?;
    services
        .set(
            Some("form.type_extension.bounds.validator"),
            Some(BOUNDS_TYPE_VALIDATOR_EXTENSION),
        )?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.repeated.validator"),
            Some(REPEATED_TYPE_VALIDATOR_EXTENSION),
        )?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.submit.validator"),
            Some(SUBMIT_TYPE_VALIDATOR_EXTENSION),
        )?
        .tag("form.type_extension", PhpArray::new())?;
    services
        .set(
            Some("form.type_extension.upload.validator"),
            Some(UPLOAD_VALIDATOR_EXTENSION),
        )?
        .args(php_array![
            service("translator"),
            param("validator.translation_domain")
        ])?
        .tag("form.type_extension", PhpArray::new())?;

    Ok(())
}
